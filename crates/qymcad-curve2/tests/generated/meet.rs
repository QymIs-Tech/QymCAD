//! The crossings of generated curves: two lines meet exactly where the algebra of their two lines puts the crossing
//! and nowhere when it puts none; a line and a circle meet as many times as the roots of their quadratic say; every
//! meeting of any two curves lies on both, inside both their boxes, and is found asked either way round.

use proptest::prelude::{prop_assert, prop_assert_eq, proptest};
use qymcad_curve2::{Arc2, Curve, MeetReach, Segment2, Sweep};
use qymcad_math::{Angle, Box2, Length, Point2, tol};

use crate::strategies::{config, curve, line, point, size};

/// A crossing of the algebra this near an end of a line (as a share of it), or this near a touch, may be found or
/// missed by the touch distance; the generator's inputs there are passed over, not judged.
const MARGIN: f64 = 1e-6;

/// The crossing of two segments by the algebra, as places along each; `None` when they run parallel.
struct Places {
    first: f64,
    second: f64,
}

/// Two segments, in the order a meeting is asked of them.
#[derive(Clone, Copy)]
struct Segments {
    first: Segment2,
    second: Segment2,
}

fn crossing(segments: &Segments) -> Option<Places> {
    let Segments { first, second } = *segments;
    let along_first = first.to - first.from;
    let along_second = second.to - second.from;
    let across = along_first.cross(along_second);
    if across.abs() <= MARGIN * along_first.length() * along_second.length() {
        return None;
    }
    let gap = second.from - first.from;
    Some(Places { first: gap.cross(along_second) / across, second: gap.cross(along_first) / across })
}

/// Whether an end of either segment lies within the touch distance of the other: such an end meets the other line by
/// the touch rule wherever the algebra puts the crossing of the two lines, and the generator's inputs there are passed
/// over (on a line of 0.01 mm the 0.001 mm touch distance is a tenth of it).
fn end_near(segments: &Segments) -> bool {
    let Segments { first, second } = *segments;
    let touch = tol::touch_for_radius(Length::mm(0.0)).mm;
    let off = |end: Point2, on: Segment2| {
        let along = on.to - on.from;
        let length = along.dot(along);
        let t = if length > 0.0 { ((end - on.from).dot(along) / length).clamp(0.0, 1.0) } else { 0.0 };
        on.from.lerp(on.to, t).distance(end)
    };
    [first.from, first.to].iter().any(|end| off(*end, second) <= touch)
        || [second.from, second.to].iter().any(|end| off(*end, first) <= touch)
}

fn inside(t: f64) -> bool {
    t > MARGIN && t < 1.0 - MARGIN
}

fn outside(t: f64) -> bool {
    t < -MARGIN || t > 1.0 + MARGIN
}

fn segment(curve: &Curve) -> Segment2 {
    match curve {
        Curve::Line(s) => *s,
        Curve::Round(_) | Curve::Oval(_) | Curve::Spline(_) => Segment2 { from: Point2::ORIGIN, to: Point2::ORIGIN },
    }
}

/// The box of a curve laid finely, grown by the sag it is laid at (the laid points stand inside a convex curve) and
/// by the touch distance it is met within.
fn grown_box(curve: &Curve, by: f64) -> Box2 {
    let laid = curve.polyline(tol::SAG_MIN);
    let b = Box2::of_points(laid.iter().copied());
    let by = by + tol::SAG_MIN.mm;
    match b {
        Box2::Empty => b,
        Box2::Spanned(span) => Box2::of_points([
            Point2 { x: span.min.x - by, y: span.min.y - by },
            Point2 { x: span.max.x + by, y: span.max.y + by },
        ]),
    }
}

