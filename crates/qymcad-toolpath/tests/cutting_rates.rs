//! THE FEEDS AND SPEEDS OF A CUTTER, over materials, diameters, engagements and machines: the feed is the turns times
//! the flutes times the chip per tooth, every rate within the machine and above zero; a cut half the diameter wide or
//! wider asks the chip of the material's table by how stiff the machine is, a narrower one a thicker chip, a deep one
//! a thinner; what the machine holds is said; the cutters refused by their sizes, a class with no data and a share of
//! no highest speed are refused by their causes. And every kind of cutter: its class, the jobs it serves, its sizes
//! checked.

use proptest::prelude::*;
use qymcad_math::{Angle, Length};
use qymcad_phrase::{Said, Tone};
use qymcad_toolpath::{
    BullNoseSize, ChipFlow, ChipLoadPoint, ConeSize, CutterClass, CutterMaterial, CutterShape, CutterUse, CuttingAsk,
    CuttingPlan, CuttingRefusal, CuttingRemark, DrillSize, Engagement, FaceMillSize, FlatEndMillSize, InputRefusal,
    MachineFrame, MachineLimits, MaterialCutting, MaterialProblem, RoundTipSize, SpindleIntent, SpindleLimits, TapSize,
    ThreadMillForm, ThreadMillSize, ToolBody, ToolRecord, TwistDrillSize, cutting_rates,
};

/// A flat end mill of `diameter` with `flutes`.
fn end_mill(diameter: f64, flutes: u32) -> CutterShape {
    CutterShape::FlatEnd(FlatEndMillSize { diameter: Length::mm(diameter), flutes, flute_length: Length::mm(20.0) })
}

/// A cutter of `shape` of carbide.
fn carbide(shape: CutterShape) -> ToolRecord {
    ToolRecord::of(shape, CutterMaterial::Carbide)
}

/// A table of the chip per tooth: 0.02-0.04 mm at 3 mm, 0.05-0.08 at 6, 0.08-0.12 at 12.
fn table() -> Vec<ChipLoadPoint> {
    vec![
        ChipLoadPoint { diameter: 3.0, low: 0.02, high: 0.04 },
        ChipLoadPoint { diameter: 6.0, low: 0.05, high: 0.08 },
        ChipLoadPoint { diameter: 12.0, low: 0.08, high: 0.12 },
    ]
}

/// The data of a material for carbide end mills asked as `spindle`.
fn material(spindle: SpindleIntent) -> Vec<MaterialCutting> {
    vec![MaterialCutting {
        class: CutterClass::EndMill,
        cutter: CutterMaterial::Carbide,
        spindle,
        chip_load: table(),
        plunge_share: 0.3,
        source: "a chart".to_owned(),
    }]
}

/// The machines the rates are held by: none described, a router of 8 000-24 000 rpm and 5 000 mm/min, a dial of steps.
fn machines() -> Vec<MachineLimits> {
    vec![
        MachineLimits::UNKNOWN,
        MachineLimits {
            spindle: SpindleLimits::Range { min: 8000.0, max: 24_000.0 },
            feed_xy: Some(5000.0),
            feed_z: Some(1000.0),
            frame: MachineFrame::Rigid,
        },
        MachineLimits {
            spindle: SpindleLimits::Steps { rpm: vec![5000.0, 10_000.0, 15_000.0, 20_000.0] },
            feed_xy: Some(3000.0),
            feed_z: None,
            frame: MachineFrame::Desktop,
        },
    ]
}

/// One case of the space: a cutter, a material, a cut, a machine.
#[derive(Clone, Debug)]
struct Case {
    diameter: f64,
    flutes: u32,
    spindle: SpindleIntent,
    share: f64,
    depth: f64,
    machine: usize,
}

fn cases() -> impl Strategy<Value = Case> {
    let spindle = prop_oneof![
        (100.0..600.0f64).prop_map(|metres_per_minute| SpindleIntent::Surface { metres_per_minute }),
        (0.3..1.0f64).prop_map(|share| SpindleIntent::Fixed { rpm: share * 20_000.0 }),
    ];
    // the diameters of the rows of the table among any others, so the chip of a row is read at its own diameter
    let diameter = prop_oneof![prop::sample::select(vec![3.0, 6.0, 12.0]), 1.0..20.0f64];
    (diameter, 1u32..5, spindle, 0.02..1.0f64, 0.1..3.0f64, 0usize..3).prop_map(
        |(diameter, flutes, spindle, share, depth, machine)| Case { diameter, flutes, spindle, share, depth, machine },
    )
}

