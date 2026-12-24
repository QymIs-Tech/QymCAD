//! WHAT THE PART'S TOOLS TAKE AND WHERE THEY LAY WHAT THEY MAKE, read against the released program: a primitive laid
//! on a face clicked, the edges a fillet and a chamfer are offered.

use qymcad_doc::TopoKind;
use qymcad_doc::{AnyId, FeatureCode, FeatureKind};
use qymcad_harness::{Driver, Fixture, ToolUse, Typed};
use qymcad_math::{Placement, Point3, Vec3};
use qymcad_tool::{Aim, SlotKey, SlotValue, code};

use crate::start;

/// A face of the block 40 x 30 x 10 from the origin clicked to lay a box on, and the frame the box stands in.
struct LaidOn {
    /// The face, where it is clicked.
    face: Point3,
    /// Where the box's X axis points.
    x: Vec3,
    /// Where the box's Z axis points: the face's outward normal.
    z: Vec3,
}

/// How far two unit vectors may stand apart and still be one.
const NEAR: f64 = 1e-6;
/// How far the point a click lands at may stand from the point aimed at: the ray of a pixel of the window meets the
/// face within 5e-6 mm of it (measured 2.6e-6 on the top of the block).
const LANDS: f64 = 1e-3;

/// The placement of the last primitive of the part.
fn placement(driver: &Driver) -> Option<Placement> {
    let node = driver.last_node(Some(FeatureCode::Primitive)).ok()?;
    let AnyId::Node(node) = node else { return None };
    driver
        .harness()
        .read(|read| match read.doc().node(node).map(|n| &n.kind) {
            Some(FeatureKind::Primitive(primitive)) => Some(primitive.placement),
            _ => None,
        })
        .flatten()
}

/// Whether the difference of two vectors is nothing within `near`.
fn nothing(difference: Vec3, near: f64) -> bool {
    difference.length() < near
}

/// The placement a primitive was laid with and the one it keeps after a reopen.
struct Kept {
    laid: Placement,
    reopened: Placement,
}

/// Whether a reopen kept the placement: its axes within [`NEAR`], its origin within [`LANDS`].
fn kept(both: &Kept) -> bool {
    let axes = [Vec3 { x: 1.0, y: 0.0, z: 0.0 }, Vec3 { x: 0.0, y: 1.0, z: 0.0 }, Vec3 { x: 0.0, y: 0.0, z: 1.0 }];
    let origin = |p: Placement| p.point(Point3::ORIGIN).to_vec();
    axes.into_iter().all(|axis| nothing(both.laid.direction(axis) - both.reopened.direction(axis), NEAR))
        && nothing(origin(both.laid) - origin(both.reopened), LANDS)
}

/// A PRIMITIVE PLACED ON A FACE STANDS ON IT, ITS Z AXIS ALONG THE NORMAL, as the released `pick_place_frame_at` laid
/// it: Z along the face's outward normal, X = a x Z with a the world X axis (the Y axis for a normal near X), the
/// origin at the point clicked; on the top of the block the box's X axis lies along world -Y, on the front along -Z.
/// The box reopened and applied again keeps the frame.
#[test]
fn a_primitive_placed_on_a_face_stands_on_it_along_its_normal() {
    let rows = [
        LaidOn {
            face: Point3 { x: 20.0, y: 15.0, z: 10.0 },
            x: Vec3 { x: 0.0, y: -1.0, z: 0.0 },
            z: Vec3 { x: 0.0, y: 0.0, z: 1.0 },
        },
        LaidOn {
            face: Point3 { x: 20.0, y: 0.0, z: 5.0 },
            x: Vec3 { x: 0.0, y: 0.0, z: -1.0 },
            z: Vec3 { x: 0.0, y: -1.0, z: 0.0 },
        },
    ];
    let mut faults = Vec::new();
    for row in rows {
        let mut driver = start("box-on-face");
        Fixture::Block.build(&mut driver).expect("the block");
        let cube = driver.tool("part", code!("box")).expect("the box");
        driver.take(&cube).expect("taken");
        driver.click_aim(&Aim::Face(row.face)).expect("the face");
        driver.settle().expect("settled");
        driver.enter().expect("Enter");
        driver.settle().expect("settled");
        let laid = placement(&driver);
        let node = driver.last_node(Some(FeatureCode::Primitive)).expect("the box");
        driver.open_row(node).expect("the box reopened");
        driver.enter().expect("Enter");
        driver.settle().expect("settled");
        let again = placement(&driver);
        driver.quit();
        let right = laid.is_some_and(|p| {
            nothing(p.direction(Vec3 { x: 1.0, y: 0.0, z: 0.0 }) - row.x, NEAR)
                && nothing(p.direction(Vec3 { x: 0.0, y: 0.0, z: 1.0 }) - row.z, NEAR)
                && nothing(p.point(Point3::ORIGIN).to_vec() - row.face.to_vec(), LANDS)
        });
        let held = match (laid, again) {
            (Some(laid), Some(reopened)) => kept(&Kept { laid, reopened }),
            _ => false,
        };
        if !right || !held {
            faults.push(format!("{:?}: laid {laid:?}, reopened {again:?}", row.face));
        }
    }
    assert!(faults.is_empty(), "{faults:#?}");
}

