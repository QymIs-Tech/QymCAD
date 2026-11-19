//! Splines through 2 to 40 generated nodes: the curve passes through every node, and where no handle holds a node
//! the curve is smooth to its second derivative across it.

use proptest::prelude::{prop_assert, proptest};
use qymcad_curve2::{BSpline, Closure, SplineThrough};
use qymcad_math::tol;

use crate::strategies::{config, nodes};

/// The step either side of an inner knot the one-sided derivatives are read at, as a share of the parameter range.
const SIDE: f64 = 1e-9;

proptest! {
    #![proptest_config(config(128))]

    #[test]
    fn a_spline_passes_through_every_node_and_is_smooth_to_its_second_derivative(nodes in nodes(40)) {
        let spec = SplineThrough { nodes: nodes.clone(), handles: Vec::new(), closure: Closure::Open };
        let Ok(spline) = BSpline::through(&spec) else {
            // Two nodes on one place make no spline; every other generated set must.
            let repeated = nodes.windows(2).any(|w| w[0].distance(w[1]) <= tol::WELD.mm);
            prop_assert!(repeated, "a spline is refused only for repeated nodes");
            return Ok(());
        };
        let scale = nodes.iter().fold(1.0_f64, |m, p| m.max(p.to_vec().length()));
        let curve = qymcad_curve2::Curve::Spline(spline.clone());
        for node in &nodes {
            let d = curve.nearest(*node).point.distance(*node);
            prop_assert!(d <= tol::SAME_POINT.mm * scale, "node {node:?} off by {d}");
        }
        let range = spline.range();
        let h = SIDE * (range.to - range.from);
        let most_acc = spline
            .inner_knots()
            .iter()
            .chain([range.from, range.to].iter())
            .map(|t| spline.derivatives(*t).acceleration.length())
            .fold(1.0_f64, f64::max);
        let most_vel = spline.inner_knots().iter().map(|t| spline.velocity(*t).length()).fold(1.0_f64, f64::max);
        for knot in spline.inner_knots() {
            let before = spline.derivatives(knot - h);
            let after = spline.derivatives(knot + h);
            prop_assert!((after.velocity - before.velocity).length() <= 1e-6 * most_vel.max(most_acc), "C1 at {knot}");
            prop_assert!((after.acceleration - before.acceleration).length() <= 1e-5 * most_acc, "C2 at {knot}");
        }
    }
}
