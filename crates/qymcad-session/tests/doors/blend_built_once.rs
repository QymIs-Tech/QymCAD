//! THE ROUNDING OF MANY EDGES IS BUILT ONCE, AT ITS SIZE: the grill of the examples - a plate with sector holes 2 mm
//! apart, 165 of their edges rounded R0.8 - made 2.1 mm thick. The roundings meet over the bridges between the holes and
//! leave no flat strip there; the kernel builds them together, once, and the body is the grill 0.1 mm taller: the same
//! faces and edges, its volume halfway between those at 2.0 and 2.2 mm, as the roundings lie on the rims whatever the
//! thickness. (That a rounding built not sound is refused at its size, not stepped back, is held where the sizes are
//! tried, in the checks of the kernel.)

use qymcad_doc::{FeatureField, FeatureValue, Id, Node, ValueInput, ValueKey};
use qymcad_math::work::WorkKind;
use qymcad_rebuild::BodyKey;

use crate::bench::{Bench, work_of};

/// The grill as rounded.
#[derive(Debug)]
struct Grill {
    faces: usize,
    edges: usize,
    /// mm^3.
    volume: f64,
}

/// The body the rounding leaves; the reason in words when it built none.
fn grill_of(bench: &mut Bench, fillet: Id<Node>) -> Result<Grill, String> {
    if bench.failed_nodes().contains(&fillet) {
        return Err(format!("{:?}", bench.state(fillet)));
    }
    let volume = bench.exact_volume(BodyKey::own(fillet));
    let built = &bench.body(fillet).built;
    Ok(Grill { faces: built.faces().len(), edges: built.edges().len(), volume })
}

#[test]
fn a_rounding_of_many_edges_is_built_once_at_its_size() {
    let mut bench = Bench::new("blend-built-once");
    let grill = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../examples/grill.qcad");
    bench.opened_copy(&grill, "grill.qcad");
    let prism = bench.doc(|doc| doc.timeline().in_order().nth(1).map(|n| n.id)).expect("the extrusion");
    let fillet = bench.doc(|doc| doc.timeline().in_order().last().map(|n| n.id)).expect("the rounding");
    let key = ValueKey::Feature(FeatureValue { node: prism, field: FeatureField::Distance });
    let work = work_of(|| {
        let _set = bench.set(key.clone(), ValueInput::Literal(2.1));
        bench.settle();
    });
    let between = grill_of(&mut bench, fillet).expect("the rounding at 2.1 mm");
    let mut at = |thick: f64| {
        let _set = bench.set(key.clone(), ValueInput::Literal(thick));
        bench.settle();
        grill_of(&mut bench, fillet).unwrap_or_else(|why| panic!("the rounding at {thick} mm: {why}"))
    };
    let (thin, thick) = (at(2.0), at(2.2));
    let mut faults = Vec::new();
    // the rounding at 2.0 mm, built once to stand for the node before the edit, and the one at 2.1 mm
    let built = work.of(WorkKind::BlendBuilt);
    if built > 2 {
        faults.push(format!("the roundings of the 165 edges built {built} times, past the two asked"));
    }
    let halfway = f64::midpoint(thin.volume, thick.volume);
    if (between.volume - halfway).abs() > 1e-6 * halfway {
        faults.push(format!("the volume at 2.1 mm is {}, halfway is {halfway}", between.volume));
    }
    for other in [&thin, &thick] {
        if (between.faces, between.edges) != (other.faces, other.edges) {
            faults.push(format!("at 2.1 mm {between:?}, beside {other:?}"));
        }
    }
    assert!(faults.is_empty(), "{faults:#?}");
}
