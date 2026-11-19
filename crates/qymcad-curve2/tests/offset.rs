//! `Curve::offset` and `Contour::offset` against the geometry an offset must have: lines and arcs exactly, ellipses and
//! splines within `tol::OFFSET` of the true offset, an inward offset past the radius refused and never laid outside.

use core::f64::consts::{FRAC_PI_2, PI};

use qymcad_curve2::{
    Arc2, BSpline, Closure, Contour, Curve, EllipseArc2, Offset, OffsetRefusal, OffsetSide, Segment2, SplineThrough,
    Sweep, TaggedEdge,
};
use qymcad_math::{Angle, Length, Point2, Vec2, tol};
use qymcad_phrase::{MessageKey, Said, Tone};

#[macro_use]
#[path = "common/line.rs"]
mod line;
#[macro_use]
#[expect(dead_code, reason = "each probe of the curves takes what it needs of the shared kit")]
#[path = "common/kit.rs"]
mod kit;
use kit::{circle, left};

/// An arc about (1, 2) of a radius, from a start angle through a signed sweep, in radians.
macro_rules! arc {
    ($radius:expr, $start:expr, $sweep:expr) => {
        Curve::Round(Arc2 {
            centre: p!(1.0, 2.0),
            radius: $radius,
            start: Angle::radians($start),
            sweep: Sweep::Part(Angle::radians($sweep)),
        })
    };
}

/// The ellipse x^2/16 + y^2/4 = 1: radius of curvature 1 at the ends of the major axis, 8 at the ends of the minor.
fn ellipse() -> Curve {
    Curve::Oval(EllipseArc2 {
        centre: Point2::ORIGIN,
        major: Vec2 { x: 4.0, y: 0.0 },
        minor: Vec2 { x: 0.0, y: 2.0 },
        start: Angle::ZERO,
        sweep: Sweep::Whole,
    })
}

/// A cubic Bezier arch over [0, 30] rising to 7.5.
fn arch() -> Curve {
    let poles = vec![p!(0.0, 0.0), p!(10.0, 10.0), p!(20.0, 10.0), p!(30.0, 0.0)];
    Curve::Spline(BSpline::new(vec![0.0, 0.0, 0.0, 0.0, 1.0, 1.0, 1.0, 1.0], poles, Closure::Open).expect("a Bezier"))
}

fn right(mm: f64) -> Offset {
    Offset { distance: Length::mm(mm), side: OffsetSide::Right }
}

/// What an offset must give.
enum Expect {
    /// Exactly these curves.
    Exactly(Vec<Curve>),
    /// Curves every point of which stands at the distance from the source within `tol::OFFSET`.
    Within,
    /// This refusal.
    Refused(OffsetRefusal),
}

struct Case {
    name: &'static str,
    curve: Curve,
    by: Offset,
    expect: Expect,
}