/// The rates of `case`, checked against their laws.
fn holds(case: &Case) -> Result<(), TestCaseError> {
    let cutter = carbide(end_mill(case.diameter, case.flutes));
    let machines = machines();
    let limits = &machines[case.machine];
    let data = material(case.spindle);
    let engagement = Engagement {
        step_down: Length::mm(case.depth * case.diameter),
        step_over: Length::mm(case.share * case.diameter),
    };
    let ask = CuttingAsk { cutter: &cutter, material: &data, engagement, limits };
    let plan = cutting_rates(ask).map_err(|refused| TestCaseError::fail(format!("{refused:?}")))?;
    let flutes = f64::from(case.flutes);
    prop_assert!((plan.feed - plan.spindle * flutes * plan.chip_load).abs() <= 1e-9 * plan.feed, "vf is not n z fz");
    for number in [plan.spindle, plan.feed, plan.plunge, plan.chip_load] {
        prop_assert!(number.is_finite() && number > 0.0, "a rate not above zero: {plan:?}");
    }
    if let Some(most) = limits.feed_xy {
        prop_assert!(plan.feed <= most, "the feed {} past the machine's {most}", plan.feed);
    }
    if let Some(most) = limits.feed_z {
        prop_assert!(plan.plunge <= most, "the plunge {} past the machine's {most}", plan.plunge);
    }
    match &limits.spindle {
        SpindleLimits::Unknown => {}
        SpindleLimits::Range { min, max } => prop_assert!(plan.spindle >= *min && plan.spindle <= *max),
        SpindleLimits::Steps { rpm } => prop_assert!(rpm.contains(&plan.spindle), "not a step: {}", plan.spindle),
    }
    let held = plan.remarks.iter().any(|remark| matches!(remark, CuttingRemark::FeedHeld { .. }));
    let rubs = plan.remarks.iter().any(|remark| matches!(remark, CuttingRemark::ChipTooThin { .. }));
    // the chip asked at the cut's own width and depth never rubs: only a feed held thins it
    prop_assert!(held || !rubs, "a chip not held rubs: {plan:?}");
    // a feed held by no machine is the chip of the row at a full-width cut no deeper than the diameter
    let row = table().into_iter().find(|row| (row.diameter - case.diameter).abs() < 1e-12);
    if let Some(row) = row
        && !held
        && case.share >= 0.5
        && case.depth <= 1.0
    {
        let asked = match limits.frame {
            MachineFrame::Desktop => row.low + (row.high - row.low) / 4.0,
            MachineFrame::Rigid => row.high,
        };
        prop_assert!((plan.chip_load - asked).abs() < 1e-9, "the chip at {} mm is {}", row.diameter, plan.chip_load);
    }
    Ok(())
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(256))]

    #[test]
    fn every_rate_is_the_turns_times_the_flutes_times_the_chip_and_stays_within_the_machine(case in cases()) {
        holds(&case)?;
    }
}

