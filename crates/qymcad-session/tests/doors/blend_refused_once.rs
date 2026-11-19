//! A ROUNDING THE KERNEL BUILDS AND FINDS NOT SOUND IS REFUSED AT ITS SIZE, NOT STEPPED BACK: the grill of the private
//! samples - a plate with sector holes 2 mm apart, 165 of their edges rounded R0.8 - made 2.1 mm thick: the kernel
//! builds the rounding of the 165 edges and the body it gives is not sound, and a size a hair smaller builds it again.
//! The rounding of the edges together is built once, not once and again at two sizes stepped back, before the edges
//! are told one by one; the node is refused as before, each edge taking alone and not together.

use qymcad_doc::{FeatureField, FeatureValue, ValueInput, ValueKey};
use qymcad_math::work::WorkKind;

use crate::bench::{Bench, work_of};

#[test]
fn a_rounding_built_not_sound_is_refused_at_its_size_not_stepped_back() {
    let mut bench = Bench::new("blend-refused-once");
    if !bench.sample_opened("grill.qcad") {
        eprintln!("PASSED OVER: the private sample grill.qcad is not in this tree");
        return;
    }
    let prism = bench.doc(|doc| doc.timeline().in_order().nth(1).map(|n| n.id)).expect("the extrusion");
    let fillet = bench.doc(|doc| doc.timeline().in_order().last().map(|n| n.id)).expect("the rounding");
    let key = ValueKey::Feature(FeatureValue { node: prism, field: FeatureField::Distance });
    let work = work_of(|| {
        let _set = bench.set(key, ValueInput::Literal(2.1));
        bench.settle();
    });
    let mut faults = Vec::new();
    let refused = format!("{:?}", bench.shot().nodes.get(&fillet));
    if !refused.contains("FilletEdgesOneByOne") {
        faults.push(format!("the rounding at 2.1 mm: {refused}"));
    }
    // the rounding at 2.0 mm, built once to stand for the node before the edit, and the one at 2.1 mm
    let built = work.of(WorkKind::BlendBuilt);
    if built > 2 {
        faults.push(format!("the roundings of the 165 edges built {built} times, past the two asked"));
    }
    assert!(faults.is_empty(), "{faults:#?}");
}
