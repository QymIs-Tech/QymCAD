//! THE PRODUCER of the overlays of the scene: what the 3D view draws over the bodies from the scene itself, and what
//! lights. The one job owned here: lay the datums by [`SceneDatum::shape`], the base planes by
//! [`SceneBasePlane::square`], the sketches shown by their curves, points and texts, and the thing under the pointer or
//! selected (a contour of a sketch among them) in the meaning it has, so every painter draws one list and the pick
//! takes a plane where its square is drawn.
//!
//! [`SceneDatum::shape`]: qymcad_scene::SceneDatum
//! [`SceneBasePlane::square`]: qymcad_scene::SceneBasePlane

use std::collections::{BTreeSet, HashSet};
use std::sync::Arc;

use qymcad_doc::{AnyId, EntityRec, EntityUse, Id, ItemRef, SketchPointRec, SketchRec, TopoKind};
use qymcad_math::work::{WorkKind, did};
use qymcad_math::{Point2, Point3, tol};
use qymcad_ops::CarriedSketch;
use qymcad_pick::{AxisRef, Hit, HitLayout, HitShape, PlaneRef, SheetAxis, SketchHit, SnapKind, Snapped};
use qymcad_raster::{
    Anchor, Cover, Dash, GlyphPiece, GlyphShape, OverDepth, Overlay, OverlayList, OverlayRole, RegionFill, Space,
    Stroke, VIEW_NUMBERS, VeilLook, plane_sheet,
};
use qymcad_scene::{
    CurveSource, DatumShape, DrawnSquare, EdgeKey, Paint, PointStands, Scene, SceneCurve, SceneSketch, SketchPointRole,
};
use qymcad_select::{Picked, SubRef};
use qymcad_tool::PointsShown;
use qymcad_view::{ScreenPoint, ScreenVec};

/// The width of the line of a plane's square, points.
const PLANE_LINE: f64 = 1.2;
/// The width of a datum axis, and of the normal of a datum plane, points.
const AXIS_LINE: f64 = 1.5;
/// The width of a datum axis selected, points.
const DATUM_AXIS_HOT_LINE: f64 = 2.6;
/// The width of the outline of a datum plane at rest, points.
const DATUM_PLANE_LINE: f64 = 1.0;
/// The width of the outline of a datum plane selected, points.
const DATUM_PLANE_HOT_LINE: f64 = 2.0;
/// The length of the normal drawn from the middle of a datum plane, mm.
const DATUM_NORMAL_MM: f64 = 20.0;
/// How far each arm of the cross of a datum point reaches from it, points; selected.
const DATUM_CROSS: f64 = 4.5;
const DATUM_CROSS_HOT: f64 = 6.0;
/// The width of the arms of the cross of a datum point, points.
const DATUM_CROSS_LINE: f64 = 1.6;
/// The radius of the ring of a datum point as a share of its arm.
const DATUM_RING_SHARE: f64 = 0.7;
/// The width of the outline of a plane a pick lights, points.
const LIT_PLANE_LINE: f64 = 2.0;
/// The width of a sketch's curve, points.
const SKETCH_LINE: f64 = 1.5;
/// The radius of a sketch point's dot, points.
const POINT_DOT: f64 = 2.5;
/// The radius of a sketch point's dot on its sheet, points: the size the released sheet drew a node at. The origin
/// is not drawn there as a point: the grid of the sheet rings it in the colour of the active.
const SHEET_POINT_DOT: f64 = 3.0;
/// The radius of the ring of a sketch's origin, points.
const ORIGIN_RING: f64 = 3.0;
/// The width of what lights, points: the width of a picked edge ([`qymcad_raster::LineNumbers::picked_edge_points`]).
const LIT_LINE: f64 = VIEW_NUMBERS.lines.picked_edge_points;
/// The radius of a lit point, points.
const LIT_DOT: f64 = 4.5;
/// The width of a closed contour under the pointer, points: a half point over a sketch's line at rest.
const CONTOUR_HOVER_LINE: f64 = 2.0;
/// The width of the lines of a sketch selected, and of a closed contour selected, points: a point over a sketch's line
/// at rest, so what is taken reads at a glance and still under the 3 points of a profile a command picked.
const SELECTED_SKETCH_LINE: f64 = 2.5;
/// The width of the lines of a sketch under the pointer in the 3D view, points: as bold as a sketch selected, so
/// pointing at a sketch reads as pointing at a face or an edge does.
const HOVERED_SKETCH_LINE: f64 = 2.5;
/// The width of the letters of a text on the sheet of its sketch, points: a fifth of a point over a line at rest, so a
/// caption reads apart from the geometry around it.
const ANNOTATION_LINE: f64 = 1.7;
/// The width of an axis of a sheet selected, points: the released sketch drew it 2.2 wide in the colour of the
/// selection over the 1.2 of an axis at rest.
const SELECTED_AXIS_LINE: f64 = 2.2;
/// How far an axis of a sheet selected is drawn each way from the origin, mm: past any view of a sheet, so it runs
/// across the whole view as the axis at rest does.
const AXIS_REACH_MM: f64 = 1.0e6;

