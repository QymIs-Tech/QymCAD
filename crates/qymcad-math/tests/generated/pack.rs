//! A packed direction comes back within its stated error for any direction, and none packs to none.

use proptest::prelude::{prop_assert, prop_assert_eq, proptest};
use qymcad_math::{pack_direction, unpack_direction};

use crate::strategies::{config, direction};

/// The worst angular error of the 16-bit octahedral packing, 0.003 deg measured over a million directions, with a
/// third more for the directions this generator reaches beside the folds.
const PACKING: f64 = 0.004;

proptest! {
    #![proptest_config(config())]

    #[test]
    fn every_direction_packs_and_unpacks_within_the_packing_error(d in direction()) {
        let packed = pack_direction(Some(d));
        prop_assert!(packed.bits != 0, "a direction never packs to none");
        let back = unpack_direction(packed);
        prop_assert!(back.is_some());
        let back = back.unwrap_or(d);
        let angle = back.get().angle_to(d.get()).to_degrees();
        prop_assert!(angle <= PACKING, "{d:?} came back {angle} deg off");
        prop_assert_eq!(pack_direction(Some(back)), packed, "a direction unpacked packs again to the same bits");
        prop_assert_eq!(unpack_direction(pack_direction(None)), None);
    }
}