fn cases() -> Vec<Case> {
    vec![
        Case {
            name: "line to the left",
            curve: line!(p!(0.0, 0.0) => p!(10.0, 0.0)),
            by: left(2.0),
            expect: Expect::Exactly(vec![line!(p!(0.0, 2.0) => p!(10.0, 2.0))]),
        },
        Case {
            name: "line to the right",
            curve: line!(p!(0.0, 0.0) => p!(10.0, 0.0)),
            by: right(2.0),
            expect: Expect::Exactly(vec![line!(p!(0.0, -2.0) => p!(10.0, -2.0))]),
        },
        Case {
            name: "counter-clockwise arc inwards",
            curve: arc!(5.0, 0.0, FRAC_PI_2),
            by: left(1.0),
            expect: Expect::Exactly(vec![arc!(4.0, 0.0, FRAC_PI_2)]),
        },
        Case {
            name: "counter-clockwise arc outwards",
            curve: arc!(5.0, 0.0, FRAC_PI_2),
            by: right(1.0),
            expect: Expect::Exactly(vec![arc!(6.0, 0.0, FRAC_PI_2)]),
        },
        Case {
            name: "clockwise arc, its left is outside",
            curve: arc!(5.0, PI, -FRAC_PI_2),
            by: left(1.0),
            expect: Expect::Exactly(vec![arc!(6.0, PI, -FRAC_PI_2)]),
        },
        Case {
            name: "circle outwards",
            curve: circle(Point2::ORIGIN, 3.0),
            by: right(2.0),
            expect: Expect::Exactly(vec![circle(Point2::ORIGIN, 5.0)]),
        },
        Case {
            name: "circle inwards by its radius",
            curve: circle(Point2::ORIGIN, 3.0),
            by: left(3.0),
            expect: Expect::Refused(OffsetRefusal::PastRadius { radius: Length::mm(3.0) }),
        },
        Case {
            name: "circle inwards past its radius is refused, never laid outside",
            curve: circle(Point2::ORIGIN, 3.0),
            by: left(5.0),
            expect: Expect::Refused(OffsetRefusal::PastRadius { radius: Length::mm(3.0) }),
        },
        Case {
            name: "arc inwards past its radius",
            curve: arc!(5.0, 0.0, FRAC_PI_2),
            by: left(7.0),
            expect: Expect::Refused(OffsetRefusal::PastRadius { radius: Length::mm(5.0) }),
        },
        Case {
            name: "a negative distance lays to the other side",
            curve: circle(Point2::ORIGIN, 3.0),
            by: left(-2.0),
            expect: Expect::Exactly(vec![circle(Point2::ORIGIN, 5.0)]),
        },
        Case {
            name: "line of no length",
            curve: line!(p!(1.0, 1.0) => p!(1.0, 1.0)),
            by: left(1.0),
            expect: Expect::Refused(OffsetRefusal::CollapsesToNothing),
        },
        Case {
            name: "distance not finite",
            curve: line!(p!(0.0, 0.0) => p!(10.0, 0.0)),
            by: left(f64::NAN),
            expect: Expect::Refused(OffsetRefusal::NotFinite),
        },
        Case { name: "ellipse outwards", curve: ellipse(), by: right(0.5), expect: Expect::Within },
        Case {
            name: "ellipse inwards within its tightest bend",
            curve: ellipse(),
            by: left(0.5),
            expect: Expect::Within,
        },
        Case {
            name: "ellipse inwards past its bend, its loops cut",
            curve: ellipse(),
            by: left(1.5),
            expect: Expect::Within,
        },
        Case {
            name: "ellipse inwards past its semi-minor axis",
            curve: ellipse(),
            by: left(2.5),
            expect: Expect::Refused(OffsetRefusal::PastRadius { radius: Length::mm(2.0) }),
        },
        Case { name: "spline to the left", curve: arch(), by: left(1.0), expect: Expect::Within },
        Case { name: "spline to the right", curve: arch(), by: right(1.0), expect: Expect::Within },
    ]
}

/// A curve got and the curve wanted.
struct Compared<'a> {
    got: &'a Curve,
    want: &'a Curve,
}

impl Compared<'_> {
    /// True when the two are the same within `tol::SAME_POINT`, read at eleven places of their parameter.
    fn agrees(&self) -> bool {
        let (rg, rw) = (self.got.range(), self.want.range());
        (0..=10).all(|k| {
            let share = f64::from(k) / 10.0;
            let got = self.got.at(rg.from + share * (rg.to - rg.from));
            let want = self.want.at(rw.from + share * (rw.to - rw.from));
            got.distance(want) <= tol::SAME_POINT.mm
        })
    }
}

/// The greatest miss of the distance from the source over 200 places of every piece.
fn worst_miss(source: &Curve, pieces: &[Curve], distance: f64) -> f64 {
    pieces
        .iter()
        .flat_map(|piece| {
            let range = piece.range();
            (0..=200).map(move |k| piece.at(range.from + f64::from(k) / 200.0 * (range.to - range.from)))
        })
        .map(|q| (source.nearest(q).point.distance(q) - distance).abs())
        .fold(0.0, f64::max)
}

