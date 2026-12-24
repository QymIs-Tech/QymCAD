//! WHAT A PASS OVER A DRAWING LAID OUT BEFORE WORKS OUT AGAIN: a line led over many shapes, or a curve stretched past them, cuts
//! what it meets alone, and what it finds is what the drawing laid from nothing gives, curves strewn about a weld apart
//! among them.

use proptest::prelude::*;
use qymcad_curve2::arrange::{KeptArrangement, Pieces, TaggedCurve, regions_laid};
use qymcad_curve2::{Arc2, BSpline, CubicBezier, Curve, Segment2, Sweep};
use qymcad_math::work::WorkKind;
use qymcad_math::{Angle, Length, Point2, tol};

use super::{Lobes, flower};

/// `rows` rows of four flowers of splines, no two of them touching, their tags from 1 000 on.
fn garden(rows: u32) -> Vec<TaggedCurve<u32>> {
    let at = |k: u32| Point2 { x: 40.0 * f64::from(k % 4), y: 40.0 * f64::from(k / 4) };
    (0..rows * 4).flat_map(|k| flower(at(k), Lobes { n: 12, tag: k + 1 })).collect()
}

/// A LINE LED OVER A DRAWING CUTS WHAT IT MEETS, whatever else its box covers: a line across a garden of flowers, its box
/// over all of them, tells one curve from the pass before and cuts the flowers it runs over and those it left; led onto
/// a node, along the side of the garden and back, the regions are, bit for bit, those found from nothing. Reported
/// behaviour: the end of one line dragged over an imported drawing of 3 236 curves had all of them told, cut and walked
/// on every frame.
#[test]
fn a_line_led_over_many_shapes_cuts_those_it_meets_alone() {
    /// How far from its middle a flower reaches at most.
    const LOBE: f64 = 13.0;
    for rows in [2_u32, 8] {
        for pieces in [Pieces::Joined, Pieces::AtMeetings] {
            let mut curves = garden(rows);
            let middles: Vec<Point2> =
                (0..4 * rows).map(|k| Point2 { x: 40.0 * f64::from(k % 4), y: 40.0 * f64::from(k / 4) }).collect();
            let from = Point2 { x: -20.0, y: 9.0 };
            let corner = Point2 { x: 150.0, y: 40.0 * f64::from(rows) };
            let laid = |to: Point2| Curve::Line(Segment2 { from, to });
            let near = |to: Point2| Point2 { x: to.x - 0.3, y: to.y + 0.2 };
            let up = Point2 { x: 6.0, y: corner.y };
            let line = curves.len();
            curves.push(TaggedCurve { curve: laid(up), tag: 9 });
            let mut kept = KeptArrangement::default();
            let _first = kept.regions_laid(&curves, tol::SKETCH_WELD, pieces);
            let node = curves[40].curve.ends().map_or(corner, |ends| ends.start);
            for (step, to) in [near(up), corner, near(corner), node, near(node), up].into_iter().enumerate() {
                let was = core::mem::replace(&mut curves[line].curve, laid(to));
                let done = qymcad_math::work::counted(|| kept.regions_laid(&curves, tol::SKETCH_WELD, pieces));
                let said = format!("{rows} rows, {pieces:?}, step {step}");
                assert_eq!(done.work.of(WorkKind::CurveTold), 1, "{said}: curves told");
                let near = |line: &Curve, middle: Point2| line.nearest_within(middle, Length::mm(LOBE)).is_some();
                let over = |middle: &&Point2| near(&was, **middle) || near(&laid(to), **middle);
                let most = 1 + 12 * u64::try_from(middles.iter().filter(over).count()).unwrap_or(0);
                let cut = done.work.of(WorkKind::CurveArranged);
                assert!(cut <= most, "{said}: {cut} curves cut, over the {most} of the flowers it runs over");
                let fresh: Vec<_> = curves
                    .iter()
                    .map(|c| TaggedCurve { curve: c.curve.mapped(qymcad_curve2::Map2::IDENTITY), tag: c.tag })
                    .collect();
                let new = regions_laid(&fresh, tol::SKETCH_WELD, pieces);
                assert_eq!(format!("{:?}", done.answer), format!("{new:?}"), "{said}");
            }
        }
    }
}

