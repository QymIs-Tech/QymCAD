//! `Contour`: made only from edges whose ends meet, measured from its exact edges, carried by a map edge by edge.

use core::f64::consts::PI;

use qymcad_curve2::{
    Arc2, BSpline, Closure, Contour, ContourRefusal, CubicBezier, Curve, EllipseArc2, Map2, Segment2, Sweep,
    TaggedEdge, Winding,
};
use qymcad_math::{Angle, Box2, Length, Point2, Vec2, tol};
use qymcad_phrase::{Arg, Said};

#[macro_use]
#[expect(dead_code, reason = "each probe of the curves takes what it needs of the shared kit")]
#[path = "common/kit.rs"]
mod kit;
use kit::circle;

/// A segment edge from one point to another, with a tag.
macro_rules! segment {
    ($from:expr => $to:expr, $tag:expr) => {
        TaggedEdge { curve: Curve::Line(Segment2 { from: $from, to: $to }), tag: $tag }
    };
}

/// True when two numbers agree within the weld distance.
macro_rules! near {
    ($value:expr, $expected:expr) => {
        ($value - $expected).abs() <= tol::WELD.mm
    };
}

/// The square [0, 2] x [0, 2], counter-clockwise, its sides tagged 0 to 3.
fn square() -> Contour<u32> {
    let corners = [p!(0.0, 0.0), p!(2.0, 0.0), p!(2.0, 2.0), p!(0.0, 2.0)];
    let edges = (0..4).map(|k| segment!(corners[k] => corners[(k + 1) % 4], u32::try_from(k).unwrap())).collect();
    Contour::new(edges).expect("the sides of a square meet")
}

#[test]
fn a_square_is_closed_and_measured_from_its_edges() {
    let square = square();
    assert_eq!(square.closure(), Closure::Closed);
    assert!(near!(square.signed_area(), 4.0), "{}", square.signed_area());
    assert!(near!(square.length(), 8.0));
    assert!(square.contains(p!(1.0, 1.0)));
    assert!(!square.contains(p!(3.0, 1.0)));
    assert!(!square.contains(p!(1.0, -0.5)));
    assert_eq!(square.points(tol::SAG_MAX).len(), 4, "a closed contour does not repeat its first point");
    match square.bounds() {
        Box2::Spanned(span) => {
            assert!(span.min.distance(p!(0.0, 0.0)) <= tol::WELD.mm && span.max.distance(p!(2.0, 2.0)) <= tol::WELD.mm);
        }
        Box2::Empty => panic!("a square has a box"),
    }
    let centre = square.centroid().expect("a square has area");
    assert!(centre.distance(p!(1.0, 1.0)) <= tol::WELD.mm, "{centre:?}");
}

#[test]
fn canonical_turns_the_winding_and_keeps_the_tags_with_their_edges() {
    let square = square();
    let clockwise = square.canonical(Winding::Clockwise);
    assert!(near!(clockwise.signed_area(), -4.0));
    let tags: Vec<u32> = clockwise.edges().iter().map(|e| e.tag).collect();
    assert_eq!(tags, vec![3, 2, 1, 0]);
    // the bottom side, tag 0, runs back from (2, 0) to (0, 0)
    let bottom = clockwise.edges().iter().find(|e| e.tag == 0).expect("tag 0");
    let ends = bottom.curve.ends().expect("a segment has ends");
    assert!(ends.start.distance(p!(2.0, 0.0)) <= tol::WELD.mm && ends.end.distance(p!(0.0, 0.0)) <= tol::WELD.mm);
    assert!(near!(clockwise.canonical(Winding::CounterClockwise).signed_area(), 4.0));
    assert_eq!(square.canonical(Winding::CounterClockwise), square);
}

#[test]
fn round_edges_measure_exactly() {
    let disc = Contour::new(vec![TaggedEdge { curve: circle(Point2::ORIGIN, 3.0), tag: 0_u32 }])
        .expect("a circle is a contour");
    assert_eq!(disc.closure(), Closure::Closed);
    assert!(near!(disc.signed_area(), PI * 9.0));
    let half_disc = Contour::new(vec![
        TaggedEdge {
            curve: Curve::Round(Arc2 {
                centre: Point2::ORIGIN,
                radius: 1.0,
                start: Angle::ZERO,
                sweep: Sweep::Part(Angle::HALF_TURN),
            }),
            tag: 0_u32,
        },
        segment!(p!(-1.0, 0.0) => p!(1.0, 0.0), 1),
    ])
    .expect("an arc and its diameter meet");
    assert!(near!(half_disc.signed_area(), PI / 2.0), "{}", half_disc.signed_area());
    let oval = Curve::Oval(EllipseArc2 {
        centre: p!(5.0, -1.0),
        major: Vec2 { x: 2.0, y: 0.0 },
        minor: Vec2 { x: 0.0, y: 1.0 },
        start: Angle::ZERO,
        sweep: Sweep::Whole,
    });
    let oval = Contour::new(vec![TaggedEdge { curve: oval, tag: 0_u32 }]).expect("an ellipse is a contour");
    assert!(near!(oval.signed_area(), 2.0 * PI), "{}", oval.signed_area());
    assert!(oval.contains(p!(5.0, -1.0)) && !oval.contains(p!(0.0, 0.0)));
}

