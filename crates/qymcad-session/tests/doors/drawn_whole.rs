//! EVERY FACE OF A BODY IS DRAWN: a face the mesher gives up on at the step of a drawing leaves a hole in the part, the
//! inside seen through it. On the private sample of a frame brought in from STEP, opened and rebuilt whole, the body of
//! the last node is drawn with every face it has at the steps the window and an export use - 0.2, 0.05 and 0.01 mm.
//! Reported behaviour: the R2 rounding of the top of a corner boss left the band of the side of the boss below it
//! undrawn - 57 faces in the body, 56 in its mesh, 92 edges of the mesh open round the boss; the band meshed at 0.01 mm
//! and not at 0.05 or 0.2.

use qymcad_kernel_port::{Answer, Question};
use qymcad_math::Length;
use qymcad_rebuild::{AskAnswer, BodyAsk, BodyKey};

use crate::bench::{Bench, samples_folder};

#[test]
fn the_rounded_boss_of_the_frame_sample_is_drawn_whole() {
    let mut bench = Bench::new("drawn-whole-frame");
    if !bench.sample_opened("bugs_fillet_again.qcad") {
        println!("PASSED OVER: the private sample bugs_fillet_again.qcad is not in {}", samples_folder().display());
        return;
    }
    bench.session.rebuild_everything();
    bench.settle();
    let failed = bench.derived().report().failed.len();
    assert_eq!(failed, 0, "the sample did not rebuild whole: {failed} nodes failed");
    let last = bench
        .doc(|doc| {
            let order: Vec<_> = doc.timeline().in_order().map(|node| node.id).collect();
            order.into_iter().rev().find(|node| bench.derived().body(BodyKey::own(*node)).is_some())
        })
        .expect("a node with a body");
    let body = BodyKey::own(last);
    let kernel = body.kernel().expect("a body of the kernel");
    let faces = match bench.asked(&BodyAsk { reads: vec![body], question: Question::Faces { body: kernel } }) {
        AskAnswer::Answer(Answer::Faces(faces)) => faces.len(),
        other @ (AskAnswer::Answer(_) | AskAnswer::Refused(_) | AskAnswer::Busy | AskAnswer::NotReady) => {
            panic!("the faces of the last body were not answered: {other:?}")
        }
    };
    let mut holes = Vec::new();
    for step in [0.2, 0.05, 0.01] {
        let question = Question::ExportMesh { body: kernel, deflection: Length::mm(step) };
        match bench.asked(&BodyAsk { reads: vec![body], question }) {
            AskAnswer::Answer(Answer::ExportMesh(built)) if built.faces().len() == faces => {}
            AskAnswer::Answer(Answer::ExportMesh(built)) => {
                holes.push(format!("at {step} mm {} of {faces} faces are drawn", built.faces().len()));
            }
            other @ (AskAnswer::Answer(_) | AskAnswer::Refused(_) | AskAnswer::Busy | AskAnswer::NotReady) => {
                holes.push(format!("at {step} mm the mesh was not answered: {other:?}"));
            }
        }
    }
    assert!(holes.is_empty(), "the rounded boss has a hole:\n{}", holes.join("\n"));
}
