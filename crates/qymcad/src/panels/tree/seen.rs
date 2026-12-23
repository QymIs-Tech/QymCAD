//! THE TREE AS THE PANEL READS IT: the rows `qymcad_tree` gives for the context the session stands in, each with what
//! it says ([`RowLook`]), and where the rollback bar stands among the operations. Nothing here decides what the tree
//! holds or says: `qymcad_tree` does; this module only reads it once per frame for the panel, the search, the rename,
//! the range of a Shift click and the harness.

use std::cell::RefCell;
use std::rc::Rc;

use egui_phosphor::regular as ph;
use qymcad_doc::{AnyId, ComponentKind, display_name};
use qymcad_phrase::DisplayName;
use qymcad_tree::{Facts, Glyph, RowLook, Shows, TreeInput, TreeRow};

use crate::program::World;

/// ONE ROW AS THE PANEL DRAWS IT: the row and what it says.
pub(crate) struct SeenRow {
    /// The row.
    pub(crate) row: TreeRow,
    /// What it says.
    pub(crate) look: RowLook,
}

/// THE TREE OF THE CONTEXT: its rows top to bottom, how many operations the rollback bar leaves built above it, and
/// the kind of the context.
pub(crate) struct Seen {
    /// The rows.
    pub(crate) rows: Vec<SeenRow>,
    /// The operations standing above the rollback bar.
    pub(crate) above_bar: usize,
    /// A part or an assembly.
    pub(crate) context: ComponentKind,
    /// The operations made of each sketch, which the ticks of the sketches read.
    pub(crate) made_of: qymcad_scene::SketchesMadeOf,
    /// Whether the components around a part worked in are shown ("In context"): the heading of the context stands
    /// then, with the field that brings a component of another assembly in, even before anything stands under it.
    pub(crate) around: qymcad_scene::Neighbours,
    /// The kept files of the imports the context shows, `None` for none: who reads each is asked of the index of
    /// dependents, a walk over the whole document.
    pub(crate) sources: Option<qymcad_tree::SourceRows>,
}

/// WHAT A READING OF THE DOCUMENT IS KEPT BY: the document's key, the revision of its derived data and the context
/// worked in. The tree, the cards of the properties and the question of a deletion are each read once for a key and
/// drawn from what was kept: their rows, words and the names of the bodies are read over the whole timeline.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) struct SeenKey {
    rows: qymcad_session::RowsKey,
    context: Option<qymcad_doc::Id<qymcad_doc::ComponentRec>>,
    /// Whether the components around are shown: the tree lists them in a part worked in context.
    around: qymcad_scene::Neighbours,
    /// Whether a sketch an operation is made of is hidden: the ticks of the sketches read it.
    used: qymcad_scene::UsedSketches,
}

impl SeenKey {
    /// The key of what the session of `world` holds now, and of whether the components around are shown.
    pub(crate) fn of(world: &World) -> SeenKey {
        let read = world.session.read();
        SeenKey {
            rows: read.rows_key(),
            context: read.context().active(),
            around: crate::scene::neighbours(world),
            used: crate::scene::used_sketches(world),
        }
    }
}

/// `job` run on the tree's input of the revision the session holds now, in the context it stands in.
pub(crate) fn with_input<R>(world: &World, job: impl FnOnce(&TreeInput<'_>) -> R) -> R {
    let read = world.session.read();
    let doc = read.doc();
    let facts = Facts::of(read.derived());
    let context = qymcad_ops::component_worked_in(doc, read.context());
    let input = TreeInput {
        doc,
        numbers: &read.state().evaluation,
        facts: &facts,
        context,
        around: crate::scene::neighbours(world),
    };
    job(&input)
}

/// THE ONE MEMORY OF THE TREE READ: the tree of the context last read and the key it was read for. The panel, the range
/// of a Shift click, the names of the records and the harness all read it; a frame at rest reads the rows once.
#[derive(Default)]
pub(crate) struct TreeMemory {
    kept: RefCell<Option<KeptTree>>,
}

/// THE TREE LAST READ and the key of what it was read from.
struct KeptTree {
    /// What the rows were read for.
    key: SeenKey,
    /// The rows.
    seen: Rc<Seen>,
}

/// THE TREE OF `world` NOW: the one kept while the document, its derived data and the context worked in are the ones
/// it was read for, else read now and kept.
pub(crate) fn seen_now(world: &World) -> Rc<Seen> {
    let key = SeenKey::of(world);
    if let Ok(kept) = world.tree.kept.try_borrow()
        && let Some(kept) = kept.as_ref()
        && kept.key == key
    {
        return Rc::clone(&kept.seen);
    }
    let seen = Rc::new(seen(world));
    if let Ok(mut kept) = world.tree.kept.try_borrow_mut() {
        *kept = Some(KeptTree { key, seen: Rc::clone(&seen) });
    }
    seen
}

/// THE TICKS OF THE SKETCHES of `world` now: the operations made of each kept with the tree, the person's ticks and the
/// setting that hides a sketch an operation is made of.
pub(crate) fn sketch_ticks(world: &World) -> qymcad_scene::SketchTicks<'_> {
    let made_of = seen_now(world).made_of.clone();
    qymcad_scene::SketchTicks::with(made_of, world.session.read().hand_shown(), crate::scene::used_sketches(world))
}

