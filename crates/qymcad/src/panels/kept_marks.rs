//! THE MARKS OF THE VIEW KEPT from the frame that laid them. The one job owned here: the datums and the sketches, the
//! selection and what the tool in hand holds as overlays, each laid again only when what it is laid from changes,
//! handed to the view as kept lists ([`qymcad_raster::KeptList`]), what a drag or a turn carries of the open sketch
//! drawn where it has carried it.

use std::collections::BTreeSet;
use std::sync::Arc;

use qymcad_doc::{AnyId, EntityRec, Id, ItemRef, SketchPointRec, SketchRec};
use qymcad_math::{Length, Placement, Point2, Rotation3, Vec2, tol};
use qymcad_ops::CarriedSketch;
use qymcad_raster::{KeptList, Overlay, OverlayList};
use qymcad_scene::{ContourEdge, Scene};
use qymcad_select::{Picked, Selection};
use qymcad_session::SessionView;
use qymcad_tool::{OpenFreedom, ToolView};
use qymcad_viewport::{HeldLit, MarksAsk, MarksView, SceneMarks};

use crate::scene::LitAsk;

/// THE MARKS OF THE VIEW LAID LAST: laid every frame, the sheet of a drawing of 3236 curves lays each of them and
/// 4593 points for a window at rest, and as many again of the selection where the drawing is selected.
#[derive(Default)]
pub(crate) struct KeptMarks {
    scene: Option<Laid<SceneOf, SceneMarks>>,
    selection: Option<Laid<SelectionOf, SelectionMarks>>,
    held: Option<Laid<HeldOf, Arc<OverlayList>>>,
}

/// Marks laid, and what they were laid from.
struct Laid<Of, Marks> {
    of: Of,
    marks: Marks,
}

/// The marks of `slot` when they were laid from the same, else those `lay` lays now.
fn kept<Of: PartialEq, Marks>(slot: &mut Option<Laid<Of, Marks>>, of: Of, lay: impl FnOnce(&Of) -> Marks) -> &Marks {
    let last = slot.take().filter(|laid| laid.of == of);
    let laid = last.unwrap_or_else(|| Laid { marks: lay(&of), of });
    &slot.insert(laid).marks
}

/// A scene told from another by which it is: one is made for every revision of the document and of the view.
#[derive(Clone)]
struct OneScene(Arc<Scene>);

impl PartialEq for OneScene {
    fn eq(&self, other: &OneScene) -> bool {
        Arc::ptr_eq(&self.0, &other.0)
    }
}

/// What the marks of the scene are laid from.
#[derive(PartialEq)]
struct SceneOf {
    scene: OneScene,
    view: MarksView,
    sag: Length,
    open: Option<Id<SketchRec>>,
    freedom: Option<OpenFreedom>,
    /// The points a drag carries of the open sketch.
    carried: Option<Arc<BTreeSet<Id<SketchPointRec>>>>,
}

/// What the marks of the selection are laid from.
#[derive(PartialEq)]
struct SelectionOf {
    scene: OneScene,
    sag: Length,
    selection: Selection,
    /// What the tool in hand holds and lights itself.
    held: Vec<Picked>,
    /// The points a drag carries of the open sketch.
    carried: Option<Arc<BTreeSet<Id<SketchPointRec>>>>,
}

/// The marks of the selection: those of what a drag carries, and those of what stays.
struct SelectionMarks {
    standing: Arc<OverlayList>,
    carried: Arc<OverlayList>,
}

/// What the marks of the picks the tool in hand holds are laid from.
#[derive(PartialEq)]
struct HeldOf {
    scene: OneScene,
    sag: Length,
    lit: HeldLit,
}

/// What the marks of a frame are asked with.
#[derive(Clone, Copy)]
pub(crate) struct MarksOf<'a> {
    /// The session.
    pub(crate) read: SessionView<'a>,
    /// The scene of the frame.
    pub(crate) scene: &'a Arc<Scene>,
    /// The sketch open.
    pub(crate) open: Option<Id<SketchRec>>,
    /// The tool in hand.
    pub(crate) tool: Option<&'a ToolView<'a>>,
}

/// The marks of a frame, as the view draws them.
pub(crate) struct FrameMarks {
    /// The scene and the selection.
    pub(crate) overlays: OverlayList,
    /// The picks the tool in hand holds.
    pub(crate) held: OverlayList,
}