#[test]
fn as_circle_knows_a_circle_in_one_piece_or_in_arcs() {
    let whole = Contour::new(vec![TaggedEdge { curve: circle(Point2::ORIGIN, 2.0), tag: 0_u32 }]).expect("a circle");
    let found = whole.as_circle().expect("a whole circle is a circle");
    assert!(near!(found.radius, 2.0) && found.centre.distance(Point2::ORIGIN) <= tol::WELD.mm);
    let arc = |start: Angle| {
        Curve::Round(Arc2 { centre: Point2::ORIGIN, radius: 2.0, start, sweep: Sweep::Part(Angle::HALF_TURN) })
    };
    let halves = Contour::new(vec![
        TaggedEdge { curve: arc(Angle::ZERO), tag: 0_u32 },
        TaggedEdge { curve: arc(Angle::HALF_TURN), tag: 1 },
    ])
    .expect("two halves meet");
    assert!(halves.as_circle().is_some());
    assert!(square().as_circle().is_none());
}

#[test]
fn every_contour_refusal_is_reachable() {
    let nan = segment!(p!(f64::NAN, 0.0) => p!(1.0, 0.0), 0);
    let gap = vec![segment!(p!(0.0, 0.0) => p!(1.0, 0.0), 0), segment!(p!(1.0, 1.0) => p!(0.0, 0.0), 1)];
    let whole =
        vec![segment!(p!(0.0, 0.0) => p!(1.0, 0.0), 0), TaggedEdge { curve: circle(Point2::ORIGIN, 1.0), tag: 1 }];
    assert_eq!(Contour::<u32>::new(Vec::new()), Err(ContourRefusal::NoEdges));
    assert_eq!(Contour::new(vec![nan]), Err(ContourRefusal::NotFinite { edge: 0 }));
    assert!(matches!(Contour::new(gap), Err(ContourRefusal::Gap { after: 0, gap }) if near!(gap.mm, 1.0)));
    assert_eq!(Contour::new(whole), Err(ContourRefusal::WholeAmongOthers { edge: 1 }));
}

#[test]
fn ends_within_the_weld_join_and_an_open_chain_stays_open() {
    let off = 0.5 * tol::WELD.mm;
    let open =
        Contour::new(vec![segment!(p!(0.0, 0.0) => p!(1.0, 0.0), 0), segment!(p!(1.0 + off, 0.0) => p!(1.0, 1.0), 1)])
            .expect("ends within the weld meet");
    assert_eq!(open.closure(), Closure::Open);
    assert!(!open.contains(p!(0.9, 0.1)), "an open contour holds nothing");
    assert!(open.centroid().is_none());
    // closed by the chord from (1, 1) back to (0, 0): the triangle of area 1/2
    assert!(near!(open.signed_area(), 0.5), "{}", open.signed_area());
}

#[test]
fn a_transform_carries_the_edges_and_a_mirror_reverses_the_winding() {
    let square = square();
    let moved = square.transformed(Map2::shift(Vec2 { x: 10.0, y: 0.0 }));
    assert!(near!(moved.signed_area(), 4.0));
    assert!(moved.contains(p!(11.0, 1.0)) && !moved.contains(p!(1.0, 1.0)));
    let axis = Segment2 { from: p!(0.0, -1.0), to: p!(0.0, 1.0) };
    let mirrored = square.transformed(Map2::mirror(axis).expect("a mirror about a line"));
    assert!(near!(mirrored.signed_area(), -4.0), "{}", mirrored.signed_area());
    // the edges themselves are mirrored, not only the points drawn for them
    for edge in mirrored.edges() {
        let ends = edge.curve.ends().expect("a segment has ends");
        assert!(ends.start.x <= tol::WELD.mm && ends.end.x <= tol::WELD.mm, "{edge:?}");
    }
    let upright = mirrored.canonical(Winding::CounterClockwise);
    assert!(near!(upright.signed_area(), 4.0));
    assert!(upright.contains(p!(-1.0, 1.0)));
    let turned = square.transformed(Map2::turn(Point2::ORIGIN, Angle::HALF_TURN));
    assert!(near!(turned.signed_area(), 4.0) && turned.contains(p!(-1.0, -1.0)));
}

