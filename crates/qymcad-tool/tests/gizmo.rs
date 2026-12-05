//! The move gizmo ([`qymcad_tool::MoveGizmo`]): six numbers in the order of the box - the shifts along X, Y, Z, then
//! the turns about them - an arrow for each shift and a ring for each turn, each driving its own field, snapped to the
//! steps of the workbench; every field in the one box, starting at zero; the handles stand at the frame's origin and
//! point along its axes as the frame is turned, by the right-hand rule (a quarter turn about Z takes X to Y, about X
//! takes Y to Z, about Y takes Z to X); 10 mm and a quarter turn are the typical steps.

use qymcad_doc::Axis3;
use qymcad_math::{Angle, Point3, Rotation3, Unit3};
use qymcad_ops::PlacementField;
use qymcad_tool::{
    Drives, FieldAnchor, FieldDefault, FieldValue, GizmoFrame, GizmoMoves, HandleKind, HandleSnap, MoveGizmo, Naming,
    Shown, TurnFields, gizmo_typical,
};

/// How far a direction of a handle may stand from the wanted one, per coordinate: a turn of a quarter is worked out
/// in floating point.
const WITHIN: f64 = 1e-9;

fn shift(axis: Axis3) -> PlacementField {
    PlacementField::Shift(axis)
}

fn turn(axis: Axis3) -> PlacementField {
    PlacementField::Turn(axis)
}

/// The six numbers in the order of the box.
fn order() -> [PlacementField; 6] {
    [shift(Axis3::X), shift(Axis3::Y), shift(Axis3::Z), turn(Axis3::X), turn(Axis3::Y), turn(Axis3::Z)]
}

#[test]
fn the_gizmo_has_an_arrow_for_each_shift_driving_its_field_and_a_ring_for_each_turn_turning_about_its_axis() {
    let gizmo = MoveGizmo::new().expect("the gizmo's keys");
    let numbers: Vec<PlacementField> = gizmo.numbers().iter().map(|one| one.number).collect();
    assert_eq!(numbers, order(), "the numbers stand otherwise in the box");
    let codes: Vec<&str> = gizmo.numbers().iter().map(|one| one.field.as_str()).collect();
    assert_eq!(codes, ["move-x", "move-y", "move-z", "turn-x", "turn-y", "turn-z"], "the codes of the fields");
    let handles = gizmo.handles();
    let mut faults = Vec::new();
    for (one, handle) in gizmo.numbers().iter().zip(&handles) {
        let kind = match one.number {
            PlacementField::Shift(_) => HandleKind::Arrow,
            PlacementField::Turn(_) => HandleKind::Ring,
        };
        if handle.kind != kind {
            faults.push(format!("{:?}: drawn as {:?}", one.number, handle.kind));
        }
        // an arrow moves its own field; a ring turns the three turns together about its own axis
        let field = |axis| gizmo.field(PlacementField::Turn(axis)).cloned().expect("a turn's field");
        let wanted = match one.number {
            PlacementField::Shift(_) => Drives::Field(one.field.clone()),
            PlacementField::Turn(about) => {
                Drives::Turn(TurnFields { x: field(Axis3::X), y: field(Axis3::Y), z: field(Axis3::Z), about })
            }
        };
        if handle.drives != wanted {
            faults.push(format!("{:?}: drives {:?}", one.number, handle.drives));
        }
        if handle.snap != HandleSnap::Stepped {
            faults.push(format!("{:?}: a drag of it does not snap to the steps", one.number));
        }
    }
    assert_eq!(handles.len(), 6, "a handle per number");
    // the gizmo within a plane holds one turn: its ring moves its own field
    let flat = MoveGizmo::in_plane().expect("the gizmo within a plane");
    for (one, handle) in flat.numbers().iter().zip(&flat.handles()) {
        if handle.drives != Drives::Field(one.field.clone()) {
            faults.push(format!("within a plane, {:?}: drives {:?}", one.number, handle.drives));
        }
    }
    // every field in the box, holding what the gizmo is told it holds before a number is given: zero for a move
    // counted from where the thing stands, the number read where it stands otherwise
    for default in [FieldDefault::Number(0.0), FieldDefault::Derived] {
        let moves = GizmoMoves {
            value: |_| FieldValue::Words,
            naming: Naming::Plain,
            shown: Shown::Always,
            default: default.clone(),
        };
        for field in gizmo.fields(&moves) {
            if field.anchor != FieldAnchor::InBox || field.default != default {
                faults.push(format!("{}: stands {:?} from {:?}", field.key.as_str(), field.anchor, field.default));
            }
        }
    }
    let typical: Vec<f64> = order().into_iter().map(gizmo_typical).collect();
    assert_eq!(typical, [10.0, 10.0, 10.0, 90.0, 90.0, 90.0], "the typical steps: 10 mm and a quarter turn");
    assert!(faults.is_empty(), "{}", faults.join("\n"));
}

/// A frame turned by a quarter about one axis, and where each axis of the world must point then.
struct TurnCase {
    about: Unit3,
    x: Unit3,
    y: Unit3,
    z: Unit3,
}

#[test]
fn the_handles_stand_at_the_frame_and_point_along_its_axes_turned_by_the_right_hand_rule() {
    let gizmo = MoveGizmo::new().expect("the gizmo's keys");
    let minus = Unit3::reversed;
    let cases = [
        TurnCase { about: Unit3::Z, x: Unit3::Y, y: minus(Unit3::X), z: Unit3::Z },
        TurnCase { about: Unit3::X, x: Unit3::X, y: Unit3::Z, z: minus(Unit3::Y) },
        TurnCase { about: Unit3::Y, x: minus(Unit3::Z), y: Unit3::Y, z: Unit3::X },
    ];
    let at = Point3 { x: 10.0, y: 20.0, z: 0.0 };
    let mut faults = Vec::new();
    for case in cases {
        let frame = GizmoFrame { at, axes: Rotation3::about(case.about, Angle::degrees(90.0)) };
        for (one, placed) in gizmo.numbers().iter().zip(gizmo.placed(frame)) {
            let axis = match one.number {
                PlacementField::Shift(axis) | PlacementField::Turn(axis) => axis,
            };
            let want = match axis {
                Axis3::X => case.x,
                Axis3::Y => case.y,
                Axis3::Z => case.z,
            };
            let (got, wanted) = (placed.dir.get(), want.get());
            let off = (got.x - wanted.x).abs() > WITHIN
                || (got.y - wanted.y).abs() > WITHIN
                || (got.z - wanted.z).abs() > WITHIN;
            if off || placed.at != at || placed.handle != one.handle {
                faults.push(format!(
                    "a quarter about {:?}: {:?} stands at {:?} along {got:?}, wanted along {wanted:?}",
                    case.about.get(),
                    one.number,
                    placed.at
                ));
            }
        }
    }
    assert!(faults.is_empty(), "{}", faults.join("\n"));
}
