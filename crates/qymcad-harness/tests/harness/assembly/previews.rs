//! The previews and views of a part moved or turned in an assembly: the preview of a feature and of a datum plane
//! standing on the part, the floor of a part stepped into, and the view following the level an undo leaves.

use super::*;

/// THE PREVIEW OF A FEATURE IN A PART MOVED IN AN ASSEMBLY STANDS ON THE PART: of two blocks in an assembly, the second
/// moved 25 along X by its card and stepped into, its top pushed 5 up - every line of the preview, placed in the world
/// as the view lays it, stands over the second block, x from 85 to 125. Reported behaviour: with the part moved in its
/// assembly, the constructions and the features were drawn elsewhere.
#[test]
fn the_preview_of_a_feature_in_a_part_moved_in_an_assembly_stands_on_the_part() {
    use qymcad_raster::{Overlay, OverlayRole, Space};
    let mut driver = start("preview-in-a-moved-part");
    Fixture::TwoBlocksInAssembly.build(&mut driver).expect("two blocks in an assembly");
    let second = *parts(&driver).get(1).expect("the second block");
    driver.select_row(AnyId::Component(second)).expect("the second part's row");
    let x = driver.say(qymcad_doc::Axis3::X.word());
    driver.fill_field(&qymcad_harness::Entry { caption: &x, text: "25" }).expect("X of the part");
    driver.enter().expect("Enter");
    driver.settle().expect("moved");
    driver.open_row(AnyId::Component(second)).expect("the second part stepped into");
    driver.settle().expect("settled");
    let tool = driver.tool("part", code!("push-face")).expect("the push of a face");
    driver.take(&tool).expect("taken");
    driver.click_aim(&Aim::Face(Point3 { x: SECOND_TOP.x + 25.0, ..SECOND_TOP })).expect("the top of the second block");
    driver.type_field(&qymcad_tool::FieldKey::of(code!("value")), "5").expect("5 typed");
    driver.settle().expect("the preview tried");
    let xs: Vec<f64> = crate::held_overlays(&mut driver)
        .iter()
        .flat_map(|item| {
            let Overlay::Lines { space, points, role: OverlayRole::Preview, .. } = item else {
                return Vec::new();
            };
            points
                .iter()
                .map(|p| match space {
                    Space::Sheet(frame) => frame.placement().point(*p).x,
                    Space::World | Space::Item(_) | Space::Sketch(_) => p.x,
                })
                .collect::<Vec<f64>>()
        })
        .collect();
    driver.quit();
    let low = xs.iter().copied().fold(f64::INFINITY, f64::min);
    let high = xs.iter().copied().fold(f64::NEG_INFINITY, f64::max);
    assert!(!xs.is_empty(), "GUARD: the push is previewed");
    assert!(low > 84.0 && high < 126.0, "the preview stands at x from {low} to {high}");
}

