//! THE OUTLINE OF A FACE OF A COPY IS READ OFF THE COPY THE VIEW SHOWS: the block drilled through brought into the
//! Machining, the facts a tool reads hand over the drawing of its copy - the one the view drew - and the outline of
//! every flat face of it, laid in its own plane, is its rectangle of the block's sizes, with the hole a circle 20
//! across on the top and the bottom, each curve tagged with an edge lying on the face.

use qymcad_curve2::Curve;
use qymcad_harness::Fixture;
use qymcad_math::{Angle, Frame3, Placement, Point3, tol};
use qymcad_ops::{DerivedFacts, FaceDrawn, FaceLaidOn, ShapeDrawn, edges_on, face_outline};
use qymcad_tool::Aim;

use crate::machining::cam_section;

/// What the outline of one flat face of the block drilled through encloses.
struct Wanted {
    /// The area inside its outer loop, mm^2.
    outer: f64,
    /// The length around its outer loop, mm.
    around: f64,
    /// The holes in it: the hole drilled through on the top and the bottom.
    holes: usize,
}

/// The outline a flat face of the block facing `normal` encloses: the top and the bottom 40 x 30 with the hole,
/// the sides 40 x 10 and 30 x 10.
fn wanted(normal: qymcad_math::Unit3) -> Wanted {
    let block = qymcad_tool::kit::BLOCK;
    let along = |axis: f64| axis.abs() >= 1.0 - tol::SAME_WAY;
    let rectangle =
        |width: f64, height: f64, holes: usize| Wanted { outer: width * height, around: 2.0 * (width + height), holes };
    if along(normal.get().z) {
        rectangle(block.width, block.depth, 1)
    } else if along(normal.get().x) {
        rectangle(block.depth, block.height, 0)
    } else {
        rectangle(block.width, block.height, 0)
    }
}

#[test]
fn every_flat_face_of_a_copy_is_laid_as_its_outline_read_off_the_copy_the_view_drew() {
    let mut driver = crate::start("machining-outline");
    Fixture::BlockWithHole.build(&mut driver).expect("the block drilled through");
    let block = qymcad_tool::kit::BLOCK;
    qymcad_harness::machining_on(&mut driver).expect("the Machining is ticked on");
    let top = Aim::Face(Point3 { x: 4.0, y: 4.0, z: block.height });
    qymcad_harness::bring_in_at(&mut driver, &top).expect("the block is brought in");
    driver.settle().expect("the program comes to rest");
    let section = cam_section(&driver);
    let entry = section.parts().next().expect("GUARD: the block came in");
    let name = qymcad_cam::copy_name(entry.id, entry.part.imports).expect("the name of the copy");
    let code = qymcad_value::Code::new("machining").expect("a code");
    let drawn = driver
        .harness()
        .read(|read| {
            let side = read.doc().section(&code)?.side(&name)?.clone();
            Some(read.facts().drawn_shape(&side, qymcad_kernel_port::Fineness::View))
        })
        .flatten()
        .expect("the copy is kept in a side file");
    let ShapeDrawn::Drawn(drawn) = drawn else { panic!("the copy the view shows is not drawn for a tool: {drawn:?}") };
    let mut flat = 0;
    for named in drawn.built.faces() {
        let Some(plane) = drawn.built.face_plane(&named.name) else { continue };
        // the wall of the hole is round: only the six flat faces of the block
        let corners: Vec<Point3> = drawn.built.face_corners(&named.name).collect();
        if corners.iter().any(|p| (*p - plane.origin).dot(plane.normal.get()).abs() > tol::HELD.mm) {
            continue;
        }
        flat += 1;
        let frame = Frame3::from_normal(plane, Angle::ZERO);
        let face = FaceDrawn { built: &drawn.built, lines: &drawn.lines, face: named.name };
        let region = face_outline(&face, FaceLaidOn { frame, carry: Placement::IDENTITY })
            .unwrap_or_else(|| panic!("a flat face of the copy gives no outline: {:?}", named.name));
        let want = wanted(plane.normal);
        let area = region.outer.signed_area().abs();
        assert!(
            (area - want.outer).abs() <= tol::SAG_MAX.mm * want.around,
            "the outer loop of a face encloses {area} mm^2, not {} mm^2",
            want.outer
        );
        assert_eq!(region.outer.edges().len(), 4, "the outer loop of a face of the block is four lines");
        assert!(region.outer.edges().iter().all(|edge| matches!(edge.curve, Curve::Line(_))), "a side is no line");
        assert_eq!(region.holes.len(), want.holes, "the holes of a face: {region:?}");
        if let [hole] = region.holes.as_slice() {
            let circle = hole.as_circle().expect("the hole is laid as a circle");
            assert!((circle.radius - 10.0).abs() <= tol::WELD.mm, "the hole is {} across", circle.radius * 2.0);
            let centre = frame.project(Point3 { x: 20.0, y: 15.0, z: plane.origin.z });
            assert!(circle.centre.distance(centre) <= tol::WELD.mm, "the hole stands at {:?}", circle.centre);
        }
        let on: Vec<_> = edges_on(&drawn.lines, named.name).collect();
        let tags = region.outer.edges().iter().chain(region.holes.iter().flat_map(|h| h.edges().iter()));
        for edge in tags {
            assert!(on.contains(&edge.tag), "a curve of the outline is tagged with an edge not on the face");
        }
    }
    assert_eq!(flat, 6, "the six flat faces of the block are laid");
    driver.quit();
}
