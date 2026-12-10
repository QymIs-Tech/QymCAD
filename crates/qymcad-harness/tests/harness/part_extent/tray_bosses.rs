//! THE BOSSES OF A TRAY UP TO BOTH FACES OF ITS BOTTOM, from the click, on a private sample (`extrude to edge.qcad`,
//! private): the extrusion up to the gentle face of the V bottom holds eight rings; reopened by a double click on its
//! row, the four rings on the left - over the keel the gentle face meets the steep one - clicked, the steep face added
//! with Shift, Enter - the extrusion is built with all twelve, nothing refused, the part grown by the four bosses, each
//! a ring (a click inside a ring near its hole takes the ring, not the hole). Reported behaviour: the four rings over
//! the keel built nothing, and the whole extrusion said it built nothing.

use qymcad_doc::AnyId;
use qymcad_math::Point3;
use qymcad_phrase::Tone;
use qymcad_rebuild::NodeOutcome;
use qymcad_tool::Aim;

use super::solid_volume;
use crate::start;

/// The id of the extrusion of the rings in the sample.
const RINGS: u64 = 4046;

/// A point of each of the four rings on the left, inside the ring (outer radius 7.5, inner 1.5) on the sketch at
/// z = 0: centres (-25, 50), (-25, -50), (-30.5, -22), (-30.5, 22).
const LEFT_RINGS: [Point3; 4] = [
    Point3 { x: -21.0, y: 50.0, z: 0.0 },
    Point3 { x: -21.0, y: -50.0, z: 0.0 },
    Point3 { x: -26.5, y: -22.0, z: 0.0 },
    Point3 { x: -26.5, y: 22.0, z: 0.0 },
];

/// A point of the steep face of the bottom, left of the keel (x = -26.26): its plane 0.9091 x + 0.4167 z = -36.25.
const STEEP: Point3 = Point3 { x: -33.0, y: 0.0, z: -15.0 };

/// The least a boss adds, mm^3: a ring of radii 7.5 and 1.5 (169.6 mm^2) at least 15 deep under the sketch.
const LEAST_A_BOSS: f64 = 169.6 * 15.0;

#[test]
fn the_rings_over_the_keel_of_a_tray_reach_both_faces_of_its_bottom_from_the_click() {
    let Some(path) = crate::private_samples::sample("extrude to edge.qcad") else {
        eprintln!("PASSED OVER: extrude to edge.qcad is not among the private samples");
        return;
    };
    let mut driver = start("tray-bosses-to-both-faces");
    driver.open(&path).expect("the sample opens");
    driver.settle().expect("the program comes to rest");
    let node = driver
        .harness()
        .read(|read| read.doc().timeline().in_order().find(|node| node.id.raw() == RINGS).map(|node| node.id))
        .flatten()
        .expect("the extrusion of the rings");
    let before = solid_volume(&mut driver).unwrap_or(0.0);
    driver.open_row(AnyId::Node(node)).expect("the extrusion reopens");
    driver.settle().expect("settled");
    for ring in LEFT_RINGS {
        driver.click_aim(&Aim::Space(ring)).expect("a ring clicked");
        driver.settle().expect("settled");
    }
    let steep = driver.aim(&Aim::Face(STEEP)).expect("the steep face on screen");
    driver.click_holding(steep, egui::Modifiers::SHIFT).expect("the steep face added");
    driver.settle().expect("settled");
    let said_before = driver.harness().told().len();
    driver.enter().expect("Enter");
    driver.settle().expect("the program comes to rest");
    let refused: Vec<String> = driver
        .harness()
        .told()
        .iter()
        .skip(said_before)
        .filter(|told| told.tone == Tone::Refusal || told.tone == Tone::Error)
        .map(|told| told.words.clone())
        .collect();
    let state = driver.harness().read(|read| read.derived().node(node).map(|n| n.outcome.clone())).flatten();
    // how many rings the extrusion holds, and how many faces it goes up to
    let held = driver
        .harness()
        .read(|read| match read.doc().node(node).map(|n| &n.kind) {
            Some(qymcad_doc::FeatureKind::Prism(prism)) => {
                let faces = if let qymcad_doc::Extent::ToFace { face, .. } = &prism.extent {
                    format!("{face:?}").matches("name:").count()
                } else {
                    0
                };
                Some(format!("{} rings, {faces} faces", prism.profiles.len()))
            }
            Some(_) | None => None,
        })
        .flatten();
    let after = solid_volume(&mut driver).unwrap_or(0.0);
    driver.quit();
    assert!(
        refused.is_empty() && state == Some(NodeOutcome::Built) && after - before > 4.0 * LEAST_A_BOSS,
        "said {refused:?}, the extrusion {state:?} holding {held:?}, the part {before:.1} -> {after:.1} mm^3"
    );
}