/// A PART DRAGGED AND TURNED BY ITS GIZMO AND STEPPED INTO AGAIN STANDS ON ITS OWN FLOOR, as the released view drew a
/// part stepped into in the frame it was built in (`relative_transform`): of two blocks in an assembly, the second
/// dragged along X and turned about Z by its gizmo and Enter pressed, then stepped into - the X axis of the floor runs
/// along the part's own X and the Y axis along its own Y, 40 and 80 mm out from its zero. Reported behaviour: a part
/// made at zero, dragged and turned by its gizmo and stepped into again, had everything inside it turned over and
/// carried away.
#[test]
fn a_part_dragged_and_turned_by_its_gizmo_stands_on_its_own_floor_when_stepped_into() {
    let mut driver = start("own-floor-of-a-turned-part");
    Fixture::TwoBlocksInAssembly.build(&mut driver).expect("two blocks in an assembly");
    let second = *parts(&driver).get(1).expect("the second block");
    driver.click_aim(&Aim::Face(SECOND_TOP)).expect("the second block clicked");
    driver.settle().expect("settled");
    let handles = crate::laid_handles(&mut driver).expect("GUARD: the gizmo is in hand");
    let x = crate::arrow_on_screen(&handles, "move-x-handle").expect("GUARD: the arrow along X is laid");
    driver.drag(&crate::along_arrow(x, 40.0)).expect("the arrow along X dragged");
    driver.settle().expect("dragged");
    let ring = crate::round_drag(&mut driver, "turn-z-handle").expect("GUARD: the ring about Z is laid");
    driver.drag(&ring).expect("the ring about Z dragged");
    driver.settle().expect("turned");
    driver.enter().expect("Enter moves the part");
    driver.settle().expect("moved");
    let _esc = driver.escape();
    driver.open_row(AnyId::Component(second)).expect("the second part stepped into");
    driver.settle().expect("settled");
    let frame = driver.view().expect("the view").camera.frame;
    let turned = frame.rotation.apply_unit(qymcad_math::Unit3::X).get().y.abs() > 0.1;
    let picture = driver.harness().window_picture().expect("a picture of the window").picture;
    let mut faults = Vec::new();
    let axes = [
        FloorAxis { name: "X", way: Point3 { x: -1.0, y: 0.0, z: 0.0 }, colour: Colour::Red },
        FloorAxis { name: "Y", way: Point3 { x: 0.0, y: -1.0, z: 0.0 }, colour: Colour::Green },
    ];
    for axis in axes {
        for far in [40.0, 80.0] {
            let local = Point3 { x: axis.way.x * far, y: axis.way.y * far, z: 0.0 };
            let Some(at) = driver.on_screen(frame.point(local)) else {
                faults.push(format!("{} {far}: off the view", axis.name));
                continue;
            };
            let cell = |v: f32| {
                qymcad_value::grid_cell(f64::from(v), qymcad_value::CellSide::UNIT).and_then(|n| u32::try_from(n).ok())
            };
            let (Some(column), Some(row)) = (cell(at.x), cell(at.y)) else { continue };
            let Some(seen) = picture.at(qymcad_raster::PixelAt { column, row }) else { continue };
            let [r, g, b] = [seen.r, seen.g, seen.b].map(i32::from);
            let lit = match axis.colour {
                Colour::Red => r > g + 40 && r > b + 40,
                Colour::Green => g > r + 40 && g > b + 40,
            };
            if !lit {
                faults
                    .push(format!("{} {far} out from the part's zero: the pixel is {seen:?}, not the axis", axis.name));
            }
        }
    }
    driver.quit();
    assert!(turned, "GUARD: the gizmo turned the part, its frame is {frame:?}");
    assert!(faults.is_empty(), "{faults:#?}");
}

/// An axis of the floor looked for: its name, the way it runs from the zero, the colour it is drawn in.
struct FloorAxis {
    name: &'static str,
    way: Point3,
    colour: Colour,
}

/// The colour an axis of the floor is drawn in.
#[derive(Clone, Copy)]
enum Colour {
    Red,
    Green,
}

