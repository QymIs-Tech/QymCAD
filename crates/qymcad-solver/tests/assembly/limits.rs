//! A drive given past the limits of its slot - typed in a panel, worked out by a formula, or left there by a limit
//! changed afterwards - places the joint at the limit it passed and reads the limit: the solve clamps the drive before
//! it pins it. Reported behaviour: a slider limited to 0..50 mm and driven to 300 mm stood at 300 mm.

use qymcad_math::{Angle, Length, Placement};
use qymcad_solver::assembly::{
    Amount, Anchoring, AsmResult, AsmVerdict, Bounds, Drive, JointKind, Limits, SlotIndex, SlotReading, solve,
};

use crate::fixtures::{Assembly, Ends, anchor, request};

/// A joint of one kind driven in one slot past one of its limits, and what the slot must read.
struct Row {
    kind: JointKind,
    slot: SlotIndex,
    drive: Amount,
    bounds: Bounds,
    reads: Amount,
}

fn travel(mm: f64) -> Amount {
    Amount::Travel(Length::mm(mm))
}

fn turn(deg: f64) -> Amount {
    Amount::Turn(Angle::degrees(deg))
}

fn rows() -> Vec<Row> {
    vec![
        Row {
            kind: JointKind::Slider(qymcad_solver::assembly::AxisIndex::Z),
            slot: SlotIndex::Second,
            drive: travel(300.0),
            bounds: Bounds { low: Some(travel(0.0)), high: Some(travel(50.0)) },
            reads: travel(50.0),
        },
        Row {
            kind: JointKind::Slider(qymcad_solver::assembly::AxisIndex::Z),
            slot: SlotIndex::Second,
            drive: travel(-20.0),
            bounds: Bounds { low: Some(travel(0.0)), high: Some(travel(50.0)) },
            reads: travel(0.0),
        },
        Row {
            kind: JointKind::Revolute,
            slot: SlotIndex::First,
            drive: turn(120.0),
            bounds: Bounds { low: None, high: Some(turn(90.0)) },
            reads: turn(90.0),
        },
        Row {
            kind: JointKind::Cylindrical,
            slot: SlotIndex::Second,
            drive: travel(-35.0),
            bounds: Bounds { low: Some(travel(-10.0)), high: None },
            reads: travel(-10.0),
        },
        Row {
            kind: JointKind::Planar,
            slot: SlotIndex::Third,
            drive: travel(80.0),
            bounds: Bounds { low: Some(travel(-5.0)), high: Some(travel(5.0)) },
            reads: travel(5.0),
        },
        Row {
            kind: JointKind::Slider(qymcad_solver::assembly::AxisIndex::Z),
            slot: SlotIndex::Second,
            drive: travel(25.0),
            bounds: Bounds { low: Some(travel(0.0)), high: Some(travel(50.0)) },
            reads: travel(25.0),
        },
    ]
}

pub(crate) fn in_slot(slot: SlotIndex, amount: Amount) -> Drive {
    let mut drive = Drive::default();
    match slot {
        SlotIndex::First => drive.first = Some(amount),
        SlotIndex::Second => drive.second = Some(amount),
        SlotIndex::Third => drive.third = Some(amount),
    }
    drive
}

fn limited(slot: SlotIndex, bounds: Bounds) -> Limits {
    let mut limits = Limits::default();
    match slot {
        SlotIndex::First => limits.first = bounds,
        SlotIndex::Second => limits.second = bounds,
        SlotIndex::Third => limits.third = bounds,
    }
    limits
}

/// An amount the solve read and the amount a row wants.
#[derive(Clone, Copy)]
struct Compared {
    read: Amount,
    wanted: Amount,
}

/// How far apart the two amounts are, mm or deg; infinite for a turn against a travel.
fn apart(compared: Compared) -> f64 {
    match (compared.read, compared.wanted) {
        (Amount::Travel(a), Amount::Travel(b)) => (a.mm - b.mm).abs(),
        (Amount::Turn(a), Amount::Turn(b)) => (a.to_degrees() - b.to_degrees()).abs(),
        (Amount::Travel(_), Amount::Turn(_)) | (Amount::Turn(_), Amount::Travel(_)) => f64::INFINITY,
    }
}

#[test]
fn a_drive_past_the_limits_of_its_slot_stands_at_the_limit() {
    let mut failures = Vec::new();
    for row in rows() {
        let mut a = Assembly::new();
        let ground = a.body(Placement::IDENTITY, Anchoring::Grounded);
        let moving = a.body(Placement::IDENTITY, Anchoring::Free);
        let ends = Ends { first: anchor(ground, Placement::IDENTITY), second: anchor(moving, Placement::IDENTITY) };
        let mate = a.joint_driven(row.kind, ends, in_slot(row.slot, row.drive));
        if let Some(m) = a.problem.mates.iter_mut().find(|m| m.key == mate) {
            m.limits = limited(row.slot, row.bounds);
        }
        let solution = solve(&a.problem, &request(1));
        let verdict = solution.groups().first().map(|g| g.verdict);
        let AsmResult::Held { readings, .. } = solution.result() else {
            failures.push(format!("{:?} {:?}: not held, {verdict:?}", row.kind, row.slot));
            continue;
        };
        let read: Option<&SlotReading> = readings.iter().find(|r| r.slot.mate == mate && r.slot.slot == row.slot);
        match read {
            Some(r) if apart(Compared { read: r.value, wanted: row.reads }) < 1e-6 => {}
            other => failures.push(format!(
                "{:?} {:?} driven to {:?}: reads {:?}, the limit is {:?}",
                row.kind, row.slot, row.drive, other, row.reads
            )),
        }
        assert_eq!(verdict, Some(AsmVerdict::Held));
    }
    assert!(failures.is_empty(), "{failures:#?}");
}
