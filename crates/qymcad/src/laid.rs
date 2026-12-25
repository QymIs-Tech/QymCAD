//! What the workbench worked in, or the tool in hand in its place, lays in the view, made ready for the scene once a
//! frame: every exact shape it keeps drawn through the session's seat of drawings
//! ([`qymcad_ops::DerivedFacts::drawn_shape`]), and the plate it asks under them. The one job owned here: the shapes a
//! workbench names turned into the bodies the scene lays, whether one still waits to be drawn, so the window draws the
//! frame that shows it, and the view framed on them once they are drawn as an add-on is entered - the view of the CAD
//! put aside, given back on leaving.

use std::any::Any;
use std::sync::Arc;

use qymcad_kernel_port::Stop;
use qymcad_math::{Fnv128, Span3};
use qymcad_ops::{Derive, DeriveAsk, DerivedAnswer, DerivedFacts, Keeps, LastOf, ShapeDrawn};
use qymcad_phrase::Phrase;
use qymcad_scene::{LaidBody, LaidLook, LaidWeight, PlateFramed, ReadyBlock};
use qymcad_threads::ThreadBudget;
use qymcad_tool::{LaidBy, PlateHolds, Stand};

use crate::program::World;
use crate::program::tool::Holding;

/// What is laid in the view this frame.
#[derive(Clone, Debug, Default)]
pub(crate) struct LaidNow {
    /// The bodies drawn, each where it stands.
    pub(crate) bodies: Vec<LaidBody>,
    /// The blocks of the heavy ones among them, made by a job: the scene takes them.
    pub(crate) ready: Vec<ReadyBlock>,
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

/// The copies of parts `now` lays: bodies that frame the view, not a clamp, a stock or a cutter.
fn copies(now: &LaidNow) -> impl Iterator<Item = SeenCopy> + '_ {
    let framing = now.bodies.iter().filter(|body| body.look.frames_the_view() && !held_against(body));
    framing.map(seen_copy)
}

/// Whether `body` is laid beside a copy to be held against it: no copy itself, and it frames the view each time it is
/// laid.
fn held_against(body: &LaidBody) -> bool {
    matches!(body.look, LaidLook::Against { .. })
}