/// Whether the base planes of the component worked in are drawn.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum BasePlanes {
    /// Drawn, and taken by the pick where no body is.
    Shown,
    /// Not drawn.
    Hidden,
}

/// Which view the overlays of the scene are laid for: a sketch at rest is drawn in its own colours in each.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum MarksView {
    /// The 3D view: the lines of a sketch at rest in the colour of a sketch shown in the model.
    Space,
    /// The flat view of a sheet: the lines of a sketch at rest in the colour of a contour, its lines being its
    /// contours.
    Sheet,
}

/// What the overlays of the scene lay.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MarksAsk<'a> {
    /// Whether the base planes are drawn.
    pub base_planes: BasePlanes,
    /// The view they are laid for.
    pub view: MarksView,
    /// How defined the points of the open sketch are, where it was judged: each point drawn in the colour of how
    /// defined it is.
    pub points: Option<PointsJudged<'a>>,
    /// The sketch open in the editor: only its points are drawn. A closed sketch shows its curves and texts alone, as
    /// the released program drew it in 3D (the contours, no point and no origin).
    pub open: Option<Id<SketchRec>>,
    /// What a drag carries of the open sketch: the curves carried are laid in a list of their own.
    pub carried: Option<&'a CarriedSketch>,
    /// The sag the curves are drawn with: smooth at the scale of the view ([`tol::sag_on_screen`]).
    pub sag: qymcad_math::Length,
}

/// How defined the points of a sketch are: the ones a motion its constraints allow still moves, and whether its
/// constraints argue.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PointsJudged<'a> {
    /// The sketch.
    pub sketch: Id<SketchRec>,
    /// The points still free.
    pub free: &'a BTreeSet<Id<SketchPointRec>>,
    /// The centres of the circles whose radius is still free.
    pub free_radii: &'a BTreeSet<Id<SketchPointRec>>,
    /// The points the constraints that argue tie.
    pub arguing: &'a BTreeSet<Id<SketchPointRec>>,
    /// Whether its constraints argue.
    pub argue: Argue,
    /// Which of its points stand at rest.
    pub shown: PointsShown,
}

/// Whether the constraints of a sketch argue with each other.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Argue {
    /// They hold together.
    No,
    /// They cannot all hold.
    Yes,
}

mod snap;
pub use snap::snap_overlays;

mod lit;
use lit::Lit;

/// THE MARKS OF THE SCENE IN FOUR LISTS, apart by what moves them: each is kept from frame to frame and drawn from a
/// buffer of the card ([`qymcad_raster::KeptList`]), what a drag carries of the open sketch apart from what stands.
#[derive(Clone, Debug)]
pub struct SceneMarks {
    /// The datums and the base planes.
    pub standing: Arc<OverlayList>,
    /// The sketches shown but the open one, and the free contours.
    pub sketches: Arc<OverlayList>,
    /// The open sketch, but what a drag carries of it.
    pub open: Arc<OverlayList>,
    /// What a drag carries of the open sketch.
    pub carried: Arc<OverlayList>,
}

impl SceneMarks {
    /// THE MARKS OF `scene` AS `ask` SAYS: the datums shown by their shapes, the base planes by their squares, the
    /// sketches shown by their curves (construction dashed; at rest in the colour of a sketch in the model in the 3D
    /// view and of a contour on a sheet), the outlines of their texts (solid, in the colour of an annotation on a
    /// sheet), and their points (the origin as a ring). A datum painted as selected is drawn in the colour of the
    /// selection, a sketch painted as selected in the colour of a sketch selected, its lines bolder. The marks of a
    /// sketch are drawn over the bodies, where the pick takes them. The free contours are drawn as the curves of a
    /// sketch, on the XY plane of the world.
    #[must_use]
    pub fn lay(scene: &Scene, ask: MarksAsk<'_>) -> SceneMarks {
        let mut standing = OverlayList::new();
        for datum in scene.datums() {
            standing.items.extend(datum_marks(datum.shape, datum.look.paint));
        }
        if ask.base_planes == BasePlanes::Shown {
            for plane in scene.base_planes() {
                let role = if plane.look.paint == Paint::Hot { OverlayRole::Selected } else { OverlayRole::Plane };
                standing.items.push(square(&plane.square, role, PLANE_LINE));
            }
        }
        let mut sketches = OverlayList::new();
        let mut open = OverlayList::new();
        let mut carried = OverlayList::new();
        for sketch in scene.sketches() {
            let points = ask.points.filter(|points| points.sketch == sketch.sketch);
            let mut marking =
                Marking { view: ask.view, points, drawn: PointsDrawn::Hidden, sag: ask.sag, part: Part::Whole };
            if ask.open == Some(sketch.sketch) {
                marking.drawn = PointsDrawn::Drawn;
                if let Some(points) = ask.carried {
                    marking.part = Part::Carried(points);
                    sketch_marks(sketch, &marking, &mut carried);
                    marking.part = Part::Standing(points);
                }
                sketch_marks(sketch, &marking, &mut open);
            } else {
                sketch_marks(sketch, &marking, &mut sketches);
            }
        }
        let rest = RestOf::view(ask.view).curves;
        for free in scene.free_contours() {
            let look = sketch_line(EntityUse::Geometry, free.look.paint, rest);
            for curve in &free.curves {
                let points = curve.polyline(ask.sag).into_iter().map(|p| Point3::at(p, 0.0)).collect();
                sketches.items.push(Overlay::Lines {
                    space: Space::World,
                    points,
                    role: look.role,
                    stroke: look.stroke,
                });
            }
        }
        SceneMarks {
            standing: Arc::new(standing),
            sketches: Arc::new(sketches),
            open: Arc::new(open),
            carried: Arc::new(carried),
        }
    }
}