#[test]
fn every_offset_case_lands_where_the_table_says() {
    let mut failures = Vec::new();
    for case in cases() {
        let got = case.curve.offset(case.by);
        match (&case.expect, &got) {
            (Expect::Exactly(want), Ok(pieces)) => {
                if pieces.len() != want.len()
                    || !pieces.iter().zip(want).all(|(got, want)| Compared { got, want }.agrees())
                {
                    failures.push(format!("{}: got {pieces:?}", case.name));
                }
            }
            (Expect::Within, Ok(pieces)) => {
                let miss = worst_miss(&case.curve, pieces, case.by.distance.mm.abs());
                if pieces.is_empty() || miss > tol::OFFSET.mm + tol::SAME_POINT.mm {
                    failures.push(format!("{}: {} pieces, worst miss {miss}", case.name, pieces.len()));
                }
            }
            (Expect::Refused(want), Err(refusal)) => {
                let same = match (want, refusal) {
                    (OffsetRefusal::PastRadius { radius: a }, OffsetRefusal::PastRadius { radius: b }) => {
                        (a.mm - b.mm).abs() <= tol::SAME_POINT.mm
                    }
                    (a, b) => a == b,
                };
                if !same {
                    failures.push(format!("{}: refused with {refusal:?}", case.name));
                }
            }
            (Expect::Exactly(_) | Expect::Within | Expect::Refused(_), _) => {
                failures.push(format!("{}: got {got:?}", case.name));
            }
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

#[test]
fn an_offset_of_a_circle_never_comes_out_bigger_when_asked_inwards() {
    for distance in [2.999, 3.0, 3.001, 6.0, 100.0] {
        match circle(Point2::ORIGIN, 3.0).offset(left(distance)) {
            Ok(pieces) => {
                let radius = match pieces.as_slice() {
                    [Curve::Round(a)] => a.radius,
                    other => panic!("an inward offset of a circle by {distance} gave {other:?}"),
                };
                assert!(radius < 3.0, "inwards by {distance} gave a circle of radius {radius}");
            }
            Err(refusal) => assert!(matches!(refusal, OffsetRefusal::PastRadius { .. }), "{refusal:?}"),
        }
    }
}

#[test]
fn every_offset_refusal_says_a_refusal_in_its_own_words() {
    let all = [
        OffsetRefusal::PastRadius { radius: Length::mm(3.0) },
        OffsetRefusal::CollapsesToNothing,
        OffsetRefusal::NotFinite,
    ];
    let mut keys: Vec<String> = all
        .iter()
        .map(|r| {
            assert_eq!(r.tone(), Tone::Refusal);
            match r.phrase().key {
                MessageKey::Builtin(key) => key.as_str().to_string(),
                MessageKey::Plugin(key) => panic!("a plugin key {key:?}"),
            }
        })
        .collect();
    keys.sort();
    keys.dedup();
    assert_eq!(keys.len(), all.len(), "{keys:?}");
}

/// The square [0, 10] x [0, 10], counter-clockwise, its sides tagged 0 to 3.
fn square() -> Contour<u32> {
    let corners = [p!(0.0, 0.0), p!(10.0, 0.0), p!(10.0, 10.0), p!(0.0, 10.0)];
    let edges = (0..4_u32)
        .zip(corners.iter().zip(corners.iter().cycle().skip(1)))
        .map(|(tag, (from, to))| TaggedEdge { curve: line!(*from => *to), tag })
        .collect();
    Contour::new(edges).expect("a square")
}

#[test]
fn a_chain_of_lines_offsets_with_sharp_corners_and_keeps_its_tags() {
    let outward = square().offset(right(1.0)).expect("outwards");
    let [grown] = outward.as_slice() else { panic!("one loop, got {outward:?}") };
    assert!((grown.signed_area() - 144.0).abs() <= tol::WELD.mm, "{}", grown.signed_area());
    assert!(grown.edges().iter().all(|e| matches!(e.curve, Curve::Line(_))), "a corner of two lines stays sharp");
    let mut tags: Vec<u32> = grown.edges().iter().map(|e| e.tag).collect();
    tags.sort_unstable();
    assert_eq!(tags, vec![0, 1, 2, 3]);
    let bottom = grown.edges().iter().find(|e| e.tag == 0).expect("the bottom side");
    let mid = bottom.curve.at(0.5);
    assert!((mid.y + 1.0).abs() <= tol::WELD.mm, "the bottom moved down by one, got {mid:?}");

    let inward = square().offset(left(1.0)).expect("inwards");
    let [shrunk] = inward.as_slice() else { panic!("one loop, got {inward:?}") };
    assert!((shrunk.signed_area() - 64.0).abs() <= tol::WELD.mm, "{}", shrunk.signed_area());
}

#[test]
fn a_chain_with_arcs_keeps_its_arcs_concentric() {
    // A slot: two half circles of radius 2 about (0, 0) and (10, 0) joined by lines, counter-clockwise.
    let half = |centre: Point2, start: f64| {
        Curve::Round(Arc2 { centre, radius: 2.0, start: Angle::radians(start), sweep: Sweep::Part(Angle::radians(PI)) })
    };
    let edges = vec![
        TaggedEdge { curve: line!(p!(0.0, -2.0) => p!(10.0, -2.0)), tag: 0_u32 },
        TaggedEdge { curve: half(p!(10.0, 0.0), -FRAC_PI_2), tag: 1 },
        TaggedEdge { curve: line!(p!(10.0, 2.0) => p!(0.0, 2.0)), tag: 2 },
        TaggedEdge { curve: half(p!(0.0, 0.0), FRAC_PI_2), tag: 3 },
    ];
    let slot = Contour::new(edges).expect("a slot");
    let grown = slot.offset(right(1.0)).expect("outwards");
    let [one] = grown.as_slice() else { panic!("one loop, got {grown:?}") };
    let want = PI * 9.0 + 10.0 * 6.0;
    assert!((one.signed_area() - want).abs() <= tol::WELD.mm, "{} against {want}", one.signed_area());
    for edge in one.edges() {
        if let Curve::Round(a) = &edge.curve {
            assert!((a.radius - 3.0).abs() <= tol::SAME_POINT.mm, "an arc of radius {}", a.radius);
            assert!(edge.tag == 1 || edge.tag == 3, "an arc tagged {}", edge.tag);
        }
    }
}

#[test]
fn a_contour_of_one_circle_is_refused_inwards_past_its_radius() {
    let disc = Contour::new(vec![TaggedEdge { curve: circle(Point2::ORIGIN, 3.0), tag: 7_u32 }]).expect("a disc");
    assert!(matches!(disc.offset(left(4.0)), Err(OffsetRefusal::PastRadius { .. })));
    let grown = disc.offset(right(1.0)).expect("outwards");
    let [one] = grown.as_slice() else { panic!("{grown:?}") };
    assert_eq!(one.edges().first().map(|e| e.tag), Some(7));
}

#[test]
fn a_short_side_swallowed_by_the_rounding_keeps_its_own_sharp_corners() {
    // An 11-corner polygon of about 20 mm, clockwise, offset outward by 40 mm: the rounding of the corner before its
    // 5.8 mm side swallows that side, and the sides on either side of it run nearly parallel.
    let corners = [
        p!(8.042_917_291_865_514, 0.0),
        p!(6.766_132_586_050_86, -4.348_329_379_401_932),
        p!(4.743_775_000_984_062, -10.387_418_327_701_18),
        p!(-1.517_934_404_566_807_3, -10.557_465_681_293_14),
        p!(-5.266_990_720_812_276, -6.078_431_319_893_865),
        p!(-19.913_734_142_620_914, -5.847_199_917_604_785),
        p!(-7.717_122_628_907_502, 2.265_951_653_101_418_6),
        p!(-5.266_990_720_812_275, 6.078_431_319_893_866),
        p!(-1.144_626_473_637_248, 7.961_051_990_763_41),
        p!(3.341_148_591_373_41, 7.316_094_904_670_987),
        p!(6.766_132_586_050_86, 4.348_329_379_401_933),
    ];
    let edges = (0..11_u32)
        .zip(corners.iter().zip(corners.iter().cycle().skip(1)))
        .map(|(tag, (from, to))| TaggedEdge { curve: line!(*from => *to), tag })
        .collect();
    let polygon = Contour::new(edges).expect("a polygon");
    let distance = 40.243_278_245_764_095;
    let grown = polygon.offset(left(distance)).expect("outwards");
    let [one] = grown.as_slice() else { panic!("one loop, got {grown:?}") };
    let mut tags: Vec<u32> = one.edges().iter().map(|e| e.tag).collect();
    tags.sort_unstable();
    assert_eq!(tags, (0..11).collect::<Vec<u32>>(), "every side keeps its piece");
    for edge in one.edges() {
        let k = usize::try_from(edge.tag).expect("a tag of a side");
        let own = Segment2 { from: corners[k], to: corners[(k + 1) % corners.len()] };
        let way = (own.to - own.from).unit().expect("a side").get();
        for t in [0.0, 0.5, 1.0] {
            let q = edge.curve.at(t);
            let off = way.cross(q - own.from);
            assert!((off - distance).abs() <= 1e-6, "{q:?} of side {} stands {off} off it", edge.tag);
        }
        let run = edge.curve.at(1.0) - edge.curve.at(0.0);
        assert!(run.dot(way) > 0.0, "side {} runs its own way", edge.tag);
    }
}

#[test]
fn an_open_spline_running_back_along_itself_is_offset_on_both_ways() {
    // a spline from (20, 0) to (10, 10) and back stops dead at its middle node, and its offset jumps from one side to
    // the other there: the middle of the piece passes the turn nearer the curve than the distance, and it is kept
    let through = SplineThrough {
        nodes: vec![p!(20.0, 0.0), p!(10.0, 10.0), p!(20.0, 0.0)],
        handles: vec![None; 3],
        closure: Closure::Open,
    };
    let curve = Curve::Spline(BSpline::through(&through).expect("a spline through three nodes"));
    for side in [OffsetSide::Left, OffsetSide::Right] {
        let pieces = curve.offset(Offset { distance: Length::mm(3.0), side });
        assert!(pieces.as_ref().is_ok_and(|p| !p.is_empty()), "offset 3 to the {side:?}: {pieces:?}");
    }
}

#[test]
fn an_arc_of_an_ellipse_inwards_past_its_semi_minor_axis_keeps_what_is_left() {
    // the arc of 16 x 4.8 a held offset of 5 is laid from: past the semi-minor axis, the offset of the arc is the
    // stretch about the end of the major axis, not nothing
    let arc = Curve::Oval(EllipseArc2 {
        centre: Point2::ORIGIN,
        major: Vec2 { x: 15.93, y: 0.0 },
        minor: Vec2 { x: 0.0, y: 4.78 },
        start: Angle::radians(0.72),
        sweep: Sweep::Part(Angle::radians(1.57)),
    });
    let pieces = arc.offset(left(5.0));
    assert!(pieces.as_ref().is_ok_and(|p| !p.is_empty()), "{pieces:?}");
}

#[test]
fn the_run_after_a_cut_loop_past_a_tight_bend_is_laid_in_about_as_many_poles_as_released() {
    // an open cubic of 11 poles turning on a bend of radius 0.011 mm, offset 4.3 to the right: the run after the
    // loop cut at that bend begins past the centre of the bend. The released program lays it in 3 pieces of 5, 13 and
    // 39 poles; held to the nearest place about each share, the third was cut up to 367 poles.
    let knots = vec![
        0.0,
        0.0,
        0.0,
        0.0,
        0.172_217_650_004_796_47,
        0.306_060_092_194_502_03,
        0.363_287_797_077_720_3,
        0.547_559_294_084_809_7,
        0.676_860_932_026_942_3,
        0.798_299_437_123_914,
        0.992_772_546_370_904_6,
        1.0,
        1.0,
        1.0,
        1.0,
    ];
    let poles = vec![
        p!(0.0, 0.0),
        p!(-3.620_681_129_227_140_4, 5.170_665_203_247_431),
        p!(-10.055_248_086_721_264, 14.359_817_817_794_987),
        p!(-39.201_810_621_248_69, 31.202_286_395_914_665),
        p!(-22.633_562_787_811_74, 6.473_412_461_325_084),
        p!(-38.708_860_699_852_21, 56.218_512_223_412_93),
        p!(-64.061_409_469_440_43, 17.070_178_514_514_996),
        p!(-42.859_966_470_118_93, 62.694_162_016_315_69),
        p!(-59.428_722_014_223_28, 22.979_656_843_561_05),
        p!(-68.696_233_918_586, 23.928_970_414_188_25),
        p!(-69.028_312_875_584_35, 23.962_986_778_413_24),
    ];
    let curve = Curve::Spline(BSpline::new(knots, poles, Closure::Open).expect("a cubic of 11 poles"));
    let distance = 4.299_173_661_842_049;
    let pieces = curve.offset(right(distance)).expect("an offset");
    let counts: Vec<usize> = pieces
        .iter()
        .map(|piece| match piece {
            Curve::Spline(b) => b.poles().len(),
            Curve::Line(_) | Curve::Round(_) | Curve::Oval(_) => 2,
        })
        .collect();
    assert_eq!(counts.len(), 3, "{counts:?}");
    // twice the released count: a fit cut a little finer is no fault, one cut up to the most spans is
    assert!(counts[2] <= 2 * 39, "the third piece in {} poles, all {counts:?}", counts[2]);
    for (k, piece) in pieces.iter().enumerate() {
        let range = piece.range();
        let farther = (0..=20_000)
            .map(|step| piece.at(range.from + f64::from(step) / 20_000.0 * (range.to - range.from)))
            .map(|q| curve.nearest(q).point.distance(q) - distance)
            .fold(0.0, f64::max);
        assert!(farther <= tol::OFFSET.mm, "piece {k} stands {farther} farther than the distance");
    }
}
