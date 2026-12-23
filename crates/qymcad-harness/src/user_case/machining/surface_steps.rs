//! THE HOUSING CUT OVER ITS WHOLE SURFACE IN THE CHAIN OF REAL USE: roughed by layers, its steep walls finished by
//! levels, its surface by rows and its inner corners by a pencil, each made and undone. The one job owned here: the
//! steps of the cuts over the surface of a part.

use qymcad_tool::{Aim, Code, code};

use super::holds;
use crate::check::{StepKind, Watch};
use crate::driver::Driver;
use crate::fixture::machining::{RunEnds, RunOn, run_on};

/// A cut over a surface and what its steps are told as.
struct CutOver {
    command: Code,
    made: &'static str,
    undone: &'static str,
}

/// THE HOUSING CUT by the side clicked in every way that takes a part whole: one record more, and undone, the document
/// as it was before.
pub(super) fn cut_over_and_undo(driver: &mut Driver, watch: &mut Watch, side: &Aim) {
    let ways = [
        CutOver {
            command: code!("rough-3d"),
            made: "the housing roughed by layers down to its surface",
            undone: "the roughing by layers undone",
        },
        CutOver {
            command: code!("waterline"),
            made: "the steep walls of the housing finished by levels",
            undone: "the finishing by levels undone",
        },
        CutOver {
            command: code!("parallel"),
            made: "the surface of the housing finished by rows",
            undone: "the finishing by rows undone",
        },
        CutOver {
            command: code!("pencil"),
            made: "the inner corners of the housing cleaned along them",
            undone: "the cleaning of the corners undone",
        },
    ];
    for CutOver { command, made, undone } in ways {
        let cut = run_on(driver, RunOn { aim: side, command, ends: RunEnds::Applied }).and_then(|()| holds(driver, 6));
        watch.step(driver, made, cut);
        let back = driver.undo().and_then(|()| driver.settle()).and_then(|()| holds(driver, 5));
        watch.step(driver, undone, back.map(|_| StepKind::Undo));
    }
}