/// The marks of a datum of `shape`, as the released view drew them: a plane by its outline in the colour of a plane
/// at rest with its normal, an axis by a solid line, a point by a cross in a ring; a datum selected bolder, in the
/// colour of the highlight.
fn datum_marks(shape: DatumShape, paint: Paint) -> Vec<Overlay> {
    let hot = paint == Paint::Hot;
    let pick = |plain: OverlayRole| if hot { OverlayRole::Highlight } else { plain };
    match shape {
        DatumShape::Square(drawn) => {
            let width = if hot { DATUM_PLANE_HOT_LINE } else { DATUM_PLANE_LINE };
            let origin = drawn.frame.origin;
            let tip = origin + drawn.frame.normal().get() * DATUM_NORMAL_MM;
            vec![
                square(&drawn, pick(OverlayRole::PlaneIdle), width),
                Overlay::Lines {
                    space: Space::World,
                    points: Arc::from([origin, tip]),
                    role: OverlayRole::PlaneNormal,
                    stroke: Stroke::solid(AXIS_LINE),
                },
            ]
        }
        DatumShape::Piece(piece) => vec![Overlay::Lines {
            space: Space::World,
            points: Arc::from([piece.from, piece.to]),
            role: pick(OverlayRole::DatumAxis),
            stroke: Stroke::solid(if hot { DATUM_AXIS_HOT_LINE } else { AXIS_LINE }),
        }],
        DatumShape::Dot(at) => vec![datum_point(at, pick(OverlayRole::DatumPoint), paint)],
    }
}

/// A datum point: a cross with a ring about it, larger when selected.
fn datum_point(at: Point3, role: OverlayRole, paint: Paint) -> Overlay {
    let arm = match paint {
        Paint::Hot => DATUM_CROSS_HOT,
        Paint::Plain => DATUM_CROSS,
    };
    let glyph = GlyphShape::cross(qymcad_raster::CrossLook {
        arm,
        arm_width: DATUM_CROSS_LINE,
        ring: arm * DATUM_RING_SHARE,
        ring_width: 1.0,
    });
    Overlay::Glyph { at: Anchor::World { at, shift: ScreenVec::ZERO }, glyph: Arc::new(glyph), role }
}

/// A plane a pick may take, lit: filled 70 of 255 with its outline over it, as the released picker drew a plane
/// under the pointer or picked.
fn lit_plane(drawn: &DrawnSquare, role: OverlayRole) -> Vec<Overlay> {
    let look = VeilLook { fill: role, cover: Cover::Plane, outline: role, width: LIT_PLANE_LINE };
    plane_sheet(drawn.corners(), look)
}

/// The closed outline of a drawn square.
fn square(drawn: &DrawnSquare, role: OverlayRole, width: f64) -> Overlay {
    let corners = drawn.corners();
    let mut points = corners.to_vec();
    points.push(corners[0]);
    Overlay::Lines { space: Space::World, points: points.into(), role, stroke: Stroke::solid(width) }
}

/// The radius of the ring about the middle of a line picked there, points, and of the dot in it: a ring of 6 in the
/// colour of a snap and a dot of 2.5 in the colour of the selection, as the released view marked it.
const MIDDLE_RING: f64 = 6.0;
/// See [`MIDDLE_RING`].
const MIDDLE_DOT: f64 = 2.5;