/// THE PREVIEW OF A DATUM PLANE IN A PART MOVED IN AN ASSEMBLY STANDS ON THE PART: of two blocks in an assembly, the
/// second moved 25 along X by its card and stepped into, the datum plane tool on its base plane XY with an offset of
/// 10 - the square of the preview stands about the part's own zero, (25, 0) and 10 up. Reported behaviour: in a part of
/// a sub-assembly, the plane a datum tool would make was drawn below and beside the part, about the world's zero.
#[test]
fn the_preview_of_a_datum_plane_in_a_part_moved_in_an_assembly_stands_on_the_part() {
    use qymcad_raster::{Overlay, OverlayRole, Space};
    let mut driver = start("datum-preview-in-a-moved-part");
    Fixture::TwoBlocksInAssembly.build(&mut driver).expect("two blocks in an assembly");
    let second = *parts(&driver).get(1).expect("the second block");
    driver.select_row(AnyId::Component(second)).expect("the second part's row");
    let x = driver.say(qymcad_doc::Axis3::X.word());
    driver.fill_field(&qymcad_harness::Entry { caption: &x, text: "25" }).expect("X of the part");
    driver.enter().expect("Enter");
    driver.settle().expect("moved");
    driver.open_row(AnyId::Component(second)).expect("the second part stepped into");
    driver.settle().expect("settled");
    let tool = driver.tool("part", code!("datum-plane")).expect("the datum plane");
    driver.take(&tool).expect("taken");
    driver.click_aim(&Aim::Space(Point3 { x: 40.0, y: -15.0, z: 0.0 })).expect("the base plane XY of the part");
    driver.type_field(&qymcad_tool::FieldKey::of(code!("offset")), "10").expect("10 typed");
    driver.settle().expect("the preview laid");
    let corners: Vec<Point3> = crate::held_overlays(&mut driver)
        .iter()
        .flat_map(|item| match item {
            Overlay::Lines { space: Space::World, points, role: OverlayRole::PreviewHelper, .. } => points.to_vec(),
            Overlay::Lines { .. }
            | Overlay::Curves { .. }
            | Overlay::ScreenLines { .. }
            | Overlay::Faces { .. }
            | Overlay::Triangles { .. }
            | Overlay::Region { .. }
            | Overlay::Glyph { .. }
            | Overlay::Text { .. }
            | Overlay::Layout { .. }
            | Overlay::Kept(_) => Vec::new(),
        })
        .collect();
    driver.quit();
    assert!(!corners.is_empty(), "GUARD: the plane is previewed");
    let count = qymcad_value::real(corners.len());
    let middle_x = corners.iter().map(|p| p.x).sum::<f64>() / count;
    let middle_y = corners.iter().map(|p| p.y).sum::<f64>() / count;
    let high = corners.iter().map(|p| p.z).fold(f64::NEG_INFINITY, f64::max);
    assert!(
        (middle_x - 25.0).abs() < 8.0 && middle_y.abs() < 8.0 && (high - 10.0).abs() < 1e-6,
        "the square stands about ({middle_x}, {middle_y}) at z {high}, not about (25, 0) at 10"
    );
}

/// THE PREVIEW OF A FEATURE IN A PART TURNED IN AN ASSEMBLY STANDS ON THE PART: of two blocks in an assembly, the
/// second turned a quarter about Z by its card and stepped into, its top pushed 5 up - every point of the preview,
/// placed in the world as the view lays it, stands over the second block turned, x from -30 to 0 and y from 60 to 100.
/// Reported behaviour: with the part placed in its assembly, the constructions and the features were drawn elsewhere.
#[test]
fn the_preview_of_a_feature_in_a_part_turned_in_an_assembly_stands_on_the_part() {
    use qymcad_raster::{Overlay, OverlayRole, Space};
    let mut driver = start("preview-in-a-turned-part");
    Fixture::TwoBlocksInAssembly.build(&mut driver).expect("two blocks in an assembly");
    let second = *parts(&driver).get(1).expect("the second block");
    driver.select_row(AnyId::Component(second)).expect("the second part's row");
    let turn = driver.say(qymcad_phrase::key!("comp-rotation"));
    let z = format!("{}{}", egui_phosphor::regular::ARROW_CLOCKWISE, driver.say(qymcad_doc::Axis3::Z.word()));
    driver.fill_field(&qymcad_harness::Entry { caption: &turn, text: "90" }).expect("the turn typed");
    driver.enter().expect("Enter");
    driver.press_words(&z).expect("turned about Z");
    driver.settle().expect("turned");
    driver.open_row(AnyId::Component(second)).expect("the second part stepped into");
    driver.settle().expect("settled");
    let tool = driver.tool("part", code!("push-face")).expect("the push of a face");
    driver.take(&tool).expect("taken");
    driver.click_aim(&Aim::Face(Point3 { x: -15.0, y: 80.0, z: SECOND_TOP.z })).expect("the top of the second block");
    driver.type_field(&qymcad_tool::FieldKey::of(code!("value")), "5").expect("5 typed");
    driver.settle().expect("the preview tried");
    let points: Vec<Point3> = crate::held_overlays(&mut driver)
        .iter()
        .flat_map(|item| {
            let Overlay::Lines { space, points, role: OverlayRole::Preview, .. } = item else {
                return Vec::new();
            };
            points
                .iter()
                .map(|p| match space {
                    Space::Sheet(frame) => frame.placement().point(*p),
                    Space::World | Space::Item(_) | Space::Sketch(_) => *p,
                })
                .collect::<Vec<Point3>>()
        })
        .collect();
    driver.quit();
    assert!(!points.is_empty(), "GUARD: the push is previewed");
    let off: Vec<&Point3> = points.iter().filter(|p| p.x < -31.0 || p.x > 1.0 || p.y < 59.0 || p.y > 101.0).collect();
    assert!(off.is_empty(), "points of the preview off the turned block: {:?}", off.iter().take(4).collect::<Vec<_>>());
}

