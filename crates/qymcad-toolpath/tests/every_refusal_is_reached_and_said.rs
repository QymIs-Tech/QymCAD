//! Every refusal of the toolpath: a table of the inputs that reach each variant, the key it says itself by and its
//! tone. A refusal no input reaches, or one said with another key, fails here. The faults of the strategy
//! ([`ProfileRefusal::Move`], [`ProfileRefusal::Offset`], [`ProfileRefusal::PieceNotLaid`]) no input reaches by
//! construction; the first two say the words of their cause, whose variants are reached here one by one.

use std::time::Duration;

use qymcad_curve2::arrange::Region;
use qymcad_curve2::thread::ThreadSide;
use qymcad_curve2::{Contour, Winding};
use qymcad_math::{Angle, Length, Point2, Point3, Span3};
use qymcad_phrase::{DisplayName, Said, Tone};
use qymcad_toolpath::{
    ArcTo, BlockAsk, BlockLeft, BoreClear, BoreJob, BullNoseSize, ChamferAsk, ChipLoadPoint, ConeSize, CutterClass,
    CutterMaterial, CutterShape, CuttingAsk, CuttingPlan, CuttingRefusal, CycleReturn, Direction, DrillCycle,
    DrillSize, DrillSpec, Dwell, EndMill, Engagement, EngravedDepth, Entry, EntrySlope, Feed, FeedRef, FlatEndMillSize,
    Heights, HeightsSpec, HelixEntry, HoleLevels, InputRefusal, JointAngle, Lead, LeadSize, Leads, MachineLimits,
    MaterialCutting, Motion, Move, MoveKind, MoveRefusal, Peck, ProfileJob, ProfileRefusal, ProgramRefusal,
    ProgramWriter, RoundAt, RoundEnd, RoundTipSize, RunOut, Scallop, Side, SlopeEnds, SlopeRange, Spindle,
    SpindleIntent, SpindleSpeed, SpindleTurn, StepDown, Stepover, Surface, TapSize, ThreadAt, ThreadMill,
    ThreadMillForm, ThreadMillJob, ThreadMillSize, ToolChange, ToolDiameter, ToolNumber, ToolRecord, ToolpathWriter,
    TwistDrill, TwistDrillSize, VCarveJob, cutting_rates,
};

#[expect(dead_code, reason = "each probe of the toolpath takes what it needs of the shared kit")]
#[path = "common/kit.rs"]
mod kit;
use kit::{circle, direct, feeds, job, open_ell, sided, square};

/// A refusal reached, the key it must say itself by and its tone.
struct Reached {
    said: Box<dyn Said>,
    key: &'static str,
    tone: Tone,
}

/// The refusal a result holds.
fn refused<T: core::fmt::Debug, E: Said + 'static>(result: Result<T, E>) -> Box<dyn Said> {
    match result {
        Ok(made) => panic!("taken: {made:?}"),
        Err(refusal) => Box::new(refusal),
    }
}

/// A sound drilling cycle at one hole: start 10, retract 3, bottom -5, in one stroke; a case changes one value of it.
fn one_hole() -> DrillSpec {
    DrillSpec {
        holes: vec![Point2 { x: 0.0, y: 0.0 }],
        start: 10.0,
        retract: 3.0,
        bottom: -5.0,
        peck: Peck::Whole,
        back: CycleReturn::Start,
        feed: FeedRef::Plunge,
    }
}

/// The sizes of `cutter` as a result: refused by its check, or taken.
fn sized(cutter: CutterShape) -> Result<(), InputRefusal> {
    cutter.refused().map_or(Ok(()), Err)
}

/// A ball of 6 mm, two flutes 20 long.
fn round() -> RoundTipSize {
    RoundTipSize { diameter: Length::mm(6.0), flutes: 2, flute_length: Length::mm(20.0) }
}

/// The data of a material for carbide end mills of 6 mm, the spindle asked as `spindle`.
fn wood(spindle: SpindleIntent) -> Vec<MaterialCutting> {
    let chip_load = vec![ChipLoadPoint { diameter: 6.0, low: 0.05, high: 0.08 }];
    vec![MaterialCutting {
        class: CutterClass::EndMill,
        cutter: CutterMaterial::Carbide,
        spindle,
        chip_load,
        plunge_share: 0.3,
        source: "a chart".to_owned(),
    }]
}

