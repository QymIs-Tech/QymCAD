//! WHAT A SKETCH AND A DATUM KEEP WHILE WHAT THEY STAND ON IS NOT BUILT - put aside by the rollback bar, switched off,
//! or refused: a sketch its last plane, a datum its last place, marked ([`crate::NodeNote::SeatAside`]) - neither is a
//! step of the history. The one job owned here: which node a node stands on that stands aside, and the place kept then.

use qymcad_doc::{DatumRec, FeatureKind, Id, Node, SketchPlane};
use qymcad_math::Frame3;

use super::Pass;
use crate::derived::Aside;
use crate::{BodyKey, NodeNote, NodeOutcome};

/// A node and a node it reads.
#[derive(Clone, Copy)]
struct NodeRead {
    reader: Id<Node>,
    maker: Id<Node>,
}

/// What a lookup of a node standing aside asks for.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Wanted {
    /// A node past the bar alone: what holds an operation back.
    PastBar,
    /// Any node standing aside: what a sketch or a datum keeps its place for.
    Any,
}

impl Pass<'_> {
    /// How the node a reader reads stands aside: past the bar, or not built this pass; `None` for the reader itself, a
    /// node built, one not reached or one stopped.
    fn aside_for(&self, read: NodeRead) -> Option<Aside> {
        let NodeRead { reader, maker } = read;
        if maker == reader {
            return None;
        }
        self.nodes.get(&maker)?.outcome.aside()
    }

    /// Whether the maker of the body `body` a reader reads stands aside as `wanted` asks: past the bar, or (any) not
    /// built and the body missing this pass - a body passed through a switched-off or refused node stands, and the
    /// reader is placed on it, as an operation is.
    fn body_aside(&self, reader: Id<Node>, body: BodyKey, wanted: Wanted) -> bool {
        match self.aside_for(NodeRead { reader, maker: body.node }) {
            Some(Aside::PastBar) => true,
            Some(Aside::NotBuilt) => wanted == Wanted::Any && !self.bodies.contains_key(&body),
            None => false,
        }
    }

    /// THE FIRST NODE `id` STANDS ON THAT STANDS ASIDE AS `wanted` ASKS: a node it reads, or the maker of a body it
    /// reads ([`Pass::body_aside`]).
    fn first_aside(&self, id: Id<Node>, wanted: Wanted) -> Option<Id<Node>> {
        let counts = |how: Aside| wanted == Wanted::Any || how == Aside::PastBar;
        let read = self
            .graph
            .reads
            .of_node(id)
            .find(|maker| self.aside_for(NodeRead { reader: id, maker: *maker }).is_some_and(counts));
        read.or_else(|| {
            let bodies = self.graph.bodies.get(&id)?;
            bodies.iter().find(|body| self.body_aside(id, **body, wanted)).map(|body| body.node)
        })
    }

    /// THE NODE THE BAR PUTS ASIDE THAT `id` STANDS ON: a node it reads, or the maker of a body it reads, standing
    /// past the bar - what holds an operation back as not built; `None` when all it reads is built or held back
    /// otherwise.
    pub(super) fn seat_aside(&self, id: Id<Node>) -> Option<Id<Node>> {
        self.first_aside(id, Wanted::PastBar)
    }

    /// WHETHER WHAT A SKETCH LIES ON STANDS ASIDE: the body of the face it lies on past the bar, or not built this pass
    /// (its maker switched off or refused), or the node that made the face by name standing aside
    /// ([`Pass::maker_aside`]: the names a sketch holds are those of the face it lies on - the points of its frame are
    /// its own) - asked before the sketch is placed, as a datum's is ([`Pass::kept_datum`]). The sketch then stays on
    /// the plane it last stood on (the world's where it never stood), shown and worked on, as a sketch does not depend
    /// on the history. Built for any other node and a sketch on a datum plane or a base plane.
    pub(super) fn seat_stands(&self, node: &Node) -> super::SeatStands {
        let FeatureKind::Sketch(sketch) = node.kind else { return super::SeatStands::Built };
        let Some(SketchPlane::Face { body, .. }) = self.view().sketch(sketch).map(|s| &s.plane) else {
            return super::SeatStands::Built;
        };
        if self.body_aside(node.id, BodyKey::from(*body), Wanted::Any) || self.maker_aside(node.id) {
            super::SeatStands::Aside
        } else {
            super::SeatStands::Built
        }
    }

    /// A DATUM WHOSE SEAT STANDS ASIDE OR IS GONE STANDS WHERE IT LAST STOOD: a node it reads, or the maker of a body
    /// it reads, stands past the bar or is not built this pass, or the node that made the face, edge or vertex it
    /// stands on by name stands aside ([`Pass::maker_aside`]) or is gone ([`Pass::maker_gone`]), and the datum was
    /// placed before - it keeps that place, shown and read, marked ([`NodeNote::SeatAside`], [`NodeNote::SeatLost`]),
    /// as a datum does not depend on the history. `false` for any other node, a datum whose seat is built, one never
    /// placed, and one whose own value is at fault, which is said whatever it stands on.
    pub(super) fn kept_datum(&mut self, node: &Node) -> bool {
        let Some(datum) = DatumRec::held_by(&node.kind).map(DatumRec::id) else { return false };
        let id = node.id;
        let aside = self.first_aside(id, Wanted::Any).is_some() || self.maker_aside(id);
        let lost = !aside && self.maker_gone(id);
        if !(aside || lost) || !self.memo.datums().contains_key(&datum) || self.value_fault(id).is_some() {
            return false;
        }
        self.keep_datum(datum);
        self.settle(id, NodeOutcome::Built, Vec::new());
        self.mark(id, if lost { NodeNote::SeatLost } else { NodeNote::SeatAside });
        true
    }

    /// WHETHER WHAT `id` STANDS ON BY NAME IS GONE: a face, an edge or a vertex its record names was made by nodes the
    /// document holds no more - its support deleted. A datum so stands where it last stood, marked as a support lost
    /// ([`NodeNote::SeatLost`]), as a sketch does, not refused. Reported behaviour: a datum whose support was deleted
    /// went red while a sketch on the same support stood where it stood.
    fn maker_gone(&self, id: Id<Node>) -> bool {
        let view = self.view();
        let Some(node) = view.timeline().node(id) else { return false };
        let Some(held) = qymcad_doc::held_by(&node.kind) else { return false };
        let refs = qymcad_doc::held_refs(view, held);
        refs.names().iter().any(|name| {
            let makers = qymcad_doc::nodes_of_name(&self.names, *name);
            !makers.is_empty() && makers.iter().all(|maker| view.timeline().node(*maker).is_none())
        })
    }

    /// WHETHER THE NODE THAT MADE WHAT `id` STANDS ON STANDS ASIDE this pass - past the bar, switched off or refused:
    /// the face, edge or vertex its record names was made by that node (the creator a name carries,
    /// [`qymcad_doc::nodes_of_name`]), so a support not found stands aside with it and is not lost. A support deleted
    /// names a node gone, which stands nowhere: lost. The creator, not the first body of the part holding the name
    /// (what a check of an operation reads by name): a face is not made while the node that creates it stands aside,
    /// whatever body carries it on later.
    pub(super) fn maker_aside(&self, id: Id<Node>) -> bool {
        let view = self.view();
        let Some(node) = view.timeline().node(id) else { return false };
        let Some(held) = qymcad_doc::held_by(&node.kind) else { return false };
        let refs = qymcad_doc::held_refs(view, held);
        refs.names().iter().any(|name| {
            qymcad_doc::nodes_of_name(&self.names, *name)
                .iter()
                .any(|maker| self.aside_for(NodeRead { reader: id, maker: *maker }).is_some())
        })
    }

    /// The plane the seat of the sketch `node` holds gave last, before its shift ([`SketchDerived::seat`]): the shift
    /// laid on it again, a turned or shifted sketch moves only as its shift does now; `None` for any other node or a
    /// sketch never laid.
    pub(super) fn last_plane(&self, node: &Node) -> Option<Frame3> {
        let FeatureKind::Sketch(sketch) = node.kind else { return None };
        Some(self.memo.sketch(sketch)?.seat)
    }
}