/// THE MIDDLES OF LINES PICKED THERE, among `places`: a ring with a dot at the middle of each line the click took by
/// its middle, beside the line lit whole as any line picked, as the released view drew a middle selected.
#[must_use]
pub fn middle_marks<'p>(scene: &Scene, places: impl IntoIterator<Item = &'p qymcad_select::PlacedPick>) -> OverlayList {
    let mut list = OverlayList::new();
    for placed in places {
        let qymcad_select::PickedAt::Middle = placed.at;
        let ItemRef::Record(AnyId::Entity(line)) = placed.picked.item else { continue };
        for sketch in scene.sketches() {
            let Some(shown) = sketch.curve(line) else { continue };
            let middle = sketch.lift(shown.curve.half_way().point);
            list.items.push(ring(middle, OverlayRole::SnapEnd, MIDDLE_RING));
            list.items.push(dot(middle, OverlayRole::Selected, MIDDLE_DOT));
        }
    }
    list
}

/// A dot of `radius` points at a point of the world.
fn dot(at: Point3, role: OverlayRole, radius: f64) -> Overlay {
    let glyph = GlyphShape { pieces: vec![GlyphPiece::Disc { centre: ScreenVec::ZERO, radius }] };
    Overlay::Glyph { at: Anchor::World { at, shift: ScreenVec::ZERO }, glyph: Arc::new(glyph), role }
}

/// A ring of `radius` points at a point of the world.
fn ring(at: Point3, role: OverlayRole, radius: f64) -> Overlay {
    let glyph = GlyphShape { pieces: vec![GlyphPiece::Ring { centre: ScreenVec::ZERO, radius, width: 1.0 }] };
    Overlay::Glyph { at: Anchor::World { at, shift: ScreenVec::ZERO }, glyph: Arc::new(glyph), role }
}

/// A polyline of the plane of `sketch`.
fn on_sheet(sketch: &SceneSketch, points: &[Point2], role: OverlayRole, stroke: Stroke) -> Overlay {
    Overlay::Lines {
        space: Space::Sheet(sketch.frame),
        points: points.iter().map(|p| Point3::at(*p, 0.0)).collect(),
        role,
        stroke,
    }
}

/// How a curve of a sketch is drawn.
#[derive(Clone, Copy)]
struct LineLook {
    role: OverlayRole,
    stroke: Stroke,
}

/// The lines of a sketch at rest: their meaning in the view and their width.
#[derive(Clone, Copy)]
struct Rest {
    role: OverlayRole,
    width: f64,
}

/// How the lines of a sketch at rest are drawn in a view: its curves, and the letters of its texts.
#[derive(Clone, Copy)]
struct RestOf {
    curves: Rest,
    letters: Rest,
}

impl RestOf {
    /// In the 3D view every line of a sketch in the colour of a sketch shown in the model; on a sheet the curves in
    /// the colour of a contour, their lines being its contours, and the letters in the colour of an annotation, a
    /// little bolder, as the sketcher drew a text.
    fn view(view: MarksView) -> RestOf {
        let sketch = Rest { role: OverlayRole::SketchLine, width: SKETCH_LINE };
        match view {
            MarksView::Space => RestOf { curves: sketch, letters: sketch },
            MarksView::Sheet => RestOf {
                curves: Rest { role: OverlayRole::ContourIdle, width: SKETCH_LINE },
                letters: Rest { role: OverlayRole::Annotation, width: ANNOTATION_LINE },
            },
        }
    }
}

/// A solid line of a sketch of `width` points, over everything.
fn sketch_stroke(width: f64) -> Stroke {
    Stroke { width, dash: Dash::Solid, depth: OverDepth::OnTop }
}

/// The look of a line of a sketch by its use: construction dashed; geometry at rest as `rest` says; a sketch painted
/// as selected in the colour of a sketch selected, its geometry bolder. Every line of a sketch is drawn over the
/// bodies, as the pick takes it over them ([`qymcad_pick::space::pick_space`]): a sketch behind a body is still seen
/// and still taken.
fn sketch_line(usage: EntityUse, paint: Paint, rest: Rest) -> LineLook {
    let dashed = |role: OverlayRole| LineLook {
        role,
        stroke: Stroke {
            width: SKETCH_LINE,
            dash: Dash::Dashed { length: qymcad_raster::CONSTRUCTION_DASH },
            depth: OverDepth::OnTop,
        },
    };
    match (usage, paint) {
        (EntityUse::Geometry, Paint::Hot) => {
            LineLook { role: OverlayRole::SketchSelected, stroke: sketch_stroke(SELECTED_SKETCH_LINE) }
        }
        (EntityUse::Construction, Paint::Hot) => dashed(OverlayRole::SketchSelected),
        (EntityUse::Geometry, Paint::Plain) => LineLook { role: rest.role, stroke: sketch_stroke(rest.width) },
        (EntityUse::Construction, Paint::Plain) => dashed(OverlayRole::SketchConstruction),
    }
}

