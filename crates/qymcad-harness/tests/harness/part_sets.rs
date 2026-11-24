//! The sets of a blend: edges given one number of their own are one set of the node, as a pro-CAD's blend keeps sets of
//! edges sharing one size; edges given numbers apart stay sets apart.

use qymcad_harness::Fixture;
use qymcad_math::Point3;
use qymcad_tool::{Aim, FieldKey, ItemField, Lit, SwitchIs, SwitchKey, code};

use crate::start;

/// The middle of the top front edge of the block 40 x 30 x 10.
const TOP_FRONT: Point3 = Point3 { x: 20.0, y: 0.0, z: 10.0 };
/// The middle of its top back edge.
const TOP_BACK: Point3 = Point3 { x: 20.0, y: 30.0, z: 10.0 };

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
    let sets = match driver.last_node(Some(qymcad_doc::FeatureCode::Fillet)) {
        Ok(qymcad_doc::AnyId::Node(node)) => driver
            .harness()
            .read(|read| match read.doc().node(node).map(|node| &node.kind) {
                Some(qymcad_doc::FeatureKind::Fillet(fillet)) => fillet
                    .edge_radii
                    .iter()
                    .map(|set| {
                        if let qymcad_doc::TopoQuery::Picks(picks) = &set.edge.query {
                            picks.len()
                        } else {
                            usize::from(matches!(set.edge.query, qymcad_doc::TopoQuery::Pick(_)))
                        }
                    })
                    .collect(),
                _ => Vec::new(),
            })
            .unwrap_or_default(),
        _ => Vec::new(),
    };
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
