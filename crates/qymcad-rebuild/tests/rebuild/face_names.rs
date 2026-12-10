//! The faces an extrusion makes from a face of a body taken as its profile are named after that face and its edges,
//! not by their place among the regions: a contour taken or let go beside the face renames none of them. A loft whose
//! first section is the top of a block names its walls after the top's edges: the outline walked from another edge
//! renames none of them.

use qymcad_doc::{
    BasePlane, Combine, ContourRec, EntityRec, Extent, FaceRef, FeatureKind, Id, LoftFeature, LoftResult, LoftSection,
    LoftWalls, Node, OffsetBase, PrismFeature, SketchRec, Target, Value,
};
use qymcad_kernel_port::NameId;
use qymcad_math::{Point2, Point3, Vec2};
use qymcad_ops::{ChangeFeature, FeatureOp, LineBy, OpRequest, Shape, SketchItems, SketchSeat, Spot};
use qymcad_rebuild::{BodyKey, NodeOutcome};

use crate::bench::{Bench, Rect, UP, curves, datum, delete_items, plane_from, plane_made};

/// The extrusion of `profiles` and the face `top`, 5 up, a body of its own.
fn prism_of(profiles: Vec<Id<ContourRec>>, top: &FaceRef) -> FeatureKind {
    FeatureKind::Prism(PrismFeature {
        profiles,
        faces: vec![top.clone()],
        extent: Extent::Length { value: Value::literal(5.0) },
        combine: Combine::NewBody,
    })
}

/// The names of the faces of the body of `prism` standing over the block's top (x within 20 of the origin): the walls
/// and caps the face made.
fn over_the_top(bench: &Bench, prism: Id<Node>) -> Vec<NameId> {
    let key = BodyKey::own(prism);
    let derived = bench.derived();
    let mut names: Vec<NameId> = bench
        .body(prism)
        .built
        .faces()
        .iter()
        .filter(|face| derived.seen_place(key, face.name).is_some_and(|seen| seen.at.x.abs() <= 20.0 + 1e-6))
        .map(|face| face.name)
        .collect();
    names.sort_unstable_by_key(|name| name.bits());
    names
}

/// The contours of `sketch`, in their order.
fn contours(bench: &Bench, sketch: Id<SketchRec>) -> Vec<Id<ContourRec>> {
    bench.sketch_held(sketch).contours.ids().collect()
}

/// THE WALLS AND CAPS OF A FACE TAKEN AS A PROFILE KEEP THEIR NAMES WHEN A CONTOUR BESIDE IT IS LET GO: the block
/// 40 x 30 x 10 about the origin, two squares 4 x 4 on its top's plane beside it (x 30 and x 40), the squares and the
/// top extruded 5 up as a body of its own; the second square alone and the top extruded instead - the faces over the
/// top (four walls and two caps) carry the same names. Named by their place among the regions, the top's region was
/// the third and then the second, and every one of its names moved.
#[test]
fn the_faces_a_face_makes_keep_their_names_when_a_contour_beside_it_is_let_go() {
    let mut bench = Bench::new("rebuild-face-profile-names");
    let block = bench.block(qymcad_math::Vec3 { x: 40.0, y: 30.0, z: 10.0 });
    let top = bench.face_ref(block, bench.face_towards(block, UP));
    let sketch = bench.sketch_on(SketchSeat::Face(top.clone()));
    bench.rect(sketch, Rect { centre: Point2 { x: 30.0, y: 0.0 }, half: Vec2 { x: 2.0, y: 2.0 } });
    let first = contours(&bench, sketch);
    bench.rect(sketch, Rect { centre: Point2 { x: 40.0, y: 0.0 }, half: Vec2 { x: 2.0, y: 2.0 } });
    let both = contours(&bench, sketch);
    let second: Vec<Id<ContourRec>> = both.iter().filter(|c| !first.contains(c)).copied().collect();
    let prism = bench.feature(prism_of(both, &top));
    bench.settle();
    let before = over_the_top(&bench, prism);
    let change = ChangeFeature { node: prism, spec: prism_of(second, &top) };
    let _changed = bench.run(&OpRequest::Feature(FeatureOp::Change(Box::new(change))));
    bench.settle();
    let after = over_the_top(&bench, prism);
    assert_eq!(before.len(), 6, "GUARD: four walls and two caps over the top, {before:?}");
    assert_eq!(after, before, "the names of the faces the top made");
}

/// The corners of the L a block and the section above it are drawn by, counter-clockwise from the origin: 30 x 20
/// less the notch 18 x 10. Its first side, drawn first, runs along y = 0.
const ELL: [Point2; 6] = [
    Point2 { x: 0.0, y: 0.0 },
    Point2 { x: 30.0, y: 0.0 },
    Point2 { x: 30.0, y: 10.0 },
    Point2 { x: 12.0, y: 10.0 },
    Point2 { x: 12.0, y: 20.0 },
    Point2 { x: 0.0, y: 20.0 },
];

