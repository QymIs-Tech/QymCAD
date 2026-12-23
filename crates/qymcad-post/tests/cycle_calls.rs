//! EVERY DRILLING CYCLE OF A SINUMERIK, READ BACK OFF ITS CALL, in millimetres and in inches: the levels, the pause,
//! the first peck, the pitch and the feeds stand in the places the manual of the cycles gives them, and the numbers are
//! those of the operation.

#[expect(dead_code, reason = "each probe of the post takes what it needs of the shared reference part")]
mod common;

use common::{CatalogueNames, Operation, controller};
use qymcad_post::{Job, ProgramInfo, ProgramUnits, emit};

/// What stands at one place of the brackets.
#[derive(Clone, Copy, Debug)]
enum Holds {
    /// Nothing: the controller takes its own value.
    Empty,
    /// This number as it stands, in any units.
    Same(f64),
    /// This length or feed of millimetres, in the units of the program.
    Mm(f64),
}

/// One operation and the brackets of its call, place by place.
struct Row {
    operation: Operation,
    cycle: &'static str,
    places: &'static [Holds],
}

use Holds::{Empty, Mm, Same};

/// The return, the plane the feed begins at, the clearance over it, the bottom, the depth from the plane.
const ROWS: &[Row] = &[
    Row { operation: Operation::DrillPlain, cycle: "CYCLE81", places: &[Mm(10.0), Mm(1.0), Same(0.0), Mm(-5.0)] },
    Row {
        operation: Operation::DrillDwell,
        cycle: "CYCLE82",
        places: &[Mm(10.0), Mm(1.0), Same(0.0), Mm(-5.0), Empty, Same(0.5)],
    },
    Row {
        operation: Operation::Drill,
        cycle: "CYCLE83",
        places: &[
            Mm(10.0),
            Mm(1.0),
            Same(0.0),
            Mm(-5.0),
            Empty,
            Mm(-2.0),
            Empty,
            Same(0.0),
            Same(0.0),
            Same(0.0),
            Same(1.0),
            Same(1.0),
        ],
    },
    // back to the plane the feed begins at: the return is that plane
    Row {
        operation: Operation::DrillBackToRetract,
        cycle: "CYCLE83",
        places: &[
            Mm(1.0),
            Mm(1.0),
            Same(0.0),
            Mm(-5.0),
            Empty,
            Mm(-2.0),
            Empty,
            Same(0.0),
            Same(0.0),
            Same(0.0),
            Same(1.0),
            Same(1.0),
        ],
    },
    // a peck deeper than the hole: the first ends at the bottom, below it the controller stops with an alarm
    Row {
        operation: Operation::DrillOnePeck,
        cycle: "CYCLE83",
        places: &[
            Mm(10.0),
            Mm(1.0),
            Same(0.0),
            Mm(-5.0),
            Empty,
            Mm(-5.0),
            Empty,
            Same(0.0),
            Same(0.0),
            Same(0.0),
            Same(1.0),
            Same(1.0),
        ],
    },
    Row {
        operation: Operation::DrillChipBreak,
        cycle: "CYCLE83",
        places: &[
            Mm(10.0),
            Mm(1.0),
            Same(0.0),
            Mm(-5.0),
            Empty,
            Mm(-2.0),
            Empty,
            Same(0.0),
            Same(0.0),
            Same(0.0),
            Same(1.0),
            Same(0.0),
        ],
    },
    // 100 mm/min at 3000 turns a minute: 0.033 mm a turn, in millimetres in a program of inches too
    Row {
        operation: Operation::Tap,
        cycle: "CYCLE84",
        places: &[
            Mm(10.0),
            Mm(1.0),
            Same(0.0),
            Mm(-5.0),
            Empty,
            Same(0.0),
            Same(3.0),
            Empty,
            Same(0.033),
            Same(0.0),
            Same(3000.0),
            Same(0.0),
            Empty,
            Same(1.0),
        ],
    },
    Row {
        operation: Operation::TapLeft,
        cycle: "CYCLE84",
        places: &[
            Mm(10.0),
            Mm(1.0),
            Same(0.0),
            Mm(-5.0),
            Empty,
            Same(0.0),
            Same(4.0),
            Empty,
            Same(-0.033),
            Same(0.0),
            Same(3000.0),
            Same(0.0),
            Empty,
            Same(1.0),
        ],
    },
    Row {
        operation: Operation::Ream,
        cycle: "CYCLE85",
        places: &[Mm(10.0), Mm(1.0), Same(0.0), Mm(-5.0), Empty, Same(0.0), Mm(100.0), Mm(100.0)],
    },
    Row {
        operation: Operation::ReamDwell,
        cycle: "CYCLE85",
        places: &[Mm(10.0), Mm(1.0), Same(0.0), Mm(-5.0), Empty, Same(0.5), Mm(100.0), Mm(100.0)],
    },
];

/// The brackets of the one call of `cycle` in `text`, place by place.
fn places_of<'t>(text: &'t str, cycle: &str) -> Vec<&'t str> {
    let mut calls = text.lines().filter_map(|line| {
        let after = line.split_once(cycle)?.1;
        after.strip_prefix('(')?.strip_suffix(')')
    });
    let call = calls.next().unwrap_or_else(|| panic!("a call of {cycle}:\n{text}"));
    assert!(calls.next().is_none(), "one call of {cycle}:\n{text}");
    call.split(',').collect()
}

/// Whether `written` says what `holds` asks in `units`, to half a step of its last decimal: three decimals of a length,
/// one of a feed.
fn says(written: &str, holds: Holds, units: ProgramUnits) -> bool {
    let read =
        |value: f64, step: f64| written.parse::<f64>().is_ok_and(|read| (read - value).abs() <= step / 2.0 + 1e-9);
    match holds {
        Empty => written.is_empty(),
        Same(value) => read(value, 0.0),
        Mm(value) => {
            let inches = match units {
                ProgramUnits::Millimetres => 1.0,
                ProgramUnits::Inches => 25.4,
            };
            read(value / inches, if value.abs() >= 100.0 { 0.1 } else { 0.001 })
        }
    }
}

#[test]
fn every_value_of_a_cycle_stands_in_its_place_of_the_call_in_either_units() {
    let names = CatalogueNames::english();
    let controller = controller("sinumerik");
    let mut faults = Vec::new();
    for row in ROWS {
        for units in [ProgramUnits::Millimetres, ProgramUnits::Inches] {
            let program = row.operation.program();
            let info = ProgramInfo { units, ..row.operation.info() };
            let what = format!("{:?} in {units:?}", row.operation);
            let code = emit(Job { program: &program, info: &info, names: &names }, &controller)
                .unwrap_or_else(|refusal| panic!("{what}: {refusal:?}"));
            let written = places_of(code.text(), row.cycle);
            let all = written.len() == row.places.len()
                && written.iter().zip(row.places).all(|(written, holds)| says(written, *holds, units));
            if !all {
                faults.push(format!("{what}: {}({}), expected {:?}", row.cycle, written.join(","), row.places));
            }
        }
    }
    assert!(faults.is_empty(), "{faults:#?}");
}
