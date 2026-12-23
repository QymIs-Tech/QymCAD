//! The crossings of generated curves: two lines meet exactly where the algebra of their two lines puts the crossing
//! and nowhere when it puts none; a line and a circle meet as many times as the roots of their quadratic say; every
//! meeting of any two curves lies on both, inside both their boxes, and is found asked either way round.

use proptest::prelude::{Strategy, prop_assert, prop_assert_eq, prop_oneof, proptest};
use qymcad_curve2::{
    Arc2, BSpline, CubicBezier, Curve, ListedMeeting, MeetReach, Meeting, Nearby, Segment2, Sweep, crossings_near,
};
use qymcad_math::work::{WorkKind, counted};
use qymcad_math::{Angle, Box2, Length, Point2, Vec2, tol};

use crate::strategies::{angle, config, curve, line, point, size};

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
    Box2::of_points(laid.iter().copied()).grown(Length::mm(by + tol::SAG_MIN.mm))
}

/// How near its place a crossing is told by the stitch, mm.
const STITCH_APART: f64 = 1e-3;

/// How near two answers put one crossing, and how near the rim of the place asked one may be told or not, mm.
const ONE_PLACE: f64 = 1e-4;

/// Whether `list` holds the crossing `of` of its pair.
fn told_in(list: &[ListedMeeting], of: &ListedMeeting) -> bool {
    list.iter().any(|one| {
        one.first == of.first && one.second == of.second && one.meeting.at.distance(of.meeting.at) <= ONE_PLACE
    })
}

/// Where the two turns of a cubic lie: the middle of them and how far apart, by its parameter.
#[derive(Clone, Copy, Debug)]
struct About {
    middle: f64,
    apart: f64,
}

/// A cubic, and the place of it worth crossing where it has one.
#[derive(Clone, Copy, Debug)]
struct Drawn {
    poles: CubicBezier,
    about: Option<About>,
}

/// A cubic by its four poles: anywhere in the box of its size, or on one line, where it may turn back over itself; or
/// forward, back and forward again along a line it hardly rises over, the place of the two turns told.
fn cubic() -> impl Strategy<Value = Drawn> {
    let legs = (0.1..1.0_f64, 0.1..1.0_f64, -9.0..-1.0_f64, 1.0..20_000.0_f64, -14.0..-4.0_f64);
    let twice = legs.prop_map(|(first, last, closeness, size, rise)| {
        let back = -(first * last).sqrt() * (1.0 + closeness.exp());
        let pole = |along: f64, third: f64| Point2 { x: along * size, y: third * size * rise.exp() };
        let start = pole(0.0, 0.0);
        let start_pull = pole(first, 1.0);
        let end_pull = pole(first + back, 2.0);
        let end = pole(first + back + last, 3.0);
        let bend = first - 2.0 * back + last;
        let about =
            Some(About { middle: (first - back) / bend, apart: 2.0 * (back * back - first * last).sqrt() / bend });
        Drawn { poles: CubicBezier { start, start_pull, end_pull, end }, about }
    });
    prop_oneof![2 => plain_cubic().prop_map(|poles| Drawn { poles, about: None }), 1 => twice]
}

fn plain_cubic() -> impl Strategy<Value = CubicBezier> {
    let share = || -1.0..1.0_f64;
    let pole = move || (share(), share()).prop_map(|c| Point2 { x: c.0, y: c.1 });
    let flat = move || share().prop_map(|x| Point2 { x, y: 0.0 });
    let free = [pole(), pole(), pole(), pole()].prop_map(|p| p).boxed();
    let turned = [flat(), flat(), flat(), flat()].prop_map(|p| p).boxed();
    (prop_oneof![free, turned], size()).prop_map(|(poles, size)| {
        let [start, start_pull, end_pull, end] = poles.map(|p| Point2 { x: p.x * size, y: p.y * size });
        CubicBezier { start, start_pull, end_pull, end }
    })
}

/// The least sine between a curve and a line their crossing is judged at: flatter, the two run together about it.
const CROSSES: f64 = 2e-3;

