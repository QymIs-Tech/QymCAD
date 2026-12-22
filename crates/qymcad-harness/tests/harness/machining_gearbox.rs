//! A PROJECT OF SEVERAL PARTS, EACH WITH ITS OWN WORK, from the click: a housing, a shaft and a cover of one assembly
//! brought into the Machining one after another, each set up, cut and its row unticked before the next comes in; every
//! part lies where it stands in the CAD, every setup and every operation is of its own part, the view shows the part of
//! the active setup alone, the project saved and opened holds it all, and the programs of each setup are its own files.

use qymcad_cam::{CamSection, PartCopyId, PartExtent};
use qymcad_harness::{
    Corners, Driver, NewDoc, ProgramsInto, Round, RunEnds, RunOn, active_setup_place, block, bring_in_at, cylinder,
    files_in, machining_on, press_machining, programs_written, run_on,
};
use qymcad_math::{Point2, Point3, Span3};
use qymcad_tool::{Aim, Code, code};

use crate::machining::{cam_section, laid, part_rows, spread, stock_of, the_copy};
use crate::machining_active::activate;
use crate::machining_programs::{NC, project_saved};

/// What a part of the project is drawn from.
#[derive(Clone, Copy, Debug)]
enum Drawn {
    /// A block between two corners.
    Block(Corners),
    /// An upright cylinder.
    Shaft(Round),
}

/// A part of the project: its shape on XY, its height, a point of its top clear of the balls of a stock, and the
/// command its work is made by.
#[derive(Clone, Debug)]
struct Worked {
    drawn: Drawn,
    height: f64,
    on: Point2,
    command: Code,
}

impl Worked {
    /// Where it is clicked: in the CAD and, as it lies where it stands there, on the table.
    fn top(&self) -> Aim {
        Aim::Face(Point3 { x: self.on.x, y: self.on.y, z: self.height })
    }
}

/// The housing, the shaft and the cover, 20 and more apart along X.
fn project() -> [Worked; 3] {
    let from = |x: f64| Point2 { x, y: 0.0 };
    let to = |x: f64| Point2 { x, y: 30.0 };
    [
        Worked {
            drawn: Drawn::Block(Corners { from: from(0.0), to: to(40.0) }),
            height: 10.0,
            on: Point2 { x: 10.0, y: 8.0 },
            command: code!("pocket"),
        },
        Worked {
            drawn: Drawn::Shaft(Round { centre: Point2 { x: 75.0, y: 15.0 }, radius: 10.0 }),
            height: 12.0,
            on: Point2 { x: 78.0, y: 11.0 },
            command: code!("contour"),
        },
        Worked {
            drawn: Drawn::Block(Corners { from: from(110.0), to: to(140.0) }),
            height: 6.0,
            on: Point2 { x: 118.0, y: 8.0 },
            command: code!("contour"),
        },
    ]
}

/// THE ASSEMBLY OF THE PROJECT, every part of it drawn, the Machining ticked on.
fn assembled(name: &str) -> Driver {
    let mut driver = crate::start(name);
    driver.new_document(NewDoc::Assembly).expect("a new assembly");
    for part in project() {
        driver.run_named("assembly", code!("new-part")).expect("a new part");
        match part.drawn {
            Drawn::Block(corners) => block(&mut driver, corners, part.height).expect("a block"),
            Drawn::Shaft(round) => cylinder(&mut driver, round, part.height).expect("a shaft"),
        }
        driver.finish_open().expect("the part left");
    }
    machining_on(&mut driver).expect("the Machining on");
    driver
}

/// The box of the copy of `part`.
fn span_of(section: &CamSection, part: PartCopyId) -> Span3 {
    match section.part(part).expect("the part").extent {
        PartExtent::Measured(span) => span,
        PartExtent::Unmeasured => panic!("a part brought in is measured"),
    }
}

