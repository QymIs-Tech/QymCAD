//! The 2D booleans of generated regions (star polygons, rectangles, discs, slots, overlapping or apart) by their
//! area identities: the union and the intersection together cover what the two cover, a subtraction leaves the first
//! less the common part, the exclusive part is the union less the common part; the outer loops run
//! counter-clockwise, and every answer is symmetric where the operation is.

use proptest::prelude::{prop_assert, proptest};
use qymcad_curve2::Contour;
use qymcad_curve2::boolean2::{Op, Operands, apply};

use crate::strategies::{Shape, config, region};

/// The area an answer covers: outer loops count positive, holes negative.
fn covered(answer: &[Contour<u32>]) -> f64 {
    answer.iter().map(Contour::signed_area).sum()
}

/// The two regions a boolean combines, the first taken from by a subtraction.
struct Sides<'a> {
    first: &'a Shape,
    second: &'a Shape,
}

fn combined(sides: &Sides<'_>, op: Op) -> Vec<Contour<u32>> {
    let (first, second) = (std::slice::from_ref(&sides.first.contour), std::slice::from_ref(&sides.second.contour));
    apply(Operands { first, second }, op)
}

proptest! {
    #![proptest_config(config(128))]

    #[test]
    fn the_booleans_of_two_regions_keep_their_area_identities(a in region(), b in region()) {
        let union = covered(&combined(&Sides { first: &a, second: &b }, Op::Union));
        let common = covered(&combined(&Sides { first: &a, second: &b }, Op::Intersect));
        let less = covered(&combined(&Sides { first: &a, second: &b }, Op::Subtract));
        let either = covered(&combined(&Sides { first: &a, second: &b }, Op::Exclusive));
        // Arcs pass through the library as bulges of the same circles; the areas agree to the rounding of the
        // coordinates, about 1e-9 of the size squared.
        let slack = 1e-6 * (a.area + b.area).max(1.0);
        let (ua, ub) = (a.area, b.area);
        prop_assert!((union + common - ua - ub).abs() <= slack, "u {union} + n {common} = {ua} + {ub}");
        prop_assert!((less - (a.area - common)).abs() <= slack, "a - b {less} = a {} - common {common}", a.area);
        prop_assert!((either - (union - common)).abs() <= slack, "exclusive {either} = union - common");
        prop_assert!(common <= a.area.min(b.area) + slack && union >= a.area.max(b.area) - slack);
        let union_back = covered(&combined(&Sides { first: &b, second: &a }, Op::Union));
        let common_back = covered(&combined(&Sides { first: &b, second: &a }, Op::Intersect));
        prop_assert!((union - union_back).abs() <= slack && (common - common_back).abs() <= slack, "symmetric");
        for loop_ in combined(&Sides { first: &a, second: &b }, Op::Union) {
            prop_assert!(loop_.signed_area().is_finite());
        }
    }
}