/// The rates of a 6 mm end mill in [`wood`] asked as `spindle`, `depth` deep, on no machine described.
fn rates(spindle: SpindleIntent, depth: f64) -> Result<CuttingPlan, CuttingRefusal> {
    let cutter =
        CutterShape::FlatEnd(FlatEndMillSize { diameter: Length::mm(6.0), flutes: 2, flute_length: Length::mm(20.0) });
    let material = wood(spindle);
    let engagement = Engagement { step_down: Length::mm(depth), step_over: Length::mm(3.0) };
    let limits = MachineLimits::UNKNOWN;
    cutting_rates(CuttingAsk {
        cutter: &ToolRecord::of(cutter, CutterMaterial::Carbide),
        material: &material,
        engagement,
        limits: &limits,
    })
}

/// The rates of an M8 x 1.25 tap on a spindle of 6000 rpm at its slowest and a feed down of 500 mm/min: it is fed
/// 7500 mm/min at its slowest turns (6000 x 1.25).
fn tapped_too_fast() -> Result<CuttingPlan, CuttingRefusal> {
    let cutter = CutterShape::Tap(TapSize {
        diameter: Length::mm(8.0),
        pitch: Length::mm(1.25),
        hand: qymcad_curve2::thread::Hand::Right,
        flute_length: Length::mm(22.0),
        flutes: 3,
    });
    let material = wood(SpindleIntent::Fixed { rpm: 600.0 })
        .into_iter()
        .map(|row| MaterialCutting { class: CutterClass::Tap, ..row })
        .collect::<Vec<_>>();
    let engagement = Engagement { step_down: Length::mm(4.0), step_over: Length::mm(8.0) };
    let limits = MachineLimits {
        spindle: qymcad_toolpath::SpindleLimits::Range { min: 6000.0, max: 24_000.0 },
        feed_z: Some(500.0),
        ..MachineLimits::UNKNOWN
    };
    cutting_rates(CuttingAsk {
        cutter: &ToolRecord::of(cutter, CutterMaterial::Carbide),
        material: &material,
        engagement,
        limits: &limits,
    })
}

/// The rates of a drill in [`wood`], which holds data for end mills alone.
fn drilled() -> Result<CuttingPlan, CuttingRefusal> {
    let cutter = CutterShape::Drill(DrillSize {
        size: TwistDrillSize {
            diameter: Length::mm(5.0),
            tip_angle: Angle::degrees(118.0),
            flute_length: Length::mm(40.0),
        },
        flutes: 2,
    });
    let material = wood(SpindleIntent::Fixed { rpm: 1000.0 });
    let engagement = Engagement { step_down: Length::mm(1.0), step_over: Length::mm(5.0) };
    let limits = MachineLimits::UNKNOWN;
    cutting_rates(CuttingAsk {
        cutter: &ToolRecord::of(cutter, CutterMaterial::Carbide),
        material: &material,
        engagement,
        limits: &limits,
    })
}