#[test]
fn a_narrow_cut_asks_a_thicker_chip_a_deep_one_a_thinner_and_the_table_is_read_between_its_rows() {
    let cutter = carbide(end_mill(6.0, 2));
    let data = material(SpindleIntent::Fixed { rpm: 10_000.0 });
    let rate = |step_over: f64, step_down: f64| {
        let engagement = Engagement { step_down: Length::mm(step_down), step_over: Length::mm(step_over) };
        let limits = MachineLimits::UNKNOWN;
        let ask = CuttingAsk { cutter: &cutter, material: &data, engagement, limits: &limits };
        cutting_rates(ask).map(|plan| plan.chip_load).expect("rates")
    };
    let full = rate(3.0, 3.0);
    assert!(
        (full - 0.0575).abs() < 1e-12,
        "half the diameter wide: a quarter of the way from 0.05 to 0.08, not {full}"
    );
    assert!((rate(6.0, 3.0) - full).abs() < 1e-12, "a slot cuts the chip of the table");
    let narrow = rate(0.6, 3.0);
    let factor = 1.0 / (2.0 * (0.1f64 * 0.9).sqrt());
    assert!((narrow - full * factor).abs() < 1e-12, "a tenth of the diameter: x{factor}, not {}", narrow / full);
    assert!((rate(0.01, 3.0) - full * 3.0).abs() < 1e-12, "the thinning is held at 3");
    assert!((rate(3.0, 7.0) - full * 0.75).abs() < 1e-12, "past one diameter deep: 3/4");
    let deep = {
        let engagement = Engagement { step_down: Length::mm(13.0), step_over: Length::mm(3.0) };
        let limits = MachineLimits::UNKNOWN;
        let ask = CuttingAsk { cutter: &cutter, material: &data, engagement, limits: &limits };
        cutting_rates(ask).expect("rates").remarks
    };
    assert!(deep.is_empty(), "a deep cut thinned by the rule is not said to rub: {deep:?}");
    assert!((rate(3.0, 13.0) - full * 0.5).abs() < 1e-12, "past two: 1/2");
    let between = carbide(end_mill(9.0, 2));
    let engagement = Engagement { step_down: Length::mm(1.0), step_over: Length::mm(9.0) };
    let limits = MachineLimits::UNKNOWN;
    let ask = CuttingAsk { cutter: &between, material: &data, engagement, limits: &limits };
    let chip = cutting_rates(ask).expect("rates").chip_load;
    assert!((chip - 0.07375).abs() < 1e-12, "9 mm: a quarter of the way from 0.065 to 0.1, not {chip}");
}

#[test]
fn what_the_machine_holds_is_said_and_a_chip_held_thin_rubs() {
    let cutter = carbide(end_mill(6.0, 2));
    let data = material(SpindleIntent::ShareOfMax { share: 0.75 });
    let engagement = Engagement { step_down: Length::mm(3.0), step_over: Length::mm(3.0) };
    let slow = MachineLimits {
        spindle: SpindleLimits::Range { min: 8000.0, max: 24_000.0 },
        feed_xy: Some(1000.0),
        feed_z: None,
        frame: MachineFrame::Desktop,
    };
    let ask = CuttingAsk { cutter: &cutter, material: &data, engagement, limits: &slow };
    let plan = cutting_rates(ask).expect("rates");
    assert!((plan.spindle - 18_000.0).abs() < 1e-9, "3/4 of 24 000, not {}", plan.spindle);
    assert!((plan.feed - 1000.0).abs() < 1e-9, "held at 1 000, not {}", plan.feed);
    assert!(plan.remarks.contains(&CuttingRemark::FeedHeld { asked: 18_000.0 * 2.0 * 0.0575, held: 1000.0 }));
    assert!(
        plan.remarks.iter().any(|remark| matches!(remark, CuttingRemark::ChipTooThin { .. })),
        "a chip of {} under 0.05 is not said to rub",
        plan.chip_load
    );
    let dial = MachineLimits { spindle: SpindleLimits::Steps { rpm: vec![10_000.0, 16_000.0, 24_000.0] }, ..slow };
    let ask = CuttingAsk { limits: &dial, ..ask };
    let plan = cutting_rates(ask).expect("rates");
    assert_eq!(plan.spindle, 16_000.0, "the step not above 18 000");
    assert!(plan.remarks.contains(&CuttingRemark::SpindleHeld { asked: 18_000.0, held: 16_000.0 }));
}

