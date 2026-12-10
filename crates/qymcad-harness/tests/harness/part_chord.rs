//! The fillet by a chord, through the window's frames: the chord typed and turned by a tilt typed lays its legs where
//! the tilt puts them.

use qymcad_doc::{AnyId, FeatureCode};
use qymcad_harness::{Driver, Fixture};
use qymcad_math::Point3;
use qymcad_tool::{Aim, ChoiceKey, FieldKey, ModeIs, ModeKey, code};

use crate::start;

/// The middle of the top front edge of the block 40 x 30 x 10.
const TOP_FRONT: Point3 = Point3 { x: 20.0, y: 0.0, z: 10.0 };
/// The chord typed, mm.
const CHORD: f64 = 3.0;

/// The area of the flat faces of the body of the last fillet looking up, mm^2.
fn top_of_the_fillet(driver: &mut Driver) -> Option<f64> {
    let AnyId::Node(node) = driver.last_node(Some(FeatureCode::Fillet)).ok()? else { return None };
    driver
        .harness()
        .read(|read| {
            read.derived().body(qymcad_rebuild::BodyKey::own(node)).map(|body| {
                // flat faces alone: the round face a chord lays about a circle looks up on the average of its normals
                body.built
                    .faces()
                    .iter()
                    .filter(|face| body.surfaces.get(&face.name) == Some(&qymcad_kernel_port::SurfaceKind::Plane))
                    .filter(|face| face.face.normal().is_some_and(|n| n.get().z > 1.0 - 1e-9))
                    .map(|face| face.face.area())
                    .sum::<f64>()
            })
        })
        .flatten()
}

/// An edge the chord rounds: the body it is on, a point of it, and the area the top keeps by the leg on the top.
struct Rounded {
    name: &'static str,
    fixture: Fixture,
    click: Aim,
    top: fn(f64) -> f64,
}

/// A CHORD TURNED BY A TILT TYPED LAYS ITS LEGS WHERE THE TILT PUTS THEM, on a straight edge and on a round one: the
/// fillet taken, the edge clicked - the top front edge of the block 40 x 30 x 10, the top rim of the cylinder R10 -
/// "By chord" chosen, the chord 3 typed, then a tilt of 0, 20 and -20 deg: each builds, and the top keeps what the leg
/// on it leaves, 3 sin(45 deg + tilt) wide - 40 x (30 - leg) on the block, pi (10 - leg)^2 on the cylinder. Reported
/// behaviour: the angle of the chord changed nothing, and the mode often refused.
#[test]
fn a_chord_turned_by_a_tilt_typed_lays_its_legs_where_the_tilt_puts_them() {
    let edges = [
        Rounded { name: "block", fixture: Fixture::Block, click: Aim::Edge(TOP_FRONT), top: |leg| 40.0 * (30.0 - leg) },
        // the four edges of the top, their corners met: the top keeps a rectangle 2 legs narrower each way, less the
        // corners the roundings take, which no tilt asked here leaves square; a quarter circle of the leg off each
        Rounded {
            name: "top face",
            fixture: Fixture::Block,
            click: Aim::Face(Point3 { x: 20.0, y: 15.0, z: 10.0 }),
            top: |leg| (40.0 - 2.0 * leg) * (30.0 - 2.0 * leg),
        },
        Rounded {
            name: "cylinder",
            fixture: Fixture::CylinderBody,
            click: Aim::Edge(Point3 { x: 30.0, y: 15.0, z: 10.0 }),
            top: |leg| std::f64::consts::PI * (10.0 - leg) * (10.0 - leg),
        },
    ];
    let mut faults = Vec::new();
    for edge in &edges {
        for tilt in [0.0_f64, 20.0, -20.0] {
            let mut driver = start(&format!("chord-tilt-{}-{tilt}", edge.name));
            edge.fixture.build(&mut driver).expect("the body");
            let fillet = driver.tool("part", code!("fillet")).expect("the fillet");
            driver.take(&fillet).expect("taken");
            driver.click_aim(&edge.click).expect("the edge");
            driver.settle().expect("settled");
            let by_chord = ModeIs { group: ModeKey::of(code!("by")), choice: ChoiceKey::of(code!("by-chord")) };
            let set = driver.set_mode(&by_chord);
            driver.settle().expect("settled");
            let typed = driver
                .type_field(&FieldKey::of(code!("chord")), &format!("{CHORD}"))
                .and_then(|()| driver.type_field(&FieldKey::of(code!("chord-tilt")), &format!("{tilt}")));
            driver.settle().expect("settled");
            driver.enter().expect("Enter");
            driver.settle().expect("settled");
            let built = crate::part_view::outcome_of(&mut driver, FeatureCode::Fillet);
            let top = top_of_the_fillet(&mut driver);
            driver.quit();
            let want = (edge.top)(CHORD * (45.0 + tilt).to_radians().sin());
            // the cylinder's top is a mesh of a circle: its area is within half a per cent of the circle's
            let near = |top: f64| (top - want).abs() < 0.05_f64.max(want * 5e-3);
            if set.is_err()
                || typed.is_err()
                || built != Some(qymcad_rebuild::NodeOutcome::Built)
                || !top.is_some_and(near)
            {
                faults.push(format!(
                    "{} tilt {tilt}: set {set:?}, typed {typed:?}, built {built:?}, top {top:?} not {want}",
                    edge.name
                ));
            }
        }
    }
    assert!(faults.is_empty(), "{faults:#?}");
}