/// The refusals of the sizes of a cutter and of its rates, one input each.
fn cutter_cases() -> Vec<Reached> {
    let ball = CutterShape::BallEnd(round());
    let bit = CutterShape::VBit(kit::cone(60.0));
    vec![
        Reached { said: refused(bit.end_mill()), key: "toolpath-not-end-mill", tone: Tone::Refusal },
        Reached { said: refused(ball.twist_drill()), key: "toolpath-not-twist-drill", tone: Tone::Refusal },
        Reached {
            said: refused(sized(CutterShape::BullNose(BullNoseSize { size: round(), corner: Length::mm(4.0) }))),
            key: "toolpath-corner-past-radius",
            tone: Tone::Refusal,
        },
        Reached {
            said: refused(sized(CutterShape::VBit(ConeSize { included: Angle::degrees(0.0), ..kit::cone(60.0) }))),
            key: "toolpath-included-angle-out-of-range",
            tone: Tone::Refusal,
        },
        Reached {
            said: refused(sized(CutterShape::VBit(ConeSize { tip: Length::mm(-1.0), ..kit::cone(60.0) }))),
            key: "toolpath-tip-past-diameter",
            tone: Tone::Refusal,
        },
        Reached {
            said: refused(rates(SpindleIntent::ShareOfMax { share: 0.5 }, 1.0)),
            key: "toolpath-no-spindle-max",
            tone: Tone::Refusal,
        },
        Reached {
            said: refused(rates(SpindleIntent::Fixed { rpm: 1000.0 }, 0.0)),
            key: "toolpath-rates-not-positive",
            tone: Tone::Refusal,
        },
        Reached { said: refused(drilled()), key: "toolpath-no-cutting-data", tone: Tone::Refusal },
        Reached { said: refused(tapped_too_fast()), key: "toolpath-tap-past-feed", tone: Tone::Refusal },
        Reached { said: refused(ball.cone()), key: "toolpath-not-cone", tone: Tone::Refusal },
        Reached {
            said: refused(kit::cone(60.0).chamfer(ChamferAsk { width: Length::mm(0.0), tip_offset: Length::mm(0.0) })),
            key: "toolpath-chamfer-not-positive",
            tone: Tone::Refusal,
        },
        Reached {
            said: refused(kit::cone(60.0).chamfer(ChamferAsk { width: Length::mm(1.0), tip_offset: Length::mm(-0.1) })),
            key: "toolpath-tip-offset-below-zero",
            tone: Tone::Refusal,
        },
    ]
}

/// The refusals of a V-carving: no region, a floor of a metre a cone of 60 deg clears in more rings than are taken.
/// `CarveRefusal::TooManyPlaces` no region a person draws reaches: walls of a hundred metres.
fn carve_cases() -> Vec<Reached> {
    let carved = |regions: &[Region<usize>]| {
        let heights =
            Heights::new(HeightsSpec { clearance: 10.0, retract: 3.0, top: 0.0, bottom: -1.0 }).expect("heights");
        let step_down = StepDown::new(Length::mm(1.0)).expect("a step");
        VCarveJob { regions, cone: kit::cone(60.0), heights, step_down, feeds: feeds() }.toolpath()
    };
    let wide = [Region { outer: square(1000.0), holes: Vec::new() }];
    vec![
        Reached { said: refused(carved(&[])), key: "toolpath-carve-no-regions", tone: Tone::Refusal },
        Reached { said: refused(carved(&wide)), key: "toolpath-carve-floor-too-wide", tone: Tone::Refusal },
    ]
}

/// The refusals of a thread milling whose cutter ends 2 mm under its teeth, in a hole as deep, and on a rod thinner
/// than its thread.
fn thread_cases() -> Vec<Reached> {
    let origin = Point2 { x: 0.0, y: 0.0 };
    let size = ThreadMillSize {
        diameter: Length::mm(6.0),
        included: Angle::degrees(60.0),
        form: ThreadMillForm::SinglePoint,
        flute_length: Length::mm(18.0),
        flutes: 3,
        tip: Length::mm(2.0),
    };
    let major = Length::mm(10.0);
    let threads = [ThreadAt {
        side: ThreadSide::Internal,
        centre: origin,
        tips: major,
        blank: Length::mm(8.5),
        top: 0.0,
        bottom: -2.0,
    }];
    let job = ThreadMillJob {
        threads: &threads,
        tool: ThreadMill::new(size).expect("a thread mill"),
        pitch: Length::mm(1.5),
        hand: qymcad_curve2::thread::Hand::Right,
        direction: Direction::Climb,
        spindle: SpindleTurn::Clockwise,
        passes: 1,
        levels: HoleLevels { clearance: 10.0, retract: 2.0, feeds: feeds(), from: origin },
    };
    // a thread of 10 at its roots on a rod of 8.5
    let on_rod = [ThreadAt { side: ThreadSide::External, bottom: -5.0, ..threads[0] }];
    let thin = ThreadMillJob { threads: &on_rod, ..job };
    vec![
        Reached { said: refused(job.toolpath()), key: "toolpath-thread-tip-fills-hole", tone: Tone::Refusal },
        Reached { said: refused(thin.toolpath()), key: "toolpath-thread-rod-too-thin", tone: Tone::Refusal },
    ]
}