/// The middles of the three sides of the L that meet neither end of its first side: the edges of a top drawn by the L
/// over these keep their faces and the faces at their ends when the first side is drawn again.
const AWAY_FROM_THE_FIRST: [Point2; 3] =
    [Point2 { x: 21.0, y: 10.0 }, Point2 { x: 12.0, y: 15.0 }, Point2 { x: 6.0, y: 20.0 }];

/// The L drawn into `sketch` as six lines, side after side from the origin; the lines in the order drawn.
fn ell(bench: &mut Bench, sketch: Id<SketchRec>) -> Vec<Id<EntityRec>> {
    let mut lines = Vec::new();
    for (k, from) in ELL.iter().enumerate() {
        let to = ELL[(k + 1) % ELL.len()];
        lines.extend(curves(&bench.draw(sketch, Shape::Line(LineBy { from: Spot::At(*from), to: Spot::At(to) }))));
    }
    lines
}

/// Where the first edge of the top of `block` (z = 10) stands among the edges its body lists: the edge the outline of
/// the top, taken as a section, is walked from.
fn first_top_edge(bench: &Bench, block: Id<Node>) -> Option<Point3> {
    let on_top = |z: f64| (z - 10.0).abs() < 1e-6;
    bench.body(block).built.edges().iter().find(|e| on_top(e.start.z) && on_top(e.end.z)).map(|e| e.middle)
}

/// The name of the wall of the body of `loft` standing over the middle of each side of `AWAY_FROM_THE_FIRST`, in that
/// order: an upright face whose middle stands there, halfway up the loft (z = 25).
fn walls_away_from_the_first(bench: &Bench, loft: Id<Node>) -> Vec<Option<NameId>> {
    let faces = bench.body(loft).built.faces();
    AWAY_FROM_THE_FIRST
        .iter()
        .map(|middle| {
            faces
                .iter()
                .find(|face| {
                    let at = face.face.centroid();
                    face.face.normal().is_some_and(|n| n.get().z.abs() < 1e-6)
                        && (at.x - middle.x).hypot(at.y - middle.y) < 1e-6
                        && (at.z - 25.0).abs() < 1e-6
                })
                .map(|face| face.name)
        })
        .collect()
}

/// THE WALLS A LOFT RAISES FROM A FACE KEEP THEIR NAMES WHEN THE OUTLINE OF THE FACE IS WALKED FROM ANOTHER EDGE: an L
/// 30 x 20 less a notch 18 x 10 pushed 10 up, its top lofted by straight walls to the same L drawn on a plane 40 above
/// the sheet, a body of its own; the first side of the block's L deleted and drawn again in its place, the last curve
/// of its sketch now, so the block's top lists its edges, and the loft walks its outline, from the next side. The walls
/// over the three sides that meet neither end of the redrawn one carry the same names. Named by their place along the
/// outline, every one of them moved by one.
#[test]
fn the_walls_a_loft_raises_from_a_face_keep_their_names_when_the_outline_of_the_face_is_walked_from_another_edge() {
    let mut bench = Bench::new("rebuild-loft-face-names");
    let foot = bench.sketch();
    let sides = ell(&mut bench, foot);
    let block = bench.prism(foot, Extent::Length { value: Value::literal(10.0) }, Combine::Add(Target::PartBody));
    bench.settle();
    let top = bench.face_ref(block, bench.face_towards(block, UP));
    let made = bench.run(&datum(&bench, plane_from(OffsetBase::World(BasePlane::Xy), 40.0)));
    let above = bench.sketch_on(SketchSeat::Datum(plane_made(&made).expect("a plane")));
    let _above_sides = ell(&mut bench, above);
    let upper: Vec<Id<ContourRec>> = bench.sketch_held(above).contours.ids().collect();
    let mut sections = vec![LoftSection::Face(top)];
    sections.extend(upper.into_iter().map(LoftSection::Contour));
    let spec = LoftFeature::of_sections(sections, LoftWalls::Ruled, LoftResult::Solid(Combine::NewBody), None);
    let loft = bench.feature(FeatureKind::Loft(spec));
    bench.settle();
    let built_before = bench.state(loft);
    let walked_before = first_top_edge(&bench, block);
    let before = walls_away_from_the_first(&bench, loft);
    // the first side drawn deleted and drawn again in its place: the last curve of the sketch now
    let first = sides.first().copied().expect("the first side drawn");
    let _deleted = bench.run(&delete_items(foot, SketchItems { entities: vec![first], ..SketchItems::default() }));
    let _redrawn = bench.draw(foot, Shape::Line(LineBy { from: Spot::At(ELL[0]), to: Spot::At(ELL[1]) }));
    bench.settle();
    let built_after = bench.state(loft);
    let walked_after = first_top_edge(&bench, block);
    let after = walls_away_from_the_first(&bench, loft);
    assert_eq!(built_before, Some(NodeOutcome::Built), "GUARD: the loft builds from the top of the block");
    assert_eq!(built_after, Some(NodeOutcome::Built), "GUARD: the loft builds again with the first side redrawn");
    assert_eq!(before.iter().flatten().count(), 3, "GUARD: a wall over each of the three sides, {before:?}");
    assert_eq!(after.iter().flatten().count(), 3, "GUARD: the walls stand untwisted after the redraw, {after:?}");
    assert_ne!(walked_after, walked_before, "GUARD: the top of the block lists its edges from another side");
    assert_eq!(after, before, "the names of the walls over the sides the redraw left alone");
}

