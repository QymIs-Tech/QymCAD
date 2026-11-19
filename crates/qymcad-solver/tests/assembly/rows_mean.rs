//! THE ROWS OF A JOINT MEAN WHAT THEY SAY: a ball joint reads zero where its points meet and the miss, 2 mm, where they
//! stand 2 apart; the angle of a cylinder lying on a plane reads zero at the square it names and the angle off it
//! elsewhere; the distance of two cylinders' axes reads zero however far along the axis the second stands and -13
//! short of 20 at 7, and pushes the second out to exactly 12 without a travel along the axis; the number of rows of
//! a joint follows from its meaning; a grounded body has no unknown and each free one six.

use qymcad_math::{Length, Placement, Vec3};
use qymcad_solver::assembly::{
    Anchoring, AsmVerdict, BodyKey, Contact, JointKind, MateKey, Tangency, joint_rows, solve,
};

use crate::fixtures::{Assembly, Ends, anchor, at, poses, request, turn};

/// The values of the rows of `mate` in `assembly`, in their order.
fn rows_of(assembly: &Assembly, mate: MateKey) -> Vec<f64> {
    let rows = joint_rows(&assembly.problem);
    rows.values.iter().zip(&rows.owners).filter(|(_, owner)| **owner == mate).map(|(v, _)| *v).collect()
}

/// Where the anchor on the ground stands, and where the free body.
#[derive(Clone, Copy)]
struct Stood {
    anchor: Placement,
    body: Placement,
}

/// A grounded body at the origin and a free one, joined by `kind` at the anchor on the ground and the origin of the free
/// body.
struct Joined {
    assembly: Assembly,
    mate: MateKey,
}

fn joined(kind: JointKind, stood: Stood) -> Joined {
    let mut assembly = Assembly::new();
    let ground = assembly.body(Placement::IDENTITY, Anchoring::Grounded);
    let free = assembly.body(stood.body, Anchoring::Free);
    let mate =
        assembly.joint(kind, Ends { first: anchor(ground, stood.anchor), second: anchor(free, Placement::IDENTITY) });
    Joined { assembly, mate }
}

#[test]
fn the_rows_of_a_ball_joint_are_zero_where_its_points_meet_and_the_miss_elsewhere() {
    let three = at(Vec3 { x: 3.0, y: 0.0, z: 0.0 });
    let met = joined(JointKind::Ball, Stood { anchor: three, body: three });
    let met_rows = rows_of(&met.assembly, met.mate);
    assert!(!met_rows.is_empty() && met_rows.iter().all(|v| v.abs() < 1e-12), "the points meet: {met_rows:?}");
    let apart = joined(JointKind::Ball, Stood { anchor: three, body: at(Vec3 { x: 5.0, y: 0.0, z: 0.0 }) });
    let miss = rows_of(&apart.assembly, apart.mate).iter().map(|v| v.abs()).fold(0.0, f64::max);
    assert!((miss - 2.0).abs() < 1e-12, "the points stand 2 apart, the rows read a miss of {miss}");
}

#[test]
fn the_angle_of_a_cylinder_on_a_plane_reads_zero_at_the_square_and_the_angle_off_it_elsewhere() {
    let lying = JointKind::Tangent(Tangency { contact: Contact::CylinderOnPlane, distance: Length::mm(0.0) });
    let mut failures = Vec::new();
    for deg in [0.0_f64, 30.0, 90.0, 150.0] {
        let pose = Placement { rotation: turn(Vec3 { x: 1.0, y: 0.0, z: 0.0 }, deg.to_radians()), shift: Vec3::ZERO };
        let set = joined(lying, Stood { anchor: Placement::IDENTITY, body: pose });
        // the angle row comes first, then the place on the plane
        let angle = rows_of(&set.assembly, set.mate).first().copied();
        let want = (deg - 90.0).to_radians();
        if angle.is_none_or(|a| (a - want).abs() > 1e-12) {
            failures.push(format!("axes {deg} deg apart: the angle row reads {angle:?}, not {want}"));
        }
    }
    assert!(failures.is_empty(), "{failures:#?}");
}

/// Two cylinders whose axes stand `distance` apart, the second at `pose`.
fn cylinders(distance: f64, pose: Placement) -> Joined {
    let beside = JointKind::Tangent(Tangency { contact: Contact::CylinderOnCylinder, distance: Length::mm(distance) });
    joined(beside, Stood { anchor: Placement::IDENTITY, body: pose })
}