/// The refusals of a boring of more turns than one goes down in: a pitch far too fine for one hole, and thirty holes
/// of a thousand turns each, the bound being of the whole boring.
fn bore_cases() -> Vec<Reached> {
    let hole = |x: f64| RoundAt {
        centre: Point2 { x, y: 0.0 },
        radius: Length::mm(10.0),
        top: 0.0,
        bottom: -10.0,
        end: RoundEnd::Through,
    };
    let row: Vec<RoundAt> = (0..30).map(|at| hole(30.0 * f64::from(at))).collect();
    let bored = |holes: &[RoundAt], pitch: f64| {
        let job = BoreJob {
            holes,
            tool: kit::mill_rounded(0.0),
            pitch: Length::mm(pitch),
            clear: BoreClear::Wall,
            direction: Direction::Climb,
            spindle: SpindleTurn::Clockwise,
            finish: None,
            levels: HoleLevels { clearance: 10.0, retract: 2.0, feeds: feeds(), from: Point2 { x: 0.0, y: 0.0 } },
        };
        job.toolpath()
    };
    assert!(bored(&row[..1], 0.01).is_ok(), "a hole of a thousand turns is bored");
    let too_many = |holes: &[RoundAt], pitch: f64| Reached {
        said: refused(bored(holes, pitch)),
        key: "toolpath-bore-too-many-turns",
        tone: Tone::Refusal,
    };
    vec![too_many(&row[..1], 1e-4), too_many(&row, 0.01)]
}

/// The input refusals, one input each.
fn input_cases() -> Vec<Reached> {
    let mill = |diameter: f64, flutes: u32, flute_length: f64| {
        EndMill::new(FlatEndMillSize { diameter: Length::mm(diameter), flutes, flute_length: Length::mm(flute_length) })
    };
    let step = |mm: f64| StepDown::new(Length::mm(mm));
    let deep = Heights::new(HeightsSpec { clearance: 10.0, retract: 3.0, top: 0.0, bottom: -200.0 }).expect("heights");
    vec![
        Reached {
            said: refused(Heights::new(HeightsSpec { clearance: f64::NAN, retract: 3.0, top: 0.0, bottom: -1.0 })),
            key: "toolpath-not-finite",
            tone: Tone::Refusal,
        },
        Reached { said: refused(Feed::new(0.0)), key: "toolpath-feed-not-positive", tone: Tone::Refusal },
        Reached { said: refused(SpindleSpeed::new(-1.0)), key: "toolpath-speed-not-positive", tone: Tone::Refusal },
        Reached { said: refused(mill(0.0, 2, 10.0)), key: "toolpath-diameter-not-positive", tone: Tone::Refusal },
        Reached { said: refused(mill(6.0, 0, 10.0)), key: "toolpath-no-flutes", tone: Tone::Refusal },
        Reached { said: refused(mill(6.0, 2, 0.0)), key: "toolpath-flute-length-not-positive", tone: Tone::Refusal },
        Reached { said: refused(ToolNumber::new(0)), key: "toolpath-tool-number-zero", tone: Tone::Refusal },
        Reached {
            said: refused(ToolNumber::new(ToolNumber::MOST + 1)),
            key: "toolpath-tool-number-past-most",
            tone: Tone::Refusal,
        },
        Reached { said: refused(step(0.0)), key: "toolpath-step-down-not-positive", tone: Tone::Refusal },
        Reached {
            said: refused(TwistDrill::new(TwistDrillSize {
                diameter: Length::mm(5.0),
                tip_angle: Angle::degrees(180.0),
                flute_length: Length::mm(30.0),
            })),
            key: "toolpath-tip-angle-out-of-range",
            tone: Tone::Refusal,
        },
        Reached {
            said: refused(Stepover::new(Length::mm(0.0))),
            key: "toolpath-stepover-not-positive",
            tone: Tone::Refusal,
        },
        Reached {
            said: refused(Stepover::new(Length::mm(3.5)).and_then(|stepover| stepover.fits(kit::mill_6()))),
            key: "toolpath-stepover-past-ring",
            tone: Tone::Refusal,
        },
        Reached { said: refused(Dwell::new(Duration::ZERO)), key: "toolpath-dwell-zero", tone: Tone::Refusal },
        Reached {
            said: refused(deep.levels(step(0.001).expect("a step"))),
            key: "toolpath-too-many-passes",
            tone: Tone::Refusal,
        },
        Reached {
            said: refused(DrillCycle::new(DrillSpec { holes: Vec::new(), ..one_hole() })),
            key: "toolpath-no-holes",
            tone: Tone::Refusal,
        },
        Reached {
            said: refused(DrillCycle::new(DrillSpec { retract: -5.0, ..one_hole() })),
            key: "toolpath-drill-retract-not-above-bottom",
            tone: Tone::Refusal,
        },
        Reached {
            said: refused(DrillCycle::new(DrillSpec { start: 1.0, ..one_hole() })),
            key: "toolpath-drill-start-below-retract",
            tone: Tone::Refusal,
        },
        Reached {
            said: refused(DrillCycle::new(DrillSpec { peck: Peck::Steps { step: Length::mm(0.0) }, ..one_hole() })),
            key: "toolpath-peck-not-positive",
            tone: Tone::Refusal,
        },
        Reached {
            said: refused(DrillCycle::new(DrillSpec { peck: Peck::Steps { step: Length::mm(1e-4) }, ..one_hole() })),
            key: "toolpath-too-many-passes",
            tone: Tone::Refusal,
        },
    ]
}