/// The edges of the slot "edges" of the tool in hand.
pub(crate) fn edges_held(driver: &Driver) -> usize {
    let key = SlotKey::new("edges").expect("a slot key");
    driver
        .harness()
        .held(|tool| {
            tool.state
                .values(&key)
                .iter()
                .filter(
                    |value| matches!(value, SlotValue::Item(p) if p.sub.is_some_and(|s| s.kind() == TopoKind::Edge)),
                )
                .count()
        })
        .unwrap_or(0)
}

/// THE FILLET AND THE CHAMFER ARE OFFERED ONLY SHARP EDGES, as the released `refresh_edges` offered them: the line a
/// blend meets the top along is a smooth edge, and a click on it with the fillet or the chamfer in hand takes no
/// edge (the face under it may be taken), where a sharp edge is taken. The top front edge of the block rounded 2,
/// the line the blend meets the top along runs at y = 2.
#[test]
fn the_fillet_and_the_chamfer_are_offered_only_sharp_edges() {
    let mut faults = Vec::new();
    for tool in [code!("fillet"), code!("chamfer")] {
        let mut driver = start("sharp-edges");
        Fixture::Block.build(&mut driver).expect("the block");
        let fillet = driver.tool("part", code!("fillet")).expect("the fillet");
        let rounded = ToolUse::of(
            fillet,
            vec![Aim::Edge(Point3 { x: 20.0, y: 0.0, z: 10.0 })],
            vec![Typed::number(code!("radius"), 2.0)],
        );
        driver.use_tool(&rounded).expect("the top front edge rounded");
        let taken = driver.tool("part", tool.clone()).expect("the tool");
        driver.take(&taken).expect("taken");
        driver.click_aim(&Aim::Edge(Point3 { x: 20.0, y: 2.0, z: 10.0 })).expect("the line of the blend");
        driver.settle().expect("settled");
        let smooth = edges_held(&driver);
        driver.click_aim(&Aim::Edge(Point3 { x: 20.0, y: 30.0, z: 10.0 })).expect("the top back edge");
        driver.settle().expect("settled");
        let sharp = edges_held(&driver);
        driver.quit();
        if smooth != 0 || sharp != 1 {
            faults.push(format!("{tool}: {smooth} edges after the smooth line, {sharp} after the sharp edge"));
        }
    }
    assert!(faults.is_empty(), "{faults:#?}");
}

/// A size of the chamfer and whether a face clicked is laid as the edges it has at that moment.
struct ChamferLaid {
    size: &'static str,
    as_edges: bool,
}

/// AN ASYMMETRIC CHAMFER ON A FACE IS LAID ON THE EDGES THE FACE HAS AT THAT MOMENT, as the released `apply_edge_cmd`
/// laid two distances and a distance with an angle on the list of edges a face click gave (`add_chamfer_ex`), while
/// the symmetric chamfer keeps the face, every edge of it as it changes (`add_chamfer_ref`): the top of the block
/// clicked, the node holds the four edges of the top by name, or the face.
#[test]
fn an_asymmetric_chamfer_on_a_face_is_laid_on_the_edges_of_that_moment() {
    let rows = [
        ChamferLaid { size: "symmetric", as_edges: false },
        ChamferLaid { size: "two-distances", as_edges: true },
        ChamferLaid { size: "distance-angle", as_edges: true },
    ];
    let mut faults = Vec::new();
    for row in rows {
        let mut driver = start("chamfer-face");
        Fixture::Block.build(&mut driver).expect("the block");
        let chamfer = driver.tool("part", code!("chamfer")).expect("the chamfer");
        driver.take(&chamfer).expect("taken");
        driver.click_aim(&Aim::Face(Point3 { x: 20.0, y: 15.0, z: 10.0 })).expect("the top");
        let size = qymcad_tool::ModeIs {
            group: qymcad_tool::ModeKey::of(code!("size")),
            choice: qymcad_tool::ChoiceKey::of(qymcad_tool::Code::new(row.size).expect("a code")),
        };
        driver.set_mode(&size).expect("the size chosen");
        driver.settle().expect("settled");
        driver.enter().expect("Enter");
        driver.settle().expect("settled");
        let node = driver.last_node(Some(FeatureCode::Chamfer)).ok();
        let query = node.and_then(|node| {
            let AnyId::Node(node) = node else { return None };
            driver
                .harness()
                .read(|read| match read.doc().node(node).map(|n| &n.kind) {
                    Some(FeatureKind::Chamfer(chamfer)) => Some(chamfer.edges.query.clone()),
                    _ => None,
                })
                .flatten()
        });
        driver.quit();
        let laid = match &query {
            Some(qymcad_doc::TopoQuery::Picks(picks)) => picks.len() == 4 && row.as_edges,
            Some(qymcad_doc::TopoQuery::Adjacent { .. }) => !row.as_edges,
            _ => false,
        };
        if !laid {
            faults.push(format!("{}: the node holds {query:?}", row.size));
        }
    }
    assert!(faults.is_empty(), "{faults:#?}");
}