/// The look of the letters of a text: solid whatever their use, as the sketcher drew a text, since dashes along the
/// small loops of a letter break it apart; construction letters in the colour of construction at the width of letters
/// at rest, letters of geometry as the lines of the sketch ([`sketch_line`]).
fn letter_line(usage: EntityUse, paint: Paint, rest: Rest) -> LineLook {
    match (usage, paint) {
        (EntityUse::Construction, Paint::Plain) => {
            LineLook { role: OverlayRole::SketchConstruction, stroke: sketch_stroke(rest.width) }
        }
        (EntityUse::Construction, Paint::Hot) => {
            LineLook { role: OverlayRole::SketchSelected, stroke: sketch_stroke(rest.width) }
        }
        (EntityUse::Geometry, Paint::Plain | Paint::Hot) => sketch_line(usage, paint, rest),
    }
}

/// The width of the dashed centre line of a circle of the open sketch, in logical points: thinner than a construction
/// line (0.7).
const CENTRE_LINE: f64 = 0.7;
/// The length of a dash of a centre line, in logical points (7).
const CENTRE_DASH: f64 = 7.0;

/// THE DASHED CENTRE LINES of every whole circle of the open sketch, faint, where the snap takes them: a tangent or a
/// dimension is laid to them as to the quadrants. Reported behaviour: a circle had no dashed cross-hair.
fn centre_lines(sketch: &SceneSketch, curves: &[&SceneCurve], list: &mut OverlayList) {
    let stroke = Stroke { width: CENTRE_LINE, dash: Dash::Dashed { length: CENTRE_DASH }, depth: OverDepth::OnTop };
    for curve in curves {
        for line in qymcad_pick::centre_lines_of(curve.entity, &curve.curve) {
            let ends = [line.piece.from, line.piece.to];
            list.items.push(on_sheet(sketch, &ends, OverlayRole::SketchConstruction, stroke));
        }
    }
}

/// The marks of a sketch shown in `view`. Its closed contours are not drawn again over its curves: at rest a contour is
/// the curves it runs along, in the colour of the view's lines at rest; it lights apart when it is under the pointer or
/// selected ([`hit_overlays`], [`picked_overlays`]).
fn sketch_marks(sketch: &SceneSketch, marking: &Marking<'_>, list: &mut OverlayList) {
    let view = marking.view;
    let paint = sketch.look.paint;
    let at_rest = RestOf::view(view);
    let curves: Vec<&SceneCurve> = sketch.curves.iter().filter(|curve| marking.part.takes(&curve.points)).collect();
    did(WorkKind::CurveDrawn, curves.len());
    for curve in curves.iter().copied() {
        let mut look = sketch_line(curve.usage, paint, at_rest.curves);
        match (curve.source, curve.usage, paint, marking.points) {
            // a curve the body lays, in the colours of the scheme for a projection that follows: it is held by the body
            (CurveSource::FollowsBody, EntityUse::Construction, Paint::Plain, _) => {
                look.role = OverlayRole::SketchFollowsBodyConstruction;
            }
            (CurveSource::FollowsBody, EntityUse::Geometry, Paint::Plain, _) => {
                look.role = OverlayRole::SketchFollowsBody;
            }
            (CurveSource::Own, EntityUse::Geometry, Paint::Plain, Some(judged)) => {
                look.role = line_state(curve, judged);
            }
            (CurveSource::Own, EntityUse::Geometry | EntityUse::Construction, _, _)
            | (CurveSource::FollowsBody, EntityUse::Geometry | EntityUse::Construction, Paint::Hot, _) => {}
        }
        list.items.push(on_sheet(sketch, &curve.curve.polyline(marking.sag), look.role, look.stroke));
    }
    if view == MarksView::Sheet {
        centre_lines(sketch, &curves, list);
    }
    text_marks(sketch, marking, list);
    if marking.drawn == PointsDrawn::Drawn {
        point_marks(sketch, marking, list);
        arc_middles(ArcsOf { sketch, curves: &curves }, marking, list);
    }
}

/// The outlines of the texts of a sketch. A text stands on no point: it stays where a drag carries curves away.
fn text_marks(sketch: &SceneSketch, marking: &Marking<'_>, list: &mut OverlayList) {
    if !marking.part.takes(&[]) {
        return;
    }
    for text in &sketch.texts {
        let look = letter_line(text.usage, sketch.look.paint, RestOf::view(marking.view).letters);
        for outline in &text.outlines {
            list.items.push(on_sheet(sketch, &outline.polyline(marking.sag), look.role, look.stroke));
        }
    }
}

