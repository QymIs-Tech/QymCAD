//! The surface tools read their source and leave it whole: the top of a cube copied out is a sheet of its area where
//! the face stands, the source still the cube; the same face offset 5 is that sheet 5 above, offset 0 the copy in
//! place. A replace of a face the body does not hold by the copy is refused or goes red, with its reason.

use qymcad_doc::{
    FaceCopyFeature, FeatureKind, Id, NameId, Node, OffsetSurfaceFeature, Picked, SurfaceReplaceFeature, TopoRef, Value,
};
use qymcad_rebuild::{BodyDerived, Sheetness};

use crate::bench::{Bench, UP};
use crate::kit::{Came, cube, face_facing, made_node, make};

/// A sheet a surface tool made: its area and the height of its middle.
#[derive(Debug)]
struct Sheet {
    area: f64,
    middle: Option<f64>,
}

/// The sheet `body` is, or none when it is not a sheet.
fn sheet_of(body: &BodyDerived) -> Option<Sheet> {
    (body.sheet == Sheetness::Sheet).then(|| {
        let mesh = body.built.mesh();
        Sheet {
            area: mesh.placed_triangles().map(qymcad_mesh::Triangle3::area).sum(),
            middle: mesh.bounds().centre().map(|c| c.z),
        }
    })
}

/// Whether `sheet` is the top of the cube, 400 mm^2, standing at `height`.
fn is_top_at(sheet: Option<&Sheet>, height: f64) -> bool {
    sheet.is_some_and(|s| (s.area - 400.0).abs() < 1e-6 && s.middle.is_some_and(|z| (z - height).abs() < 1e-6))
}

/// The cube is still whole and unconsumed after a tool that read it.
fn cube_whole(bench: &Bench, cube: Id<Node>) -> bool {
    let body = bench.body(cube);
    body.consumed_by.is_none() && (body.built.mesh().volume() - 8000.0).abs() < 1e-6
}

#[test]
fn the_top_of_a_cube_copied_out_is_a_sheet_of_its_area_and_the_cube_stays() {
    let mut bench = Bench::new("ported-face-copy");
    let block = cube(&mut bench);
    let spec =
        FeatureKind::FaceCopy(FaceCopyFeature { source: Bench::body_ref(block), faces: face_facing(&bench, UP) });
    let copy = made_node(&mut bench, spec);
    bench.settle();
    let sheet = sheet_of(bench.body(copy));
    assert!(is_top_at(sheet.as_ref(), 20.0), "the copy of the top: {sheet:?}, not 400 at 20");
    assert!(cube_whole(&bench, block), "the cube was taken by the copy of its top");
}

/// An offset of the table and the height its sheet stands at.
struct Offset {
    by: f64,
    at: f64,
}

#[test]
fn the_top_of_a_cube_offset_stands_its_distance_above_and_zero_is_the_copy_in_place() {
    let mut faults = Vec::new();
    for Offset { by, at } in [Offset { by: 5.0, at: 25.0 }, Offset { by: 0.0, at: 20.0 }] {
        let mut bench = Bench::new(&format!("ported-offset-surface-{by}"));
        let block = cube(&mut bench);
        let spec = FeatureKind::OffsetSurface(OffsetSurfaceFeature {
            source: Bench::body_ref(block),
            faces: face_facing(&bench, UP),
            offset: Value::literal(by),
        });
        let node = made_node(&mut bench, spec);
        bench.settle();
        let sheet = bench.derived().body(qymcad_rebuild::BodyKey::own(node)).and_then(sheet_of);
        if !is_top_at(sheet.as_ref(), at) {
            faults.push(format!("offset {by}: {sheet:?}, not 400 at {at}"));
        }
        if !cube_whole(&bench, block) {
            faults.push(format!("offset {by}: the cube was taken"));
        }
    }
    assert!(faults.is_empty(), "{faults:#?}");
}

#[test]
fn a_replace_of_a_face_the_body_does_not_hold_goes_red_with_its_reason() {
    let mut bench = Bench::new("ported-surface-lost-target");
    let block = cube(&mut bench);
    let top = FeatureKind::FaceCopy(FaceCopyFeature { source: Bench::body_ref(block), faces: face_facing(&bench, UP) });
    let copy = made_node(&mut bench, top);
    let lost = TopoRef::picks(vec![Picked { name: NameId::from_bits(0xdead_beef), seen: None }]);
    let replace = SurfaceReplaceFeature { source: Bench::body_ref(block), faces: lost, surface: Bench::body_ref(copy) };
    // refused at the door or red after the rebuild, it says why
    match make(&mut bench, FeatureKind::SurfaceReplace(replace)) {
        Came::Refused(why) => assert!(!why.is_empty(), "the replace was refused with no reason said"),
        Came::Built(held) => panic!("a replace of a face the body does not hold was built: {held:?}"),
    }
}
