//! Generated closed contours (star polygons, rectangles, slots of lines and half circles, discs), run either way: the
//! area from the exact edges is the area of the shape's own formula, the canonical form runs the way asked, the
//! canonical form of the canonical form is itself, the tags stay with their edges, and the shape holds its inside.

use proptest::prelude::{prop_assert, prop_assert_eq, proptest};
use qymcad_curve2::{Contour, Winding};

use crate::strategies::{config, region};

fn tags(contour: &Contour<u32>) -> Vec<u32> {
    let mut all: Vec<u32> = contour.edges().iter().map(|e| e.tag).collect();
    all.sort_unstable();
    all
}

proptest! {
    #![proptest_config(config(256))]

    #[test]
    fn a_closed_contour_has_the_area_of_its_shape_and_runs_the_way_its_canonical_form_says(r in region()) {
        let area = r.contour.signed_area();
        prop_assert!((area.abs() - r.area).abs() <= 1e-9 * r.area.max(1.0), "{} against {}", area, r.area);
        let left = r.contour.canonical(Winding::CounterClockwise);
        let right = r.contour.canonical(Winding::Clockwise);
        prop_assert!(left.signed_area() > 0.0, "counter-clockwise is positive");
        let whole_round = r.contour.edges().len() == 1;
        if !whole_round {
            prop_assert!(right.signed_area() < 0.0, "clockwise is negative");
        }
        prop_assert_eq!(left.canonical(Winding::CounterClockwise), left.clone(), "canonical twice is canonical once");
        prop_assert_eq!(right.canonical(Winding::Clockwise), right.clone());
        prop_assert_eq!(tags(&left), tags(&r.contour), "the tags stay");
        for edge in left.edges() {
            let original = &r.contour.edges()[usize::try_from(edge.tag).unwrap_or(0)];
            let length = original.curve.length();
            prop_assert!((edge.curve.length() - length).abs() <= 1e-9 * length.max(1.0), "a tag stays with its edge");
        }
        prop_assert!(r.contour.contains(r.inside), "the shape holds its inside");
        prop_assert!((left.length() - r.contour.length()).abs() <= 1e-9 * r.contour.length().max(1.0));
    }
}
