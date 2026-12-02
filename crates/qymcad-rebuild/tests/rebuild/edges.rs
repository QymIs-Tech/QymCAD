//! The edges of a block a check picks by where they run: the one job of a check that names an edge by its ends.

use qymcad_doc::{Id, Node};

use crate::bench::Bench;

/// The two ends of a drawn line, in either order.
pub(crate) struct Ends {
    /// One end.
    pub(crate) a: qymcad_math::Point3,
    /// The other end.
    pub(crate) b: qymcad_math::Point3,
}

/// The edge of the block of `node` whose drawn line runs between the two `ends`.
pub(crate) fn edge_between(bench: &Bench, node: Id<Node>, ends: &Ends) -> qymcad_doc::Picked {
    let Ends { a, b } = *ends;
    let near = |p: &qymcad_math::Point3, q: qymcad_math::Point3| p.distance(q) < qymcad_math::tol::WELD.mm;
    let line = bench
        .body(node)
        .lines
        .iter()
        .find(|l| match (l.points.first(), l.points.last()) {
            (Some(first), Some(last)) => (near(first, a) && near(last, b)) || (near(first, b) && near(last, a)),
            _ => false,
        })
        .map(|l| l.name)
        .expect("the edge of the block");
    bench.pick(node, line)
}
