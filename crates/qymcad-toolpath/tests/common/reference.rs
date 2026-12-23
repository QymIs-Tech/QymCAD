//! THE REFERENCE PART of the toolpath and of the posts: a plate 40 x 30 with corners rounded by 5 and a hole of 10
//! through it, cut from 10 mm stock, and the one program that makes it. The probes of the toolpath check this program;
//! the probes of every post write it and hold the file to its golden. Self-contained: it reads nothing of a kit, so a
//! post's probes take it by path.
//!
//! The setup's zero is the lower-left corner of the plate on its top face: the plate spans X 0..40, Y 0..30, Z -10..0,
//! the hole stands at X 20, Y 15. The program: a pilot hole pecked with a 5 mm drill (`T2`), then with a 6 mm flat end
//! mill (`T1`) the hole cut inside and the outline outside, climb, by arc leads, 2.5 mm a pass.

use std::time::Duration;

use qymcad_curve2::{Arc2, Bulge, Closure, Contour, Curve, Sweep, TaggedEdge};
use qymcad_math::{Angle, Length, Point2};
use qymcad_phrase::DisplayName;
use qymcad_toolpath::{
    Coolant, CycleReturn, Direction, DrillCycle, DrillSpec, Dwell, EndMill, Entry, Feed, FeedRef, FeedTable,
    FlatEndMillSize, Heights, HeightsSpec, InnerCorners, Lead, LeadSize, Leads, Peck, ProfileJob, Program,
    ProgramWriter, Side, SidedChain, Spindle, SpindleSpeed, SpindleTurn, StepDown, ToolChange, ToolDiameter,
    ToolNumber, Toolpath,
};

/// The centre of the hole.
pub(crate) const HOLE_CENTRE: Point2 = Point2 { x: 20.0, y: 15.0 };

/// The outline of the plate: 40 x 30 from the origin, corners rounded by 5, counter-clockwise.
pub(crate) fn outline() -> Contour<usize> {
    let quarter = (core::f64::consts::PI / 8.0).tan();
    let at = |x: f64, y: f64| Point2 { x, y };
    let vertices = [
        Bulge { at: at(5.0, 0.0), bulge: 0.0 },
        Bulge { at: at(35.0, 0.0), bulge: quarter },
        Bulge { at: at(40.0, 5.0), bulge: 0.0 },
        Bulge { at: at(40.0, 25.0), bulge: quarter },
        Bulge { at: at(35.0, 30.0), bulge: 0.0 },
        Bulge { at: at(5.0, 30.0), bulge: quarter },
        Bulge { at: at(0.0, 25.0), bulge: 0.0 },
        Bulge { at: at(0.0, 5.0), bulge: quarter },
    ];
    Contour::of_bulges(&vertices, Closure::Closed).expect("the outline is a contour")
}

/// The hole: a whole circle of diameter 10.
pub(crate) fn hole() -> Contour<usize> {
    let curve = Curve::Round(Arc2 { centre: HOLE_CENTRE, radius: 5.0, start: Angle::ZERO, sweep: Sweep::Whole });
    Contour::new(vec![TaggedEdge { curve, tag: 0 }]).expect("the hole is a contour")
}

/// The 6 mm flat end mill, two flutes, 22 mm of flute.
pub(crate) fn end_mill() -> EndMill {
    EndMill::new(FlatEndMillSize { diameter: Length::mm(6.0), flutes: 2, flute_length: Length::mm(22.0) })
        .expect("the end mill")
}

/// The heights of the milling: clearance 15, retract 5, top 0, bottom -10.
pub(crate) fn mill_heights() -> Heights {
    Heights::new(HeightsSpec { clearance: 15.0, retract: 5.0, top: 0.0, bottom: -10.0 }).expect("heights")
}

/// The feeds of the milling: 900 mm/min along the cut, 300 down.
pub(crate) fn mill_feeds() -> FeedTable {
    FeedTable { cut: Feed::new(900.0).expect("a feed"), plunge: Feed::new(300.0).expect("a feed") }
}

