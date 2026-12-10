//! THE LINE AN AXIS OF A PATTERN OF COMPONENTS STANDS ON ([`qymcad_ops::seen_pattern_line`]): the one reading the
//! copies of a pattern of a sub-assembly - its mirror, its clones - lay their own patterns by, for every way an axis is
//! taken on a body.

use qymcad_doc::{AxisOnBody, BodyAxis, CompPatternAxis, TopoRef, VertexPair};
use qymcad_math::{AxisLine, Vec3};

use crate::bench::Bench;

/// Two lines to tell one by.
#[derive(Clone, Copy)]
struct Lines {
    first: AxisLine,
    second: AxisLine,
}

/// Whether two lines are one: each origin on the other line, the directions parallel either way.
fn one_line(lines: Lines) -> bool {
    let Lines { first, second } = lines;
    let off = |line: AxisLine, p: qymcad_math::Point3| line.nearest(p).distance(p);
    let parallel = first.direction.get().cross(second.direction.get()).length() < 1e-9;
    parallel && off(first, second.origin) < 1e-9 && off(second, first.origin) < 1e-9
}

/// Two vertices an axis is taken through.
#[derive(Clone, Copy, Debug)]
enum Through {
    /// The two ends of the edge.
    TheEnds,
    /// Its first end, twice: one point, no line.
    OnePoint,
}

/// AN AXIS THROUGH TWO VERTICES OF A BODY STANDS ON THE LINE THROUGH THEM, WHERE THE BODY IS SEEN: an edge of the top
/// of a block 10 x 10 x 10 in a part put 50 along X and 20 along Y - the axis of a pattern of components taken through
/// its two ends stands on the line the axis taken along the edge stands on, in the world, from x = 45; through one end
/// twice it stands nowhere. Reported behaviour: the mirror and the clones of a sub-assembly refused a pattern turned
/// about two vertices, its axis seen nowhere.
#[test]
fn an_axis_through_two_vertices_of_a_body_stands_on_the_line_through_them() {
    let mut faults = Vec::new();
    for through in [Through::TheEnds, Through::OnePoint] {
        let mut bench = Bench::new(&format!("pattern-axis-two-vertices-{through:?}"));
        let root = bench.root();
        let placement = qymcad_math::Placement::shift(Vec3 { x: 50.0, y: 20.0, z: 0.0 });
        let part = super::made(
            &mut bench,
            &qymcad_ops::OpRequest::Assembly(qymcad_ops::AssemblyOp::NewPart(qymcad_ops::NewComponent {
                parent: root,
                placement,
            })),
        );
        let block = bench.block_in(part, Vec3 { x: 10.0, y: 10.0, z: 10.0 });
        bench.settle();
        let edge = *bench.edges_at(block, 10.0).first().expect("GUARD: an edge of the top");
        let ends = bench.body(block).edge_vertices(edge).expect("GUARD: the vertices of the edge");
        let body = Bench::body_ref(block);
        let on = |axis: BodyAxis| CompPatternAxis::Body(Box::new(AxisOnBody { body, axis }));
        let along = on(BodyAxis::Edge(TopoRef::one(bench.pick(block, edge))));
        let second = match through {
            Through::TheEnds => ends.end,
            Through::OnePoint => ends.start,
        };
        let pair = VertexPair {
            from: TopoRef::one(bench.pick(block, ends.start)),
            to: TopoRef::one(bench.pick(block, second)),
        };
        let read = bench.session.read();
        let facts = read.facts();
        let of_edge = qymcad_ops::seen_pattern_line(read.doc(), &facts, &along);
        let of_vertices = qymcad_ops::seen_pattern_line(read.doc(), &facts, &on(BodyAxis::Vertices(pair)));
        let wanted = match through {
            Through::TheEnds => of_edge
                .as_ref()
                .ok()
                .zip(of_vertices.as_ref().ok())
                .is_some_and(|both| one_line(Lines { first: *both.0, second: *both.1 }) && both.1.origin.x > 40.0),
            Through::OnePoint => of_vertices.is_err(),
        };
        if !wanted {
            faults.push(format!("{through:?}: along the edge {of_edge:?}, through the vertices {of_vertices:?}"));
        }
    }
    assert!(faults.is_empty(), "{faults:#?}");
}
