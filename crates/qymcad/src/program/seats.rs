//! WHAT THE ANSWER TO "THE SUPPORT IS GONE" DOES ([`crate::panels::seat_lost`]): a datum plane laid where each sketch
//! stands and the sketch seated on it, each datum given by numbers where it stands
//! ([`qymcad_ops::FeatureOp::DatumWhereItStands`]), one undo step; the sketches and datums left where they are; or the
//! support picked again - the first sketch selected, its part stepped into, and the command that seats a sketch taken
//! with it, so the person clicks its new face or plane; with no sketch, the first datum reopened in its tool. The
//! question is dropped in every case. The one job owned here: the three answers.

use qymcad_doc::AnyId;
use qymcad_ops::{Batch, BatchStep, OpRequest, SketchOp, StepDoes};
use qymcad_shell::{DialogId, ShellRequest};
use qymcad_tool::{Code, Origin, code};

use super::Program;
use crate::ask::SeatLostAsk;
use crate::panels::dialogs::SEAT_LOST;

/// The command that seats a sketch on another face or plane, in the workbench worked in.
const SEAT_A_SKETCH: Code = code!("move-sketch");

/// The answer to the question about sketches without their support.
pub(crate) fn answered(program: &mut Program, ask: SeatLostAsk) {
    program.hand.shell_asks.push(ShellRequest::Close(DialogId::new(SEAT_LOST)));
    let question = program.world.session.seat_lost();
    program.world.session.seats_answered();
    let Some(question) = question else { return };
    match ask {
        SeatLostAsk::Plane => {
            let mut steps: Vec<BatchStep> = question
                .sketches
                .iter()
                .map(|sketch| BatchStep {
                    at: None,
                    does: StepDoes::Request(OpRequest::Sketch(SketchOp::PlaneWhereItStands(*sketch))),
                })
                .collect();
            steps.extend(question.datums.iter().map(|node| BatchStep {
                at: None,
                does: StepDoes::Request(OpRequest::Feature(qymcad_ops::FeatureOp::DatumWhereItStands(*node))),
            }));
            program.operation(&OpRequest::Batch(Batch { steps }));
        }
        SeatLostAsk::Leave => {}
        SeatLostAsk::Repick => {
            // the first sketch is picked a support again; the others stay where they stand, marked. With no sketch,
            // the first datum is reopened in its tool, its support picked there
            let Some(first) = question.sketches.first() else {
                if let Some(datum) = question.datums.first() {
                    // as a double click on its row does ([`crate::panels::tree::reopened`])
                    let asks = crate::panels::tree::reopened(program.world.session.read().doc(), *datum, Origin::Menu);
                    for ask in asks {
                        program.answer(ask);
                    }
                }
                return;
            };
            // the command that seats a sketch is of the part's workbench: the road to the sketch - its part stepped
            // into, its row selected ([`crate::panels::faults::road_to`]) - first
            let road = crate::panels::faults::road_to(program.world.session.read().doc(), AnyId::Sketch(*first));
            for ask in road {
                program.answer(ask);
            }
            if let Some(crate::ask::Ask::Command(command)) =
                super::route::bench_command(&program.world, SEAT_A_SKETCH, Origin::Menu)
            {
                program.run_command(&command);
            }
        }
    }
}