#[test]
fn the_curve_a_contour_refusal_names_is_said_counted_from_one() {
    for at in [0_usize, 1, 9, usize::MAX] {
        let refusals = [
            ContourRefusal::NotFinite { edge: at },
            ContourRefusal::WholeAmongOthers { edge: at },
            ContourRefusal::Gap { after: at, gap: Length::mm(1.0) },
        ];
        for refusal in refusals {
            let said = refusal.phrase().args.iter().find(|a| a.name == "edge").map(|a| a.value.clone());
            let want = i64::try_from(at.saturating_add(1)).unwrap_or(i64::MAX);
            assert_eq!(said, Some(Arg::Count(want)), "{refusal:?} names another curve");
        }
    }
}

/// THE BOX OF A CONTOUR IS THE EXACT BOX OF ITS EDGES: a whole circle of radius 10 starting at 0.3 rad is laid at
/// points that miss its four extremes, and its box is still -10 .. 10 each way, within 1e-12. Red before: the box of
/// the laid points stood up to the sag of the circle inside it.
#[test]
fn the_box_of_a_contour_is_the_exact_box_of_its_edges() {
    let turned =
        Curve::Round(Arc2 { centre: Point2::ORIGIN, radius: 10.0, start: Angle::radians(0.3), sweep: Sweep::Whole });
    let contour = Contour::new(vec![TaggedEdge { curve: turned, tag: 0_u32 }]).expect("a circle closes");
    match contour.bounds() {
        Box2::Spanned(span) => assert!(
            span.min.distance(p!(-10.0, -10.0)) <= 1e-12 && span.max.distance(p!(10.0, 10.0)) <= 1e-12,
            "the box of the circle: {span:?}"
        ),
        Box2::Empty => panic!("a circle has a box"),
    }
}

/// A CONTOUR UNDER OTHER NAMES IS THE ONE ITS EDGES MAKE: of a square, a whole circle, a closed bow of a spline and a
/// chain left open, the contour renamed is what the renamed edges make anew, edge for edge and to the bit of
/// its area and box, and what it was laid as is not laid again; an edge given no name leaves no contour.
#[test]
fn a_contour_renamed_is_the_one_its_edges_make_and_is_not_laid_again() {
    let spline = BSpline::bezier(CubicBezier {
        start: p!(0.0, 0.0),
        start_pull: p!(1.0, 2.0),
        end_pull: p!(3.0, 2.0),
        end: p!(4.0, 0.0),
    });
    let bow = vec![
        TaggedEdge { curve: Curve::Spline(spline), tag: 5 },
        segment!(p!(4.0, 0.0) => p!(4.0, -3.0), 6),
        segment!(p!(4.0, -3.0) => p!(0.0, 0.0), 7),
    ];
    let chain = bow.iter().take(2).cloned().collect();
    let made = |edges| Contour::new(edges).expect("the edges meet");
    let round = made(vec![TaggedEdge { curve: circle(p!(1.0, 1.0), 2.0), tag: 4 }]);
    for contour in [square(), round, made(bow), made(chain)] {
        let edges: Vec<TaggedEdge<u32>> =
            contour.edges().iter().map(|e| TaggedEdge { curve: e.curve.clone(), tag: e.tag + 10 }).collect();
        let anew = Contour::new(edges).expect("the edges meet");
        let (area, bounds) = (contour.signed_area(), contour.bounds());
        let within = contour.contains(p!(1.0, 0.5));
        let done = qymcad_math::work::counted(|| contour.renamed(&|tag| Some(tag + 10)));
        let renamed = done.answer.expect("every edge is named");
        assert_eq!(renamed, anew, "the contour");
        let asked = qymcad_math::work::counted(|| {
            assert_eq!(renamed.signed_area().to_bits(), area.to_bits(), "the area");
            assert_eq!(renamed.bounds(), bounds, "the box");
            assert_eq!(renamed.contains(p!(1.0, 0.5)), within, "what it holds");
        });
        assert_eq!(within, anew.contains(p!(1.0, 0.5)), "what the edges make anew holds");
        assert_eq!(asked.work.of(qymcad_math::work::WorkKind::AreaMeasured), 0, "areas measured");
        // the bands belong to the contour, not to its curves, which a contour made anew would share
        assert_eq!(asked.work.of(qymcad_math::work::WorkKind::EdgeBanded), 0, "edges banded");
        assert!(contour.renamed(&|tag| (tag % 2 == 0).then_some(tag)).is_none() || contour.edges().len() == 1);
    }
}
