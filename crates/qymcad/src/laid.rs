//! What the workbench worked in, or the tool in hand in its place, lays in the view, made ready for the scene once a
//! frame: every exact shape it keeps drawn through the session's seat of drawings
//! ([`qymcad_ops::DerivedFacts::drawn_shape`]), and the plate it asks under them. The one job owned here: the shapes a
//! workbench names turned into the bodies the scene lays, whether one still waits to be drawn, so the window draws the
//! frame that shows it, and the view framed on them once they are drawn as an add-on is entered - the view of the CAD
//! put aside, given back on leaving.

use std::sync::Arc;

use qymcad_ops::ShapeDrawn;
use qymcad_scene::{LaidBody, LaidPlate, PlateFramed};
use qymcad_tool::{LaidBy, Stand};

use crate::program::World;
use crate::program::tool::Holding;

/// What is laid in the view this frame.
#[derive(Clone, Debug, Default)]
pub(crate) struct LaidNow {
    /// The bodies drawn, each where it stands.
    pub(crate) bodies: Vec<LaidBody>,
    /// The plate asked under them and the frame the view is seated in over it.
    pub(crate) stand: Option<Stand>,
    /// The items whose shape is asked of the session and not drawn yet: the next frames show them.
    pub(crate) waiting: Vec<qymcad_doc::LaidRef>,
    /// The records of the add-on with no body that are selected by their rows.
    pub(crate) records: Vec<qymcad_doc::LaidRef>,
    /// The sketches carried onto what is laid.
    pub(crate) carried: Vec<qymcad_scene::Carried>,
    /// Whose bodies they are.
    pub(crate) by: LaidBy,
}

impl LaidNow {
    /// Whether a shape still waits to be drawn; every one drawn, or refused, otherwise.
    pub(crate) fn drawing(&self) -> bool {
        !self.waiting.is_empty()
    }
}

/// Whether the view waits to be framed on what an add-on lays, once it is drawn: the first framing of a document
/// ([`qymcad_view::FirstFraming`]) frames what the scene shows when it first has something, which in an add-on is the
/// table before its copies are drawn; this one waits for every copy.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum LaidFit {
    /// Nothing to frame.
    #[default]
    Done,
    /// An add-on was entered: the view is framed on what it lays as soon as every shape is drawn and one at least is;
    /// while it lays nothing the framing waits.
    Wanted,
}

/// THE ONE DOOR OF THE ADD-ON WORKED IN: `chosen` taken, from the path bar or as an add-on is switched off on its page
/// of the settings ([`add_on_changed`]).
pub(crate) fn set_add_on(world: &mut World, chosen: Option<qymcad_tool::WorkbenchId>) {
    if chosen != world.add_on {
        let was = core::mem::replace(&mut world.add_on, chosen);
        add_on_changed(world, was.as_ref());
    }
}

/// A DOCUMENT OPENED OR STARTED while an add-on is worked in: its view of the CAD is put aside in turn and the view is
/// framed on what the add-on lays of it, once drawn.
pub(crate) fn document_replaced(world: &mut World) {
    if world.add_on.is_some() {
        let _aside = world.session.section_view(qymcad_session::SectionView::Entered);
        world.laid_fit = LaidFit::Wanted;
        world.laid_seen.clear();
    }
}

/// THE ADD-ON WORKED IN CHANGED from `was` to what the world holds now: entered from the CAD, the view of the CAD is
/// put aside and the view is framed on what the add-on lays once it is drawn; another add-on chosen, it is framed
/// again; the CAD chosen, the view put aside comes back.
fn add_on_changed(world: &mut World, was: Option<&qymcad_tool::WorkbenchId>) {
    world.laid_seen.clear();
    match (was, world.add_on.as_ref()) {
        (_, None) => {
            let _back = world.session.section_view(qymcad_session::SectionView::Left);
            world.laid_fit = LaidFit::Done;
        }
        (None, Some(_)) => {
            let _aside = world.session.section_view(qymcad_session::SectionView::Entered);
            world.laid_fit = LaidFit::Wanted;
        }
        (Some(_), Some(_)) => world.laid_fit = LaidFit::Wanted,
    }
}

/// WHETHER THE VIEW IS TO BE FRAMED NOW on what the add-on lays: framing wanted, every shape drawn, and a shape laid or
/// the plate they stand on; while nothing is, the framing waits.
pub(crate) fn fit_due(world: &World) -> bool {
    world.laid_fit == LaidFit::Wanted
        && !world.laid.drawing()
        && (!world.laid.bodies.is_empty() || world.laid.stand.is_some())
}

