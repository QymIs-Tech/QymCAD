//! What is under the pointer. The one job owned here: the one question the click, the hover, the menu and the box ask
//! ([`Picker`]), and the one point of the model a turn, a pan, a zoom and a look-at hold ([`point_under`]).
//!
//! A click on nothing is a place, not a miss, when the tool in hand wishes for a place of that kind: the place of space
//! is the point under the pointer by [`point_under`], the place of a sheet the sheet point under it. Reported
//! behaviour: a primitive placed by a click on empty ground had no point to stand at, because the pick answered
//! "nothing" and the tool was never asked.
//!
//! On a sheet, a tool that takes a place of the sheet (a drawing tool) takes the place the cursor snapped to, by the
//! one snap ([`snap_sheet`] and [`Snapped::hit`]): an end, a middle, a crossing, a node of the grid. What lights under
//! the pointer is that same hit, so the point a click lays is the point that lit.
//!
//! [`Snapped::hit`]: qymcad_pick::Snapped::hit

use std::cell::OnceCell;

use qymcad_doc::{Id, SketchPointRec};
use qymcad_math::{Best, Point2, Point3};
use qymcad_pick::space::{FacesSeen, SpaceScene, in_box, pick_clicked_handle, pick_space, surface_under};
use qymcad_pick::{
    EmptyPlace, Hit, PickScope, PlaceKind, PointerAt, ReachTable, ScreenBox, SheetScene, SnapAsk, SnapSettings,
    Snapped, WantKind, Wants, in_box_sheet, pick_over_sheet, pick_sheet, snap_sheet,
};
use qymcad_scene::Scene;
use qymcad_select::Modifiers;
use qymcad_settings::PickPrecision;
use qymcad_view::{Camera, Depth, ScreenPoint};

/// How the cursor snaps on the sheet of the open sketch while a tool that takes a place of the sheet is in hand.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SheetSnap<'a> {
    /// The person's snapping choices.
    pub settings: SnapSettings,
    /// Where the line being drawn starts, when one is: the place it touches a curve is offered first.
    pub drawing_from: Option<Point2>,
    /// The first node of a spline being drawn that a click back on closes it: a vertex of the snap.
    pub closes_at: Option<Point2>,
    /// The points a drag moves: no targets of the snap.
    pub moving: &'a [Id<SketchPointRec>],
}

impl SheetSnap<'_> {
    /// What to ask of the sheet when the cursor is at `at`, with these choices.
    fn ask(&self, at: PointerAt) -> SnapAsk {
        SnapAsk {
            at,
            settings: self.settings,
            drawing_from: self.drawing_from,
            closes_at: self.closes_at,
            moving: self.moving.to_vec(),
        }
    }
}

/// What is under the pointer.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Under {
    /// What the pointer takes; `None` for nothing.
    pub hit: Option<Hit>,
    /// Where the cursor snapped, when `hit` is what it snapped to.
    pub snapped: Option<Snapped>,
}

/// WHAT IS UNDER THE POINTER, ASKED ONCE A FRAME: the first place asked is kept with its answer, and the hover, a click
/// and the mark of the snap at that place read it. It lives in the frame, so the scene, the view and the wish it was
/// asked of stand as long as it does.
#[derive(Default)]
pub(crate) struct UnderOnce {
    asked: OnceCell<UnderAt>,
}

/// A place asked and what is under it.
struct UnderAt {
    at: PointerAt,
    under: Under,
}

impl UnderOnce {
    /// What is under `at`, asked by `ask` unless it is the place kept.
    pub(crate) fn of(&self, at: PointerAt, ask: impl Fn() -> Under) -> Under {
        let kept = self.asked.get_or_init(|| UnderAt { at, under: ask() });
        if kept.at == at { kept.under } else { ask() }
    }
}

/// Whether a tool of the wish `wants` lays places of a sheet that snaps by `snap`: its places are the snap's then.
pub(crate) fn lays_places(snap: Option<&SheetSnap<'_>>, wants: &Wants) -> bool {
    snap.is_some() && wants.takes(WantKind::Place(PlaceKind::Sheet))
}

/// THE PICKER of one frame: the view shown, with what the pick reads in it.
#[derive(Clone, Copy)]
pub enum Picker<'a> {
    /// The 3D view: the scene, the camera and the layouts drawn over it.
    Space(SpaceScene<'a>),
    /// The sheet of the open sketch.
    Sheet {
        /// What the sheet shows.
        scene: SheetScene<'a>,
        /// How the cursor snaps on it; `None` where nothing snaps.
        snap: Option<&'a SheetSnap<'a>>,
    },
}