/// A PRIMITIVE CLICKED ONTO A PART MOVED IN AN ASSEMBLY STANDS WHERE IT WAS CLICKED: of two blocks in an assembly, the
/// second moved 25 along X by its card and stepped into, the box clicked on the top of its block - the box is kept at
/// the point of the top in the frame of the part, (80, 15, 10), and reopened and applied again stays there. Reported
/// behaviour: in a part moved in its assembly, a primitive stood away from the place clicked.
#[test]
fn a_primitive_clicked_onto_a_part_moved_in_an_assembly_stands_where_it_was_clicked() {
    use crate::assembly::{SECOND_TOP, parts};
    let mut driver = start("box-on-a-moved-part");
    Fixture::TwoBlocksInAssembly.build(&mut driver).expect("two blocks in an assembly");
    let second = *parts(&driver).get(1).expect("the second block");
    driver.select_row(AnyId::Component(second)).expect("the second part's row");
    let x = driver.say(qymcad_doc::Axis3::X.word());
    driver.fill_field(&qymcad_harness::Entry { caption: &x, text: "25" }).expect("X of the part");
    driver.enter().expect("Enter");
    driver.settle().expect("moved");
    driver.open_row(AnyId::Component(second)).expect("the second part stepped into");
    driver.settle().expect("settled");
    let cube = driver.tool("part", code!("box")).expect("the box");
    driver.take(&cube).expect("taken");
    driver.click_aim(&Aim::Face(Point3 { x: SECOND_TOP.x + 25.0, ..SECOND_TOP })).expect("the top of the block");
    driver.settle().expect("settled");
    driver.enter().expect("Enter");
    driver.settle().expect("settled");
    let laid = placement(&driver);
    let node = driver.last_node(Some(FeatureCode::Primitive)).expect("the box");
    driver.open_row(node).expect("the box reopened");
    driver.enter().expect("Enter");
    driver.settle().expect("settled");
    let again = placement(&driver);
    driver.quit();
    let at = |p: Option<Placement>| p.map(|p| p.point(Point3::ORIGIN));
    let lands = |p: Option<Placement>| at(p).is_some_and(|o| nothing(o.to_vec() - SECOND_TOP.to_vec(), LANDS));
    assert!(
        lands(laid) && lands(again),
        "the box at {:?}, reopened at {:?}, not at {SECOND_TOP:?}",
        at(laid),
        at(again)
    );
}