/// A copy of a part laid in the view, told by its item and by the shape drawn for it: an id taken again after an undo
/// names another shape, so a part brought in in its place is a new one.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct SeenCopy {
    item: qymcad_doc::LaidRef,
    /// The address of the drawing of its shape, kept by the session's seat of drawings while it is laid.
    shape: usize,
}

/// The copies of parts `now` lays: the bodies that frame the view, not a clamp, a stock or a cutter.
fn copies(now: &LaidNow) -> impl Iterator<Item = SeenCopy> + '_ {
    let framing = now.bodies.iter().filter(|body| body.look.frames_the_view());
    framing.map(|body| SeenCopy { item: body.item, shape: Arc::as_ptr(&body.built).addr() })
}

/// Whether a copy of a part was laid since the add-on was entered.
#[derive(Clone, Copy, PartialEq, Eq)]
enum CopiesSeen {
    /// None yet: the table stands alone.
    Never,
    /// One at least, shown or hidden since by its tick.
    Before,
}

impl CopiesSeen {
    /// How `seen` stands.
    fn of(seen: &std::collections::BTreeSet<SeenCopy>) -> CopiesSeen {
        if seen.is_empty() { CopiesSeen::Never } else { CopiesSeen::Before }
    }
}

/// THE SPAN OF THE PLATE `now` LOOKS AT, with copies laid `seen` so far: the table of the machine being chosen, or
/// standing before any part was on it; not when every copy is hidden by its tick, so a tick moves no camera.
fn plate_looked_at(now: &LaidNow, seen: CopiesSeen) -> Option<qymcad_math::Span3> {
    let bare = seen == CopiesSeen::Never && now.waiting.is_empty() && copies(now).next().is_none();
    let looked_at = |plate: &LaidPlate| bare || plate.framed == PlateFramed::Whole;
    now.stand.map(|stand| stand.plate).filter(looked_at).map(|plate| plate.span)
}

/// WHAT IS LAID NOW becomes `laid`. A copy of a part never laid before while the add-on worked in stays the same - a
/// part brought in - has the view framed again, so what came in is seen; a copy laid again after a tick hid it, a
/// clamp, a stock or a cutter laid moves no camera, nor does a shape gone, every copy gone with it; a plate looked at
/// ([`PlateFramed`]) that comes, changes for another or is looked at no more has it framed again too. The view of the
/// add-on is seated in the frame it asks over them: a part turned over on its table is seen as it lies there.
pub(crate) fn lay(world: &mut World, laid: LaidNow) {
    let by_bench = world.laid.by == LaidBy::Workbench && laid.by == LaidBy::Workbench;
    let before = CopiesSeen::of(&world.laid_seen);
    let new_copies: Vec<SeenCopy> = copies(&laid).filter(|copy| !world.laid_seen.contains(copy)).collect();
    let brought = by_bench && !new_copies.is_empty();
    if laid.by == LaidBy::Workbench {
        world.laid_seen.extend(new_copies);
    }
    let another_plate =
        plate_looked_at(&laid, CopiesSeen::of(&world.laid_seen)) != plate_looked_at(&world.laid, before);
    if world.add_on.is_some() && (another_plate || brought) {
        world.laid_fit = LaidFit::Wanted;
    }
    if world.add_on.is_some() {
        let seat = laid.stand.map(|stand| stand.frame);
        let _seated = world.session.section_view(qymcad_session::SectionView::Seated(seat));
    }
    world.laid = laid;
}

/// What the tool in hand has to do with what is laid.
#[derive(Clone, Copy)]
pub(crate) struct InHand<'a> {
    /// What it holds.
    pub(crate) held: &'a Holding,
    /// What it lays itself ([`qymcad_tool::Derived::lays`]).
    pub(crate) lays: Option<&'a qymcad_tool::ToolLaid>,
    /// What it has the laid bodies stand on ([`qymcad_tool::Derived::stand`]).
    pub(crate) stand: Option<Stand>,
}