#[test]
fn a_cutter_refused_by_its_sizes_a_class_with_no_data_and_a_share_of_no_highest_speed_are_refused_by_their_causes() {
    let data = material(SpindleIntent::ShareOfMax { share: 0.5 });
    let engagement = Engagement { step_down: Length::mm(1.0), step_over: Length::mm(1.0) };
    let limits = MachineLimits::UNKNOWN;
    let refused = |shape: &CutterShape, made_of: CutterMaterial| {
        let cutter = ToolRecord::of(*shape, made_of);
        cutting_rates(CuttingAsk { cutter: &cutter, material: &data, engagement, limits: &limits }).err()
    };
    assert_eq!(refused(&end_mill(6.0, 2), CutterMaterial::Carbide), Some(CuttingRefusal::NoSpindleMax));
    assert_eq!(
        refused(&end_mill(6.0, 2), CutterMaterial::Hss),
        Some(CuttingRefusal::NoCuttingData { class: CutterClass::EndMill })
    );
    assert_eq!(
        refused(&end_mill(6.0, 0), CutterMaterial::Carbide),
        Some(CuttingRefusal::Cutter(InputRefusal::NoFlutes))
    );
    let drill = CutterShape::Drill(DrillSize {
        size: TwistDrillSize {
            diameter: Length::mm(5.0),
            tip_angle: Angle::degrees(118.0),
            flute_length: Length::mm(40.0),
        },
        flutes: 2,
    });
    assert_eq!(
        refused(&drill, CutterMaterial::Carbide),
        Some(CuttingRefusal::NoCuttingData { class: CutterClass::Drill })
    );
    let flat = Engagement { step_down: Length::mm(0.0), step_over: Length::mm(1.0) };
    let ask = CuttingAsk { cutter: &carbide(end_mill(6.0, 2)), material: &data, engagement: flat, limits: &limits };
    assert_eq!(cutting_rates(ask).err(), Some(CuttingRefusal::NotPositive));
    // a table out of order, and none, are no data to read
    for rows in [
        vec![],
        vec![
            ChipLoadPoint { diameter: 6.0, low: 0.05, high: 0.08 },
            ChipLoadPoint { diameter: 3.0, low: 0.02, high: 0.04 },
        ],
    ] {
        let bad = vec![MaterialCutting {
            class: CutterClass::EndMill,
            cutter: CutterMaterial::Carbide,
            spindle: SpindleIntent::Fixed { rpm: 10_000.0 },
            chip_load: rows,
            plunge_share: 0.3,
            source: "a chart".to_owned(),
        }];
        let ask = CuttingAsk { cutter: &carbide(end_mill(6.0, 2)), material: &bad, engagement, limits: &limits };
        let refused = Some(CuttingRefusal::Material(MaterialProblem::Table { class: CutterClass::EndMill }));
        assert_eq!(cutting_rates(ask).err(), refused, "a table of no rising rows read");
    }
}

/// One kind of cutter with its class, the jobs it serves, and a size of it the check refuses.
struct Kind {
    shape: CutterShape,
    class: CutterClass,
    serves: Vec<CutterUse>,
    broken: CutterShape,
    refused: InputRefusal,
}

/// The cutters that mill: end mills, balls, bull noses, face mills and cones.
fn milling_kinds() -> Vec<Kind> {
    let round = RoundTipSize { diameter: Length::mm(6.0), flutes: 2, flute_length: Length::mm(20.0) };
    let face =
        FaceMillSize { diameter: Length::mm(50.0), inserts: 4, lead: Angle::degrees(45.0), depth: Length::mm(5.0) };
    let cone = ConeSize { diameter: Length::mm(6.0), included: Angle::degrees(60.0), tip: Length::mm(0.2), flutes: 2 };
    vec![
        Kind {
            shape: end_mill(6.0, 2),
            class: CutterClass::EndMill,
            serves: vec![CutterUse::Wall, CutterUse::Floor, CutterUse::Top, CutterUse::Engrave],
            broken: end_mill(0.0, 2),
            refused: InputRefusal::DiameterNotPositive { diameter: Length::mm(0.0) },
        },
        Kind {
            shape: CutterShape::BallEnd(round),
            class: CutterClass::Ball,
            serves: vec![CutterUse::Wall, CutterUse::Engrave],
            broken: CutterShape::BallEnd(RoundTipSize { flutes: 0, ..round }),
            refused: InputRefusal::NoFlutes,
        },
        Kind {
            shape: CutterShape::BullNose(BullNoseSize { size: round, corner: Length::mm(1.0) }),
            class: CutterClass::EndMill,
            serves: vec![CutterUse::Wall, CutterUse::Floor, CutterUse::Top, CutterUse::Engrave],
            broken: CutterShape::BullNose(BullNoseSize { size: round, corner: Length::mm(3.5) }),
            refused: InputRefusal::CornerPastRadius { corner: Length::mm(3.5), radius: Length::mm(3.0) },
        },
        Kind {
            shape: CutterShape::FaceMill(face),
            class: CutterClass::EndMill,
            serves: vec![CutterUse::Top],
            broken: CutterShape::FaceMill(FaceMillSize { lead: Angle::degrees(0.0), ..face }),
            refused: InputRefusal::FaceLeadOutOfRange { angle: Angle::degrees(0.0) },
        },
        Kind {
            shape: CutterShape::FaceMill(FaceMillSize { lead: Angle::degrees(90.0), ..face }),
            class: CutterClass::EndMill,
            serves: vec![CutterUse::Wall, CutterUse::Floor, CutterUse::Top],
            broken: CutterShape::FaceMill(FaceMillSize { lead: Angle::degrees(95.0), ..face }),
            refused: InputRefusal::FaceLeadOutOfRange { angle: Angle::degrees(95.0) },
        },
        Kind {
            shape: CutterShape::VBit(cone),
            class: CutterClass::Cone,
            serves: vec![CutterUse::Engrave, CutterUse::Flank],
            broken: CutterShape::VBit(ConeSize { included: Angle::degrees(180.0), ..cone }),
            refused: InputRefusal::IncludedAngleOutOfRange { angle: Angle::degrees(180.0) },
        },
        Kind {
            shape: CutterShape::Chamfer(cone),
            class: CutterClass::Cone,
            serves: vec![CutterUse::Engrave, CutterUse::Flank, CutterUse::Hole],
            broken: CutterShape::Chamfer(ConeSize { tip: Length::mm(6.0), ..cone }),
            refused: InputRefusal::TipPastDiameter { tip: Length::mm(6.0), diameter: Length::mm(6.0) },
        },
    ]
}

