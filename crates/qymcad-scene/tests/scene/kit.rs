//! The bench the ported checks of the scene stand on: the bench of the probes of the rebuild
//! (`qymcad-rebuild/tests/rebuild/bench.rs`, mounted here by its path) - a session on the real kernel in a home of its
//! own, its jobs run in place, the requests a person's tools make sent through the edit door - and what the scene
//! adds to it: components of either kind, their ticks and placements, and the scene made by the one producer
//! (`scene_of`) from the revision and the derived data the session holds, under a state of the view the check names.

use std::sync::Arc;

use qymcad_doc::{AnyId, ComponentRec, Id, ItemRef, Node, Visibility};
use qymcad_math::Placement;
use qymcad_ops::{AssemblyOp, ContextPath, NewComponent, OpRequest, PlaceComponent, SetVisibility, VisibilityTarget};
use qymcad_scene::{
    BlocksAhead, DocCurves, Editing, GpuBlocks, HandShown, HeldPieces, ItemLook, Scene, SceneCache, SceneInput,
    SectionPlane, ShowRules, Shown, blocks_ahead, scene_of, shown,
};
use qymcad_scheme::Palette;
use qymcad_session::{ContextChange, Navigated};

#[expect(
    dead_code,
    reason = "the bench is shared whole with the probes of the session, the rebuild and the operations"
)]
#[path = "../../../qymcad-session/tests/common/bench.rs"]
mod bench;

pub(crate) use bench::{Bench, Circle, Rect, datum_in, import_of, plane_from, plane_made};

/// What the card holds once every piece of `blocks` was sent.
pub(crate) fn held_whole(blocks: &GpuBlocks) -> HeldPieces {
    let mut held = HeldPieces::laid(blocks);
    blocks.pieces.iter().for_each(|piece| held.took(piece));
    held
}

/// What kind of component a new one is.
#[derive(Clone, Copy, Debug)]
pub(crate) enum Kind {
    /// A part: one body.
    Part,
    /// An assembly: components inside it.
    Assembly,
}

/// The state of the view a scene is made under: what the viewport holds besides the document. The context is the
/// session's own unless one is named.
#[derive(Clone, Debug)]
pub(crate) struct ViewAsk {
    pub(crate) context: Option<ContextPath>,
    pub(crate) editing: Editing,
    pub(crate) section: Option<SectionPlane>,
    pub(crate) looks: Vec<ItemLook>,
    pub(crate) show: ShowRules,
    pub(crate) hand: Vec<HandShown>,
    pub(crate) palette: Palette,
    pub(crate) laid: Vec<qymcad_scene::LaidBody>,
    pub(crate) plate: Option<qymcad_scene::LaidPlate>,
}

impl Default for ViewAsk {
    fn default() -> ViewAsk {
        ViewAsk {
            context: None,
            editing: Editing::Nothing,
            section: None,
            looks: Vec::new(),
            show: ShowRules::default(),
            hand: Vec::new(),
            palette: qymcad_scheme::dark(),
            laid: Vec::new(),
            plate: None,
        }
    }
}

/// What the scene's checks do to the bench beyond what the rebuild's checks do.
impl Bench {
    /// A new component of `kind` in `parent`, standing at `placement`; the context is left where it was.
    pub(crate) fn component(&mut self, kind: Kind, parent: Id<ComponentRec>, placement: Placement) -> Id<ComponentRec> {
        let new = NewComponent { parent, placement };
        let op = match kind {
            Kind::Part => AssemblyOp::NewPart(new),
            Kind::Assembly => AssemblyOp::NewAssembly(new),
        };
        let back = self.session.read().context().clone();
        let made = self.run(&OpRequest::Assembly(op));
        let _moved = self.session.navigate(ContextChange::To(back));
        made.iter().find_map(|id| if let AnyId::Component(c) = id { Some(*c) } else { None }).expect("a component")
    }

    /// Steps into the component at the end of `path` (from the root down), as a double click on its row does.
    pub(crate) fn enter_through(&mut self, path: &[Id<ComponentRec>]) {
        let to = ContextChange::To(ContextPath::through(path.to_vec()));
        assert_eq!(self.session.navigate(to), Navigated::Moved, "into {path:?}");
    }

    /// The tick of `component` in the tree set to `visibility`.
    pub(crate) fn tick(&mut self, component: Id<ComponentRec>, visibility: Visibility) {
        let set = SetVisibility { target: VisibilityTarget::One(component), visibility };
        let _made = self.run(&OpRequest::Assembly(AssemblyOp::Visibility(set)));
    }

    /// `component` moved to stand at `placement`.
    pub(crate) fn place(&mut self, component: Id<ComponentRec>, placement: Placement) {
        let _made = self.run(&OpRequest::Assembly(AssemblyOp::Place(PlaceComponent { component, placement })));
    }

    /// The own body of `node` as an item of the scene.
    pub(crate) fn item(node: Id<Node>) -> ItemRef {
        ItemRef::Body(Bench::body_ref(node))
    }

    /// `answer` asked of the input of a scene made now under `ask`: the revision and the derived data the session
    /// holds, the context it works in unless `ask` names one.
    fn under<R>(&self, ask: &ViewAsk, answer: impl FnOnce(&SceneInput<'_>) -> R) -> R {
        let read = self.session.read();
        let curves = DocCurves::new(read.derived());
        let context = ask.context.clone().unwrap_or_else(|| read.context().clone());
        let input = SceneInput {
            doc: read.state(),
            derived: read.derived(),
            context: &context,
            editing: ask.editing,
            section: ask.section,
            tool_looks: &ask.looks,
            show: ask.show,
            hand: &ask.hand,
            palette: &ask.palette,
            curves: &curves,
            carried: &[],
            laid: &ask.laid,
            plate: ask.plate,
        };
        answer(&input)
    }

    /// THE SCENE the viewport makes now under `ask`, by the one producer, from `cache`.
    pub(crate) fn scene(&self, ask: &ViewAsk, cache: &mut SceneCache) -> Arc<Scene> {
        self.under(ask, |input| scene_of(input, cache))
    }

    /// The blocks the scene under `ask` has a job lay before `cache` shows its bodies.
    pub(crate) fn ahead(&self, ask: &ViewAsk, cache: &SceneCache) -> Option<BlocksAhead> {
        self.under(ask, |input| blocks_ahead(input, cache))
    }

    /// THE VISIBILITY RULE for `item` under `ask`.
    pub(crate) fn shown(&self, ask: &ViewAsk, item: ItemRef) -> Shown {
        self.under(ask, |input| shown(input, item))
    }
}