/// THE BODIES LAID NOW where the person stands: those the tool in hand lays itself, else, as it says what it holds,
/// what each workbench names, drawn by the session; a shape the kernel refused is left out.
pub(crate) fn laid_now(world: &World, hand: &InHand<'_>) -> LaidNow {
    let InHand { held, lays, stand } = *hand;
    if let Some(own) = lays {
        return LaidNow { bodies: own.bodies.clone(), stand, by: LaidBy::Tool, ..LaidNow::default() };
    }
    let asked = world.with_bench(held, |view| world.registry.laid(view));
    if asked.is_empty() {
        return LaidNow::default();
    }
    let facts = world.session.read().facts();
    let mut now = LaidNow { stand, ..LaidNow::default() };
    for laid in asked {
        let turned = turned(&facts, &laid);
        now.bodies.extend(turned.bodies);
        now.waiting.extend(turned.waiting);
        now.stand = now.stand.or(laid.stand);
        now.records.extend(laid.records);
        now.carried.extend(laid.carried);
    }
    now
}

/// What a workbench lays, turned into the bodies a scene lays.
pub(crate) struct Turned {
    /// The bodies drawn, each where it stands: the shapes drawn, then the bodies laid as they are.
    pub(crate) bodies: Vec<LaidBody>,
    /// The items whose shape is not drawn yet.
    pub(crate) waiting: Vec<qymcad_doc::LaidRef>,
}

/// THE BODIES `laid` NAMES: every shape drawn through the session's seat of drawings, a shape the kernel refused left
/// out; the one turning of what a workbench lays, for the view and for a picture of it.
pub(crate) fn turned(facts: &dyn qymcad_ops::DerivedFacts, laid: &qymcad_tool::BenchLaid) -> Turned {
    let mut turned = Turned { bodies: Vec::new(), waiting: Vec::new() };
    for shape in &laid.shapes {
        match facts.drawn_shape(&shape.shape, qymcad_kernel_port::Fineness::View) {
            ShapeDrawn::Drawn(drawn) => turned.bodies.push(LaidBody {
                item: shape.item,
                built: Arc::clone(&drawn.built),
                kinds: drawn.faces.clone(),
                lines: Arc::clone(&drawn.lines),
                vertices: Arc::clone(&drawn.vertices),
                world: shape.world,
                look: shape.look,
            }),
            ShapeDrawn::Waiting => turned.waiting.push(shape.item),
            ShapeDrawn::Refused(_) | ShapeDrawn::Unfinished => {}
        }
    }
    turned.bodies.extend(laid.bodies.iter().cloned());
    turned
}

/// THE SELECTION LET GO OF WHAT IS NO LONGER LAID: a copy taken out, undone, or the add-on left for the CAD leaves no
/// pick of it standing, invisible and acted on by nothing; a face, an edge or a vertex of a copy brought in again that
/// the new copy does not draw is let go too, and a record with no body its add-on names no more. A copy whose shape is
/// still being drawn is missing from what is laid, and its picks wait for it: a copy brought in again keeps the picks
/// of the elements it still has. While the tool in hand lays its own bodies in place of the workbench's nothing is let
/// go: the copies stand again, selected as they were, once it is put down.
pub(crate) fn let_go_unlaid(world: &mut World) {
    if world.laid.by == LaidBy::Tool {
        return;
    }
    let laid = &world.laid;
    let drawn = |item: qymcad_doc::LaidRef| laid.bodies.iter().find(|body| body.item == item);
    let stands = |picked: &qymcad_select::Picked, item: qymcad_doc::LaidRef| {
        if laid.waiting.contains(&item) || laid.records.contains(&item) {
            return true;
        }
        let Some(body) = drawn(item) else {
            return laid.stand.is_some_and(|stand| stand.plate.item == item) && picked.sub.is_none();
        };
        picked.sub.is_none_or(|sub| match sub.kind() {
            qymcad_doc::TopoKind::Face => body.built.faces().iter().any(|face| face.name == sub.name()),
            qymcad_doc::TopoKind::Edge => body.built.edges().iter().any(|edge| edge.name == sub.name()),
            qymcad_doc::TopoKind::Vertex => body.vertices.iter().any(|vertex| vertex.name == sub.name()),
        })
    };
    let gone: Vec<qymcad_select::Picked> = world
        .session
        .read()
        .selection()
        .items()
        .iter()
        .filter(|picked| matches!(picked.item, qymcad_doc::ItemRef::Laid(item) if !stands(picked, item)))
        .copied()
        .collect();
    if !gone.is_empty() {
        let change = qymcad_select::SelectionChange::of(qymcad_select::SelectionOp::Toggle, gone);
        world.session.select(change, &qymcad_select::NoRows);
    }
}