impl Picker<'_> {
    /// What the pointer at `at` takes by `wants`: the thing the one picker finds, else the place under the pointer
    /// when the wish takes a place of this view's kind, else `None`. On a sheet that snaps, a wish that takes a place
    /// of the sheet takes what the cursor snapped to (a handle or a glyph laid over the sheet still comes first, and
    /// so does a text of the sketch when the wish takes one - the text tool answers a click on a label standing there):
    /// the snapped thing when the wish takes its kind, else the place of the sheet it snapped to.
    #[must_use]
    pub fn hit(&self, at: PointerAt, wants: &Wants, reach: &ReachTable) -> Under {
        if let Picker::Sheet { scene, snap: Some(snap) } = self
            && lays_places(Some(snap), wants)
        {
            return match pick_over_sheet(scene, at, wants, reach) {
                Some(over) => Under { hit: Some(over), snapped: None },
                None => snapped(scene, snap, at, wants, *reach),
            };
        }
        Under { hit: self.thing(at, wants, *reach).or_else(|| self.place(at.screen, wants)), snapped: None }
    }

    /// The thing of the view under `at` the one picker finds by `wants`, with no place and no snap: what a press takes
    /// to drag.
    pub(crate) fn thing(&self, at: PointerAt, wants: &Wants, reach: ReachTable) -> Option<Hit> {
        match self {
            Picker::Space(scene) => pick_space(scene, at, wants, &reach),
            Picker::Sheet { scene, .. } => pick_sheet(scene, at, wants, &reach),
        }
    }

    /// Where the cursor at `at` snaps on a sheet that snaps, and to what: the mark of the snap is drawn from it. `None`
    /// in the 3D view and on a sheet that does not snap.
    pub(crate) fn snap_at(&self, at: PointerAt, reach: ReachTable) -> Option<Snapped> {
        let Picker::Sheet { scene, snap: Some(snap) } = self else { return None };
        Some(snap_sheet(scene, &snap.ask(at), &reach))
    }

    /// Where the cursor at `at` snaps on a sheet while a drag moves points of it ([`SheetSnap::moving`], no targets),
    /// and to what: the mark of the snap is drawn from it; `None` in the 3D view, on a sheet that does not snap, and
    /// while no point of the sheet moves.
    pub(crate) fn snapped(&self, at: PointerAt, reach: ReachTable) -> Option<Snapped> {
        let Picker::Sheet { snap: Some(snap), .. } = self else { return None };
        if snap.moving.is_empty() {
            return None;
        }
        self.snap_at(at, reach)
    }

    /// What a box takes by `wants`, by the rule its direction gives.
    #[must_use]
    pub fn in_box(&self, frame: ScreenBox, wants: &Wants) -> Vec<Hit> {
        match self {
            Picker::Space(scene) => in_box(scene, frame, wants),
            Picker::Sheet { scene, .. } => in_box_sheet(scene, frame, wants),
        }
    }

    /// Whether the press at `at` begins on the model: a face of a body shown is under it. A drag of the program's own
    /// layout turns the view from the model and draws a box from empty space.
    pub(crate) fn on_model(&self, at: ScreenPoint) -> bool {
        match self {
            Picker::Space(scene) => face_at(scene, at).is_some(),
            Picker::Sheet { .. } => false,
        }
    }

    /// The layout element under `at` that a drag takes: a handle, in the 3D view; a sheet takes no handle by itself.
    pub(crate) fn handle(&self, at: ScreenPoint, reach: ReachTable) -> Option<Hit> {
        let Picker::Space(_) = self else { return None };
        let wants = Wants { kinds: vec![WantKind::Handle], scope: PickScope::AnyVisible };
        self.thing(PointerAt { screen: at, modifiers: Modifiers::NONE }, &wants, reach)
    }

    /// The handle under `at` a click takes before what lies under it: a handle only clicked (the end a share counts
    /// from, the first leg of a bevel), the nearest of them, whatever handle that drags stands as near. A handle that
    /// drags is no click's: it lies along an edge (the arrow of a point along it), and a click on the edge there is
    /// the edge's.
    pub(crate) fn clicked_handle(&self, at: ScreenPoint, reach: ReachTable) -> Option<Hit> {
        let Picker::Space(scene) = self else { return None };
        pick_clicked_handle(scene, at, &reach)
    }

    /// The body under `at` that the gesture of taking a part carries.
    pub(crate) fn body(&self, at: ScreenPoint, reach: ReachTable) -> Option<Hit> {
        let wants = Wants { kinds: vec![WantKind::Body], scope: PickScope::InContext };
        match self {
            Picker::Space(scene) => {
                pick_space(scene, PointerAt { screen: at, modifiers: Modifiers::NONE }, &wants, &reach)
            }
            Picker::Sheet { .. } => None,
        }
    }

    /// The place under `at`, when `wants` takes a place of this view's kind.
    fn place(&self, at: ScreenPoint, wants: &Wants) -> Option<Hit> {
        let place = match self {
            Picker::Space(scene) if wants.takes(WantKind::Place(PlaceKind::Space)) => {
                EmptyPlace::Space { at: point_under(scene.scene, scene.camera, at) }
            }
            Picker::Sheet { scene, .. } if wants.takes(WantKind::Place(PlaceKind::Sheet)) => {
                EmptyPlace::Sheet { sketch: scene.sketch.sketch, at: scene.sheet.unproject(at) }
            }
            Picker::Space(_) | Picker::Sheet { .. } => return None,
        };
        Some(Hit::Place { place })
    }
}