/// The points of a sketch shown at rest: the drawn ones dots, its origin a ring in space.
fn point_marks(sketch: &SceneSketch, marking: &Marking<'_>, list: &mut OverlayList) {
    let view = marking.view;
    let paint = sketch.look.paint;
    let rest = if paint == Paint::Hot { OverlayRole::SketchSelected } else { OverlayRole::SketchLine };
    for point in &sketch.points {
        if !marking.part.takes(&[point.id]) || !at_rest_shown(point, marking.points) {
            continue;
        }
        let at = sketch.lift(point.at);
        // a point of the open sketch in the colour of how defined it is: green held, yellow still free, red while the
        // constraints argue (a harmless repeat reddens nothing)
        let role = match marking.points {
            None => rest,
            Some(judged) if judged.arguing.contains(&point.id) => OverlayRole::SketchPointArguing,
            Some(judged) if judged.free.contains(&point.id) => OverlayRole::SketchPointFree,
            Some(_) => OverlayRole::SketchPointHeld,
        };
        list.items.push(match point.role {
            SketchPointRole::Drawn => dot(at, role, if view == MarksView::Sheet { SHEET_POINT_DOT } else { POINT_DOT }),
            SketchPointRole::Origin if view == MarksView::Sheet => continue,
            SketchPointRole::Origin => ring(at, rest, ORIGIN_RING),
        });
    }
}

/// The curves of a sketch whose arcs show their middles.
#[derive(Clone, Copy)]
struct ArcsOf<'a> {
    sketch: &'a SceneSketch,
    curves: &'a [&'a SceneCurve],
}

/// THE MIDDLE OF EVERY ARC OF THE OPEN SKETCH, a dot on the curve half way between its ends, drawn always as a centre
/// is: an arc is led by it, its ends standing still and its curve through the pointer. In the colour of how defined the
/// arc is. Reported behaviour: an arc had its two ends and its centre but no point on itself to drag its radius by.
fn arc_middles(arcs: ArcsOf<'_>, marking: &Marking<'_>, list: &mut OverlayList) {
    let ArcsOf { sketch, curves } = arcs;
    let size = if marking.view == MarksView::Sheet { SHEET_POINT_DOT } else { POINT_DOT };
    for curve in curves {
        let qymcad_curve2::Curve::Round(arc) = &curve.curve else { continue };
        if curve.source != CurveSource::Own || arc.sweep == qymcad_curve2::Sweep::Whole {
            continue;
        }
        let role = match marking.points.map(|judged| defined(curve, judged)) {
            Some(Defined::Arguing) => OverlayRole::SketchPointArguing,
            Some(Defined::Free) => OverlayRole::SketchPointFree,
            Some(Defined::Held) => OverlayRole::SketchPointHeld,
            None => OverlayRole::SketchLine,
        };
        list.items.push(dot(sketch.lift(curve.curve.half_way().point), role, size));
    }
}

/// THE ROLE OF A LINE OF THE OPEN SKETCH by how defined it is, as its points are coloured: red while a constraint that
/// argues ties a point of it, the colour of a free line while a point it runs through is free, held otherwise. A
/// circle whose centre is held but whose radius is free reads as free.
fn line_state(curve: &SceneCurve, judged: PointsJudged<'_>) -> OverlayRole {
    match defined(curve, judged) {
        Defined::Arguing => OverlayRole::SketchLineArguing,
        Defined::Free => OverlayRole::SketchLineFree,
        Defined::Held => OverlayRole::SketchLineHeld,
    }
}

/// How defined a curve of the open sketch is, by its points.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Defined {
    /// A constraint that argues ties a point of it.
    Arguing,
    /// A point it runs through is free.
    Free,
    /// Every point of it is held.
    Held,
}

/// How defined `curve` is ([`Defined`]).
fn defined(curve: &SceneCurve, judged: PointsJudged<'_>) -> Defined {
    if curve.points.iter().any(|point| judged.arguing.contains(point)) {
        Defined::Arguing
    } else if curve.points.iter().any(|point| judged.free.contains(point) || judged.free_radii.contains(point)) {
        Defined::Free
    } else {
        Defined::Held
    }
}

/// Whether `point` stands at rest: every point but a point of a curve of the open sketch while its settings show
/// those only when the curve is lit and its constraints do not argue (a point in conflict is drawn always).
fn at_rest_shown(point: &qymcad_scene::ScenePoint, judged: Option<PointsJudged<'_>>) -> bool {
    let Some(judged) = judged else { return true };
    if judged.arguing.contains(&point.id) {
        return true;
    }
    match (judged.shown, point.stands) {
        (PointsShown::OfCurvesLit, PointStands::OnCurve) => point.role == SketchPointRole::Origin,
        // a centre is drawn always: a circle or a polygon is led by it. Reported behaviour: the centres of circles and
        // polygons were gone, and the shape could not be dragged by them
        (PointsShown::Every, _) | (_, PointStands::Alone | PointStands::Centre) => true,
    }
}

/// How the marks of one sketch are laid: the view, and how defined its points are where it was judged.
struct Marking<'a> {
    view: MarksView,
    points: Option<PointsJudged<'a>>,
    drawn: PointsDrawn,
    /// The sag the curves are drawn with.
    sag: qymcad_math::Length,
    part: Part<'a>,
}