impl qymcad_tool::SketchEyes for World {
    fn ticked(&self, sketch: qymcad_doc::Id<qymcad_doc::SketchRec>) -> qymcad_doc::Visibility {
        sketch_ticks(self).ticked(sketch)
    }

    fn hand_ticked(&self, item: &qymcad_doc::ItemRef) -> Option<qymcad_doc::Visibility> {
        qymcad_scene::hand_tick(self.session.read().hand_shown(), *item)
    }
}

/// THE TREE OF `world` read now.
fn seen(world: &World) -> Seen {
    with_input(world, |input| {
        let rows = qymcad_tree::rows(input);
        let above_bar = qymcad_tree::built_above_bar(input, &rows);
        let context = input.doc.component(input.context).map_or(ComponentKind::Assembly, |record| record.kind);
        let rows = rows.into_iter().map(|row| SeenRow { look: qymcad_tree::look(input, &row), row }).collect();
        let made_of = qymcad_scene::SketchesMadeOf::of(input.doc, crate::scene::used_sketches(world));
        let sources = qymcad_tree::source_rows(input.doc, input.context);
        Seen { rows, above_bar, context, made_of, around: input.around, sources }
    })
}

/// THE NAME OF A RECORD AS THE TREE WRITES IT: the words of its row in the tree of the context (a node the program
/// named by what it does with its numbers), a body by the name the document keeps for it; a record with no row in the
/// context by its shown name. The search finds a row by these words and the rename starts from them.
pub(crate) fn record_name(world: &World, id: AnyId) -> DisplayName {
    let seen = seen_now(world);
    record_row(&seen, id).map_or_else(|| display_name(&world.session.read().doc(), id), |row| row.look.words.clone())
}

/// The row of the record `id` itself in `seen`, not the row of a body it shows.
fn record_row(seen: &Seen, id: AnyId) -> Option<&SeenRow> {
    seen.rows.iter().find(|row| row.row.id == id && row.row.shows == Shows::Record)
}

/// THE WORDS OF THE ROW OF `id` IN THE TREE OF THE CONTEXT as a person reads them after its glyph, what follows the
/// name with them ([`super::row_said`]); `None` while the record has no row there.
pub(crate) fn row_words_of(world: &World, id: AnyId) -> Option<String> {
    let seen = seen_now(world);
    Some(super::row_said(&world.words, &record_row(&seen, id)?.look))
}

/// THE NAME OF A BODY AS THE TREE WRITES IT: the words of its row in the tree of the context; the name the document
/// keeps for it, else the words of its kind, when it has no row there.
pub(crate) fn body_name(world: &World, body: qymcad_doc::BodyRef) -> DisplayName {
    let seen = seen_now(world);
    seen.rows.iter().find(|row| row.row.shows == Shows::Body { body }).map_or_else(
        || display_name(&world.session.read().doc(), AnyId::Component(body_owner(world, body))),
        |row| row.look.words.clone(),
    )
}

/// The component `body` stands for ([`qymcad_rebuild::Derived::body_owner`]), else the root.
fn body_owner(world: &World, body: qymcad_doc::BodyRef) -> qymcad_doc::Id<qymcad_doc::ComponentRec> {
    let read = world.session.read();
    read.derived().body_owner(read.doc(), body).unwrap_or_else(|| read.doc().root())
}

/// The icon of a glyph, as the released tree drew each kind.
pub(crate) fn icon_of(glyph: Glyph) -> &'static str {
    match glyph {
        Glyph::Cube => ph::CUBE,
        Glyph::CubeTransparent => ph::CUBE_TRANSPARENT,
        Glyph::Source => ph::CUBE_FOCUS,
        Glyph::Stack => ph::STACK,
        Glyph::Sketch => ph::POLYGON,
        Glyph::Plane => ph::SELECTION_ALL,
        Glyph::Point => ph::DOT,
        Glyph::Axis => ph::LINE_SEGMENT,
        Glyph::Cylinder => ph::CYLINDER,
        Glyph::Circle => ph::CIRCLE,
        Glyph::Hexagon => ph::HEXAGON,
        Glyph::Triangle => ph::TRIANGLE,
        Glyph::Shell => ph::BOUNDING_BOX,
        Glyph::LinearPattern => ph::DOTS_THREE_OUTLINE,
        Glyph::CircularPattern => ph::ARROWS_CLOCKWISE,
        Glyph::Mirror => ph::FLIP_HORIZONTAL,
        Glyph::Scissors => ph::SCISSORS,
        Glyph::Intersect => ph::INTERSECT,
        Glyph::Move => ph::ARROWS_OUT_CARDINAL,
        Glyph::Spiral => ph::SPIRAL,
        Glyph::Import => ph::FILE_ARROW_DOWN,
        Glyph::PushFace => ph::ARROWS_OUT_LINE_VERTICAL,
        Glyph::Stitch => ph::INTERSECT_SQUARE,
        Glyph::Patch => ph::BANDAIDS,
        Glyph::Replace => ph::SWAP,
        Glyph::FaceCopy => ph::COPY_SIMPLE,
        Glyph::Offset => ph::SELECTION_FOREGROUND,
        Glyph::Erase => ph::ERASER,
        Glyph::SplitFace => ph::GRID_FOUR,
        Glyph::Thicken => ph::STACK_SIMPLE,
        Glyph::SplitBody => ph::SQUARE_SPLIT_HORIZONTAL,
        Glyph::Draft => ph::ANGLE,
    }
}
