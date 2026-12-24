//! Links between welded nodes walked into chains: the one stitching of this crate, for the section cap and the face
//! outline. The links of a node are kept by node, so stitching `n` links costs `n` steps, not `n^2` searches.

use std::collections::BTreeSet;

use qymcad_math::work::{self, WorkKind};

/// A link between two nodes of a weld.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Link {
    pub(crate) from: usize,
    pub(crate) to: usize,
}

/// A link without its direction, the lower node first: a link given twice (an edge lying in a section plane comes
/// from both triangles at it) is walked once.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub(crate) struct NodePair {
    pub(crate) low: usize,
    pub(crate) high: usize,
}

impl Link {
    /// The link without its direction.
    pub(crate) fn pair(self) -> NodePair {
        NodePair { low: self.from.min(self.to), high: self.from.max(self.to) }
    }

    fn other(self, end: usize) -> usize {
        if self.from == end { self.to } else { self.from }
    }
}

/// The chains a set of links makes.
pub(crate) struct Chains {
    /// The chains that came back to their start, as their nodes in order (the start not repeated).
    pub(crate) closed: Vec<Vec<usize>>,
    /// How many walks ended without coming back. A walk starts at the first link not yet walked, so an open chain
    /// entered in its middle counts as two walks; the number says that something did not close, not how much.
    pub(crate) open: usize,
}

/// The chains of `links` over nodes `0..nodes`. Links from a node to itself and links given twice count once or not
/// at all; a node where more than two links meet (two loops touching at a point) is walked through in the order its
/// links came, which gives one loop touching itself there.
pub(crate) fn chains(links: &[Link], nodes: usize) -> Chains {
    let mut seen = BTreeSet::new();
    let unique: Vec<Link> = links.iter().copied().filter(|l| l.from != l.to && seen.insert(l.pair())).collect();
    work::did(WorkKind::NodeSetOut, nodes);
    let mut at: Vec<Vec<usize>> = vec![Vec::new(); nodes];
    for (k, link) in unique.iter().enumerate() {
        if let Some(list) = at.get_mut(link.from) {
            list.push(k);
        }
        if let Some(list) = at.get_mut(link.to) {
            list.push(k);
        }
    }
    let mut used = vec![false; unique.len()];
    let mut found = Chains { closed: Vec::new(), open: 0 };
    for (first, link) in unique.iter().enumerate() {
        if used[first] {
            continue;
        }
        used[first] = true;
        let start = link.from;
        let mut chain = vec![start];
        let mut here = link.to;
        let closed = loop {
            if here == start {
                break true;
            }
            chain.push(here);
            let next = at.get(here).and_then(|list| list.iter().copied().find(|&k| !used[k]));
            let Some(next) = next else { break false };
            used[next] = true;
            here = unique[next].other(here);
        };
        if closed {
            found.closed.push(chain);
        } else {
            found.open += 1;
        }
    }
    found
}
