//! A CONTOUR WIDENED COVERS WHAT STANDS WITHIN THE HALF WIDTH OF IT AND NOTHING MORE, over generated runs of lines and
//! arcs, open and closed, of every half width from a tenth of a millimetre to past the length of their sides: a place
//! nearer than that lies in the answer, a farther one lies in none, every place of its boundary stands that far from
//! the contour, and the answer is the same asked twice.

use proptest::prelude::*;
use qymcad_curve2::arrange::Region;
use qymcad_curve2::{Arc2, Closure, Contour, Curve, MeetReach, Segment2, Sweep, TaggedEdge};
use qymcad_math::{Angle, Length, Point2, tol};

/// The next side of a run: how far, how much it turns from the one before, and how it goes there.
#[derive(Clone, Copy, Debug)]
struct Side {
    long: f64,
    turn: f64,
    bent: Bent,
}

/// How a side goes.
#[derive(Clone, Copy, Debug)]
enum Bent {
    /// Straight.
    Not,
    /// Along an arc of this sweep, rad, its chord the side.
    By(f64),
}

/// The contour of `sides` from the origin, every turn to the left of the side before or to its right.
fn run(sides: &[Side], closure: Closure) -> Contour<usize> {
    let mut at = Point2::ORIGIN;
    let mut way = 0.0_f64;
    let mut edges = Vec::new();
    for side in sides {
        way += side.turn;
        let to = Point2 { x: at.x + side.long * way.cos(), y: at.y + side.long * way.sin() };
        edges.push(between(Segment2 { from: at, to }, side.bent));
        at = to;
    }
    if closure == Closure::Closed {
        edges.push(between(Segment2 { from: at, to: Point2::ORIGIN }, Bent::Not));
    }
    let tagged = edges.into_iter().enumerate().map(|(tag, curve)| TaggedEdge { curve, tag }).collect();
    Contour::new(tagged).expect("a run end to end")
}

/// The curve over `chord`.
fn between(chord: Segment2, bent: Bent) -> Curve {
    let Bent::By(sweep) = bent else { return Curve::Line(chord) };
    let (from, to) = (chord.from, chord.to);
    let off = 0.5 / (sweep / 2.0).tan();
    let centre = Point2 {
        x: f64::midpoint(from.x, to.x) - (to.y - from.y) * off,
        y: f64::midpoint(from.y, to.y) + (to.x - from.x) * off,
    };
    let start = Angle::radians((from.y - centre.y).atan2(from.x - centre.x));
    Curve::Round(Arc2 { centre, radius: centre.distance(from), start, sweep: Sweep::Part(Angle::radians(sweep)) })
}

/// Whether two sides of `contour` meet anywhere but where one runs on into the other.
fn crosses_itself(contour: &Contour<usize>) -> bool {
    let edges = contour.edges();
    (0..edges.len()).flat_map(|one| (0..one).map(move |other| [one, other])).any(|pair| {
        let [one, other] = pair.map(|index| &edges[index].curve);
        let ends = |curve: &Curve| curve.ends().map(|ends| [ends.start, ends.end]).into_iter().flatten();
        let joint = |p: Point2| [one, other].into_iter().all(|curve| ends(curve).any(|end| end.distance(p) < 1e-6));
        one.meet(other, MeetReach::Touch).iter().any(|met| !joint(one.at(met.on_first)))
    })
}

/// Sides of a run, each turned a little from the one before.
fn sides() -> impl Strategy<Value = Vec<Side>> {
    let bent = prop_oneof![Just(Bent::Not), (0.3..2.0f64).prop_map(Bent::By), (0.3..2.0f64).prop_map(|s| Bent::By(-s))];
    let side = (5.0..40.0f64, -0.6..0.6f64, bent).prop_map(|(long, turn, bent)| Side { long, turn, bent });
    prop::collection::vec(side, 1..4)
}