/// The refusals of the heights out of their order, one input each.
fn height_cases() -> Vec<Reached> {
    vec![
        Reached {
            said: refused(Heights::new(HeightsSpec { clearance: 2.0, retract: 3.0, top: 0.0, bottom: -1.0 })),
            key: "toolpath-clearance-below-retract",
            tone: Tone::Refusal,
        },
        Reached {
            said: refused(Heights::new(HeightsSpec { clearance: 10.0, retract: 0.0, top: 0.0, bottom: -1.0 })),
            key: "toolpath-retract-not-above-top",
            tone: Tone::Refusal,
        },
        Reached {
            said: refused(kit::heights().feeding_from(4.0)),
            key: "toolpath-feed-above-retract",
            tone: Tone::Refusal,
        },
        Reached {
            said: refused(kit::heights().feeding_from(0.0)),
            key: "toolpath-feed-not-above-top",
            tone: Tone::Refusal,
        },
        Reached {
            said: refused(kit::heights().feeding_from(f64::NAN)),
            key: "toolpath-not-finite",
            tone: Tone::Refusal,
        },
        Reached {
            said: refused(Heights::new(HeightsSpec { clearance: 10.0, retract: 3.0, top: 0.0, bottom: 0.0 })),
            key: "toolpath-bottom-not-below-top",
            tone: Tone::Refusal,
        },
    ]
}

/// The refusals of the way in and out, one input each.
fn entry_cases() -> Vec<Reached> {
    vec![
        Reached {
            said: refused(LeadSize::new(Length::mm(2000.0))),
            key: "toolpath-lead-out-of-range",
            tone: Tone::Refusal,
        },
        Reached {
            said: refused(EntrySlope::new(Angle::degrees(60.0))),
            key: "toolpath-slope-out-of-range",
            tone: Tone::Refusal,
        },
        Reached {
            said: refused(HelixEntry::new(Length::mm(0.0), EntrySlope::DEFAULT)),
            key: "toolpath-helix-out-of-range",
            tone: Tone::Refusal,
        },
        Reached {
            said: refused(RunOut::new(Length::mm(-1.0))),
            key: "toolpath-run-out-out-of-range",
            tone: Tone::Refusal,
        },
    ]
}