/// How the second piece of a joined body is made.
#[derive(Clone, Copy, Debug)]
enum Second {
    /// A box primitive 10 x 10 x 10 on the block's top.
    Box,
    /// A square 10 x 10 drawn on a sketch seated on the block's top, extruded 10.
    Extrusion,
}

/// The part, its block and the piece added on its top, in one body.
struct Joined {
    part: Id<qymcad_doc::ComponentRec>,
    block: Id<Node>,
    piece: Id<Node>,
}

/// The block 40 x 30 x 10 about the origin and a 10 x 10 x 10 piece made on its top as `second` says, one body, built.
fn joined(bench: &mut Bench, second: Second) -> Joined {
    let part = bench.part();
    let block = bench.block(qymcad_math::Vec3 { x: 40.0, y: 30.0, z: 10.0 });
    let piece = match second {
        Second::Box => bench.box_primitive(crate::bench::Block {
            size: qymcad_math::Vec3 { x: 10.0, y: 10.0, z: 10.0 },
            at: qymcad_math::Vec3 { x: 0.0, y: 0.0, z: 10.0 },
            combine: Combine::Add(Target::PartBody),
        }),
        Second::Extrusion => {
            let top = bench.face_towards(block, UP);
            let face = bench.face_ref(block, top);
            let sketch = bench.sketch_on(SketchSeat::Face(face));
            bench.square(sketch, 5.0);
            bench.prism(sketch, Extent::Length { value: Value::literal(10.0) }, Combine::Add(Target::PartBody))
        }
    };
    bench.settle();
    Joined { part, block, piece }
}

/// AN AXIS ON AN EDGE OF A JOINED BODY IS FOUND BY ITS NAME: the block and a piece on its top in one body (a box, or a
/// square extruded from a sketch on the top), a datum axis laid on an upright edge of the piece - it builds, and says
/// nothing of having been found by its place. Reported behaviour: an axis on an edge of a joined body said in yellow
/// that it was found by its place.
#[test]
fn an_axis_on_an_edge_of_a_joined_body_is_found_by_its_name() {
    let mut faults = Vec::new();
    for second in [Second::Box, Second::Extrusion] {
        let mut bench = Bench::new(&format!("axis-on-a-joined-body-{second:?}"));
        let Joined { part, block: _, piece } = joined(&mut bench, second);
        let upright = bench.part_body(part).and_then(|body| {
            body.built
                .edges()
                .iter()
                .find(|e| (e.start.z - e.end.z).abs() > 5.0 && e.start.z.min(e.end.z) >= 10.0 - 1e-6)
                .map(|e| e.name)
        });
        let Some(edge) = upright else {
            faults.push(format!("{second:?}: GUARD: no upright edge of the piece"));
            continue;
        };
        let pick = bench.pick(piece, edge);
        let shape = qymcad_ops::DatumShape::Axis(qymcad_doc::AxisDef::FromEdge {
            edge: qymcad_doc::TopoRef::picks(vec![pick]),
            body: qymcad_doc::DatumBody::OfPart,
        });
        let new = qymcad_ops::NewDatum { shape, part, place: qymcad_doc::NodePlace::AtBar };
        let made = bench.run(&OpRequest::Feature(FeatureOp::NewDatum(Box::new(new))));
        bench.settle();
        let node = qymcad_doc::first_node(&made);
        let built = node.and_then(|node| bench.derived().node(node).cloned());
        let fine = built.as_ref().is_some_and(|b| {
            b.outcome == NodeOutcome::Built
                && !b.notes.iter().any(|n| matches!(n, qymcad_rebuild::NodeNote::FoundByPlace { .. }))
        });
        if !fine {
            let outcome = built.as_ref().map(|b| b.outcome.clone());
            let notes = built.map(|b| b.notes);
            faults.push(format!("{second:?}: the axis {outcome:?}, said {notes:?}"));
        }
    }
    assert!(faults.is_empty(), "{faults:#?}");
}

