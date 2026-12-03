//! The problem of a sketch kept from step to step ([`qymcad_ops::SketchReadings::problem`]) against the problem built
//! whole ([`qymcad_ops::sketch_problem`]): the same, bit for bit, after every step of a sketch growing figure by
//! figure, and patched rather than built again.

use qymcad_math::{Point2, Vec2};
use qymcad_ops::SketchReadings;

use qymcad_math::work::WorkKind;

use crate::bench::{Bench, Rect, work_of};

/// How many steps the sketch grows by.
const STEPS: u32 = 24;

/// THE PROBLEM KEPT FROM STEP TO STEP IS THE ONE BUILT WHOLE, WHATEVER WAS DRAWN: a sketch of four rectangles grown
/// by one more rectangle a step, every seventh step undone, the problem asked of the memory after each step and after
/// each undo - the same, bit for bit, as the problem built whole from the sketch as it stands; after a rectangle drawn
/// the memory walks fewer records than the whole build, so the patch was taken. A rectangle drawn is new points, new
/// lines, new constraints and a new figure, all made after every record before them.
#[test]
fn the_problem_kept_from_step_to_step_is_the_one_built_whole_whatever_was_drawn() {
    let mut bench = Bench::new("sketch-kept-problem");
    let sketch = bench.sketch();
    let at = |k: u32| Point2 { x: 12.0 * f64::from(k % 8), y: 9.0 * f64::from(k / 8) };
    let half = |k: u32| Vec2 { x: 3.0 + f64::from(k % 3), y: 2.0 + f64::from(k % 2) };
    for k in 0..4 {
        bench.rect(sketch, Rect { centre: at(k), half: half(k) });
    }
    bench.settle();
    let mut readings = SketchReadings::default();
    let mut faults = Vec::new();
    faults.extend(asked(&bench, sketch, &mut readings).fault("at the start"));
    for k in 4..4 + STEPS {
        bench.rect(sketch, Rect { centre: at(k), half: half(k) });
        bench.settle();
        let drawn = asked(&bench, sketch, &mut readings);
        faults.extend(drawn.fault(&format!("rectangle {k}")));
        if !drawn.patched() {
            faults.push(format!("rectangle {k}: the memory walked as much as a whole build, no patch taken"));
        }
        if k % 7 == 0 {
            bench.undo_steps(1);
            bench.settle();
            faults.extend(asked(&bench, sketch, &mut readings).fault(&format!("rectangle {k} undone")));
        }
    }
    assert!(faults.is_empty(), "{faults:#?}");
}

/// What the memory answered of a sketch against a whole build.
struct Asked {
    /// Whether the problem kept is the one built whole, bit for bit.
    kept: Kept,
    /// The records the memory walked for the problem.
    patched: u64,
    /// The records the whole build walked.
    built: u64,
}

/// Whether the problem kept is the one built whole.
#[derive(PartialEq, Eq)]
enum Kept {
    /// The same, bit for bit.
    Same,
    /// Another.
    Differs,
}

impl Asked {
    /// The fault of a step, where the two problems differ.
    fn fault(&self, step: &str) -> Option<String> {
        (self.kept == Kept::Differs).then(|| format!("{step}: the problem kept differs from the problem built whole"))
    }

    /// Whether the memory patched: it walked fewer records than the whole build.
    fn patched(&self) -> bool {
        self.patched < self.built
    }
}

/// The problem of the sketch `sketch` of `bench` asked of `readings` and built whole, each counted.
fn asked(bench: &Bench, sketch: qymcad_doc::Id<qymcad_doc::SketchRec>, readings: &mut SketchReadings) -> Asked {
    let held = bench.sketch_held(sketch);
    let evaluation = bench.session.read().state().evaluation.clone();
    let mut kept = None;
    let patched = work_of(|| kept = Some(readings.problem(&held, &evaluation))).of(WorkKind::RecordWalked);
    let mut whole = None;
    let built = work_of(|| whole = Some(qymcad_ops::sketch_problem(&held, &evaluation))).of(WorkKind::RecordWalked);
    Asked { kept: if kept == whole { Kept::Same } else { Kept::Differs }, patched, built }
}