/// The move refusals, one input each.
fn move_cases() -> Vec<Reached> {
    let at = |x: f64, y: f64| Point3 { x, y, z: 0.0 };
    let arc_to = |to: Point3, centre: Point2| Motion::Arc {
        arc: ArcTo { to, centre, turn: Winding::CounterClockwise },
        feed: FeedRef::Cut,
    };
    let fed_from_nowhere = {
        let mut writer = ToolpathWriter::new(feeds());
        writer.push(Move::new(MoveKind::Cut, Motion::Line { to: at(1.0, 0.0), feed: FeedRef::Cut }).expect("a move"))
    };
    let from_origin = |motion: Motion| {
        let mut writer = ToolpathWriter::new(feeds());
        writer.push(Move::new(MoveKind::Rapid, Motion::Rapid { to: at(1.0, 0.0) }).expect("a move")).expect("taken");
        writer.push(Move::new(MoveKind::Cut, motion).expect("a move"))
    };
    vec![
        Reached {
            said: refused(Move::new(MoveKind::Rapid, Motion::Rapid { to: at(f64::INFINITY, 0.0) })),
            key: "toolpath-move-not-finite",
            tone: Tone::Error,
        },
        Reached {
            said: refused(Move::new(MoveKind::Plunge, arc_to(at(0.0, 1.0), Point2 { x: 0.0, y: 0.0 }))),
            key: "toolpath-move-kind-and-motion",
            tone: Tone::Error,
        },
        Reached { said: refused(fed_from_nowhere), key: "toolpath-move-fed-from-nowhere", tone: Tone::Error },
        Reached {
            said: refused(from_origin(arc_to(at(1.0, 0.0), Point2 { x: 0.0, y: 0.0 }))),
            key: "toolpath-move-whole-turn",
            tone: Tone::Error,
        },
        Reached {
            said: refused(from_origin(arc_to(at(0.0, 2.0), Point2 { x: 0.0, y: 0.0 }))),
            key: "toolpath-move-arc-off-circle",
            tone: Tone::Error,
        },
    ]
}

/// The program refusals, one input each.
fn program_cases() -> Vec<Reached> {
    let spindle_on = Spindle::On { speed: SpindleSpeed::new(12_000.0).expect("a speed"), turn: SpindleTurn::Clockwise };
    let no_tool = ProgramWriter::new().spindle(spindle_on);
    let spindle_off = {
        let mut writer = ProgramWriter::new();
        writer.tool_change(ToolChange {
            number: ToolNumber::new(1).expect("a number"),
            about: DisplayName::Given("6 mm end mill".into()),
            diameter: ToolDiameter::new(Length::mm(6.0)).expect("6 mm"),
        });
        writer.drill(DrillCycle::new(one_hole()).expect("a cycle"), feeds())
    };
    vec![
        Reached { said: refused(no_tool), key: "toolpath-program-no-tool", tone: Tone::Refusal },
        Reached { said: refused(spindle_off), key: "toolpath-program-spindle-off", tone: Tone::Refusal },
    ]
}

