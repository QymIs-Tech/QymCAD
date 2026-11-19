//! The normals a mesh carries follow it when it is placed: every packed normal of a generated tube, placed anywhere
//! and turned any way, comes back turned by the placement's rotation within the packing's error, twice over (packed
//! before and after the turn).

use proptest::prelude::{prop_assert, prop_assert_eq, proptest};
use qymcad_math::{Affine3, pack_direction, unpack_direction};

use crate::strategies::{config, direction, placement, tube};

/// The worst angular error of a direction packed twice: twice the 0.003 deg of one packing, with a third more.
const TWICE_PACKED: f64 = 0.008;

proptest! {
    #![proptest_config(config(64))]

    #[test]
    fn the_normals_of_a_placed_mesh_are_its_normals_turned(
        t in tube(), at in placement(), normals in proptest::collection::vec(direction(), 16..=16),
    ) {
        let mesh = t.mesh();
        let count = mesh.vertices().len();
        let given: Vec<_> = (0..count).map(|k| normals[k % normals.len()]).collect();
        let packed = given.iter().map(|d| pack_direction(Some(*d))).collect();
        let carried = mesh.with_normals(packed).expect("one per vertex");
        let moved = carried.transformed(Affine3::from(at)).expect("a placed tube");
        prop_assert_eq!(moved.normals().len(), count);
        for (normal, want) in moved.normals().iter().zip(&given) {
            let got = unpack_direction(*normal).expect("a direction");
            let turned = at.rotation.apply_unit(*want);
            let angle = got.get().angle_to(turned.get()).to_degrees();
            prop_assert!(angle <= TWICE_PACKED, "{angle} deg off");
        }
    }
}