/// The cutters that go down a hole or round its wall: drills, spot drills, taps, reamers, counterbores, thread mills.
fn hole_kinds() -> Vec<Kind> {
    let drill = DrillSize {
        size: TwistDrillSize {
            diameter: Length::mm(5.0),
            tip_angle: Angle::degrees(118.0),
            flute_length: Length::mm(40.0),
        },
        flutes: 2,
    };
    let spot = ConeSize { diameter: Length::mm(10.0), included: Angle::degrees(90.0), tip: Length::mm(0.0), flutes: 3 };
    let tap = TapSize {
        diameter: Length::mm(8.0),
        pitch: Length::mm(1.25),
        hand: qymcad_curve2::thread::Hand::Right,
        flute_length: Length::mm(22.0),
        flutes: 3,
    };
    let straight = FlatEndMillSize { diameter: Length::mm(6.0), flutes: 6, flute_length: Length::mm(26.0) };
    let thread_mill = ThreadMillSize {
        diameter: Length::mm(6.0),
        included: Angle::degrees(60.0),
        form: ThreadMillForm::SinglePoint,
        flute_length: Length::mm(18.0),
        flutes: 3,
        tip: Length::mm(1.0),
    };
    vec![
        Kind {
            shape: CutterShape::Drill(drill),
            class: CutterClass::Drill,
            serves: vec![CutterUse::Hole],
            broken: CutterShape::Drill(DrillSize { flutes: 0, ..drill }),
            refused: InputRefusal::NoFlutes,
        },
        Kind {
            shape: CutterShape::Spot(spot),
            class: CutterClass::Drill,
            serves: vec![CutterUse::Hole],
            broken: CutterShape::Spot(ConeSize { included: Angle::degrees(0.0), ..spot }),
            refused: InputRefusal::IncludedAngleOutOfRange { angle: Angle::degrees(0.0) },
        },
        Kind {
            shape: CutterShape::Tap(tap),
            class: CutterClass::Tap,
            serves: vec![CutterUse::Hole],
            broken: CutterShape::Tap(TapSize { pitch: Length::mm(8.0), ..tap }),
            refused: InputRefusal::PitchOutOfRange { pitch: Length::mm(8.0), diameter: Length::mm(8.0) },
        },
        Kind {
            shape: CutterShape::Reamer(straight),
            class: CutterClass::Reamer,
            serves: vec![CutterUse::Hole],
            broken: CutterShape::Reamer(FlatEndMillSize { flutes: 0, ..straight }),
            refused: InputRefusal::NoFlutes,
        },
        Kind {
            shape: CutterShape::Counterbore(straight),
            class: CutterClass::Drill,
            serves: vec![CutterUse::Hole],
            broken: CutterShape::Counterbore(FlatEndMillSize { diameter: Length::mm(-1.0), ..straight }),
            refused: InputRefusal::DiameterNotPositive { diameter: Length::mm(-1.0) },
        },
        Kind {
            shape: CutterShape::ThreadMill(thread_mill),
            class: CutterClass::ThreadMill,
            serves: vec![CutterUse::Thread],
            broken: CutterShape::ThreadMill(ThreadMillSize {
                form: ThreadMillForm::MultiForm { pitch: Length::mm(1.0), rows: 0 },
                ..thread_mill
            }),
            refused: InputRefusal::NoRows,
        },
    ]
}