proptest! {
    #![proptest_config(config(256))]

    #[test]
    fn two_lines_meet_where_the_algebra_puts_their_crossing(a in line(), b in line()) {
        let (sa, sb) = (segment(&a), segment(&b));
        let found = a.meet(&b, MeetReach::Touch);
        let segments = Segments { first: sa, second: sb };
        if end_near(&segments) {
            return Ok(());
        }
        match crossing(&segments) {
            Some(places) if inside(places.first) && inside(places.second) => {
                prop_assert_eq!(found.len(), 1, "one crossing");
                let want = sa.from.lerp(sa.to, places.first);
                let scale = 1.0_f64.max(want.to_vec().length());
                prop_assert!(found[0].at.distance(want) <= 1e-9 * scale, "{:?} against {:?}", found[0].at, want);
            }
            Some(places) if outside(places.first) || outside(places.second) => {
                prop_assert!(found.is_empty(), "no crossing where the algebra puts none: {found:?}");
            }
            Some(_) | None => {}
        }
    }

    #[test]
    fn a_line_meets_a_circle_as_often_as_their_quadratic_has_roots_on_the_line(
        l in line(), centre in point(), radius in size(),
    ) {
        let s = segment(&l);
        let circle = Curve::Round(Arc2 { centre, radius, start: Angle::ZERO, sweep: Sweep::Whole });
        let d = s.to - s.from;
        let f = s.from - centre;
        let (qa, qb, qc) = (d.dot(d), 2.0 * f.dot(d), f.dot(f) - radius * radius);
        let disc = qb * qb - 4.0 * qa * qc;
        let roots: Vec<f64> = if disc < 0.0 {
            Vec::new()
        } else {
            let root = disc.sqrt();
            vec![(-qb - root) / (2.0 * qa), (-qb + root) / (2.0 * qa)]
        };
        // A line passing within the touch distance of the circle, or ending within it, meets it by the touch rule
        // (and is counted by its own table); such inputs are passed over here.
        let touch = 2.0 * tol::touch_for_radius(Length::mm(radius)).mm;
        let to_line = {
            let t = (-(f.dot(d)) / qa).clamp(0.0, 1.0);
            (s.from + d * t).distance(centre)
        };
        let near_touch = (to_line - radius).abs() <= touch;
        let near_end = [s.from, s.to].iter().any(|end| (end.distance(centre) - radius).abs() <= touch);
        if !near_touch && !near_end {
            let want = roots.iter().filter(|t| **t > 0.0 && **t < 1.0).count();
            let found = l.meet(&circle, MeetReach::Touch);
            prop_assert_eq!(found.len(), want, "{:?}", found);
            for m in &found {
                prop_assert!((m.at.distance(centre) - radius).abs() <= 1e-7 * radius.max(1.0));
            }
        }
    }

    #[test]
    fn every_meeting_lies_on_both_curves_inside_both_boxes_and_is_found_either_way_round(
        a in curve(), b in curve(),
    ) {
        let found = a.meet(&b, MeetReach::Touch);
        let back = b.meet(&a, MeetReach::Touch);
        prop_assert_eq!(found.len(), back.len(), "as many meetings asked either way round");
        let scale = 1.0_f64.max(a.length()).max(b.length());
        let reach = tol::TOUCH.share * scale;
        let boxes = [grown_box(&a, reach), grown_box(&b, reach)];
        for m in &found {
            prop_assert!(a.at(m.on_first).distance(m.at) <= reach, "on the first: {m:?}");
            prop_assert!(b.at(m.on_second).distance(m.at) <= reach, "on the second: {m:?}");
            for b in &boxes {
                prop_assert!(contains(*b, m.at), "inside the boxes: {m:?}");
            }
            prop_assert!(back.iter().any(|n| n.at.distance(m.at) <= reach), "found the other way round: {m:?}");
        }
        if !found.is_empty() {
            prop_assert!(boxes[0].meets(boxes[1]), "meeting curves have meeting boxes");
        }
    }
}

fn contains(b: Box2, p: Point2) -> bool {
    match b {
        Box2::Empty => false,
        Box2::Spanned(span) => p.x >= span.min.x && p.x <= span.max.x && p.y >= span.min.y && p.y <= span.max.y,
    }
}