/// A CURVE STRETCHED PAST EVERY OTHER CUTS NONE OF THEM: a spline drawn out beside a garden of flowers to a thousand times
/// their size, it gives the drawing one touch distance after another, and the flowers stand as they were cut; the
/// regions are, bit for bit, those found from nothing. Reported behaviour: of the frames of a drag of one line of a
/// drawing of 3 236 curves some took three times as long as the others, each time every curve was cut again.
#[test]
fn a_curve_stretched_past_the_rest_cuts_itself_alone() {
    for pieces in [Pieces::Joined, Pieces::AtMeetings] {
        let mut curves = garden(4);
        let from = Point2 { x: -900.0, y: -900.0 };
        let line = curves.len();
        // a bow, whose bend grows with its length: the distance two curves touch within goes by the widest bend
        let bow = |length: f64| {
            let at = |share: f64, off: f64| Point2 { x: from.x + off * length, y: from.y - share * length };
            Curve::Spline(BSpline::bezier(CubicBezier {
                start: from,
                start_pull: at(0.3, -0.1),
                end_pull: at(0.7, -0.1),
                end: at(1.0, 0.0),
            }))
        };
        curves.push(TaggedCurve { curve: bow(1.0), tag: 9 });
        let mut kept = KeptArrangement::default();
        let _first = kept.regions_laid(&curves, tol::SKETCH_WELD, pieces);
        for length in [3.0, 20.0, 90.0, 400.0, 2_000.0, 9_000.0, 5.0] {
            curves[line].curve = bow(length);
            let done = qymcad_math::work::counted(|| kept.regions_laid(&curves, tol::SKETCH_WELD, pieces));
            let cut = done.work.of(WorkKind::CurveArranged);
            assert!(cut <= 1, "{pieces:?}, {length} mm long: {cut} curves cut");
            let new = regions_laid(&curves, tol::SKETCH_WELD, pieces);
            assert_eq!(format!("{:?}", done.answer), format!("{new:?}"), "{pieces:?}, {length} mm long");
        }
    }
}

/// A MEMORY BEGUN FROM ANOTHER KNOWS WHAT THAT ONE LAID OUT: the first drawing told to it, one line of it led on, tells
/// that line alone, cuts the flowers it runs over and those it left, and finds the regions found from nothing; the
/// memory it was begun from answers as before.
#[test]
fn a_memory_begun_from_another_cuts_what_differs_alone() {
    let mut curves = garden(4);
    let from = Point2 { x: -20.0, y: 0.0 };
    let line = curves.len();
    let across = |y: f64| Curve::Line(Segment2 { from, to: Point2 { x: 150.0, y } });
    curves.push(TaggedCurve { curve: across(0.0), tag: 9 });
    let mut known = KeptArrangement::default();
    let first = known.regions_laid(&curves, tol::SKETCH_WELD, Pieces::Joined);
    let mut kept = KeptArrangement::default();
    kept.begin_from(&known);
    assert!(!kept.follows(), "a memory begun follows no drawing yet");
    let began = curves.clone();
    curves[line].curve = across(2.0);
    let done = qymcad_math::work::counted(|| kept.regions_laid(&curves, tol::SKETCH_WELD, Pieces::Joined));
    assert_eq!(done.work.of(WorkKind::CurveTold), 1, "curves told");
    let cut = done.work.of(WorkKind::CurveArranged);
    assert!(cut <= 1 + 4 * 12, "{cut} curves cut, over the line and the row of four flowers it runs over");
    let new = regions_laid(&curves, tol::SKETCH_WELD, Pieces::Joined);
    assert_eq!(format!("{:?}", done.answer), format!("{new:?}"), "the line led on");
    let again = qymcad_math::work::counted(|| known.regions_laid(&began, tol::SKETCH_WELD, Pieces::Joined));
    assert_eq!(again.work.of(WorkKind::CurveArranged), 0, "the memory begun from cuts nothing");
    assert_eq!(format!("{:?}", again.answer), format!("{first:?}"), "the memory begun from");
}

/// TWO SHAPES THAT MEET NOWHERE AND WELD AT THEIR ENDS ARE LAID AS ONE: two sides of a square and the other two, the ends
/// of the one pair off those of the other by less than the weld and by more than two curves touch within, enclose one
/// region, found from nothing and through a memory alike; moved off by twice the weld they enclose none.
#[test]
fn two_corners_that_weld_and_do_not_meet_enclose_a_region() {
    /// A weld ten times the distance two sides touch within.
    const WELD: Length = Length::mm(0.01);
    let corner = |ends: [Point2; 3], tag: u32| {
        let side = |k: usize| Curve::Line(Segment2 { from: ends[k], to: ends[k + 1] });
        [TaggedCurve { curve: side(0), tag }, TaggedCurve { curve: side(1), tag: tag + 1 }]
    };
    let at = |x: f64, y: f64| Point2 { x, y };
    let drawing = |welds: f64| {
        let off = welds * WELD.mm;
        let low = corner([at(0.0, 10.0), at(0.0, 0.0), at(10.0, 0.0)], 1);
        let high = corner([at(10.0 + off, off), at(10.0 + off, 10.0 + off), at(off, 10.0 + off)], 3);
        low.into_iter().chain(high).collect::<Vec<_>>()
    };
    let mut kept = KeptArrangement::default();
    for (welds, regions) in [(0.6, 1), (2.0, 0), (0.6, 1), (0.0, 1)] {
        let curves = drawing(welds);
        let fresh = regions_laid(&curves, WELD, Pieces::Joined);
        assert_eq!(fresh.list.len(), regions, "{welds} of the weld apart");
        let through = kept.regions_laid(&curves, WELD, Pieces::Joined);
        assert_eq!(format!("{through:?}"), format!("{fresh:?}"), "{welds} of the weld apart, through the memory");
    }
}