/// EVERY PART HAS ITS OWN WORK: as many setups and operations as parts, the setup and the operation standing `n`-th of
/// the `n`-th part alone, the operation in that setup, the stock round that part and clear of the others.
fn each_its_own(section: &CamSection) {
    let parts: Vec<PartCopyId> = section.parts().map(|entry| entry.id).collect();
    let setups: Vec<_> = section.setups().collect();
    let operations: Vec<_> = section.operations().collect();
    assert_eq!(setups.len(), parts.len(), "a setup to each part");
    assert_eq!(operations.len(), parts.len(), "an operation to each part");
    for (place, part) in parts.iter().enumerate() {
        let setup = &setups[place];
        assert_eq!(setup.setup.parts, vec![*part], "the setup {place} is not of its part alone");
        assert_eq!(operations[place].op.setup, setup.id, "the operation {place} is in another setup");
        assert_eq!(operations[place].op.parts(), vec![*part], "the operation {place} cuts another part");
        let stock = stock_of(section.measured(setup.setup).expect("the setup measured"));
        for other in &parts {
            let gap = stock.gap_from_above(span_of(section, *other));
            assert_eq!(gap < 0.0, other == part, "the stock {place} over the part {other:?}: a gap of {gap}");
        }
    }
}

/// THE ONE COPY IN THE VIEW IS THAT OF `part`, where the section says it lies.
fn seen_alone(driver: &mut Driver, part: PartCopyId) {
    let count = spread(&laid(driver)).copies.len();
    assert_eq!(count, 1, "the part {part:?} does not stand alone in the view");
    let wanted = span_of(&cam_section(driver), part).centre();
    let seen = the_copy(driver).centre();
    // the round part is drawn by chords
    assert!((seen - wanted).length() < 0.1, "the copy in the view stands at {seen:?}, the part {part:?} at {wanted:?}");
}

/// THE WORK OF THE `place`-th PART (from 0) MADE as a person makes it: brought in, alone in the view where it stands in
/// the CAD, set up and cut.
fn worked(driver: &mut Driver, place: usize) {
    let part = &project()[place];
    let top = part.top();
    bring_in_at(driver, &top).expect("the part brought in");
    // the Machining left and entered again: it frames what it lays
    press_machining(driver).expect("back to the CAD");
    press_machining(driver).expect("the Machining framing the part");
    let new = cam_section(driver).parts().last().map(|entry| entry.id).expect("the part");
    let at = cam_section(driver).part(new).expect("the part").laid_by;
    assert!(at.length() < 1e-6, "the part {place} is laid {at:?} aside of the ones hidden");
    seen_alone(driver, new);
    run_on(driver, RunOn { aim: &top, command: code!("setup"), ends: RunEnds::Applied }).expect("the setup");
    run_on(driver, RunOn { aim: &top, command: part.command.clone(), ends: RunEnds::Applied }).expect("the cut");
}

#[test]
fn a_project_of_several_parts_keeps_each_with_its_own_setup_operation_and_programs() {
    let mut driver = assembled("machining-gearbox");
    let count = project().len();
    for place in 0..count {
        worked(&mut driver, place);
        if place + 1 < count {
            // the part ready: its tick taken off, the next one comes in where it stands
            let row = part_rows(&driver)[place].clone();
            driver.press_row_tick(&row).expect("the part ready unticked");
            driver.settle().expect("settled");
        }
    }
    each_its_own(&cam_section(&driver));
    let folder = project_saved(&mut driver);
    let project = folder.join("block.qcad");
    driver.open(&project).expect("the project opened again");
    driver.settle().expect("settled");
    let section = cam_section(&driver);
    each_its_own(&section);
    assert_eq!(active_setup_place(&driver), Some(count - 1), "GUARD: the setup made last is the active one");
    let parts: Vec<PartCopyId> = section.parts().map(|entry| entry.id).collect();
    // opened, every part is ticked: a setup made active shows its own part alone all the same
    for (part, place) in parts.iter().zip(1_u32..) {
        activate(&mut driver, place);
        seen_alone(&mut driver, *part);
    }
    let programs = folder.join(NC);
    for place in 1..=parts.len() {
        let setup = u32::try_from(place).expect("a small number");
        let into = ProgramsInto { setup, folder: &programs };
        let names = programs_written(&mut driver, into).expect("the programs of the setup written");
        assert_eq!(names.len(), place, "the setup {place} did not add a file of its own: {names:?}");
    }
    let texts: Vec<String> = files_in(&programs)
        .iter()
        .map(|name| std::fs::read_to_string(programs.join(name)).expect("a program written"))
        .collect();
    driver.quit();
    let twice = texts.iter().enumerate().any(|(at, text)| texts[..at].contains(text));
    assert!(texts.iter().all(|text| !text.is_empty()) && !twice, "two setups are written as one program");
}
