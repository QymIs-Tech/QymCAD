//! EVERY HOLE OF A DRILLING OF THE PART OF THIS TEST CRATE IS DRILLED AT ITS PLACE TO ITS BOTTOM: for every cycle,
//! return and bottom and the part turned about Z, each hole at its place from the zero, down to its bottom; a hole
//! standing aside, holes of two diameters, a drill wider than the hole and holes of an earlier copy refused, places of
//! a sketch never stale.

use proptest::prelude::*;
use qymcad_cam::{
    CamRefusal, CamTool, CycleBack, DrillBottom, DrillCycleKind, DrillInput, DrillRecord, HolesFrom, HolesTaken,
    OperationInput, OperationKind, OperationParts, PathWork, SketchSource, drill_cycles, operation_path,
};
use qymcad_math::{Angle, Bits128, Length, Placement, Point2, Rotation3, Unit3, Vec3, tol};

use super::{bottom_under, drill_of, drilling, holes, part_placed, section_placed, setup_of};

/// Every cycle, return and bottom - the hole's, or `depth` under each mouth - of the drilling of the holes, on the part
/// turned about Z by `turn`.
fn every_drilling_of_the_part(turn: Angle, depth: Length) -> Result<(), TestCaseError> {
    let placed = Placement { rotation: Rotation3::about(Unit3::Z, turn), shift: Vec3 { x: 30.0, y: -10.0, z: 0.0 } };
    let part = part_placed(placed);
    let setup = setup_of(placed);
    let cycles = [
        DrillCycleKind::Drill,
        DrillCycleKind::Dwell { seconds: 0.5 },
        DrillCycleKind::Peck { step: Length::mm(2.0) },
        DrillCycleKind::ChipBreak { step: Length::mm(2.0) },
    ];
    let bottoms = [drilling().heights.bottom, DrillBottom::Depth { depth }];
    for cycle in cycles {
        for back in [CycleBack::Clearance, CycleBack::Retract] {
            for bottom in bottoms {
                let mut record = DrillRecord { cycle, back, ..drilling() };
                record.heights.bottom = bottom;
                let what = format!("{cycle:?} {back:?} {bottom:?} {turn:?}");
                let drilled = drill_cycles(DrillInput { drill: &record, tool: &drill_of(6.0), setup, part: &part })
                    .map_err(|refused| TestCaseError::fail(format!("{what}: {refused:?}")))?;
                for hole in &record.holes.holes {
                    let world = placed.point(hole.top);
                    let at = Point2 { x: world.x - setup.zero.x, y: world.y - setup.zero.y };
                    let cycle = drilled
                        .cycles
                        .iter()
                        .find(|cycle| cycle.spec().holes.iter().any(|p| p.distance(at) <= tol::HELD.mm))
                        .ok_or_else(|| TestCaseError::fail(format!("{what}: a hole not drilled at its place")))?;
                    let mouth = world.z - setup.zero.z;
                    let bottom = match record.heights.bottom {
                        DrillBottom::Depth { depth } => mouth - depth.mm,
                        DrillBottom::HoleBottom | DrillBottom::TipThrough { .. } | DrillBottom::AcrossMouth { .. } => {
                            bottom_under(mouth, hole.end)
                        }
                    };
                    let spec = cycle.spec();
                    prop_assert!(
                        (spec.bottom - bottom).abs() <= tol::HELD.mm,
                        "{what}: bottom {} not {bottom}",
                        spec.bottom
                    );
                    let returns = match back {
                        CycleBack::Clearance => qymcad_toolpath::CycleReturn::Start,
                        CycleBack::Retract => qymcad_toolpath::CycleReturn::Retract,
                    };
                    prop_assert_eq!(spec.back, returns, "{}", what);
                    // 2 mm over the stock, which stands 5 mm over the holes with its top at the zero
                    prop_assert!((spec.retract - 2.0).abs() <= tol::HELD.mm, "{what}: retract {}", spec.retract);
                }
            }
        }
    }
    Ok(())
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(24))]

    #[test]
    fn every_hole_of_a_drilling_is_drilled_at_its_place_to_its_bottom_wherever_the_part_turns(
        turn in 0.0..360.0f64,
        depth in 0.5..9.0f64,
    ) {
        every_drilling_of_the_part(Angle::degrees(turn), Length::mm(depth))?;
    }
}

#[test]
fn a_hole_standing_aside_a_drill_wider_than_its_hole_and_holes_of_an_earlier_copy_are_refused() {
    let part = part_placed(Placement::IDENTITY);
    let section = section_placed(Placement::IDENTITY);
    let setup = setup_of(Placement::IDENTITY);
    let drill_with = |record: &DrillRecord, tool: &CamTool| {
        drill_cycles(DrillInput { drill: record, tool, setup, part: &part }).err()
    };
    let drill = |record: &DrillRecord| drill_with(record, &drill_of(6.0));
    // a hole along X, along Y, up +Z, or leaning a hair past the sameness of a way
    let lean = Vec3 { x: 0.02, y: 0.0, z: -1.0 }.unit().expect("a way");
    for down in [Unit3::X, Unit3::Y, Unit3::Z, lean] {
        let mut aside = drilling();
        aside.holes.holes[0].down = down;
        assert_eq!(drill(&aside), Some(CamRefusal::HoleNotAlongZ), "{down:?}");
    }
    let mut two = drilling();
    two.holes.holes[1].diameter = Length::mm(4.0);
    assert_eq!(drill(&two), Some(CamRefusal::HolesOfTwoDiameters));
    let wide = drill_with(&drilling(), &drill_of(8.0));
    assert_eq!(wide, Some(CamRefusal::DrillWiderThanHole { drill: Length::mm(8.0), hole: Length::mm(6.0) }));
    let stale = DrillRecord { holes: HolesTaken { from: HolesFrom::Copy { imports: 0 }, ..holes() }, ..drilling() };
    assert_eq!(drill(&stale), Some(CamRefusal::HolesNotOfCopy));
    // places of a sketch follow the part: no bringing in of it makes them stale
    let source = SketchSource { sketch: ron::from_str("1").expect("an id"), picks: Vec::new(), print: Bits128::of(0) };
    let drawn = DrillRecord { holes: HolesTaken { from: HolesFrom::Sketch(source), ..holes() }, ..drilling() };
    assert_eq!(drill(&drawn), None, "places of a sketch are refused");
    // the one door of the path of an operation takes a drilling and gives its cycles
    let kind = OperationKind::Drill(drilling());
    let input = OperationInput {
        kind: &kind,
        tool: &drill_of(6.0),
        setup,
        parts: &OperationParts::of(&section, &kind),
        turn: qymcad_toolpath::SpindleTurn::Clockwise,
        found: qymcad_cam::StockFound::AsSetup,
    };
    let path = operation_path(input, &|| false).expect("the path of the drilling");
    assert!(matches!(path.work, PathWork::Cycles(_)), "a drilling gives no cycles");
    assert!(!path.drawn(tol::SAG_MIN).is_empty(), "the drilling is not drawn");
}