impl KeptMarks {
    /// The marks of `ask`, the sketch open drawn by its `freedom`.
    pub(crate) fn of(&mut self, ask: MarksOf<'_>, freedom: Option<OpenFreedom>) -> FrameMarks {
        let MarksOf { read, scene, open, tool } = ask;
        let shown = &read.view().view;
        let sag = tol::sag_on_screen(shown.px_per_mm());
        let one = OneScene(Arc::clone(scene));
        let carry = read.carried_sketch();
        let by = carry.as_ref().map_or(Placement::IDENTITY, |carried| carried_by(carried, scene));
        let carried = carry.as_ref().map(|carried| Arc::clone(&carried.points));
        let moved = |marks: &Arc<OverlayList>| Overlay::Kept(KeptList::new(Arc::clone(marks), by));

        let view = crate::scene::marks_of(shown, open, None).view;
        let of = SceneOf { scene: one.clone(), view, sag, open, freedom, carried: carried.clone() };
        let laid = kept(&mut self.scene, of, |of| {
            let ask = crate::scene::marks_of(shown, open, of.freedom.as_ref());
            SceneMarks::lay(scene, MarksAsk { carried: carry.as_ref(), ..ask })
        });
        let scene_marks = laid.clone();

        let held = tool.map(qymcad_viewport::held_picks).unwrap_or_default();
        let of = SelectionOf { scene: one.clone(), sag, selection: read.selection().clone(), held, carried };
        let laid =
            kept(&mut self.selection, of, |_| selection_marks(read, scene, LitOf { tool, carry: carry.as_ref() }));
        let mut items: Vec<Overlay> = [&scene_marks.standing, &scene_marks.sketches, &scene_marks.open]
            .into_iter()
            .map(Overlay::standing)
            .collect();
        if carry.is_some() {
            items.push(moved(&scene_marks.carried));
        }
        items.push(Overlay::standing(&laid.standing));
        if carry.is_some() {
            items.push(moved(&laid.carried));
        }

        let held = tool.map(|tool| {
            let of = HeldOf { scene: one, sag, lit: HeldLit::of(tool) };
            moved(kept(&mut self.held, of, |of| Arc::new(of.lit.overlays(scene, sag))))
        });
        FrameMarks { overlays: OverlayList { items }, held: OverlayList { items: held.into_iter().collect() } }
    }
}

/// What the marks of the selection are told apart by: the tool in hand, which lights what it holds, and what a drag
/// carries.
#[derive(Clone, Copy)]
struct LitOf<'a> {
    tool: Option<&'a ToolView<'a>>,
    carry: Option<&'a CarriedSketch>,
}

/// The marks of the selection beside what the tool in hand lights ([`crate::scene::selection_lit_beside`]).
fn selection_marks(read: SessionView<'_>, scene: &Scene, of: LitOf<'_>) -> SelectionMarks {
    let goes = |picked: &Picked| of.carry.is_some_and(|carried| goes_with(carried, scene, picked));
    let lit = |takes: &dyn Fn(&Picked) -> bool| {
        Arc::new(crate::scene::selection_lit_beside(read, scene, LitAsk { tool: of.tool, takes }))
    };
    let carried = if of.carry.is_some() { lit(&goes) } else { Arc::default() };
    SelectionMarks { standing: lit(&|picked| !goes(picked)), carried }
}

/// Whether `picked` goes with what a drag carries: a point carried, a curve standing on one, a contour every curve of
/// which does.
fn goes_with(carried: &CarriedSketch, scene: &Scene, picked: &Picked) -> bool {
    let Some(sketch) = scene.sketch(carried.sketch) else { return false };
    let goes = |curve: Id<EntityRec>| sketch.curve(curve).is_some_and(|shown| carried.takes(&shown.points));
    match picked.item {
        ItemRef::Record(AnyId::SketchPoint(point)) => carried.takes(&[point]),
        ItemRef::Record(AnyId::Entity(curve)) => goes(curve),
        ItemRef::Record(AnyId::Contour(contour)) => sketch.contours.iter().any(|shown| {
            shown.id == contour
                && shown.outline.edges().iter().all(|edge| match edge.tag {
                    ContourEdge::Curve(curve) => goes(curve),
                    ContourEdge::Letter(_) => false,
                })
        }),
        ItemRef::Record(_) | ItemRef::Body(_) | ItemRef::Laid(_) => false,
    }
}

/// Where a drag or a turn has carried what it carries, in the world: the turn about the normal of the sheet, the zero
/// of the sheet going where the map takes it.
fn carried_by(carried: &CarriedSketch, scene: &Scene) -> Placement {
    let Some(sketch) = scene.sketch(carried.sketch) else { return Placement::IDENTITY };
    let turn = carried.by.vector(Vec2 { x: 1.0, y: 0.0 }).heading();
    let rotation = Rotation3::about(sketch.frame.normal(), turn);
    let zero = sketch.frame.lift(carried.by.point(Point2::ORIGIN));
    Placement { rotation, shift: zero.to_vec() - rotation.apply(sketch.frame.origin.to_vec()) }
}