/// The profile refusals, one input each.
fn profile_cases() -> Vec<Reached> {
    let none: [Contour<usize>; 0] = [];
    let small = [circle(Point2 { x: 0.0, y: 0.0 }, 2.0)];
    let open = [open_ell()];
    let block = [square(30.0)];
    let arc = Lead::Arc(LeadSize::new(Length::mm(1.0)).expect("a lead"));
    let long = Lead::Straight(LeadSize::new(Length::mm(25.0)).expect("a lead"));
    let shallow_tool =
        EndMill::new(FlatEndMillSize { diameter: Length::mm(6.0), flutes: 2, flute_length: Length::mm(5.0) })
            .expect("a mill");
    let with = |chains: &[Contour<usize>], side: Side, leads: Leads| {
        job(&sided(chains, side), Direction::Climb, leads).toolpath()
    };
    let laid = sided(&block, Side::On);
    let mut stocked_on = job(&laid, Direction::Climb, direct());
    stocked_on.stock_to_leave = Length::mm(0.5);
    let laid = sided(&block, Side::Outside);
    let mut eaten = job(&laid, Direction::Climb, direct());
    eaten.stock_to_leave = Length::mm(-3.0);
    let laid = sided(&block, Side::Outside);
    let mut unknown = job(&laid, Direction::Climb, direct());
    unknown.stock_to_leave = Length::mm(f64::NAN);
    let laid = sided(&block, Side::Outside);
    let mut shallow = job(&laid, Direction::Climb, direct());
    shallow.tool = shallow_tool;
    let laid = sided(&block, Side::Outside);
    let mut fine = job(&laid, Direction::Climb, direct());
    fine.heights =
        Heights::new(HeightsSpec { clearance: 10.0, retract: 3.0, top: 0.0, bottom: -19.0 }).expect("heights");
    fine.step_down = StepDown::new(Length::mm(0.001)).expect("a step");
    let helix = HelixEntry::new(Length::mm(20.0), EntrySlope::DEFAULT).expect("a helix");
    let on = sided(&block, Side::On);
    let inside = sided(&block, Side::Inside);
    let wound = |side| {
        let laid = if side == Side::On { &on } else { &inside };
        ProfileJob { entry: Entry::Helix(helix), ..job(laid, Direction::Climb, direct()) }
    };
    vec![
        Reached {
            said: refused(with(&none, Side::Outside, direct())),
            key: "toolpath-profile-no-chains",
            tone: Tone::Refusal,
        },
        Reached {
            said: refused(with(&open, Side::Inside, direct())),
            key: "toolpath-profile-side-of-open-chain",
            tone: Tone::Refusal,
        },
        Reached {
            said: refused(with(&small, Side::Inside, direct())),
            key: "toolpath-profile-tool-too-big",
            tone: Tone::Refusal,
        },
        Reached {
            said: refused(stocked_on.toolpath()),
            key: "toolpath-profile-stock-on-centreline",
            tone: Tone::Refusal,
        },
        Reached { said: refused(eaten.toolpath()), key: "toolpath-stock-past-tool", tone: Tone::Refusal },
        Reached { said: refused(unknown.toolpath()), key: "toolpath-not-finite", tone: Tone::Refusal },
        Reached { said: refused(shallow.toolpath()), key: "toolpath-deeper-than-flutes", tone: Tone::Refusal },
        Reached {
            said: refused(with(&block, Side::On, Leads { lead_in: arc, lead_out: Lead::Direct })),
            key: "toolpath-profile-lead-on-centreline",
            tone: Tone::Refusal,
        },
        Reached {
            said: refused(with(&block, Side::Inside, Leads { lead_in: Lead::Direct, lead_out: long })),
            key: "toolpath-profile-lead-hits-part",
            tone: Tone::Refusal,
        },
        Reached { said: refused(fine.toolpath()), key: "toolpath-too-many-passes", tone: Tone::Refusal },
        Reached {
            said: refused(wound(Side::On).toolpath()),
            key: "toolpath-profile-helix-on-centreline",
            tone: Tone::Refusal,
        },
        Reached {
            said: refused(wound(Side::Inside).toolpath()),
            key: "toolpath-profile-helix-hits-part",
            tone: Tone::Refusal,
        },
    ]
}

/// The refusals of a block of material: a box flat along Z, a cell of no length.
fn block_cases() -> Vec<Reached> {
    let whole = |height: f64, cell: f64| {
        let span = Span3 { min: Point3::ORIGIN, max: Point3 { x: 20.0, y: 10.0, z: height } };
        BlockLeft::whole(BlockAsk { span, cell: Length::mm(cell) })
    };
    vec![
        Reached { said: refused(whole(0.0, 1.0)), key: "toolpath-block-no-box", tone: Tone::Refusal },
        Reached { said: refused(whole(5.0, 0.0)), key: "toolpath-block-no-cell", tone: Tone::Error },
    ]
}

/// The refusals of the values of a cut over a surface: a corner, a ridge, slopes and a depth out of their ranges, no
/// triangles to cut over.
fn surface_cases() -> Vec<Reached> {
    let slopes = |from: f64, to: f64| SlopeRange::new(SlopeEnds { from: Angle::degrees(from), to: Angle::degrees(to) });
    let refuses = |said: Box<dyn Said>, key: &'static str| Reached { said, key, tone: Tone::Refusal };
    vec![
        refuses(refused(JointAngle::of_corner(Angle::degrees(89.0))), "toolpath-corner-out-of-range"),
        refuses(refused(JointAngle::of_corner(Angle::degrees(176.0))), "toolpath-corner-out-of-range"),
        refuses(refused(Scallop::new(Length::mm(0.0))), "toolpath-scallop-out-of-range"),
        refuses(refused(slopes(30.0, 20.0)), "toolpath-slopes-out-of-range"),
        refuses(refused(slopes(-1.0, 20.0)), "toolpath-slopes-out-of-range"),
        refuses(refused(EngravedDepth::new(Length::mm(0.0))), "toolpath-engraved-depth-not-positive"),
        refuses(refused(Surface::of(&[])), "toolpath-surface-no-triangles"),
    ]
}

