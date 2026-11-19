//! Placements and rotations by their identities: composition is associative and acts as one move after the other,
//! the identity and the inverse undo, the stored rows read back, the rotation vector reads back, the nearest rotation
//! of a drifted matrix is a proper rotation near it, and a turn about a line keeps the line.

use proptest::prelude::{prop_assert, proptest};
use qymcad_math::{Angle, Matrix3, Placement, Point3, Rotation3, Vec3};

use crate::strategies::{axis_line, config, placement, point, rotation};

/// How far two answers of one move may stand apart, as a share of the sizes involved: the products of a few
/// rotations lose a few units of the last place each.
const ROUNDING: f64 = 1e-11;

/// The scale of a comparison: one, or the largest size it moves.
fn scale(sizes: &[f64]) -> f64 {
    sizes.iter().fold(1.0_f64, |most, size| most.max(size.abs()))
}

/// A value a check read and the value it should be.
#[derive(Clone, Copy)]
struct Pair<T> {
    got: T,
    want: T,
}

fn same_point(pair: Pair<Point3>, at: f64) -> bool {
    pair.got.distance(pair.want) <= ROUNDING * at
}

/// A matrix's distance from orthonormal with determinant one, the largest of its entries.
fn off_rotation(m: Matrix3) -> f64 {
    let gram = [
        m.x.dot(m.x) - 1.0,
        m.y.dot(m.y) - 1.0,
        m.z.dot(m.z) - 1.0,
        m.x.dot(m.y),
        m.y.dot(m.z),
        m.z.dot(m.x),
        m.determinant() - 1.0,
    ];
    gram.iter().fold(0.0_f64, |most, v| most.max(v.abs()))
}

/// Largest difference of two matrices' entries.
fn matrix_gap(pair: Pair<Matrix3>) -> f64 {
    let Pair { got: a, want: b } = pair;
    [(a.x - b.x).length(), (a.y - b.y).length(), (a.z - b.z).length()].iter().fold(0.0_f64, |m, v| m.max(*v))
}

proptest! {
    #![proptest_config(config())]

    #[test]
    fn a_composition_moves_a_point_as_one_move_after_the_other_and_groups_either_way(
        a in placement(), b in placement(), c in placement(), p in point(),
    ) {
        let at = scale(&[p.to_vec().length(), a.shift.length(), b.shift.length(), c.shift.length()]);
        let after = b.point(a.point(p));
        let composed = a.then(b).point(p);
        prop_assert!(same_point(Pair { got: composed, want: after }, at), "a then b moves p as b after a");
        let left = a.then(b).then(c);
        let right = a.then(b.then(c));
        prop_assert!(same_point(Pair { got: left.point(p), want: right.point(p) }, at), "then is associative");
    }

    #[test]
    fn the_identity_changes_nothing_and_the_inverse_undoes_a_placement(a in placement(), p in point()) {
        let at = scale(&[p.to_vec().length(), a.shift.length()]);
        let after_identity = a.then(Placement::IDENTITY).point(p);
        prop_assert!(same_point(Pair { got: after_identity, want: a.point(p) }, at), "identity after");
        let before_identity = Placement::IDENTITY.then(a).point(p);
        prop_assert!(same_point(Pair { got: before_identity, want: a.point(p) }, at), "identity before");
        let there_and_back = a.then(a.inverse()).point(p);
        prop_assert!(same_point(Pair { got: there_and_back, want: p }, at), "a then its inverse leaves p");
        let back_and_there = a.inverse().then(a).point(p);
        prop_assert!(same_point(Pair { got: back_and_there, want: p }, at), "the inverse then a leaves p");
        prop_assert!(off_rotation(a.inverse().rotation.matrix()) <= ROUNDING, "the inverse is a rotation");
    }

    #[test]
    fn a_placement_reads_back_from_its_stored_rows(a in placement(), p in point()) {
        let back = Placement::from_rows(a.rows());
        let at = scale(&[p.to_vec().length(), a.shift.length()]);
        prop_assert!(same_point(Pair { got: back.point(p), want: a.point(p) }, at), "the rows read back");
    }

    #[test]
    fn a_rotation_reads_back_from_its_rotation_vector(r in rotation()) {
        let w = r.vector();
        prop_assert!(w.length() <= core::f64::consts::PI + ROUNDING, "the vector is at most a half turn long");
        let back = Rotation3::of_vector(w);
        prop_assert!(matrix_gap(Pair { got: back.matrix(), want: r.matrix() }) <= 1e-9, "{w:?} rebuilds the rotation");
    }

    #[test]
    fn the_nearest_rotation_of_a_drifted_matrix_is_a_proper_rotation_beside_it(
        r in rotation(),
        drift in proptest::collection::vec(-1e-3..1e-3_f64, 9),
    ) {
        let m = r.matrix();
        let drifted = Matrix3 {
            x: m.x + Vec3 { x: drift[0], y: drift[1], z: drift[2] },
            y: m.y + Vec3 { x: drift[3], y: drift[4], z: drift[5] },
            z: m.z + Vec3 { x: drift[6], y: drift[7], z: drift[8] },
        };
        let repaired = Rotation3::nearest(drifted);
        prop_assert!(off_rotation(repaired.matrix()) <= ROUNDING * 10.0, "the repair is a proper rotation");
        let beside = matrix_gap(Pair { got: repaired.matrix(), want: m });
        prop_assert!(beside <= 1e-2, "the repair stands beside the rotation drifted");
        let itself = Rotation3::nearest(m).matrix();
        prop_assert!(matrix_gap(Pair { got: itself, want: m }) <= 1e-12, "a rotation is its own nearest");
        let mirror = Matrix3 { x: m.x, y: m.y, z: -m.z };
        prop_assert!(off_rotation(Rotation3::nearest(mirror).matrix()) <= ROUNDING * 10.0, "a mirror repaired");
    }

    #[test]
    fn a_turn_about_a_line_keeps_the_line_and_the_distance_to_it(
        line in axis_line(), degrees in -720.0..720.0_f64, p in point(), along in -100.0..100.0_f64,
    ) {
        let turn = Placement::about_line(line, Angle::degrees(degrees));
        let on = line.origin + line.direction.get() * along;
        let at = scale(&[p.to_vec().length(), line.origin.to_vec().length(), along]);
        prop_assert!(same_point(Pair { got: turn.point(on), want: on }, at), "a point of the line stays");
        let moved = turn.point(p);
        prop_assert!((line.distance(moved) - line.distance(p)).abs() <= ROUNDING * at, "the distance stays");
        let back = Placement::about_line(line, Angle::degrees(-degrees));
        prop_assert!(same_point(Pair { got: back.point(moved), want: p }, at), "the turn back undoes it");
    }
}