/// Whether `hit` is an element of a layout drawn over the view (a handle of the tool, a glyph): it is taken where it is
/// drawn, before any snap.
pub(crate) fn laid_over(hit: &Hit) -> bool {
    matches!(hit, Hit::Handle { .. } | Hit::Glyph { .. })
}

/// What a click on the sheet of `scene` takes where the cursor at `at` snaps: the snapped thing when `wants` takes its
/// kind, else the place of the sheet the cursor snapped to.
fn snapped(scene: &SheetScene<'_>, snap: &SheetSnap<'_>, at: PointerAt, wants: &Wants, reach: ReachTable) -> Under {
    let snapped = snap_sheet(scene, &snap.ask(at), &reach);
    let found = snapped.hit(scene);
    let hit = if wants.takes(found.kind()) {
        found
    } else {
        Hit::Place { place: EmptyPlace::Sheet { sketch: scene.sketch.sketch, at: snapped.point } }
    };
    Under { hit: Some(hit), snapped: Some(snapped) }
}

/// THE POINT OF THE FACE OF A BODY THE VIEW SHOWS under `at`, by the one picker, through the face alone: no layout, no
/// edge, no point; `None` where no face is under it.
#[must_use]
pub fn face_at(scene: &SpaceScene<'_>, at: ScreenPoint) -> Option<Point3> {
    let faces = Wants { kinds: vec![WantKind::Face], scope: PickScope::AnyVisible };
    let bare = SpaceScene { scene: scene.scene, camera: scene.camera, layouts: &[], sketch: None, faces: scene.faces };
    let reach = ReachTable { precision: PickPrecision::Normal };
    match pick_space(&bare, PointerAt { screen: at, modifiers: Modifiers::NONE }, &faces, &reach)? {
        Hit::Face { at: point, .. } => Some(point),
        Hit::Edge { .. }
        | Hit::Corner { .. }
        | Hit::Body { .. }
        | Hit::Plane { .. }
        | Hit::Axis { .. }
        | Hit::DatumPoint { .. }
        | Hit::Sketch { .. }
        | Hit::Contour { .. }
        | Hit::Glyph { .. }
        | Hit::Handle { .. }
        | Hit::Row { .. }
        | Hit::Place { .. } => None,
    }
}

/// THE POINT UNDER the screen point `at` that the view turns about, a pan grabs, a zoom holds, a middle click looks at
/// and a tool placed in space is put at: the point of the face of a body seen there, else of any surface drawn solid
/// there ([`qymcad_pick::space::surface_under`]: the table under the stock, picked as no thing); over empty space the
/// point of the ray there at the depth of the body whose box lands nearest to `at` on the screen, of the bodies wholly
/// in front of the eye; and only with no body in sight, the point of the plane through the centre square to the view.
///
/// The plane through the centre alone answered over empty space, and after a view framed at 4 m was wheeled down to a
/// part, that centre stood metres away from anything on the screen: the view turned about a point far off the part.
#[must_use]
pub fn point_under(scene: &Scene, camera: &Camera, at: ScreenPoint) -> Point3 {
    let bare = SpaceScene { scene, camera, layouts: &[], sketch: None, faces: FacesSeen::Front };
    if let Some(point) = face_at(&bare, at).or_else(|| surface_under(&bare, at)) {
        return point;
    }
    let depth = nearest_body_depth(scene, camera, at).unwrap_or(Depth::CENTRE);
    camera.on_ray_at_depth(at, depth)
}

/// The depth of the middle of the body whose box lands nearest to `at`, of the bodies standing wholly in front of the
/// eye.
fn nearest_body_depth(scene: &Scene, camera: &Camera, at: ScreenPoint) -> Option<Depth> {
    let inv = camera.inv_d_eye();
    let lens = camera.lens();
    let mut best = Best::least();
    for item in scene.items() {
        let Some(span) = item.bounds() else { continue };
        let projected: Vec<_> = span.corners().into_iter().map(|c| lens.project(c)).collect();
        // A box reaching behind the eye, or cut by it, is no body in sight.
        if inv > 0.0 && projected.iter().any(|p| p.depth.mm * inv <= -1.0) {
            continue;
        }
        let gap = gap_to_box(at, projected.iter().map(|p| p.screen));
        best.offer_with(gap, || lens.project(span.min.lerp(span.max, 0.5)).depth);
    }
    best.found()
}

/// How far `at` is from the screen box of `points`: nought inside it.
fn gap_to_box(at: ScreenPoint, points: impl Iterator<Item = ScreenPoint>) -> f64 {
    let mut min = ScreenPoint { x: f64::INFINITY, y: f64::INFINITY };
    let mut max = ScreenPoint { x: f64::NEG_INFINITY, y: f64::NEG_INFINITY };
    for p in points {
        min = ScreenPoint { x: min.x.min(p.x), y: min.y.min(p.y) };
        max = ScreenPoint { x: max.x.max(p.x), y: max.y.max(p.y) };
    }
    let dx = (min.x - at.x).max(at.x - max.x).max(0.0);
    let dy = (min.y - at.y).max(at.y - max.y).max(0.0);
    dx.hypot(dy)
}
