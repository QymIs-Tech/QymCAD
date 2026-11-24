//! The sets of a blend: edges given one number of their own are one set of the node, as a pro-CAD's blend keeps sets of
//! edges sharing one size; edges given numbers apart stay sets apart; reopened, each set's number stands at its
//! values, the field itself holding the first set's.

use qymcad_harness::Driver;
use qymcad_harness::Fixture;
use qymcad_math::Point3;
use qymcad_tool::{Aim, ChoiceKey, FieldKey, ItemField, Lit, ModeIs, ModeKey, SwitchIs, SwitchKey, code};

use crate::start;

/// The middle of the top front edge of the block 40 x 30 x 10.
const TOP_FRONT: Point3 = Point3 { x: 20.0, y: 0.0, z: 10.0 };
/// The middle of its top back edge.
const TOP_BACK: Point3 = Point3 { x: 20.0, y: 30.0, z: 10.0 };
/// The middle of its top face.
const TOP: Point3 = Point3 { x: 20.0, y: 15.0, z: 10.0 };

/// A set of a blend as recorded: how many edges it names one by one (none for the edges of a face) and its first
/// number.
#[derive(Debug, PartialEq)]
struct SetRead {
    picks: usize,
    number: Option<f64>,
}

/// The number a value holds, where it is no formula.
fn literal(value: &qymcad_doc::Value) -> Option<f64> {
    match value.input() {
        qymcad_doc::ValueInput::Literal(number) => Some(*number),
        qymcad_doc::ValueInput::Formula(_) => None,
    }
}

/// How many edges a set names one by one.
fn picks_of(edges: &qymcad_doc::TopoRef) -> usize {
    if edges.query.is_pick_list() { edges.query.picked().len() } else { 0 }
}

/// The sets of the last fillet or chamfer of the part, each with its first number.
fn sets_now(driver: &Driver, code: qymcad_doc::FeatureCode) -> Vec<SetRead> {
    let Ok(qymcad_doc::AnyId::Node(node)) = driver.last_node(Some(code)) else { return Vec::new() };
    driver
        .harness()
        .read(|read| match read.doc().node(node).map(|node| &node.kind) {
            Some(qymcad_doc::FeatureKind::Fillet(fillet)) => fillet
                .edge_radii
                .iter()
                .map(|set| SetRead { picks: picks_of(&set.edge), number: literal(&set.radius) })
                .collect(),
            Some(qymcad_doc::FeatureKind::Chamfer(chamfer)) => chamfer
                .edge_sizes
                .iter()
                .map(|set| {
                    let first = match &set.size {
                        qymcad_doc::ChamferSize::Symmetric { distance }
                        | qymcad_doc::ChamferSize::TwoDistances { first: distance, .. }
                        | qymcad_doc::ChamferSize::DistanceAngle { distance, .. } => distance,
                    };
                    SetRead { picks: picks_of(&set.edge), number: literal(first) }
                })
                .collect(),
            _ => Vec::new(),
        })
        .unwrap_or_default()
}

/// The number the per-item field `field` holds for the value `item` of the tool in hand.
fn item_number(driver: &Driver, field: &FieldKey, item: u32) -> Option<f64> {
    driver
        .harness()
        .held(|tool| tool.state.item_entry(field, item).map(|entry| entry.text.clone()))
        .flatten()
        .and_then(|text| text.parse::<f64>().ok())
}

/// The top front and top back edges of the block rounded, "Radius per edge" ticked, the front given 3 and the back
/// `back`; how many sets of edges the fillet records, and how many edges each names.
fn sets_of(back: &str) -> Vec<usize> {
    let mut driver = start(&format!("fillet-sets-{back}"));
    Fixture::Block.build(&mut driver).expect("the block");
    let fillet = driver.tool("part", code!("fillet")).expect("the fillet");
    driver.take(&fillet).expect("taken");
    for aim in [Aim::Edge(TOP_FRONT), Aim::Edge(TOP_BACK)] {
        driver.click_aim(&aim).expect("clicked");
        driver.settle().expect("settled");
    }
    driver
        .set_switch(&SwitchIs { key: SwitchKey::of(code!("radius-per-edge")), is: Lit::On })
        .expect("Radius per edge ticked");
    let own = FieldKey::of(code!("edge-radius"));
    driver.type_item(&ItemField { field: own.clone(), item: 0 }, "3").expect("the front's radius");
    driver.type_item(&ItemField { field: own, item: 1 }, back).expect("the back's radius");
    driver.enter().expect("Enter");
    driver.settle().expect("settled");
    let sets = sets_now(&driver, qymcad_doc::FeatureCode::Fillet).into_iter().map(|set| set.picks).collect();
    driver.quit();
    sets
}

/// EDGES GIVEN ONE RADIUS OF THEIR OWN ARE ONE SET OF THE FILLET: the top front and top back edges both given 3 are one
/// set of two edges; the back given 4 instead, two sets of one edge each.
#[test]
fn edges_given_one_radius_of_their_own_are_one_set_of_the_fillet() {
    assert_eq!(sets_of("3"), vec![2], "both edges at 3");
    assert_eq!(sets_of("4"), vec![1, 1], "the front at 3, the back at 4");
}