/// The profile of `chains` on `side`, climb, by arc leads of `lead`.
fn profile(chains: &[Contour<usize>], side: Side, lead: f64) -> Toolpath {
    let arc = Lead::Arc(LeadSize::new(Length::mm(lead)).expect("a lead"));
    let sided: Vec<SidedChain<usize>> = chains.iter().map(|chain| SidedChain { chain: chain.clone(), side }).collect();
    ProfileJob {
        chains: &sided,
        tool: end_mill(),
        heights: mill_heights(),
        step_down: StepDown::new(Length::mm(2.5)).expect("a step"),
        stock_to_leave: Length::mm(0.0),
        finish: None,
        feeds: mill_feeds(),
        leads: Leads { lead_in: arc, lead_out: arc },
        tabs: None,
        entry: Entry::Plunge,
        start: None,
        corners: InnerCorners::Rounded,
        direction: Direction::Climb,
        spindle: SpindleTurn::Clockwise,
        compensation: qymcad_toolpath::Compensation::InComputer,
        between: qymcad_toolpath::Between::Lift,
        aside: None,
    }
    .toolpath()
    .expect("the profile of the reference part")
}

/// The hole cut inside, by arc leads of 1 mm (the centre runs on a circle of radius 2).
pub(crate) fn hole_path() -> Toolpath {
    profile(&[hole()], Side::Inside, 1.0)
}

/// The outline cut outside, by arc leads of 2 mm.
pub(crate) fn outline_path() -> Toolpath {
    profile(&[outline()], Side::Outside, 2.0)
}

/// The pilot of the hole: one hole pecked 3 mm at a time to -11.5 from a start of 15 and a retract plane of 2.
pub(crate) fn pilot() -> DrillCycle {
    DrillCycle::new(DrillSpec {
        holes: vec![HOLE_CENTRE],
        start: 15.0,
        retract: 2.0,
        bottom: -11.5,
        peck: Peck::Steps { step: Length::mm(3.0) },
        back: CycleReturn::Start,
        feed: FeedRef::Plunge,
    })
    .expect("the pilot")
}

/// THE PROGRAM OF THE REFERENCE PART: a note, the pilot with `T2`, a dwell for the coolant, the hole and the outline
/// with `T1`, every step of the language at least once.
pub(crate) fn reference_program() -> Program {
    let speed = |rpm: f64| SpindleSpeed::new(rpm).expect("a speed");
    let given = |text: &str| DisplayName::Given(text.to_owned());
    let mut program = ProgramWriter::new();
    program.note(given("Reference plate 40 x 30 R5, hole 10"));

    program.tool_change(ToolChange {
        number: ToolNumber::new(2).expect("T2"),
        about: given("Drill 5 mm"),
        diameter: ToolDiameter::new(Length::mm(5.0)).expect("5 mm"),
    });
    program.spindle(Spindle::On { speed: speed(3000.0), turn: SpindleTurn::Clockwise }).expect("a tool is in");
    program.coolant(Coolant::Flood);
    program.dwell(Dwell::new(Duration::from_millis(1500)).expect("a dwell"));
    let drill_feeds = FeedTable { cut: Feed::new(150.0).expect("a feed"), plunge: Feed::new(150.0).expect("a feed") };
    program.drill(pilot(), drill_feeds).expect("the drill turns");
    program.coolant(Coolant::Off);

    program.tool_change(ToolChange {
        number: ToolNumber::new(1).expect("T1"),
        about: given("Flat end mill 6 mm"),
        diameter: end_mill().diameter(),
    });
    program.spindle(Spindle::On { speed: speed(12_000.0), turn: SpindleTurn::Clockwise }).expect("a tool is in");
    program.coolant(Coolant::Mist);
    program.note(given("Hole"));
    program.toolpath(&hole_path()).expect("the mill turns");
    program.note(given("Outline"));
    program.toolpath(&outline_path()).expect("the mill turns");
    program.coolant(Coolant::Off);
    program.spindle(Spindle::Off).expect("a stop is always taken");
    program.finish()
}