/// A SKETCH LAID BY A CORNER OF A FACE OF A PART MOVED IN AN ASSEMBLY HAS ITS ORIGIN AT THAT CORNER OF THE PART: of two
/// blocks in an assembly, the second moved 25 along X by its card and stepped into, the sketch tool clicked by the
/// corner of its top seen at (125, 30, 10) - the corner (100, 30) of the top in the frame of the part, where the
/// sketch is seated. Reported behaviour: the origin was put at the corner in the numbers of the world, (125, 30), 25
/// off the corner clicked.
#[test]
fn a_sketch_laid_by_a_corner_of_a_moved_part_has_its_origin_at_that_corner() {
    use crate::assembly::parts;
    let mut driver = start("sketch-origin-moved-part");
    Fixture::TwoBlocksInAssembly.build(&mut driver).expect("two blocks in an assembly");
    let second = *parts(&driver).get(1).expect("the second block");
    driver.select_row(AnyId::Component(second)).expect("the second part's row");
    let x = driver.say(qymcad_doc::Axis3::X.word());
    driver.fill_field(&qymcad_harness::Entry { caption: &x, text: "25" }).expect("X of the part");
    driver.enter().expect("Enter");
    driver.settle().expect("moved");
    driver.open_row(AnyId::Component(second)).expect("the second part stepped into");
    driver.settle().expect("settled");
    let tool = driver.tool("part", code!("sketch")).expect("the sketch tool");
    driver.take(&tool).expect("the sketch taken");
    driver.click_aim(&Aim::Face(Point3 { x: 124.8, y: 29.85, z: 10.0 })).expect("the top by its corner");
    driver.settle().expect("settled");
    let shift = driver.harness().read(|read| read.doc().sketches().iter().last().map(|s| s.frame.shift)).flatten();
    driver.quit();
    let at = qymcad_math::Point2 { x: 100.0, y: 30.0 };
    assert!(
        matches!(shift, Some(qymcad_doc::FrameShift::Shifted(by)) if by.distance(at) < 1e-6),
        "the sketch shifted {shift:?}, not to the corner {at:?} of the part"
    );
}

/// Two blocks in an assembly, the second turned a quarter about Z by its card and stepped into: its top, 40 x 30 from
/// (100, 0) in the part, stands from (-30, 100) in the world.
pub(crate) fn in_a_turned_part(driver: &mut Driver) {
    Fixture::TwoBlocksInAssembly.build(driver).expect("two blocks in an assembly");
    let second = *crate::assembly::parts(driver).get(1).expect("the second block");
    driver.select_row(AnyId::Component(second)).expect("the second part's row");
    let turn = driver.say(qymcad_phrase::key!("comp-rotation"));
    let z = format!("{}{}", egui_phosphor::regular::ARROW_CLOCKWISE, driver.say(qymcad_doc::Axis3::Z.word()));
    driver.fill_field(&qymcad_harness::Entry { caption: &turn, text: "90" }).expect("the turn typed");
    driver.enter().expect("Enter");
    driver.press_words(&z).expect("turned about Z");
    driver.settle().expect("turned");
    driver.open_row(AnyId::Component(second)).expect("the second part stepped into");
    driver.settle().expect("settled");
}

/// A SKETCH LAID BY A CORNER OF A FACE OF A PART TURNED IN AN ASSEMBLY HAS ITS ORIGIN AT THAT CORNER OF THE PART: of
/// two blocks in an assembly, the second turned a quarter about Z by its card and stepped into, the sketch tool clicked
/// by the corner of its top seen at (-30, 100, 10) - the corner (100, 30) of the top in the frame of the part, where
/// the sketch is seated. Reported behaviour: the origin was put at the corner in the numbers of the world.
#[test]
fn a_sketch_laid_by_a_corner_of_a_turned_part_has_its_origin_at_that_corner() {
    let mut driver = start("sketch-origin-turned-part");
    in_a_turned_part(&mut driver);
    let tool = driver.tool("part", code!("sketch")).expect("the sketch tool");
    driver.take(&tool).expect("the sketch taken");
    driver.click_aim(&Aim::Face(Point3 { x: -29.85, y: 99.8, z: 10.0 })).expect("the top by its corner");
    driver.settle().expect("settled");
    let shift = driver.harness().read(|read| read.doc().sketches().iter().last().map(|s| s.frame.shift)).flatten();
    driver.quit();
    let at = qymcad_math::Point2 { x: 100.0, y: 30.0 };
    assert!(
        matches!(shift, Some(qymcad_doc::FrameShift::Shifted(by)) if by.distance(at) < 1e-6),
        "the sketch shifted {shift:?}, not to the corner {at:?} of the part"
    );
}