/// `contour` widened by `half` as it should be.
fn widened_as_it_should(contour: &Contour<usize>, half: f64) -> Result<(), TestCaseError> {
    let ask = || contour.widened(Length::mm(half)).map_err(|refused| TestCaseError::fail(format!("{refused:?}")));
    let regions: Vec<Region<usize>> = ask()?;
    prop_assert_eq!(&regions, &ask()?, "asked twice");
    let off = |p: Point2| contour.distance_to(p).unwrap_or(f64::INFINITY);
    for wall in regions.iter().flat_map(|region| std::iter::once(&region.outer).chain(&region.holes)) {
        for edge in wall.edges() {
            for k in 0..=8 {
                let at = off(edge.curve.at(f64::from(k) / 8.0));
                prop_assert!((at - half).abs() <= 2.0 * tol::OFFSET.mm, "the boundary stands {} off, not {}", at, half);
            }
        }
    }
    let bounds = contour.bounds().grown(Length::mm(1.2 * half));
    let (corner, size) = match bounds {
        qymcad_math::Box2::Spanned(span) => (span.min, span.max - span.min),
        qymcad_math::Box2::Empty => return Err(TestCaseError::fail("no box")),
    };
    for i in 0..=24 {
        for j in 0..=24 {
            let p = Point2 { x: corner.x + size.x * f64::from(i) / 24.0, y: corner.y + size.y * f64::from(j) / 24.0 };
            let covered = regions.iter().any(|region| region.contains(p));
            if (off(p) - half).abs() > 2.0 * tol::OFFSET.mm {
                prop_assert_eq!(covered, off(p) < half, "{:?} stands {} off, half the width {}", p, off(p), half);
            }
        }
    }
    Ok(())
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(400))]

    #[test]
    fn a_run_widened_covers_what_stands_within_half_the_width_and_nothing_more(
        sides in sides(),
        half in 0.1..15.0f64,
        closure in prop_oneof![Just(Closure::Open), Just(Closure::Closed)],
    ) {
        let closure = if sides.len() < 2 { Closure::Open } else { closure };
        let contour = run(&sides, closure);
        prop_assume!(!crosses_itself(&contour));
        widened_as_it_should(&contour, half)?;
    }
}

/// A whole circle widened is a ring, and a disc once the half width passes its radius.
#[test]
fn a_circle_widened_is_a_ring_until_its_middle_is_covered() {
    let arc = Arc2 { centre: Point2::ORIGIN, radius: 8.0, start: Angle::ZERO, sweep: Sweep::Whole };
    let circle = Contour::new(vec![TaggedEdge { curve: Curve::Round(arc), tag: 0 }]).expect("a circle");
    for (half, holes) in [(2.0, 1), (7.5, 1), (8.5, 0)] {
        let regions = circle.widened(Length::mm(half)).expect("widened");
        assert_eq!(regions.iter().map(|region| region.holes.len()).collect::<Vec<_>>(), vec![holes], "by {half}");
        widened_as_it_should(&circle, half).expect("as it should");
    }
}

/// A letter C whose mouth the stroke closes leaves the place inside it: the outline grown round that place runs round
/// it too.
#[test]
fn a_contour_whose_mouth_closes_leaves_the_place_inside_it() {
    let corners = [(0.0, 0.0), (40.0, 0.0), (40.0, 18.0), (36.0, 18.0), (36.0, 4.0), (4.0, 4.0), (4.0, 36.0)];
    let rest = [(36.0, 36.0), (36.0, 22.0), (40.0, 22.0), (40.0, 40.0), (0.0, 40.0)];
    let corners: Vec<Point2> = corners.into_iter().chain(rest).map(|(x, y)| Point2 { x, y }).collect();
    let ends = corners.iter().zip(corners.iter().cycle().skip(1));
    let sides = ends
        .enumerate()
        .map(|(tag, (from, to))| TaggedEdge { curve: Curve::Line(Segment2 { from: *from, to: *to }), tag });
    let letter = Contour::new(sides.collect()).expect("a letter C");
    for half in [1.0, 1.9, 2.5, 6.0] {
        widened_as_it_should(&letter, half).expect("as it should");
    }
}

#[test]
fn a_width_that_is_none_is_refused() {
    let line = run(&[Side { long: 10.0, turn: 0.0, bent: Bent::Not }], Closure::Open);
    for half in [0.0, -1.0, f64::NAN, f64::INFINITY] {
        assert!(line.widened(Length::mm(half)).is_err(), "a half width of {half} is taken");
    }
}
