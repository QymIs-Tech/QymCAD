//! The documents of roundings the kernel refused, opened as saved: every operation of each built, and the last
//! rounding of the pocket given the arc between the two edges it rounds. Reported behaviour: a rounding of a long and a
//! short bottom edge of a pocket built, and with the arc between them added it was refused as ending at a smooth
//! junction.

use qymcad_doc::{EdgeReach, FeatureKind, FilletFeature, Id, Node, Picked, TopoQuery, TopoRef};
use qymcad_math::Point3;
use qymcad_ops::{ChangeFeature, FeatureOp, OpRequest};
use qymcad_rebuild::{BodyKey, NodeOutcome};

use crate::bench::Bench;

/// The reported documents of roundings this probe opens.
const SAMPLES: [&str; 3] = ["test_ff_on_edge.qcad", "test_ff_on_edge_2.qcad", "test_ff_on_edge_3.qcad"];

/// The reported pocket, its last rounding taking a long and a short bottom edge.
const POCKET: &str = "test_ff_on_edge_3.qcad";

/// Near the middle of the arc between the two bottom edges the last rounding of the pocket takes.
const ARC_BETWEEN: Point3 = Point3 { x: 55.121_3, y: -26.121_3, z: 0.0 };

/// The bench of the private sample `name`, opened as saved; none where the sample is not here.
fn opened(name: &str) -> Option<Bench> {
    let mut bench = Bench::new(&format!("reported-roundings-{name}"));
    bench.sample_opened(name).then_some(bench)
}

/// A rounding of a document: its node and its record.
struct Rounding {
    node: Id<Node>,
    fillet: FilletFeature,
}

/// The last rounding of the timeline of `bench`.
fn last_rounding(bench: &Bench) -> Option<Rounding> {
    bench.doc(|doc| {
        doc.timeline()
            .in_order()
            .filter_map(|n| {
                if let FeatureKind::Fillet(fillet) = &n.kind {
                    Some(Rounding { node: n.id, fillet: fillet.clone() })
                } else {
                    None
                }
            })
            .last()
    })
}

/// EVERY OPERATION OF THE REPORTED DOCUMENTS OF ROUNDINGS IS BUILT, opened as they were saved.
#[test]
fn every_operation_of_the_reported_documents_of_roundings_is_built() {
    let faults: Vec<String> = SAMPLES
        .iter()
        .filter_map(|name| {
            opened(name).map(|bench| bench.newly_failed(&[]).into_iter().map(move |f| format!("{name}: {f}")))
        })
        .flatten()
        .collect();
    assert!(faults.is_empty(), "{faults:#?}");
}

/// THE LAST ROUNDING OF THE REPORTED POCKET TAKES THE ARC BETWEEN ITS TWO EDGES: the edge of its body nearest the arc
/// between the long and the short bottom edge it rounds added to it, reaching the edges picked only and along their
/// tangent chain - each change makes a step and the rounding is built either way.
#[test]
fn the_last_rounding_of_the_reported_pocket_takes_the_arc_between_its_two_edges() {
    let Some(mut bench) = opened(POCKET) else { return };
    let Some(Rounding { node, fillet }) = last_rounding(&bench) else { panic!("the pocket ends in a rounding") };
    let TopoQuery::Picks(picks) = &fillet.edges.query else { panic!("the rounding picks its edges") };
    let key = BodyKey::from(fillet.source);
    let arc = bench.derived().body(key).and_then(|body| {
        body.built
            .edges()
            .iter()
            .min_by(|a, b| a.middle.distance(ARC_BETWEEN).total_cmp(&b.middle.distance(ARC_BETWEEN)))
            .map(|e| e.name)
    });
    let Some(arc) = arc else { panic!("the body of the rounding has edges") };
    assert!(picks.iter().all(|p| p.name != arc), "the arc is not rounded yet");
    let mut more = picks.clone();
    more.push(Picked { name: arc, seen: bench.derived().seen_place(key, arc) });
    let mut faults = Vec::new();
    for reach in [EdgeReach::PickedOnly, EdgeReach::TangentChain] {
        let spec = FeatureKind::Fillet(FilletFeature { edges: TopoRef::picks(more.clone()), reach, ..fillet.clone() });
        let _made = bench.run(&OpRequest::Feature(FeatureOp::Change(Box::new(ChangeFeature { node, spec }))));
        bench.settle();
        if let Some(NodeOutcome::Failed { refusal, .. }) = bench.state(node) {
            faults.push(format!("{reach:?}: {refusal:?}"));
        }
        bench.undo_steps(1);
        bench.settle();
    }
    assert!(faults.is_empty(), "{faults:#?}");
}