#[test]
fn the_distance_of_two_axes_ignores_how_far_along_and_reads_the_shortfall() {
    let mut failures = Vec::new();
    for along in [0.0, 20.0, -75.0] {
        let set = cylinders(7.0, at(Vec3 { x: 7.0, y: 0.0, z: along }));
        // the distance row comes last, after the rows that align the axes
        let row = rows_of(&set.assembly, set.mate).last().copied();
        if row.is_none_or(|r| r.abs() > 1e-12) {
            failures.push(format!("7 from the axis and {along} along it: the distance row reads {row:?}"));
        }
    }
    let short = cylinders(20.0, at(Vec3 { x: 7.0, y: 0.0, z: 0.0 }));
    let row = rows_of(&short.assembly, short.mate).last().copied();
    if row.is_none_or(|r| (r + 13.0).abs() > 1e-12) {
        failures.push(format!("7 from the axis, 20 asked: the distance row reads {row:?}, not -13"));
    }
    assert!(failures.is_empty(), "{failures:#?}");
}

#[test]
fn the_distance_of_two_axes_pushes_the_part_out_to_exactly_that_distance() {
    let set = cylinders(12.0, at(Vec3 { x: 30.0, y: 0.0, z: 5.0 }));
    let solution = solve(&set.assembly.problem, &request(1));
    assert_eq!(solution.groups()[0].verdict, AsmVerdict::Held, "the cylinders meet");
    let stands = poses(&solution)[1].shift;
    let from_axis = (stands.x * stands.x + stands.y * stands.y).sqrt();
    assert!((from_axis - 12.0).abs() < 1e-6, "the second stands {from_axis} from the axis, not 12");
    assert!((stands.z - 5.0).abs() < 1e-6, "nothing is asked along the axis, yet the second went to z = {}", stands.z);
}

#[test]
fn a_grounded_body_has_no_unknown_and_each_free_one_six() {
    let mut assembly = Assembly::new();
    let ground = assembly.body(Placement::IDENTITY, Anchoring::Grounded);
    let first = assembly.body(at(Vec3 { x: 10.0, y: 0.0, z: 0.0 }), Anchoring::Free);
    let second = assembly.body(at(Vec3 { x: 20.0, y: 0.0, z: 0.0 }), Anchoring::Free);
    let origin = |body: BodyKey| anchor(body, Placement::IDENTITY);
    let _hinge = assembly.joint(JointKind::Revolute, Ends { first: origin(ground), second: origin(first) });
    let _slide = assembly.joint(
        JointKind::Slider(qymcad_solver::assembly::AxisIndex::Z),
        Ends { first: origin(first), second: origin(second) },
    );
    let rows = joint_rows(&assembly.problem);
    let of = |body: BodyKey| rows.unknowns.iter().filter(|u| u.body == body).count();
    assert_eq!(rows.unknowns.len(), 12, "two free bodies are twelve unknowns");
    assert_eq!(of(ground), 0, "the grounded body has an unknown");
    assert_eq!([of(first), of(second)], [6, 6], "each free body is six unknowns");
}

/// A kind and the rows its meaning gives.
struct Meant {
    kind: JointKind,
    rows: usize,
}

/// THE NUMBER OF ROWS FOLLOWS FROM THE MEANING: a ball joint holds a point - three coordinates; a parallel joint a
/// direction - the whole difference of the axes, three, as two read a half turn as no miss; a cylinder on a plane
/// an angle and a distance, one each; a sphere on a plane and on a sphere one distance; two cylinders a direction
/// and a distance, four.
#[test]
fn the_number_of_rows_of_a_joint_follows_from_its_meaning() {
    let tangent = |contact: Contact| JointKind::Tangent(Tangency { contact, distance: Length::mm(1.0) });
    let table = [
        Meant { kind: JointKind::Ball, rows: 3 },
        Meant { kind: JointKind::Parallel, rows: 3 },
        Meant { kind: tangent(Contact::CylinderOnPlane), rows: 2 },
        Meant { kind: tangent(Contact::SphereOnPlane), rows: 1 },
        Meant { kind: tangent(Contact::SphereOnSphere), rows: 1 },
        Meant { kind: tangent(Contact::CylinderOnCylinder), rows: 4 },
    ];
    let mut failures = Vec::new();
    for Meant { kind, rows } in table {
        let set = joined(kind, Stood { anchor: Placement::IDENTITY, body: at(Vec3 { x: 3.0, y: 1.0, z: 2.0 }) });
        let got = rows_of(&set.assembly, set.mate).len();
        if got != rows {
            failures.push(format!("{kind:?}: {got} rows, its meaning gives {rows}"));
        }
    }
    assert!(failures.is_empty(), "{failures:#?}");
}