/// Which marks of a sketch are laid, by the points a drag carries.
#[derive(Clone, Copy)]
enum Part<'a> {
    /// All of them.
    Whole,
    /// Those that stay.
    Standing(&'a CarriedSketch),
    /// Those carried.
    Carried(&'a CarriedSketch),
}

impl Part<'_> {
    /// Whether what stands on `points` is of this part ([`CarriedSketch::takes`]).
    fn takes(self, points: &[Id<SketchPointRec>]) -> bool {
        match self {
            Part::Whole => true,
            Part::Standing(carried) => !carried.takes(points),
            Part::Carried(carried) => carried.takes(points),
        }
    }
}

/// Whether the points of a sketch are drawn: those of the sketch open in the editor, and no other.
#[derive(Clone, Copy, PartialEq, Eq)]
enum PointsDrawn {
    Drawn,
    Hidden,
}

/// The outline of a contour in the coordinates of its sketch, closed.
fn closed_outline(shown: &qymcad_scene::SceneContour, sag: qymcad_math::Length) -> Vec<Point2> {
    let mut points = shown.outline.points(sag);
    if let (Some(first), Some(last)) = (points.first().copied(), points.last().copied())
        && first.distance(last) > tol::SAME_POINT.mm
    {
        points.push(first);
    }
    points
}

/// How a thing under the pointer lights: in what meaning, in which view, with the sag the view draws curves with.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct HitLight {
    /// The meaning it is drawn in.
    pub role: OverlayRole,
    /// The view it lights in.
    pub view: MarksView,
    /// The sag of its curves ([`tol::sag_on_screen`]).
    pub sag: qymcad_math::Length,
}

/// THE OVERLAYS OF WHAT LIGHTS: `hit` drawn in `role` over the scene, as `view` shows it - a face or a body filled,
/// an edge, an axis or a curve of a sketch along its line, a plane by its square, a closed contour by its outline, a
/// point by a dot, an element of a layout by its shape. In the 3D view a thing of a sketch lights the whole sketch,
/// every line of it bolder, as a face or an edge lights under a tool that takes them, and a point of it is marked by a
/// dot besides; a closed contour lights its region too, on a sheet and in the 3D view, filled under the lines
/// ([`RegionFill::UnderPointer`]), the region a click would take. A tree row and an empty place light nothing in the
/// view.
#[must_use]
pub fn hit_overlays(scene: &Scene, hit: &Hit, how: HitLight, layouts: &[&dyn HitLayout]) -> OverlayList {
    let HitLight { role, view, sag } = how;
    let mut list = OverlayList::new();
    let light = Lit { scene, role, sag };
    match *hit {
        Hit::Face { item, face, .. } => list.items.extend(light.faces(item, face)),
        Hit::Edge { item, edge, .. } => list.items.extend(light.edge(item, edge)),
        Hit::Corner { at, .. } | Hit::DatumPoint { at, .. } => list.items.push(dot(at, role, LIT_DOT)),
        Hit::Body { item } => list.items.extend(light.body(item)),
        Hit::Plane { plane, .. } => list.items.extend(light.plane(plane)),
        Hit::Axis { axis } => list.items.extend(light.axis(axis)),
        Hit::Sketch { sketch, hit } => {
            if let Some(shown) = scene.sketch(sketch) {
                match view {
                    MarksView::Space => {
                        light.whole_sketch(shown, &mut list);
                        if let Some(dot) = light.sketch(shown, hit).filter(|o| matches!(o, Overlay::Glyph { .. })) {
                            list.items.push(dot);
                        }
                    }
                    MarksView::Sheet => {
                        list.items.extend(light.sketch(shown, hit));
                        if let SketchHit::Curve { curve, .. } = hit {
                            list.items.extend(light.curve_points(shown, curve, &mut HashSet::new()));
                        }
                    }
                }
            }
        }
        Hit::Contour { sketch, contour } => {
            if let Some(shown) = scene.sketch(sketch) {
                // filled in the 3D view too: its outline alone read as a line of the sketch, not the closed contour a
                // click takes. Reported behaviour: the contour was not lit on hover.
                if shown.contours.iter().any(|c| c.id == contour) {
                    list.items.push(Overlay::Region { sketch, contour, fill: RegionFill::UnderPointer });
                }
                list.items.extend(light.contour(shown, contour));
            }
        }
        Hit::Handle { layout, element } => {
            let found = layouts
                .iter()
                .find(|l| l.id() == layout)
                .and_then(|l| l.elements().iter().find(|e| e.id == element).map(|e| e.shape.clone()));
            if let Some(shape) = found {
                list.items.push(light.shape(&shape));
            }
        }
        // a glyph lights itself under the pointer, larger and in the colour of a hover, as the released badge of a
        // joint did: a dot of the hover laid over it covered the mark of its kind
        Hit::Row { .. } | Hit::Place { .. } | Hit::Glyph { .. } => {}
    }
    list
}

