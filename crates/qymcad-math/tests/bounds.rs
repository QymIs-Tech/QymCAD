//! The union of boxes over seeded spans across the coordinate range: it holds both, it is the smallest such box, it
//! does not depend on the order, and the box of an empty side is the other side.

use qymcad_math::{Box3, Point3, Span3};

/// Spans drawn per run: enough that every ordering of corners along every axis is met many times.
const RUNS: usize = 2000;

#[path = "common/numbers.rs"]
mod numbers;

use numbers::Numbers;

impl Numbers {
    /// A coordinate in -1e6..1e6 mm.
    fn coordinate(&mut self) -> f64 {
        let share = f64::from(u32::try_from(self.next() >> 32).expect("32 bits")) / f64::from(u32::MAX);
        share * 2e6 - 1e6
    }

    fn point(&mut self) -> Point3 {
        Point3 { x: self.coordinate(), y: self.coordinate(), z: self.coordinate() }
    }

    fn span(&mut self) -> Span3 {
        let Box3::Spanned(span) = Box3::of_points([self.point(), self.point()]) else { unreachable!("two points") };
        span
    }
}

/// Whether the span holds the point on every axis.
fn holds(span: Span3, p: Point3) -> bool {
    span.min.x <= p.x
        && p.x <= span.max.x
        && span.min.y <= p.y
        && p.y <= span.max.y
        && span.min.z <= p.z
        && p.z <= span.max.z
}

#[test]
fn the_union_of_two_spans_is_the_smallest_box_holding_both_in_either_order() {
    let mut numbers = Numbers { state: 7 };
    for _ in 0..RUNS {
        let one = numbers.span();
        let two = numbers.span();
        let both = one.union(two);
        assert_eq!(both, two.union(one), "the order does not matter");
        for corner in [one.min, one.max, two.min, two.max] {
            assert!(holds(both, corner), "{both:?} holds {corner:?}");
        }
        let smallest = Box3::of_points([one.min, one.max, two.min, two.max]);
        assert_eq!(Box3::Spanned(both), smallest, "no larger than the corners need");
        assert_eq!(Box3::Spanned(one).union(Box3::Spanned(two)), smallest, "the box door agrees with the span door");
        assert_eq!(one.union(one), one, "a span with itself is itself");
    }
}

#[test]
fn the_union_with_an_empty_box_is_the_other_box() {
    let mut numbers = Numbers { state: 11 };
    for _ in 0..RUNS {
        let span = Box3::Spanned(numbers.span());
        assert_eq!(span.union(Box3::Empty), span);
        assert_eq!(Box3::Empty.union(span), span);
    }
    assert_eq!(Box3::Empty.union(Box3::Empty), Box3::Empty);
}

/// THE EIGHT CORNERS OF A SPAN are eight places, each on the box, each a corner (every coordinate a min or a max), the
/// lower corner first and the upper last, X changing fastest; and a box made of them is the span again.
#[test]
fn the_eight_corners_of_a_span_are_its_corners_in_order() {
    let mut numbers = Numbers { state: 11 };
    for _ in 0..RUNS {
        let span = numbers.span();
        let corners = span.corners();
        let on_edge =
            |value: f64, low: f64, high: f64| value.to_bits() == low.to_bits() || value.to_bits() == high.to_bits();
        assert!(
            corners.iter().all(|c| holds(span, *c)
                && on_edge(c.x, span.min.x, span.max.x)
                && on_edge(c.y, span.min.y, span.max.y)
                && on_edge(c.z, span.min.z, span.max.z)),
            "{span:?}: a corner off the box"
        );
        assert_eq!((corners[0], corners[7]), (span.min, span.max), "{span:?}: the first and the last corner");
        assert_eq!(corners[1], Point3 { x: span.max.x, ..span.min }, "{span:?}: X changes fastest");
        assert_eq!(Box3::of_points(corners), Box3::Spanned(span), "{span:?}: the box of its corners");
    }
}