/// What tells `body` from another laid under its item.
fn seen_copy(body: &LaidBody) -> SeenCopy {
    SeenCopy { item: body.item, shape: Arc::as_ptr(&body.built).addr() }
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

/// Whether the workbench lays its plate with no part to stand on it: the last one left it, not hidden by a tick.
fn empty_plate(laid: &LaidNow) -> bool {
    laid.by == LaidBy::Workbench && holds(laid) == Some(PlateHolds::Nothing) && no_copies(laid)
}

/// Whether anything is there to lie on the plate of what is laid; `None` with no plate.
fn holds(laid: &LaidNow) -> Option<PlateHolds> {
    laid.stand.map(|stand| stand.holds)
}

/// Whether no copy of a part is laid, none still being drawn.
fn no_copies(laid: &LaidNow) -> bool {
    laid.waiting.is_empty() && copies(laid).next().is_none()
}

/// Whether what is laid shows its plate alone, with copies laid `seen` so far: the table standing before any part was
/// on it; not when every copy is hidden by its tick, so a tick moves no camera.
fn bare(laid: &LaidNow, seen: CopiesSeen) -> bool {
    seen == CopiesSeen::Never && no_copies(laid)
}

/// The box of the plate of what is laid.
fn plate_span(laid: &LaidNow) -> Option<Span3> {
    laid.stand.map(|stand| stand.plate.span)
}

/// Whether the whole plate of what is laid is looked at: the table of the machine being chosen.
fn plate_whole(laid: &LaidNow) -> bool {
    laid.stand.is_some_and(|stand| stand.plate.framed == PlateFramed::Whole)
}

/// WHETHER THE PLATE ASKS FOR THE VIEW TO BE FRAMED as `laid` takes the place of what is laid now. Looked at whole from
/// now on ([`PlateFramed::Whole`]), it does, be it the very plate that stood there; looked at still, for another plate
/// alone. Looked at no more, it does when no step changed the document since it last was - the machine let go, the view
/// comes back onto the parts - and does not when one did: applied, the table stays in the view whole, be it as large as
/// the one before. A bare table does as it changes for another, and so does the table the last part left,
/// be it the very table of a machine that lay under the part, the view close on the part; a table whose parts are all
/// hidden by their ticks moves no camera.
fn plate_reframes(world: &World, laid: &LaidNow, before: CopiesSeen) -> bool {
    let another = plate_span(laid) != plate_span(&world.laid);
    match (plate_whole(&world.laid), plate_whole(laid)) {
        (false, true) => true,
        (true, true) => another,
        (true, false) => world.laid_whole_at == Some(world.session.read().head().rev),
        (false, false) => {
            let left = empty_plate(laid) && holds(&world.laid) == Some(PlateHolds::Parts);
            left || another && (empty_plate(laid) || bare(&world.laid, before))
        }
    }
}

/// WHAT IS LAID NOW becomes `laid`. A copy of a part never laid before while the add-on worked in stays the same - a
/// part brought in - has the view framed again, so what came in is seen, and so has a body held against a copy each
/// time it is laid; a copy laid again after a tick hid it, a clamp, a stock or a cutter laid moves no camera, nor does
/// a shape gone; the plate has it framed as [`plate_reframes`] says, and the table the last part left is bare again: the
/// part laid next is the first on it. The view of the add-on is
/// seated in the frame it asks over them: a part turned over on its table is seen as it lies there.
pub(crate) fn lay(world: &mut World, laid: LaidNow) {
    let by_bench = world.laid.by == LaidBy::Workbench && laid.by == LaidBy::Workbench;
    let before = CopiesSeen::of(&world.laid_seen);
    let new_copies: Vec<SeenCopy> = copies(&laid).filter(|copy| !world.laid_seen.contains(copy)).collect();
    let beside = |laid: &LaidNow| -> Vec<SeenCopy> {
        laid.bodies.iter().filter(|body| held_against(body)).map(seen_copy).collect()
    };
    let stood = beside(&world.laid);
    let put_beside = beside(&laid).iter().any(|body| !stood.contains(body));
    // the first copies stand in place of the bare table the view was framed on, whoever laid what stood before them
    let first = before == CopiesSeen::Never && laid.by == LaidBy::Workbench;
    let brought = (by_bench || first) && !new_copies.is_empty();
    if laid.by == LaidBy::Workbench {
        world.laid_seen.extend(new_copies);
    }
    let by_plate = plate_reframes(world, &laid, before);
    // the table looked at whole is reframed over parts hidden by their ticks too: those are still laid before
    let looked_at_whole = plate_whole(&world.laid) || plate_whole(&laid);
    if by_plate && !looked_at_whole && empty_plate(&laid) {
        world.laid_seen.clear();
    }
    if world.add_on.is_some() && (by_plate || brought || put_beside) {
        world.laid_fit = LaidFit::Wanted;
    }
    if world.add_on.is_some() {
        let seat = laid.stand.map(|stand| stand.frame);
        let _seated = world.session.section_view(qymcad_session::SectionView::Seated(seat));
    }
    if plate_whole(&laid) {
        world.laid_whole_at = Some(world.session.read().head().rev);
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

/// THE BODIES LAID NOW where the person stands: those the tool in hand lays itself in place of the others, else, as it
/// says what it holds, what each workbench names, drawn by the session, and those the tool lays beside them; a shape
/// the kernel refused is left out.
pub(crate) fn laid_now(world: &World, hand: &InHand<'_>) -> LaidNow {
    let InHand { held, lays, stand } = *hand;
    if let Some(own) = lays.filter(|own| own.laid_by() == LaidBy::Tool) {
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
        now.waiting.extend(turned.waiting);
        for body in turned.bodies {
            // asked under a section too, so the block of the whole stands ready when the section is taken off
            let whole = block_seen(&facts, &body);
            // a block cut by the section is another at every step of the plane: it is laid in the frame
            let ahead = if world.section.is_none() { whole } else { BlockSeen::InFrame };
            match ahead {
                BlockSeen::Ready(block) => now.ready.push(block),
                BlockSeen::InFrame => {}
                BlockSeen::Waiting => {
                    now.waiting.push(body.item);
                    continue;
                }
            }
            now.bodies.push(body);
        }
        now.stand = now.stand.or(laid.stand);
        now.records.extend(laid.records);
        now.carried.extend(laid.carried);
    }
    now.bodies.extend(lays.into_iter().flat_map(|own| own.bodies.iter().cloned()));
    now
}

/// What tells the block of a laid body apart from another value derived under its digest.
const BLOCK_TAG: &str = "laid-block";

/// The block of a laid body as a frame finds it.
enum BlockSeen {
    /// Laid by the frame itself.
    InFrame,
    /// Made by a job.
    Ready(ReadyBlock),
    /// Being made.
    Waiting,
}

/// A heavy body whose block is to be made.
struct BlockMade {
    body: LaidBody,
    threads: Option<ThreadBudget>,
}

impl Derive for BlockMade {
    fn derive(&self, _stop: &dyn Stop) -> Result<Arc<dyn Any + Send + Sync>, Phrase> {
        Ok(Arc::new(self.body.block_ahead(self.threads.as_ref())))
    }
}

/// THE BLOCK OF `body`, made once by a job where it is the heavy copy of a part: the first frame of a mesh of a million
/// triangles held the window for as long as its hierarchy was grown. A stock being cut is another mesh at every step
/// and is laid by the frame, as a light body is.
fn block_seen(facts: &dyn DerivedFacts, body: &LaidBody) -> BlockSeen {
    if body.weight() == LaidWeight::Light || !body.look.frames_the_view() {
        return BlockSeen::InFrame;
    }
    let mut hash = Fnv128::new();
    hash.bytes(BLOCK_TAG.as_bytes());
    hash.bytes(&body.item.whole().to_le_bytes());
    // the address names the mesh as long as the value is kept: the block holds the mesh
    hash.bytes(&Arc::as_ptr(&body.built).addr().to_le_bytes());
    let make = || -> Arc<dyn Derive> { Arc::new(BlockMade { body: body.clone(), threads: facts.threads().cloned() }) };
    let keeps = Keeps::LastOf(LastOf { name: BLOCK_TAG, of: body.item.whole() });
    match facts.derived(&DeriveAsk { key: hash.value(), make: &make, keeps }) {
        DerivedAnswer::Ready(value) => value
            .downcast::<ReadyBlock>()
            .map_or(BlockSeen::InFrame, |block| BlockSeen::Ready(ReadyBlock::clone(&block))),
        DerivedAnswer::Waiting => BlockSeen::Waiting,
        DerivedAnswer::Refused(_) | DerivedAnswer::Unfinished => BlockSeen::InFrame,
    }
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
pub(crate) fn turned(facts: &dyn DerivedFacts, laid: &qymcad_tool::BenchLaid) -> Turned {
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
/// the new copy does not draw is let go too, and a record its add-on names no more. A record named stands picked with
/// its body out of the view as well: the row of a copy unticked is selected and deleted as any other. A copy whose
/// shape is still being drawn is missing from what is laid, and its picks wait for it: a copy brought in again keeps
/// the picks of the elements it still has. While the tool in hand lays its own bodies in place of the workbench's
/// nothing is let go: the copies stand again, selected as they were, once it is put down.
pub(crate) fn let_go_unlaid(world: &mut World) {
    if world.laid.by == LaidBy::Tool {
        return;
    }
    let laid = &world.laid;
    let drawn = |item: qymcad_doc::LaidRef| laid.bodies.iter().find(|body| body.item == item);
    let stands = |picked: &qymcad_select::Picked, item: qymcad_doc::LaidRef| {
        // a record stands picked whole whatever the view shows of it; what is picked of its shape stands as drawn
        if laid.waiting.contains(&item) || (picked.sub.is_none() && laid.records.contains(&item)) {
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