/// The share of the size of a curve it may leave a line by between two crossings told as one: some 2 um on a curve of
/// 200 mm, below what a drawing holds. Two crossings of one laid piece closer than that may settle from its starts onto
/// one of them.
const RUNS_ALONG: f64 = 1e-5;

/// How many times the stitch two crossings stand apart to be told as two.
const TWO_PLACES: f64 = 4.0;

proptest! {
    #![proptest_config(config(2048))]

    #[test]
    fn a_line_crosses_a_spline_at_every_place_it_is_drawn_through(
        drawn in cubic(), from in 0.001..0.999_f64, step in -7.0..0.0_f64, heading in angle(), through_two in 0_u8..2,
    ) {
        let spline = Curve::Spline(BSpline::bezier(drawn.poles));
        let from = drawn.about.map_or(from, |turns| turns.middle + 2.0 * turns.apart * (from - 0.5));
        let from = from.clamp(0.001, 0.999);
        let to = (from + step.exp()).min(0.999);
        let one = spline.at(from);
        let other = spline.at(to);
        let secant = (other - one).unit().filter(|_| through_two == 1);
        let way = secant.map_or_else(|| Vec2::at_heading(Angle::radians(heading)), qymcad_math::Unit2::get);
        let long = 10.0 * (spline.held_in().size().length() + 1.0);
        let line = Curve::Line(Segment2 { from: one - way * long, to: one + way * (long * 1.1) });
        let mut through = vec![from];
        if secant.is_some() && one.distance(other) > TWO_PLACES * STITCH_APART {
            through.push(to);
        }
        let met = spline.meet(&line, MeetReach::Stitch);
        for t in through {
            let across = spline.tangent(t).map_or(0.0, |tangent| tangent.get().cross(way).abs());
            let place = spline.at(t);
            // two crossings the curve runs between within the stitch of the line, or a share of its size, may be told as one
            let near = STITCH_APART.max(RUNS_ALONG * spline.held_in().size().length());
            let along = |m: &Meeting| {
                (0..=16)
                    .map(|k| spline.at(t + (m.on_first - t) * f64::from(k) / 16.0))
                    .all(|p| (p - one).cross(way).abs() <= near)
            };
            let told = met.iter().any(|m| m.at.distance(place) <= STITCH_APART || along(m));
            prop_assert!(across < CROSSES || told, "no crossing at {t} ({place:?}), {across} across: {met:?}");
        }
    }
}

proptest! {
    #![proptest_config(config(256))]

    #[test]
    fn the_crossings_about_a_place_are_those_of_whole_curves_there_each_curve_laid_once(
        curves in proptest::collection::vec(curve(), 2..7), by in point(), within in size(), pick in 0_usize..64,
    ) {
        let curves: Vec<&Curve> = curves.iter().collect();
        let mut whole = Vec::new();
        for (first, one) in curves.iter().enumerate() {
            for (second, other) in curves.iter().enumerate().skip(first + 1) {
                whole.extend(one.meet(other, MeetReach::Stitch).into_iter().map(|meeting| {
                    ListedMeeting { first, second, meeting }
                }));
            }
        }
        // the place asked stands at a crossing where there is one, or most of the places asked hold none
        let at = if whole.is_empty() { by } else { whole[pick % whole.len()].meeting.at };
        let told = counted(|| crossings_near(&curves, Nearby { at, within: Length::mm(within) }));
        let laid = told.work.of(WorkKind::CurveLaid);
        prop_assert!(laid <= u64::try_from(curves.len()).unwrap_or(0), "{laid} layings of {} curves", curves.len());
        for m in &told.answer {
            prop_assert!(told_in(&whole, m), "told a crossing the whole curves have not: {m:?}");
            prop_assert!(m.meeting.at.distance(at) <= within, "told past the place asked: {m:?}");
        }
        for w in whole.iter().filter(|w| w.meeting.at.distance(at) <= within - ONE_PLACE) {
            prop_assert!(told_in(&told.answer, w), "a crossing of the whole curves not told: {w:?}");
        }
    }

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
