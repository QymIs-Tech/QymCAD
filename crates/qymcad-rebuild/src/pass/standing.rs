//! WHERE A PIECE GONE A NODE READS STANDS NOW: a node reads a piece of a body (`N/k`, k > 0) - the body shown, a
//! rounding picked on it - and that piece is gone though `N` is built, its geometry carried on in a body another node
//! made: a sketch put on another face moved the extrusion past the post, and the square the post's body held apart is
//! now a piece of the extrusion's. The read follows the edges a rounding names, not the place a body had: it stands in
//! the body of this pass, among those the node reads and none of them takes further, on which the resolver finds the
//! most of what the node names. Nothing of the document is written: the record keeps its body; the node's derived data
//! holds where it stands ([`crate::Standing`]). The one job owned here: finding where a read of a piece gone stands.

use qymcad_doc::{Cardinality, Id, NameId, Node, Picked, Record, RefSet, TopoQuery, TopoRef};
use qymcad_phrase::{Phrase, key};

use super::Pass;
use crate::derived::{BodyDerived, stands_in};
use crate::resolve::{Live, resolve};
use crate::{BodyKey, NodeOutcome, Standing};

impl Pass<'_> {
    /// THE PIECES GONE `node` READS, each set to the body it stands in now: what the node names by a topological name -
    /// the edges and the faces a rounding, a chamfer or a shell picks - resolved on the bodies of this pass made by
    /// the nodes it reads ([`crate::graph::Graph::reads`]) and taken by none of them, the one the most of them are
    /// found on. A piece built, a piece of a node not built (its own cause stands), the own body of a node, a tie and
    /// a node that names nothing stand as they are.
    pub(super) fn stand_reads(&mut self, node: &Node) {
        self.standing.remove(&node.id);
        let Some(read) = self.graph.bodies.get(&node.id) else { return };
        let mut refs = RefSet::new();
        node.refs(&mut refs);
        let names = refs.names();
        if names.is_empty() {
            return;
        }
        let makers: Vec<Id<Node>> = self.graph.reads.of_node(node.id).collect();
        let mut found = Vec::new();
        let mut held = None;
        for asked in read {
            let maker_built = self.nodes.get(&asked.node).is_some_and(|made| made.outcome == NodeOutcome::Built);
            if asked.slot.index == 0 || asked.node == node.id || self.bodies.contains_key(asked) || !maker_built {
                continue;
            }
            // the names are the node's own, whichever piece asks: the body holding the most of them is looked for once
            let body = *held.get_or_insert_with(|| self.holding_most(Reading { makers: &makers, read }, names));
            if let Some(body) = body {
                found.push(Standing { asked: *asked, body });
            }
        }
        if !found.is_empty() {
            self.standing.insert(node.id, found);
        }
    }

    /// The body `reader` reads as `asked` stands in, in this pass ([`Pass::stand_reads`]).
    pub(crate) fn stands_in(&self, reader: Id<Node>, asked: BodyKey) -> BodyKey {
        self.standing.get(&reader).map_or(asked, |standing| stands_in(standing, asked))
    }

    /// Of the bodies of this pass `reading.makers` made, none of them takes further and the node reads not already,
    /// the one the most of `names` resolve on; `None` where none holds one, or two hold the most alike - a guess would
    /// build on a body the person did not pick.
    fn holding_most(&self, reading: Reading<'_>, names: &[NameId]) -> Option<BodyKey> {
        let Reading { makers, read } = reading;
        let mut best: Vec<BodyKey> = Vec::new();
        let mut most = 0;
        for (key, body) in &self.bodies {
            let taken = self.graph.chain.consumed.get(key).is_some_and(|taker| makers.contains(taker));
            if !makers.contains(&key.node) || taken || read.contains(key) {
                continue;
            }
            let held = names.iter().filter(|name| self.resolves_on(body, **name)).count();
            if held > most {
                most = held;
                best = vec![*key];
            } else if held == most && held > 0 {
                best.push(*key);
            }
        }
        match best.as_slice() {
            [one] => Some(*one),
            _ => None,
        }
    }

    /// Whether the resolver finds `name` on `body`, by the name alone: no place, so no other element stands for it.
    fn resolves_on(&self, body: &BodyDerived, name: NameId) -> bool {
        let live = Live {
            built: &body.built,
            lines: &body.lines,
            axes: body.kinds.axes(),
            names: &self.names,
            witnessing: None,
            pools: None,
        };
        // a name carried onto several pieces is still held by the body
        let reference =
            TopoRef { query: TopoQuery::Pick(Picked { name, seen: None }), expect: Cardinality::AtLeastOne };
        resolve(&reference, &live, Phrase::new(key!("rebuild-what-reference")))
            .is_ok_and(|resolved| !resolved.names.is_empty())
    }
}

/// What a node reads, to look for the body a piece gone stands in: the nodes it reads and the bodies it reads.
#[derive(Clone, Copy)]
struct Reading<'r> {
    makers: &'r [Id<Node>],
    read: &'r [BodyKey],
}