#[test]
fn every_refusal_is_reached_by_an_input_and_says_its_own_key() {
    let cases: Vec<Reached> = [
        input_cases(),
        height_cases(),
        entry_cases(),
        cutter_cases(),
        move_cases(),
        program_cases(),
        profile_cases(),
        block_cases(),
        carve_cases(),
        thread_cases(),
        bore_cases(),
        surface_cases(),
    ]
    .into_iter()
    .flatten()
    .collect();
    for case in cases {
        let phrase = case.said.phrase();
        assert_eq!(phrase.key.text(), case.key, "the key of {phrase:?}");
        assert_eq!(case.said.tone(), case.tone, "the tone of {}", case.key);
    }
}

#[test]
fn a_profile_refusal_is_the_one_asked_not_merely_some_refusal() {
    let small = [circle(Point2 { x: 0.0, y: 0.0 }, 2.0)];
    let refused = job(&sided(&small, Side::Inside), Direction::Climb, direct()).toolpath();
    assert_eq!(refused, Err(ProfileRefusal::ToolTooBig { chain: 0, diameter: Length::mm(6.0) }));
    let block = [square(30.0)];
    let long = Lead::Straight(LeadSize::new(Length::mm(25.0)).expect("a lead"));
    let refused =
        job(&sided(&block, Side::Inside), Direction::Climb, Leads { lead_in: Lead::Direct, lead_out: long }).toolpath();
    assert_eq!(refused, Err(ProfileRefusal::LeadHitsPart { chain: 0 }));
    let laid = sided(&block, Side::Outside);
    let mut unknown = job(&laid, Direction::Climb, direct());
    unknown.stock_to_leave = Length::mm(f64::NAN);
    assert_eq!(unknown.toolpath(), Err(ProfileRefusal::Input(InputRefusal::NotFinite)));
    let fed = ToolpathWriter::new(feeds())
        .push(Move::new(MoveKind::LeadIn, Motion::Line { to: Point3::ORIGIN, feed: FeedRef::Cut }).expect("a move"));
    assert_eq!(fed, Err(MoveRefusal::FedFromNowhere { kind: MoveKind::LeadIn }));
    assert_eq!(
        ProgramWriter::new().drill(DrillCycle::new(one_hole()).expect("a cycle"), feeds()),
        Err(ProgramRefusal::NoTool)
    );
}

#[test]
fn a_tool_diameter_is_taken_above_zero_and_refused_otherwise() {
    for bad in [0.0, -1.0, -0.0, f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
        let refused = ToolDiameter::new(Length::mm(bad));
        assert!(matches!(refused, Err(InputRefusal::DiameterNotPositive { .. })), "{bad} is refused");
    }
    for good in [1e-6, 0.5, 6.0, 1000.0] {
        assert_eq!(ToolDiameter::new(Length::mm(good)).map(|d| d.length().mm), Ok(good), "{good} is kept as given");
    }
}

#[test]
fn a_drill_goes_down_each_hole_in_the_fewest_strokes_that_reach_the_bottom() {
    let whole = DrillCycle::new(one_hole()).expect("a cycle");
    assert_eq!(whole.strokes(), 1, "one stroke without pecks");
    // retract 3, bottom -5: 8 mm of pecks
    for step in [0.7, 1.0, 2.5, 3.0, 4.0, 8.0, 10.0] {
        let cycle =
            DrillCycle::new(DrillSpec { peck: Peck::Steps { step: Length::mm(step) }, ..one_hole() }).expect("a cycle");
        let strokes = f64::from(cycle.strokes());
        assert!(strokes * step >= 8.0, "peck {step}: {strokes} strokes reach the bottom");
        assert!((strokes - 1.0) * step < 8.0, "peck {step}: one stroke fewer would not, the count is the least");
    }
}