#[test]
fn every_kind_of_cutter_has_its_class_serves_its_jobs_and_has_its_sizes_checked() {
    let kinds = milling_kinds().into_iter().chain(hole_kinds());
    for kind in kinds {
        assert_eq!(kind.shape.class(), kind.class, "{:?}", kind.shape);
        let jobs = [
            CutterUse::Wall,
            CutterUse::Floor,
            CutterUse::Top,
            CutterUse::Engrave,
            CutterUse::Hole,
            CutterUse::Flank,
            CutterUse::Thread,
        ];
        for job in jobs {
            assert_eq!(kind.shape.serves(job), kind.serves.contains(&job), "{:?} for {job:?}", kind.shape);
        }
        assert_eq!(kind.shape.refused(), None, "{:?} refused", kind.shape);
        assert_eq!(kind.broken.refused(), Some(kind.refused), "{:?}", kind.broken);
        let milled = [CutterUse::Wall, CutterUse::Floor, CutterUse::Top].iter().any(|job| kind.serves.contains(job));
        assert_eq!(kind.shape.end_mill().is_ok(), milled, "{:?}", kind.shape);
        assert_eq!(kind.shape.hole_cutter().is_ok(), kind.serves.contains(&CutterUse::Hole), "{:?}", kind.shape);
        assert_eq!(kind.shape.thread_mill().is_ok(), kind.serves.contains(&CutterUse::Thread), "{:?}", kind.shape);
        assert_eq!(kind.shape.cone().is_ok(), kind.serves.contains(&CutterUse::Flank), "{:?}", kind.shape);
    }
}

/// The plan of `tool` in `material` on `limits`, cutting its whole width half its diameter deep.
fn planned(tool: &ToolRecord, material: &[MaterialCutting], limits: &MachineLimits) -> CuttingPlan {
    let across = tool.shape.diameter();
    let engagement = Engagement { step_down: Length::mm(across.mm / 2.0), step_over: across };
    cutting_rates(CuttingAsk { cutter: tool, material, engagement, limits }).expect("rates")
}

/// THE FLAT OF AN END MILL IS WHAT ITS CORNER LEAVES, and a bull nose rounded to its centre serves no floor, as a ball.
#[test]
fn the_flat_of_an_end_mill_is_what_its_corner_leaves() {
    let round = RoundTipSize { diameter: Length::mm(6.0), flutes: 2, flute_length: Length::mm(20.0) };
    let bull = |corner| CutterShape::BullNose(BullNoseSize { size: round, corner: Length::mm(corner) });
    let flat = |shape: CutterShape| shape.end_mill().expect("an end mill").flat_radius();
    assert_eq!(flat(end_mill(6.0, 2)), Length::mm(3.0));
    assert_eq!(flat(bull(1.0)), Length::mm(2.0));
    assert_eq!(flat(CutterShape::BallEnd(round)), Length::mm(0.0));
    assert!(bull(2.9).serves(CutterUse::Floor) && !bull(3.0).serves(CutterUse::Floor));
}

#[test]
fn a_spindle_too_fast_at_its_slowest_is_warned_of_and_one_too_slow_at_its_fastest_is_only_said() {
    let tool = carbide(end_mill(6.0, 2));
    let data = material(SpindleIntent::Fixed { rpm: 4000.0 });
    let turning =
        |min: f64, max: f64| MachineLimits { spindle: SpindleLimits::Range { min, max }, ..MachineLimits::UNKNOWN };
    let fast = planned(&tool, &data, &turning(10_000.0, 24_000.0)).remarks;
    assert_eq!(fast, vec![CuttingRemark::SpindleTooFast { asked: 4000.0, held: 10_000.0 }]);
    assert_eq!(fast[0].tone(), Tone::Warning, "a cutter that burns is not warned of");
    let slow = planned(&tool, &data, &turning(100.0, 3000.0)).remarks;
    assert_eq!(slow, vec![CuttingRemark::SpindleHeld { asked: 4000.0, held: 3000.0 }]);
    assert_eq!(slow[0].tone(), Tone::Info);
}