/// THE SETS OF A FILLET REOPENED STAND AT THEIR EDGES AND THE FIELD CHANGES THE FIRST SET: the top front edge at 3 and
/// the top back at `back`, reopened, each edge reads its set's radius; 5 typed at the field of the radius and Enter -
/// every edge of the first set takes 5, the back keeps its own where it was a set apart.
#[test]
fn the_sets_of_a_fillet_reopened_stand_at_their_edges_and_the_field_changes_the_first_set() {
    for back in ["3", "4"] {
        let mut driver = start(&format!("fillet-sets-reopened-{back}"));
        Fixture::Block.build(&mut driver).expect("the block");
        let fillet = driver.tool("part", code!("fillet")).expect("the fillet");
        driver.take(&fillet).expect("taken");
        for aim in [Aim::Edge(TOP_FRONT), Aim::Edge(TOP_BACK)] {
            driver.click_aim(&aim).expect("clicked");
            driver.settle().expect("settled");
        }
        driver
            .set_switch(&SwitchIs { key: SwitchKey::of(code!("radius-per-edge")), is: Lit::On })
            .expect("Radius per edge ticked");
        let own = FieldKey::of(code!("edge-radius"));
        driver.type_item(&ItemField { field: own.clone(), item: 0 }, "3").expect("the front's radius");
        driver.type_item(&ItemField { field: own.clone(), item: 1 }, back).expect("the back's radius");
        driver.enter().expect("Enter");
        driver.settle().expect("settled");
        let node = driver.last_node(Some(qymcad_doc::FeatureCode::Fillet)).expect("the fillet made");
        driver.open_row(node).expect("reopened");
        driver.settle().expect("settled");
        let front = item_number(&driver, &own, 0);
        let back_reopened = item_number(&driver, &own, 1);
        driver.type_field(&own, "5").expect("5 typed at the field");
        driver.enter().expect("Enter");
        driver.settle().expect("settled");
        let sets = sets_now(&driver, qymcad_doc::FeatureCode::Fillet);
        driver.quit();
        let back_number = back.parse::<f64>().ok();
        assert_eq!(front, Some(3.0), "the front reopened with the back at {back}");
        assert_eq!(back_reopened, back_number, "the back reopened at {back}");
        let want = if back == "3" {
            vec![SetRead { picks: 2, number: Some(5.0) }]
        } else {
            vec![SetRead { picks: 1, number: Some(5.0) }, SetRead { picks: 1, number: back_number }]
        };
        assert_eq!(sets, want, "5 typed at the field with the back at {back}");
    }
}

/// A FACE OF A CHAMFER OF TWO LEGS KEEPS ITS SIZE OVER A REOPEN: the top front edge at legs 1 and 1 and the top face at
/// 2 and 2, "Size per edge" ticked, two sets - the edge, and the three other edges of the face, laid as the edges of
/// the moment; reopened, each of those edges reads 2; Enter at once records the same two sets.
#[test]
fn a_face_of_a_chamfer_of_two_legs_keeps_its_size_over_a_reopen() {
    let mut driver = start("chamfer-face-reopened");
    Fixture::Block.build(&mut driver).expect("the block");
    let chamfer = driver.tool("part", code!("chamfer")).expect("the chamfer");
    driver.take(&chamfer).expect("taken");
    for aim in [Aim::Edge(TOP_FRONT), Aim::Face(TOP)] {
        driver.click_aim(&aim).expect("clicked");
        driver.settle().expect("settled");
    }
    driver
        .set_mode(&ModeIs { group: ModeKey::of(code!("size")), choice: ChoiceKey::of(code!("two-distances")) })
        .expect("two legs");
    driver
        .set_switch(&SwitchIs { key: SwitchKey::of(code!("size-per-edge")), is: Lit::On })
        .expect("Size per edge ticked");
    let leg = FieldKey::of(code!("edge-leg"));
    let leg2 = FieldKey::of(code!("edge-leg2"));
    for field in [&leg, &leg2] {
        driver.type_item(&ItemField { field: field.clone(), item: 0 }, "1").expect("the edge's legs");
        driver.type_item(&ItemField { field: field.clone(), item: 1 }, "2").expect("the face's legs");
    }
    driver.enter().expect("Enter");
    driver.settle().expect("settled");
    let made = sets_now(&driver, qymcad_doc::FeatureCode::Chamfer);
    let node = driver.last_node(Some(qymcad_doc::FeatureCode::Chamfer)).expect("the chamfer made");
    driver.open_row(node).expect("reopened");
    driver.settle().expect("settled");
    let face = item_number(&driver, &leg, 1);
    driver.enter().expect("Enter");
    driver.settle().expect("settled");
    let again = sets_now(&driver, qymcad_doc::FeatureCode::Chamfer);
    driver.quit();
    let want = vec![SetRead { picks: 1, number: Some(1.0) }, SetRead { picks: 3, number: Some(2.0) }];
    assert_eq!(made, want, "the sets made");
    assert_eq!(face, Some(2.0), "the leg of an edge of the face reopened");
    assert_eq!(again, want, "the sets after the reopen and Enter");
}