/// A curve between two places of a coarse grid, each end off it by some share of the weld: a segment, an arc over half a
/// turn or a spline, by `kind`.
#[derive(Clone, Copy, Debug)]
struct Strewn {
    kind: u8,
    from: Point2,
    to: Point2,
}

impl Strewn {
    fn curve(self) -> Curve {
        let Strewn { kind, from, to } = self;
        let across = (to - from).left();
        match kind {
            0 => Curve::Line(Segment2 { from, to }),
            1 => {
                let centre = from.lerp(to, 0.5);
                let start = (from - centre).heading();
                let sweep = Sweep::Part(Angle::degrees(180.0));
                Curve::Round(Arc2 { centre, radius: centre.distance(from), start, sweep })
            }
            _ => Curve::Spline(BSpline::bezier(CubicBezier {
                start: from,
                start_pull: from.lerp(to, 0.3) + across * 0.4,
                end_pull: from.lerp(to, 0.7) + across * -0.2,
                end: to,
            })),
        }
    }
}

/// A place of the grid, off it along each axis by one of the shares of the weld two ends may or may not weld at.
fn strewn_place() -> impl Strategy<Value = Point2> {
    let off = || prop::sample::select(vec![0.0, 0.0, 0.4, -0.7, 0.95, 1.4, -1.9, 2.3]);
    (0..5_i32, 0..5_i32, off(), off()).prop_map(|(column, row, x, y)| Point2 {
        x: f64::from(column) * 6.0 + x * tol::SKETCH_WELD.mm,
        y: f64::from(row) * 6.0 + y * tol::SKETCH_WELD.mm,
    })
}

/// One such curve, now and then far longer than the rest: the distance two curves touch within grows with the longest.
fn strewn() -> impl Strategy<Value = Strewn> {
    let longer = prop::sample::select(vec![1.0, 1.0, 1.0, 1.0, 9.0, 80.0]);
    (0..3_u8, strewn_place(), strewn_place(), longer)
        .prop_map(|(kind, from, to, longer)| Strewn { kind, from, to: Point2 { x: to.x * longer, y: to.y } })
        .prop_filter("a curve of some length", |curve| curve.from.distance(curve.to) > 1.0)
}

proptest! {
    /// CURVES STREWN WITH ENDS ABOUT A WELD APART, changed one after another: the regions found through one kept
    /// arrangement, and through one begun from it as it stood before, are, bit for bit, those found from nothing, though
    /// parts of a group that weld to each other without meeting stand in it.
    #[test]
    fn curves_strewn_about_a_weld_apart_are_laid_as_from_nothing(
        first in prop::collection::vec(strewn(), 4..24),
        steps in prop::collection::vec((any::<prop::sample::Index>(), strewn()), 1..6),
        pieces in prop::sample::select(vec![Pieces::Joined, Pieces::AtMeetings]),
    ) {
        let mut curves: Vec<TaggedCurve<u32>> =
            first.iter().zip(0..).map(|(one, tag)| TaggedCurve { curve: one.curve(), tag }).collect();
        let mut kept = KeptArrangement::default();
        let _first = kept.regions_laid(&curves, tol::SKETCH_WELD, pieces);
        for (at, now) in steps {
            at.get_mut(&mut curves).curve = now.curve();
            let mut begun = KeptArrangement::default();
            begun.begin_from(&kept);
            let new = format!("{:?}", regions_laid(&curves, tol::SKETCH_WELD, pieces));
            prop_assert_eq!(format!("{:?}", kept.regions_laid(&curves, tol::SKETCH_WELD, pieces)), new.clone());
            prop_assert_eq!(format!("{:?}", begun.regions_laid(&curves, tol::SKETCH_WELD, pieces)), new, "begun");
        }
    }
}