#[test]
fn a_cutter_thinner_than_the_table_takes_a_chip_in_proportion_and_a_drill_is_fed_by_the_turn() {
    let data = material(SpindleIntent::Fixed { rpm: 10_000.0 });
    let chip = |diameter| planned(&carbide(end_mill(diameter, 2)), &data, &MachineLimits::UNKNOWN).chip_load;
    assert!((chip(1.0) - chip(3.0) / 3.0).abs() < 1e-12, "1 mm takes {}, 3 mm {}", chip(1.0), chip(3.0));
    let size =
        TwistDrillSize { diameter: Length::mm(6.0), tip_angle: Angle::degrees(118.0), flute_length: Length::mm(40.0) };
    let drill = carbide(CutterShape::Drill(DrillSize { size, flutes: 2 }));
    let row = MaterialCutting { class: CutterClass::Drill, plunge_share: 1.0, ..data[0].clone() };
    let plan = planned(&drill, &[row], &MachineLimits::UNKNOWN);
    assert!((plan.feed - 10_000.0 * 0.0575).abs() < 1e-9, "fed by the tooth, not by the turn: {}", plan.feed);
    assert!((plan.plunge - plan.feed).abs() < 1e-9, "a drill plunges at its feed");
    // a drill goes down alone: the slow axis of the machine holds it, not the fast ones
    let limits = MachineLimits { feed_xy: Some(1500.0), feed_z: Some(200.0), ..MachineLimits::UNKNOWN };
    let row = MaterialCutting { class: CutterClass::Drill, plunge_share: 1.0, ..data[0].clone() };
    let held = planned(&drill, &[row], &limits);
    assert!((held.feed - 200.0).abs() < 1e-9, "a drill fed past the feed of Z: {}", held.feed);
    assert!(held.remarks.iter().any(|remark| matches!(remark, CuttingRemark::FeedHeld { .. })), "{:?}", held.remarks);
}

#[test]
fn a_thin_cutter_on_a_machine_of_no_known_speed_is_offered_the_top_of_a_router_and_that_is_said() {
    let data = material(SpindleIntent::Surface { metres_per_minute: 300.0 });
    let plan = |diameter| planned(&carbide(end_mill(diameter, 2)), &data, &MachineLimits::UNKNOWN);
    let assumed =
        |plan: &CuttingPlan| plan.remarks.iter().any(|remark| matches!(remark, CuttingRemark::SpindleAssumed { .. }));
    let thin = plan(1.0);
    assert!((thin.spindle - 24_000.0).abs() < 1e-9 && assumed(&thin), "{thin:?}");
    let wide = plan(6.0);
    assert!(wide.spindle < 24_000.0 && !assumed(&wide), "{wide:?}");
}

#[test]
fn a_class_with_no_row_of_its_own_is_rated_by_the_one_that_asks_no_less_of_it_and_compression_by_none() {
    let data = material(SpindleIntent::Fixed { rpm: 10_000.0 });
    let limits = MachineLimits::UNKNOWN;
    let mill = carbide(end_mill(6.0, 2));
    let single = carbide(end_mill(6.0, 1));
    assert_eq!(single.class(), CutterClass::SingleFlute);
    let chip = |tool: &ToolRecord| planned(tool, &data, &limits).chip_load;
    assert!((chip(&single) - chip(&mill)).abs() < 1e-12, "one flute with no row is not rated as an end mill");
    let packs = ToolRecord { chips: ChipFlow::Compression, ..mill };
    let engagement = Engagement { step_down: Length::mm(3.0), step_over: Length::mm(6.0) };
    let refused = cutting_rates(CuttingAsk { cutter: &packs, material: &data, engagement, limits: &limits }).err();
    assert_eq!(refused, Some(CuttingRefusal::NoCuttingData { class: CutterClass::Compression }));
}