/// EVERY FACE OF A BODY TWO EXTRUSIONS MADE TOGETHER IS IN THE TABLE OF NAMES, BY THE NODE THAT MADE IT: the block
/// 40 x 30 x 10 and a 10 x 10 x 10 piece on its top added to the same body - a box, or a square extruded from a
/// sketch on the top - each face of the body the rebuild built is a face the derived table of names holds, and the
/// faces the piece made lead back to its node ([`qymcad_doc::nodes_of_name`]). Reported behaviour: the table held the
/// faces of the first body alone, so a door reading it was blind to the rest.
#[test]
fn every_face_of_a_body_two_extrusions_made_together_is_in_the_table_of_names() {
    let mut faults = Vec::new();
    for second in [Second::Box, Second::Extrusion] {
        let mut bench = Bench::new(&format!("names-of-a-joined-body-{second:?}"));
        let Joined { part, block, piece } = joined(&mut bench, second);
        let faces: Vec<NameId> = bench
            .part_body(part)
            .map(|body| body.built.faces().iter().map(|face| face.name).collect())
            .unwrap_or_default();
        let table = bench.derived().names();
        let held: Vec<NameId> = table.face_ids().collect();
        let missing = faces.iter().filter(|face| !held.contains(face)).count();
        let made_by =
            |node| faces.iter().filter(|face| qymcad_doc::nodes_of_name(table, **face).contains(&node)).count();
        let of_piece = made_by(piece);
        let of_block = made_by(block);
        if faces.len() <= 6 || missing > 0 || of_piece < 5 || of_block < 5 {
            faults.push(format!(
                "{second:?}: {} faces, {missing} not in the table; by the piece {of_piece}, by the block {of_block}",
                faces.len()
            ));
        }
    }
    assert!(faults.is_empty(), "{faults:#?}");
}

/// Where a bar across the top of the block stands: its middle along X.
#[derive(Clone, Copy, Debug)]
struct BarAt {
    x: f64,
}

/// EVERY FLAT FACE ON THE TOP OF A BLOCK SPLIT BY A BAR IS EXTRUDED: the block 40 x 30 x 10 about the origin and a bar
/// 10 x 30 x 10 across its whole depth added on its top - flush with its left end, in its middle, flush with its right
/// end - each face of the body looking up at the height of the block's top (one strip, or the two strips the bar
/// leaves) extruded 5 as a body of its own builds. Reported behaviour: a narrow strip of a face beside a wall was
/// refused "The outline of the face does not close into a region", though it is a closed rectangle.
#[test]
fn every_flat_face_on_the_top_of_a_block_split_by_a_bar_is_extruded() {
    let mut faults = Vec::new();
    for at in [BarAt { x: -15.0 }, BarAt { x: 0.0 }, BarAt { x: 15.0 }] {
        let mut bench = Bench::new(&format!("strips-beside-a-bar-{}", at.x));
        let _part = bench.part();
        let _block = bench.block(qymcad_math::Vec3 { x: 40.0, y: 30.0, z: 10.0 });
        let bar = bench.box_primitive(crate::bench::Block {
            size: qymcad_math::Vec3 { x: 10.0, y: 30.0, z: 10.0 },
            at: qymcad_math::Vec3 { x: at.x, y: 0.0, z: 10.0 },
            combine: Combine::Add(Target::PartBody),
        });
        bench.settle();
        let key = BodyKey::own(bar);
        let strips: Vec<NameId> = bench
            .body(bar)
            .built
            .faces()
            .iter()
            .filter(|face| {
                bench.derived().seen_place(key, face.name).is_some_and(|seen| {
                    (seen.at.z - 10.0).abs() < 1e-6 && seen.way.is_some_and(|way| way.get().z > 0.999)
                })
            })
            .map(|face| face.name)
            .collect();
        if strips.is_empty() {
            faults.push(format!("{at:?}: GUARD: no face looks up at the top of the block"));
        }
        for strip in strips {
            let face = bench.face_ref(bar, strip);
            let node = bench.feature(prism_of(Vec::new(), &face));
            bench.settle();
            let outcome = bench.derived().node(node).map(|built| built.outcome.clone());
            if outcome != Some(NodeOutcome::Built) {
                faults.push(format!("{at:?}: the strip {strip:?} extruded: {outcome:?}"));
            }
        }
    }
    assert!(faults.is_empty(), "{faults:#?}");
}
