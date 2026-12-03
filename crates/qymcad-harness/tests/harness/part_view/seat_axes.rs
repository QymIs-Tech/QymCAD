//! THE AXES OF A SKETCH LAID ON A FACE ARE THE FACE AS IT IS SEEN FROM OUTSIDE: the view turned to a face of the block
//! by the view cube, the face clicked with the sketch tool - the new sketch stands upright on it, X to the right as the
//! view sees it and Y up.
//!
//! Reported behaviour: a sketch on some faces lay turned by 90 deg one way or the other: on the back and the left of a
//! block X ran up the face, on the bottom X ran along world Y.

use qymcad_harness::{Driver, End, Fixture, ToolUse};
use qymcad_math::{Point3, Unit3};
use qymcad_tool::{Aim, code};
use qymcad_view::{CubeEdge, StandardView};

use super::start;

/// A face of the block 40 x 30 x 10 from the origin: the faces and edges of the view cube clicked in turn to look at
/// it (a face of the cube hidden from the opening view is reached over an edge seen from a face beside it), a point of
/// the face, and the axes a sketch on it must take.
#[derive(Clone, Copy, Debug)]
struct Face {
    from: &'static [StandardView],
    at: Point3,
    x: Unit3,
    y: Unit3,
}

/// The X and Y of the sketch the face's click laid, as the rebuild placed it.
fn axes_of_new_sketch(driver: &mut Driver, at: Point3) -> Option<[Unit3; 2]> {
    let tool = driver.tool("part", code!("sketch")).expect("the sketch tool");
    // a face clicked opens the sketch at once and puts the tool down: the frame is read below
    let _opened = driver.use_tool(&ToolUse { end: End::InHand, ..ToolUse::of(tool, vec![Aim::Face(at)], Vec::new()) });
    let _down = driver.put_down();
    driver.settle().expect("settled");
    driver
        .harness()
        .read(|read| {
            let sketch = read.doc().sketches().ids().last()?;
            read.derived().sketch(sketch).map(|derived| [derived.frame.x, derived.frame.y])
        })
        .flatten()
}

/// THE SKETCH ON EVERY SIDE OF THE BLOCK STANDS UPRIGHT, X TO THE RIGHT: the front - X along +X; the back - along -X;
/// the left - along -Y; the right - along +Y; Y along +Z on all four; the top - X along +X, Y along +Y; the bottom - X
/// along +X, Y along -Y.
#[test]
fn a_sketch_on_any_face_of_a_block_stands_upright_with_x_to_the_right_as_the_face_is_seen() {
    let minus = |u: Unit3| u.reversed();
    let faces = [
        Face { from: &[StandardView::Front], at: Point3 { x: 20.0, y: 0.0, z: 5.0 }, x: Unit3::X, y: Unit3::Z },
        Face {
            from: &[StandardView::Right, StandardView::Edge(CubeEdge::BackRight), StandardView::Back],
            at: Point3 { x: 20.0, y: 30.0, z: 5.0 },
            x: minus(Unit3::X),
            y: Unit3::Z,
        },
        Face {
            from: &[StandardView::Front, StandardView::Edge(CubeEdge::FrontLeft), StandardView::Left],
            at: Point3 { x: 0.0, y: 15.0, z: 5.0 },
            x: minus(Unit3::Y),
            y: Unit3::Z,
        },
        Face { from: &[StandardView::Right], at: Point3 { x: 40.0, y: 15.0, z: 5.0 }, x: Unit3::Y, y: Unit3::Z },
        Face { from: &[StandardView::Top], at: Point3 { x: 20.0, y: 15.0, z: 10.0 }, x: Unit3::X, y: Unit3::Y },
        Face {
            from: &[StandardView::Front, StandardView::Edge(CubeEdge::FrontBottom), StandardView::Bottom],
            at: Point3 { x: 20.0, y: 15.0, z: 0.0 },
            x: Unit3::X,
            y: minus(Unit3::Y),
        },
    ];
    let mut faults = Vec::new();
    for face in faces {
        let mut driver = start("seat-axes");
        Fixture::Block.build(&mut driver).expect("the block");
        driver.put_down().expect("nothing in hand");
        for view in face.from {
            driver.look_from(*view).expect("the face of the cube clicked");
        }
        let axes = axes_of_new_sketch(&mut driver, face.at);
        driver.quit();
        let near = |a: Unit3, b: Unit3| (a.get() - b.get()).length() < 1e-9;
        if !matches!(axes, Some([x, y]) if near(x, face.x) && near(y, face.y)) {
            faults
                .push(format!("{:?}: the sketch's X and Y {axes:?}, wanted {:?} and {:?}", face.from, face.x, face.y));
        }
    }
    assert!(faults.is_empty(), "{faults:#?}");
}