/// The edges `names` of `item` lit in the meaning `role`, each as a pick of it lights it; an edge the scene does not
/// show lights nothing.
#[must_use]
pub fn edges_lit(
    scene: &Scene,
    item: ItemRef,
    names: &[qymcad_doc::NameId],
    role: OverlayRole,
    sag: qymcad_math::Length,
) -> Vec<Overlay> {
    let light = Lit { scene, role, sag };
    names.iter().filter_map(|name| light.edge_named(item, *name)).collect()
}

/// The faces `names` of `item` lit in the meaning `role`, tinted as a pick of a face lights it; none where the scene
/// does not show `item`.
#[must_use]
pub fn faces_lit(scene: &Scene, item: ItemRef, names: &[qymcad_doc::NameId], role: OverlayRole) -> Option<Overlay> {
    Lit { scene, role, sag: tol::SAG_MAX }.faces_named(item, names)
}

/// THE PICKS THE SCENE PAINTS ITSELF: a whole body, and a part or a subassembly by every body it holds, each asked
/// hot of the look of the scene ([`qymcad_scene::LookAsk::Hot`]), as the released view drew a body or a component
/// selected (`highlight_mesh_set`). Laid as overlays instead, every triangle of what was picked was placed and drawn
/// over again on every frame: the sample frame taken whole, 1 968 057 marks over a turn of the view against 4 305
/// for a block. Reported behaviour: a part selected in the view was not lit whole.
#[must_use]
pub fn painted_whole(picked: &[Picked]) -> Vec<qymcad_scene::ItemLook> {
    picked
        .iter()
        .filter(|one| one.sub.is_none() && matches!(one.item, ItemRef::Body(_) | ItemRef::Record(AnyId::Component(_))))
        .map(|one| qymcad_scene::ItemLook { item: one.item, ask: qymcad_scene::LookAsk::Hot })
        .collect()
}

/// THE SKETCHES AND DATUMS SELECTED WHOLE, asked shown while they are - a record hidden by its tick among them: it
/// stands in the view in the colour of the selection ([`picked_overlays`]) and is hidden again once let go. Reported
/// behaviour: a hidden sketch clicked in the tree was not shown selected in the view.
#[must_use]
pub fn shown_selected(picked: &[Picked]) -> Vec<qymcad_scene::ItemLook> {
    picked
        .iter()
        .filter(|one| one.sub.is_none())
        .filter(|one| {
            matches!(one.item, ItemRef::Record(id)
                if qymcad_doc::FeatureCode::holding(id).is_some_and(qymcad_doc::FeatureCode::out_of_history))
        })
        .map(|one| qymcad_scene::ItemLook { item: one.item, ask: qymcad_scene::LookAsk::InHand })
        .collect()
}

/// THE OVERLAYS OF THE SELECTION: what is selected and is not painted as selected by the scene's own look (a face, an
/// edge or a vertex of a body, a datum, a thing of a sketch, a whole sketch), in the colour of the selection.
#[must_use]
pub fn picked_overlays(scene: &Scene, picked: &[Picked], sag: qymcad_math::Length) -> OverlayList {
    let light = Lit { scene, role: OverlayRole::Selected, sag };
    let mut list = OverlayList::new();
    // the faces of one item lit as one overlay: a rounding of a grid selected lights thousands of faces of one body,
    // and an overlay a face reads every triangle of the body once for each of them
    let mut faces: std::collections::BTreeMap<ItemRef, Vec<qymcad_doc::NameId>> = std::collections::BTreeMap::new();
    // a point two curves selected meet at, or selected with a curve of its own, is dotted once
    let mut dotted: HashSet<Id<SketchPointRec>> = HashSet::new();
    for one in picked {
        match (one.item, one.sub) {
            (item, Some(sub)) => match sub.kind() {
                TopoKind::Face => faces.entry(item).or_default().push(sub.name()),
                TopoKind::Edge => list.items.extend(light.edge(item, sub)),
                TopoKind::Vertex => list.items.extend(light.vertex(item, sub)),
            },
            // a whole body, and a part or a subassembly by every body it holds, the scene paints hot itself
            // ([`painted_whole`])
            (ItemRef::Body(_) | ItemRef::Laid(_) | ItemRef::Record(AnyId::Component(_)), None) => {}
            // a sketch selected (its row of the tree, or taken by a tool) lit over every curve it shows
            (ItemRef::Record(AnyId::Sketch(sketch)), None) => list.items.extend(light.sketch_whole(sketch)),
            (ItemRef::Record(AnyId::SketchPoint(point)), None) if !dotted.insert(point) => {}
            (ItemRef::Record(id), None) => {
                list.items.extend(light.record(id));
                if let AnyId::Entity(curve) = id {
                    for sketch in scene.sketches() {
                        list.items.extend(light.curve_points(sketch, curve, &mut dotted));
                    }
                }
            }
        }
    }
    for (item, names) in faces {
        list.items.extend(light.faces_named(item, &names));
    }
    list
}