#[test]
fn the_body_of_a_tool_is_checked_with_its_sizes() {
    let whole =
        ToolBody { shank: Some(Length::mm(6.0)), length: Some(Length::mm(50.0)), stickout: Some(Length::mm(30.0)) };
    let tool = |body| ToolRecord { body, ..carbide(end_mill(6.0, 2)) };
    assert_eq!(tool(whole).refused(), None);
    let none = Length::mm(0.0);
    for body in [
        ToolBody { shank: Some(none), ..whole },
        ToolBody { length: Some(none), ..whole },
        ToolBody { stickout: Some(none), ..whole },
    ] {
        assert_eq!(tool(body).refused(), Some(InputRefusal::BodyNotPositive { size: none }), "{body:?}");
    }
    let short = Length::mm(19.0);
    assert_eq!(
        tool(ToolBody { length: Some(short), ..whole }).refused(),
        Some(InputRefusal::ShorterThanFlutes { length: short, flute_length: Length::mm(20.0) })
    );
}

/// The rates of an M8 x 1.25 tap of carbide turned at a fixed 600 rpm, on `limits`.
fn tapped(limits: &MachineLimits) -> Result<CuttingPlan, CuttingRefusal> {
    let size = TapSize {
        diameter: Length::mm(8.0),
        pitch: Length::mm(1.25),
        hand: qymcad_curve2::thread::Hand::Right,
        flute_length: Length::mm(22.0),
        flutes: 3,
    };
    let row = MaterialCutting { class: CutterClass::Tap, ..material(SpindleIntent::Fixed { rpm: 600.0 })[0].clone() };
    let tool = carbide(CutterShape::Tap(size));
    let engagement = Engagement { step_down: Length::mm(4.0), step_over: Length::mm(8.0) };
    cutting_rates(CuttingAsk { cutter: &tool, material: &[row], engagement, limits })
}

/// A TAP GOES DOWN ONE PITCH A TURN ON EVERY MACHINE: as asked where the machine feeds that fast down, its turns
/// lowered to the fastest feed down where it does not, refused where even its slowest turns feed past it - over the
/// machines of no limit, a fast Z, a slow Z, a dial of steps and a spindle that will not turn slowly enough.
#[test]
fn a_tap_goes_down_one_pitch_a_turn_its_turns_lowered_to_the_feed_down_or_refused() {
    let limits = |spindle, feed_z| MachineLimits { spindle, feed_z, ..MachineLimits::UNKNOWN };
    let range = |min, max| SpindleLimits::Range { min, max };
    let steps = SpindleLimits::Steps { rpm: vec![200.0, 300.0, 1000.0] };
    let cases = [
        limits(SpindleLimits::Unknown, None),
        limits(range(100.0, 3000.0), Some(2000.0)),
        limits(range(100.0, 3000.0), Some(500.0)),
        limits(steps, Some(500.0)),
        limits(range(1000.0, 3000.0), Some(500.0)),
    ];
    for machine in &cases {
        match tapped(machine) {
            Ok(plan) => {
                let turn = plan.feed / plan.spindle;
                assert!((turn - 1.25).abs() < 1e-9, "{machine:?}: {turn} mm a turn, not the pitch");
                assert!((plan.chip_load - 1.25).abs() < 1e-9 && (plan.plunge - plan.feed).abs() < 1e-9, "{plan:?}");
                assert!(machine.feed_z.is_none_or(|most| plan.feed <= most + 1e-9), "{machine:?}: {plan:?}");
                let lowered = plan.spindle < 600.0;
                let said = plan.remarks.iter().any(|remark| matches!(remark, CuttingRemark::SpindleHeld { .. }));
                assert_eq!(lowered, said, "{machine:?}: the turns lowered unsaid or said unlowered: {plan:?}");
            }
            Err(refusal) => {
                assert_eq!(refusal, CuttingRefusal::TapPastFeed { pitch: Length::mm(1.25), most: 500.0 });
                assert_eq!(refusal.tone(), Tone::Refusal);
            }
        }
    }
    let as_asked = tapped(&cases[1]).expect("a fast Z");
    assert!((as_asked.spindle - 600.0).abs() < 1e-9, "turns lowered with no need: {as_asked:?}");
    assert!((tapped(&cases[2]).expect("a slow Z").spindle - 400.0).abs() < 1e-9, "not lowered to 500 / 1.25");
    assert!((tapped(&cases[3]).expect("a dial").spindle - 300.0).abs() < 1e-9, "not the step under 400");
    assert!(tapped(&cases[4]).is_err(), "a spindle of 1000 at its slowest feeds 1250 past 500 and is not refused");
}