/// THE VIEW FOLLOWS THE FRAME OF THE LEVEL WORKED IN WHEN AN UNDO TAKES THE PERSON OUT: of two blocks in an assembly,
/// the second moved 25 along X by its card and stepped into - the view stands in the frame of the part, its origin 25
/// along X; Ctrl+Z takes back the move and the level with it - the view stands in the frame of the assembly again, its
/// origin at the world's. Reported behaviour: the view kept the frame of the part after the undo, the whole assembly
/// drawn 25 aside and its floor off.
#[test]
fn the_view_follows_the_frame_of_the_level_when_an_undo_takes_the_person_out() {
    let mut driver = start("view-after-undo-of-a-move");
    Fixture::TwoBlocksInAssembly.build(&mut driver).expect("two blocks in an assembly");
    let second = *parts(&driver).get(1).expect("the second block");
    driver.select_row(AnyId::Component(second)).expect("the second part's row");
    let x = driver.say(qymcad_doc::Axis3::X.word());
    driver.fill_field(&qymcad_harness::Entry { caption: &x, text: "25" }).expect("X of the part");
    driver.enter().expect("Enter");
    driver.settle().expect("moved");
    driver.open_row(AnyId::Component(second)).expect("the second part stepped into");
    driver.settle().expect("settled");
    let inside = driver.view().expect("the view").camera.frame.point(Point3::ORIGIN);
    driver.undo().expect("Ctrl+Z");
    driver.settle().expect("settled");
    let after = driver.view().expect("the view").camera.frame.point(Point3::ORIGIN);
    driver.quit();
    assert!((inside.x - 25.0).abs() < 1e-6, "GUARD: the view in the part stands at {inside:?}");
    assert!(after.to_vec().length() < 1e-6, "the view after the undo stands at {after:?}, not in the assembly's frame");
}

/// THE SECTION BY A BASE PLANE OF A PART MOVED IN AN ASSEMBLY STANDS ON THE PART: of two blocks in an assembly, the
/// second moved 25 along Y by its card and stepped into, the view section taken and the part's XZ plane clicked - the
/// section stands at y = 25, where the part's XZ plane is, its normal across Y; not at y = 0, where the plane of the
/// assembly is. Reported behaviour: the section and the mirror of an assembly read a base plane at the zero of the
/// world.
#[test]
fn the_section_by_a_base_plane_of_a_part_moved_in_an_assembly_stands_on_the_part() {
    let mut driver = start("section-in-a-moved-part");
    Fixture::TwoBlocksInAssembly.build(&mut driver).expect("two blocks in an assembly");
    let second = *parts(&driver).get(1).expect("the second block");
    driver.select_row(AnyId::Component(second)).expect("the second part's row");
    let y = driver.say(qymcad_doc::Axis3::Y.word());
    driver.fill_field(&qymcad_harness::Entry { caption: &y, text: "25" }).expect("Y of the part");
    driver.enter().expect("Enter");
    driver.settle().expect("moved");
    driver.open_row(AnyId::Component(second)).expect("the second part stepped into");
    driver.settle().expect("settled");
    let tool = driver.tool("part", code!("section")).expect("the view section");
    driver.take(&tool).expect("taken");
    driver.click_aim(&Aim::Space(Point3 { x: 15.0, y: 25.0, z: 15.0 })).expect("the part's XZ plane");
    driver.settle().expect("settled");
    let plane = crate::part_dress::section_shown(&mut driver);
    driver.quit();
    let stands = plane.is_some_and(|p| (p.origin.y - 25.0).abs() < 1e-6 && p.normal.get().y.abs() > 1.0 - 1e-9);
    assert!(stands, "the section stands at {plane:?}");
}