/// A SKETCH ON A BASE PLANE OF A PART OF AN ASSEMBLY OPENS FLAT, as a new sketch opens: of two blocks in an assembly,
/// the second stepped into, the sketch tool taken and a base plane clicked in the view beside the blocks - XY, XZ and
/// YZ in turn - the sketch opens and the view looks straight onto its plane.
///
/// Reported behaviour: a sketch laid on the base plane XY of a part stepped into opened, and the view stayed a view of
/// the space at an angle.
#[test]
fn a_sketch_on_a_base_plane_of_a_part_of_an_assembly_opens_flat() {
    use crate::assembly::parts;
    let mut faults = Vec::new();
    for base in [
        BaseClick { at: Point3 { x: 15.0, y: -15.0, z: 0.0 }, normal: qymcad_math::Unit3::Z, placed: Placed::AtZero },
        // the part moved 25 along X: its XY plane clicked where it stands, beside its block moved with it
        BaseClick { at: Point3 { x: 40.0, y: -15.0, z: 0.0 }, normal: qymcad_math::Unit3::Z, placed: Placed::Moved },
        BaseClick { at: Point3 { x: 30.0, y: 0.0, z: 20.0 }, normal: qymcad_math::Unit3::Y, placed: Placed::AtZero },
        BaseClick { at: Point3 { x: 0.0, y: -15.0, z: 15.0 }, normal: qymcad_math::Unit3::X, placed: Placed::AtZero },
    ] {
        let mut driver = start("sketch-base-plane-flat");
        Fixture::TwoBlocksInAssembly.build(&mut driver).expect("two blocks in an assembly");
        let second = *parts(&driver).get(1).expect("the second block");
        if base.placed == Placed::Moved {
            driver.select_row(AnyId::Component(second)).expect("the second part's row");
            let x = driver.say(qymcad_doc::Axis3::X.word());
            driver.fill_field(&qymcad_harness::Entry { caption: &x, text: "25" }).expect("X of the part");
            driver.enter().expect("Enter");
            driver.settle().expect("moved");
        }
        driver.open_row(AnyId::Component(second)).expect("the second part stepped into");
        driver.settle().expect("settled");
        let tool = driver.tool("part", code!("sketch")).expect("the sketch tool");
        driver.take(&tool).expect("the sketch taken");
        driver.click_aim(&Aim::Space(base.at)).expect("the base plane clicked");
        driver.settle().expect("settled");
        driver.calm_frames();
        let view = driver.view().expect("the view");
        driver.quit();
        let forward = view.camera.basis().forward;
        let square = forward.get().dot(base.normal.get()).abs();
        if view.sketch.is_none() || square < 1.0 - 1e-6 {
            faults.push(format!(
                "{:?}, the part {:?}: sketch open {}, looking along {forward:?}",
                base.normal,
                base.placed,
                view.sketch.is_some()
            ));
        }
    }
    assert!(faults.is_empty(), "{faults:#?}");
}

/// A base plane clicked in the view: where, the normal of the plane, and where the part stands.
struct BaseClick {
    at: Point3,
    normal: qymcad_math::Unit3,
    placed: Placed,
}

/// Where the part stepped into stands in the assembly.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Placed {
    /// At the assembly's origin.
    AtZero,
    /// Moved 25 along X by its card.
    Moved,
}

/// A SKETCH ON A BASE PLANE OF AN EMPTY PART OPENS FLAT: a part with nothing in it, the sketch tool taken and the base
/// plane XY picked - clicked in the view, or by its row under the Origin of the tree - the sketch opens and the view
/// looks straight down onto XY.
///
/// Reported behaviour: a sketch laid on the base plane XY of a part with no body opened, and the view stayed a view of
/// the space at an angle.
#[test]
fn a_sketch_on_a_base_plane_of_an_empty_part_opens_flat() {
    let mut faults = Vec::new();
    for by in [PickedBy::View, PickedBy::Tree] {
        let mut driver = start("sketch-empty-part-flat");
        Fixture::FirstPart.build(&mut driver).expect("a part");
        let tool = driver.tool("part", code!("sketch")).expect("the sketch tool");
        driver.take(&tool).expect("the sketch taken");
        match by {
            PickedBy::View => {
                driver.click_aim(&Aim::Space(Point3 { x: 15.0, y: -15.0, z: 0.0 })).expect("XY clicked in the view");
            }
            PickedBy::Tree => {
                driver
                    .click_aim(&Aim::Row(qymcad_phrase::MessageKey::Builtin(qymcad_phrase::key!("plane-xy"))))
                    .expect("XY clicked under the Origin");
            }
        }
        driver.settle().expect("settled");
        driver.calm_frames();
        let view = driver.view().expect("the view");
        driver.quit();
        let forward = view.camera.basis().forward;
        if view.sketch.is_none() || forward.get().dot(qymcad_math::Unit3::Z.get()).abs() < 1.0 - 1e-6 {
            faults.push(format!("{by:?}: sketch open {}, looking along {forward:?}", view.sketch.is_some()));
        }
    }
    assert!(faults.is_empty(), "{faults:#?}");
}

/// How a base plane is picked.
#[derive(Clone, Copy, Debug)]
enum PickedBy {
    /// Clicked in the view.
    View,
    /// Clicked by its row under the Origin.
    Tree,
}
