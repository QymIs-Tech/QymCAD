//! The regions a set of curves encloses (`arrange::regions`), on the sketches the released program was checked by:
//! primitives one at a time (a rectangle, a circle, a triangle, a hexagon, a slot) are one region of their exact area;
//! a lone circle of any radius is pi r^2; a ring cut by a diameter is two half rings of 117.8 and two half discs of
//! 39.3; nested contours make a region with a hole; tangencies do not tear regions (a circle and a tangent line, two
//! tangent circles, a circle in a square, the dumbbell of three circles and four tangents, 2789.55 trimmed); two
//! squares sharing a corner are two; a non-convex notched arch is one; a gap of 2e-4 at a corner closes within the
//! profile weld; a spline closes a region with lines, with itself (a figure of eight) and over a rectangle; a spline,
//! a line or a quarter of an ellipse hanging into a region is no edge of it; a whole ellipse is cut as any curve and
//! every piece of it on a region is a piece of the ellipse; a line touching a fillet, its ends off by what a solve
//! leaves, keeps the face of the rounded rectangle.

use core::f64::consts::PI;

use qymcad_curve2::arrange::{Regions, TaggedCurve, regions};
use qymcad_curve2::boolean2::{Op, Operands, apply};
use qymcad_curve2::polygon::{RegularCorner, RegularRing};
use qymcad_curve2::{Arc2, Closure, Contour, Curve, EllipseArc2, Ends2, Segment2, Sweep, TaggedEdge, Winding};
use qymcad_math::{Angle, Length, Point2, Span2, Vec2, tol};

#[macro_use]
#[path = "common/line.rs"]
mod line;
#[macro_use]
#[expect(dead_code, reason = "each probe of the curves takes what it needs of the shared kit")]
#[path = "common/kit.rs"]
mod kit;
use kit::{circle, points, spline, tagged};

/// The sides of the rectangle from one corner to the other.
macro_rules! rect {
    ($low:expr => $high:expr) => {
        rectangle(Span2 { min: $low, max: $high })
    };
}

/// The four sides of the rectangle between two corners, counter-clockwise.
fn rectangle(span: Span2) -> Vec<Curve> {
    let Span2 { min: low, max: high } = span;
    let c = [low, p!(high.x, low.y), high, p!(low.x, high.y)];
    (0..4).map(|k| line!(c[k] => c[(k + 1) % 4])).collect()
}

/// The closed loop of lines through `corners`.
fn polygon(corners: &[Point2]) -> Vec<Curve> {
    (0..corners.len()).map(|k| line!(corners[k] => corners[(k + 1) % corners.len()])).collect()
}

/// An axis-aligned ellipse or an arc of one, from the eccentric angle `start` through `sweep`.
#[derive(Clone, Copy)]
struct Oval {
    centre: Point2,
    along_x: f64,
    along_y: f64,
    start: f64,
    sweep: Sweep,
}

fn oval(o: Oval) -> Curve {
    Curve::Oval(EllipseArc2 {
        centre: o.centre,
        major: Vec2 { x: o.along_x, y: 0.0 },
        minor: Vec2 { x: 0.0, y: o.along_y },
        start: Angle::radians(o.start),
        sweep: o.sweep,
    })
}

fn found(curves: Vec<Curve>) -> Regions<usize> {
    regions(&tagged(curves), tol::WELD)
}

/// The outer areas of the regions of `curves`, smallest first.
fn areas(curves: Vec<Curve>) -> Vec<f64> {
    let mut out: Vec<f64> = found(curves).list.iter().map(|r| r.outer.signed_area()).collect();
    out.sort_by(f64::total_cmp);
    out
}

/// A sketch of the matrix and what its regions must be.
struct Row {
    name: &'static str,
    curves: Vec<Curve>,
    want: Want,
}

/// What the regions of a row must be.
enum Want {
    /// One region of this area, within a share of it.
    One { area: f64, share: f64 },
    /// This many regions.
    Count(usize),
    /// Regions of these areas, smallest first, within `slack` mm^2 each.
    Areas { areas: Vec<f64>, slack: f64 },
}

/// The ellipse of the cases that cut a whole ellipse: about (50, 10), semi-axes 40 and 8.
fn the_ellipse() -> Curve {
    oval(Oval { centre: p!(50.0, 10.0), along_x: 40.0, along_y: 8.0, start: 0.0, sweep: Sweep::Whole })
}

/// The dumbbell: a circle of 20 about the origin, circles of 10 about (+-40, 0), and the four outer tangents.
struct Dumbbell {
    middle: f64,
    side: f64,
    apart: f64,
}

/// Where an arc starts and how far it turns, in radians.
#[derive(Clone, Copy)]
struct Turn {
    start: f64,
    sweep: f64,
}

const DUMBBELL: Dumbbell = Dumbbell { middle: 20.0, side: 10.0, apart: 40.0 };

impl Dumbbell {
    /// The angle of the points of tangency from the axis.
    fn touch(&self) -> f64 {
        ((self.middle - self.side) / self.apart).acos()
    }

    fn tangents(&self) -> Vec<Curve> {
        let th = self.touch();
        // where the upper right tangent leaves the middle circle and reaches the right one
        let m = p!(self.middle * th.cos(), self.middle * th.sin());
        let s = p!(self.apart + self.side * th.cos(), self.side * th.sin());
        vec![
            line!(m => s),
            line!(p!(m.x, -m.y) => p!(s.x, -s.y)),
            line!(p!(-m.x, m.y) => p!(-s.x, s.y)),
            line!(p!(-m.x, -m.y) => p!(-s.x, -s.y)),
        ]
    }

    fn untrimmed(&self) -> Vec<Curve> {
        let mut out = vec![
            circle(Point2::ORIGIN, self.middle),
            circle(p!(self.apart, 0.0), self.side),
            circle(p!(-self.apart, 0.0), self.side),
        ];
        out.extend(self.tangents());
        out
    }

    /// The outline left when the inner arcs are trimmed away: the outer arc of each circle and the tangents.
    fn trimmed(&self) -> Vec<Curve> {
        let th = self.touch();
        let arc = |centre: Point2, radius: f64, turn: Turn| {
            Curve::Round(Arc2 {
                centre,
                radius,
                start: Angle::radians(turn.start),
                sweep: Sweep::Part(Angle::radians(turn.sweep)),
            })
        };
        let mut out = vec![
            arc(Point2::ORIGIN, self.middle, Turn { start: th, sweep: PI - 2.0 * th }),
            arc(Point2::ORIGIN, self.middle, Turn { start: PI + th, sweep: PI - 2.0 * th }),
            arc(p!(self.apart, 0.0), self.side, Turn { start: -th, sweep: 2.0 * th }),
            arc(p!(-self.apart, 0.0), self.side, Turn { start: PI - th, sweep: 2.0 * th }),
        ];
        out.extend(self.tangents());
        out
    }

    /// The area of the trimmed outline: twice the hull of the middle circle and a side circle, less the middle disc.
    fn area(&self) -> f64 {
        let th = self.touch();
        let big = self.middle;
        let small = self.side;
        let d = self.apart;
        let hull = big * big * (PI - th) + small * small * th + (big + small) * (d * d - (big - small).powi(2)).sqrt();
        2.0 * hull - PI * big * big
    }
}

#[expect(clippy::too_many_lines, reason = "one table of the sketches of the matrix reads as one piece")]
fn rows() -> Vec<Row> {
    let hexagon = RegularRing { middle: Point2::ORIGIN, radius: 10.0, first: 0.0 };
    let corners: Vec<Point2> = (0..6).map(|index| hexagon.corner(RegularCorner { index, sides: 6 })).collect();
    let slot = vec![
        line!(p!(0.0, -2.5) => p!(20.0, -2.5)),
        Curve::Round(Arc2 {
            centre: p!(20.0, 0.0),
            radius: 2.5,
            start: Angle::radians(-PI / 2.0),
            sweep: Sweep::Part(Angle::HALF_TURN),
        }),
        line!(p!(20.0, 2.5) => p!(0.0, 2.5)),
        Curve::Round(Arc2 {
            centre: p!(0.0, 0.0),
            radius: 2.5,
            start: Angle::radians(PI / 2.0),
            sweep: Sweep::Part(Angle::HALF_TURN),
        }),
    ];
    let one = |area: f64| Want::One { area, share: 0.01 };
    let notch = points(&[
        [0.0, 0.0],
        [20.0, 50.0],
        [40.0, 50.0],
        [40.0, 20.0],
        [60.0, 20.0],
        [60.0, 50.0],
        [80.0, 50.0],
        [100.0, 0.0],
    ]);
    let half_ellipse = oval(Oval {
        centre: Point2::ORIGIN,
        along_x: 10.0,
        along_y: 4.0,
        start: 0.0,
        sweep: Sweep::Part(Angle::HALF_TURN),
    });
    vec![
        Row { name: "a rectangle", curves: rect!(p!(0.0, 0.0) => p!(30.0, 20.0)), want: one(600.0) },
        Row { name: "a rectangle 40 x 30", curves: rect!(Point2::ORIGIN => p!(40.0, 30.0)), want: one(1200.0) },
        Row { name: "a circle", curves: vec![circle(p!(5.0, 5.0), 10.0)], want: one(PI * 100.0) },
        Row { name: "a lone circle", curves: vec![circle(Point2::ORIGIN, 7.0)], want: one(PI * 49.0) },
        Row {
            name: "a triangle from lines",
            curves: polygon(&points(&[[0.0, 0.0], [30.0, 0.0], [0.0, 30.0]])),
            want: one(450.0),
        },
        Row { name: "a hexagon", curves: polygon(&corners), want: one(1.5 * 3.0_f64.sqrt() * 100.0) },
        Row { name: "a slot", curves: slot, want: one(20.0 * 5.0 + PI * 2.5 * 2.5) },
        Row {
            name: "a ring cut by a diameter",
            curves: vec![
                circle(Point2::ORIGIN, 10.0),
                circle(Point2::ORIGIN, 5.0),
                line!(p!(-20.0, 0.0) => p!(20.0, 0.0)),
            ],
            want: Want::Areas { areas: vec![PI * 12.5, PI * 12.5, PI * 37.5, PI * 37.5], slack: 3.0 },
        },
        Row {
            name: "two separate rectangles",
            curves: [rect!(p!(0.0, 0.0) => p!(10.0, 10.0)), rect!(p!(20.0, 0.0) => p!(30.0, 10.0))].concat(),
            want: Want::Count(2),
        },
        Row {
            name: "a rectangle and a circle in it",
            curves: [rect!(p!(0.0, 0.0) => p!(40.0, 30.0)), vec![circle(p!(20.0, 15.0), 5.0)]].concat(),
            want: Want::Count(2),
        },
        Row {
            name: "a circle with a tangent line",
            curves: vec![circle(Point2::ORIGIN, 10.0), line!(p!(-20.0, 10.0) => p!(20.0, 10.0))],
            want: one(PI * 100.0),
        },
        Row {
            name: "two circles touching from outside",
            curves: vec![circle(Point2::ORIGIN, 10.0), circle(p!(25.0, 0.0), 15.0)],
            want: Want::Count(2),
        },
        Row {
            name: "two squares sharing a corner",
            curves: [rect!(p!(-10.0, -10.0) => p!(0.0, 0.0)), rect!(p!(0.0, 0.0) => p!(10.0, 10.0))].concat(),
            want: Want::Areas { areas: vec![100.0, 100.0], slack: 1.0 },
        },
        Row {
            name: "the trimmed dumbbell",
            curves: DUMBBELL.trimmed(),
            want: Want::One { area: DUMBBELL.area(), share: 0.02 },
        },
        Row { name: "an arch with a notch in its top", curves: polygon(&notch), want: Want::Count(1) },
        Row {
            name: "a line from the end of a line closing a triangle with the end of another on it",
            curves: vec![
                line!(p!(0.0, 0.0) => p!(10.0, 0.0)),
                line!(p!(10.0, 0.0) => p!(10.0, 10.0)),
                line!(p!(10.0, 10.0) => p!(0.05, 0.0)),
            ],
            want: Want::Count(1),
        },
        Row {
            name: "half an ellipse closed by its diameter",
            curves: vec![half_ellipse.clone(), line!(p!(-10.0, 0.0) => p!(10.0, 0.0))],
            want: Want::One { area: PI * 40.0 / 2.0, share: 0.005 },
        },
        Row { name: "an arc of an ellipse alone", curves: vec![half_ellipse], want: Want::Count(0) },
        Row {
            name: "a whole ellipse",
            curves: vec![oval(Oval {
                centre: Point2::ORIGIN,
                along_x: 10.0,
                along_y: 4.0,
                start: 0.0,
                sweep: Sweep::Whole,
            })],
            want: Want::One { area: PI * 40.0, share: 0.005 },
        },
    ]
}

fn row_faults(row: Row) -> Option<String> {
    let got = areas(row.curves);
    let fine = match &row.want {
        Want::One { area, share } => got.len() == 1 && ((got[0] - area) / area).abs() <= *share,
        Want::Count(n) => got.len() == *n,
        Want::Areas { areas: want, slack } => {
            got.len() == want.len() && got.iter().zip(want).all(|(g, w)| (g - w).abs() <= *slack)
        }
    };
    (!fine).then(|| format!("{}: regions of {got:?}", row.name))
}

#[test]
fn every_sketch_of_the_matrix_has_the_regions_it_should() {
    let failures: Vec<String> = rows().into_iter().filter_map(row_faults).collect();
    assert!(failures.is_empty(), "{} of the sketches:\n{}", failures.len(), failures.join("\n"));
}

#[test]
fn a_gap_of_two_tenths_of_a_micron_at_a_corner_closes_within_the_weld_of_a_sketch() {
    let curves = tagged(vec![
        line!(p!(0.0, 0.0) => p!(10.0, 0.0)),
        line!(p!(10.0, 0.0) => p!(10.0, 10.0)),
        line!(p!(10.0, 10.0) => p!(0.0, 10.0)),
        line!(p!(0.0, 10.0) => p!(0.0002, 0.0)),
    ]);
    // the weld the sketch's regions are found with, by every caller of the program
    let closed = regions(&curves, tol::SKETCH_WELD);
    assert_eq!(closed.list.len(), 1, "a profile with a gap of 2e-4 at a corner closes: {:?}", closed.list);
}

/// A fixed pseudo-random sequence, xorshift64.
struct Seq(u64);

/// The lowest and highest value a draw may give.
struct Between {
    low: f64,
    high: f64,
}

impl Seq {
    /// The next draw in 0..1.
    fn next(&mut self) -> f64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        let top = u32::try_from(self.0 >> 32).expect("32 bits");
        f64::from(top) / 4_294_967_296.0
    }

    fn within(&mut self, range: &Between) -> f64 {
        range.low + (range.high - range.low) * self.next()
    }
}

#[test]
fn lone_circle_region_matches_its_radius() {
    let mut bad = Vec::new();
    for seed in 1..=200_u64 {
        let mut seq = Seq(seed | 1);
        let radius = seq.within(&Between { low: 0.5, high: 100.0 });
        let place = Between { low: -10.0, high: 10.0 };
        let centre = p!(seq.within(&place), seq.within(&place));
        let got = areas(vec![circle(centre, radius)]);
        let want = PI * radius * radius;
        if !got.iter().any(|a| ((a - want) / want).abs() < 0.02) {
            bad.push(format!("seed {seed}: a circle of r = {radius:.3} gave regions {got:?}, not about {want:.3}"));
        }
    }
    assert!(bad.is_empty(), "a lone circle is lost or distorted:\n{}", bad.join("\n"));
}

#[test]
fn nested_contours_make_a_region_with_a_hole() {
    let sketches = [
        Nested {
            name: "two concentric circles",
            curves: vec![circle(Point2::ORIGIN, 10.0), circle(Point2::ORIGIN, 5.0)],
        },
        Nested {
            name: "a square in a square",
            curves: [rect!(p!(0.0, 0.0) => p!(40.0, 40.0)), rect!(p!(10.0, 10.0) => p!(30.0, 30.0))].concat(),
        },
    ];
    for Nested { name, curves } in sketches {
        let got = found(curves);
        assert_eq!(got.list.len(), 2, "{name}: the outer one with its hole, and the inner one: {:#?}", got.list);
        let mut by_size: Vec<_> = got.list.iter().collect();
        by_size.sort_by(|a, b| a.outer.signed_area().total_cmp(&b.outer.signed_area()));
        assert!(by_size[0].holes.is_empty(), "{name}: the inner one has no hole of its own");
        assert_eq!(by_size[1].holes.len(), 1, "{name}: the inner one is a hole of the outer one");
        let hole = by_size[1].holes[0].signed_area();
        assert!((hole - by_size[0].outer.signed_area()).abs() < 1e-6, "{name}: the hole is the inner one, {hole}");
    }
}

/// A sketch whose outer region holds an inner one.
struct Nested {
    name: &'static str,
    curves: Vec<Curve>,
}

#[test]
fn the_untrimmed_dumbbell_does_not_fall_apart_at_its_tangencies() {
    let got = areas(DUMBBELL.untrimmed());
    assert!(got.len() >= 5, "three circles and two belts between the tangents: {got:?}");
    assert!(got.iter().all(|a| *a >= 1.0), "a tangency spawned a sliver: {got:?}");
}

#[test]
fn a_square_with_an_inscribed_circle_is_the_circle_and_the_square_about_it() {
    let got = areas([rect!(p!(0.0, 0.0) => p!(20.0, 20.0)), vec![circle(p!(10.0, 10.0), 10.0)]].concat());
    let disc = got.iter().any(|a| ((a - PI * 100.0) / (PI * 100.0)).abs() < 0.02);
    assert!(got.len() >= 2 && disc, "the square and a circle of 314: {got:?}");
}

#[test]
fn a_spline_closed_by_two_lines_is_one_region_of_its_area() {
    let arch = spline(points(&[[0.0, 0.0], [5.0, 6.0], [10.0, 0.0]]), Closure::Open);
    // the cap of the curve over its chord, and the triangle under the chord: 10 x 5 / 2
    let want = qymcad_math::ring_area(&arch.polyline(tol::SAG_MIN)).abs() + 25.0;
    let got = areas(vec![arch, line!(p!(10.0, 0.0) => p!(5.0, -5.0)), line!(p!(5.0, -5.0) => p!(0.0, 0.0))]);
    assert_eq!(got.len(), 1, "a spline and two lines close one region: {got:?}");
    assert!((got[0] - want).abs() < 0.01 * want, "the region of {} is not the {want} they bound", got[0]);
}

#[test]
fn a_spline_crossing_itself_gives_its_two_lobes() {
    let eight = spline(points(&[[-10.0, 5.0], [-10.0, -5.0], [10.0, 5.0], [10.0, -5.0]]), Closure::Closed);
    let got = areas(vec![eight]);
    assert_eq!(got.len(), 2, "a figure of eight gives two lobes: {got:?}");
    assert!((got[0] - got[1]).abs() < 0.02 * got[0], "the lobes of a symmetric figure of eight are equal: {got:?}");
}

#[test]
fn a_closed_spline_over_a_rectangle_gives_the_parts_the_two_make() {
    let ring = spline(points(&[[10.0, 0.0], [0.0, 10.0], [-10.0, 0.0], [0.0, -10.0]]), Closure::Closed);
    let inside = qymcad_math::ring_area(&ring.polyline(tol::SAG_MIN)).abs();
    let got = areas([vec![ring], rect!(p!(-5.0, -15.0) => p!(5.0, 15.0))].concat());
    // the middle the two share, the two sides of the spline left and right, the two ends of the rectangle
    assert_eq!(got.len(), 5, "a closed spline over a rectangle makes five parts: {got:?}");
    let union = inside + 10.0 * 30.0 - got.iter().copied().fold(0.0, f64::max);
    let sum: f64 = got.iter().sum();
    assert!((sum - union).abs() < 0.01 * union, "the parts cover {sum}, not the {union} of the two together");
}

#[test]
fn a_spline_a_line_or_a_quarter_of_an_ellipse_hanging_into_a_region_is_no_edge_of_it() {
    let quarter = oval(Oval {
        centre: p!(7.0, 0.0),
        along_x: 2.0,
        along_y: 4.0,
        start: PI / 2.0,
        sweep: Sweep::Part(Angle::radians(PI / 2.0)),
    });
    let hanging = [
        spline(points(&[[5.0, 0.0], [4.0, 3.0], [6.0, 5.0]]), Closure::Open),
        quarter,
        line!(p!(5.0, 0.0) => p!(5.0, 4.0)),
    ];
    let mut failures = Vec::new();
    for curve in hanging {
        let mut curves = rect!(p!(0.0, 0.0) => p!(10.0, 10.0));
        curves.push(curve);
        let got = found(curves);
        let on_edge = got.list.iter().any(|r| r.outer.edges().iter().any(|e| e.tag == 4));
        let area = got.list.first().map(|r| r.outer.signed_area());
        if got.list.len() != 1 || area.is_none_or(|a| (a - 100.0).abs() > 1e-6) || on_edge {
            let count = got.list.len();
            failures.push(format!("{count} regions of area {area:?}, the hanging curve on an edge {on_edge}"));
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

/// What crosses the whole ellipse, and the shares of its area the regions inside it hold.
struct Crossing {
    name: &'static str,
    curve: Curve,
    shares: &'static [f64],
}

#[test]
fn a_whole_ellipse_is_cut_as_any_curve() {
    let whole = PI * 40.0 * 8.0;
    let cases = [
        Crossing {
            name: "a line through its centre",
            curve: line!(p!(0.0, 10.0) => p!(100.0, 10.0)),
            shares: &[0.5, 0.5],
        },
        Crossing {
            name: "an upright line through its centre",
            curve: line!(p!(50.0, 0.0) => p!(50.0, 20.0)),
            shares: &[0.5, 0.5],
        },
        Crossing {
            name: "a spline across it",
            curve: spline(points(&[[50.0, -5.0], [52.0, 10.0], [50.0, 25.0]]), Closure::Open),
            shares: &[0.48, 0.52],
        },
        Crossing { name: "a circle over its end", curve: circle(p!(90.0, 10.0), 6.0), shares: &[] },
        Crossing {
            name: "an arc across it",
            curve: oval(Oval {
                centre: p!(50.0, 2.0),
                along_x: 20.0,
                along_y: 20.0,
                start: 0.0,
                sweep: Sweep::Part(Angle::HALF_TURN),
            }),
            shares: &[],
        },
    ];
    let mut failures = Vec::new();
    for case in cases {
        let got = found(vec![the_ellipse(), case.curve]);
        let on_ellipse: Vec<&Contour<usize>> =
            got.list.iter().map(|r| &r.outer).filter(|c| c.edges().iter().any(|e| e.tag == 0)).collect();
        if on_ellipse.len() < 2 {
            failures.push(format!("{}: the ellipse bounds {} region(s), it is not cut", case.name, on_ellipse.len()));
            continue;
        }
        if !case.shares.is_empty() {
            let mut shares: Vec<f64> = on_ellipse.iter().map(|c| c.signed_area() / whole).collect();
            shares.sort_by(f64::total_cmp);
            if shares.len() != case.shares.len() || shares.iter().zip(case.shares).any(|(g, s)| (g - s).abs() > 0.02) {
                let want = case.shares;
                failures.push(format!("{}: the regions inside hold {shares:?} of it, not {want:?}", case.name));
            }
        }
        let not_pieces = on_ellipse
            .iter()
            .flat_map(|c| c.edges())
            .filter(|e| e.tag == 0 && !matches!(e.curve, Curve::Oval(_)))
            .count();
        if not_pieces > 0 {
            failures.push(format!("{}: {not_pieces} edges of the ellipse are no piece of it", case.name));
        }
    }
    // an ellipse no curve crosses, inside a rectangle: two regions, the ellipse one whole edge
    let alone = found([vec![the_ellipse()], rect!(p!(0.0, -10.0) => p!(100.0, 30.0))].concat());
    let disc = alone.list.iter().find(|r| r.outer.edges().iter().any(|e| e.tag == 0));
    let whole_edge = disc.is_some_and(|r| {
        r.outer.edges().len() == 1
            && matches!(r.outer.edges()[0].curve, Curve::Oval(EllipseArc2 { sweep: Sweep::Whole, .. }))
            && (r.outer.signed_area() - whole).abs() < 0.01 * whole
    });
    if alone.list.len() != 2 || !whole_edge {
        failures.push(format!("an ellipse alone in a rectangle: {} regions, the ellipse {disc:?}", alone.list.len()));
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

/// An entity of the sketch of rounded rectangles: its id and its curve.
struct Entity {
    id: u64,
    curve: Curve,
}

/// A point of that sketch: its id and where it stands.
struct Spot {
    id: u64,
    xy: [f64; 2],
}

/// An arc of that sketch: its centre and the ends it runs between, by their ids, and its way round.
struct ArcParts {
    centre: u64,
    ends: [u64; 2],
    winding: Winding,
}

const SPOTS: [Spot; 31] = [
    Spot { id: 5, xy: [0.0, 0.0] },
    Spot { id: 6, xy: [-125.0, 24.999_999_993_575_03] },
    Spot { id: 7, xy: [-75.0, 24.999_999_993_575_03] },
    Spot { id: 8, xy: [-75.0, 125.0] },
    Spot { id: 9, xy: [-125.0, 125.0] },
    Spot { id: 14, xy: [-100.0, 74.999_999_996_787_52] },
    Spot { id: 16, xy: [0.0, 0.0] },
    Spot { id: 18, xy: [-39.999_999_999_999_275, 24.999_999_993_575_03] },
    Spot { id: 19, xy: [-40.0, 125.0] },
    Spot { id: 24, xy: [-57.5, 74.999_999_996_787_52] },
    Spot { id: 27, xy: [-40.0, 160.0] },
    Spot { id: 28, xy: [-75.0, 160.0] },
    Spot { id: 33, xy: [-57.5, 142.5] },
    Spot { id: 36, xy: [-75.0, 135.0] },
    Spot { id: 37, xy: [-65.0, 125.0] },
    Spot { id: 38, xy: [-65.0, 135.0] },
    Spot { id: 40, xy: [-75.0, 150.0] },
    Spot { id: 41, xy: [-65.0, 160.0] },
    Spot { id: 42, xy: [-65.0, 150.0] },
    Spot { id: 44, xy: [-50.0, 125.0] },
    Spot { id: 45, xy: [-40.0, 135.0] },
    Spot { id: 46, xy: [-50.0, 135.0] },
    Spot { id: 48, xy: [-50.0, 160.0] },
    Spot { id: 49, xy: [-40.0, 150.0] },
    Spot { id: 50, xy: [-50.0, 150.0] },
    Spot { id: 52, xy: [-85.000_004_741_247_38, 125.0] },
    Spot { id: 53, xy: [-75.0, 115.000_005_683_450_9] },
    Spot { id: 54, xy: [-85.0, 115.0] },
    Spot { id: 56, xy: [-125.0, 114.999_999_863_041_07] },
    Spot { id: 57, xy: [-114.999_999_893_462_23, 125.0] },
    Spot { id: 58, xy: [-115.0, 115.0] },
];

/// The rounded rectangle and its neighbours as a sketch left them after a solve, the ends of its fillets 4.7e-6 and
/// 5.7e-6 mm off their circles, and the line 138 along the top from the end of a fillet to the corner.
fn rounded_rectangles() -> Vec<Entity> {
    let at = |id: u64| -> Point2 {
        SPOTS.iter().find(|s| s.id == id).map(|s| p!(s.xy[0], s.xy[1])).expect("a point of the sketch")
    };
    let l = |id: u64, ends: [u64; 2]| Entity { id, curve: line!(at(ends[0]) => at(ends[1])) };
    let arc = |id: u64, parts: ArcParts| {
        let ends = Ends2 { start: at(parts.ends[0]), end: at(parts.ends[1]) };
        Entity { id, curve: Curve::Round(Arc2::from_ends(at(parts.centre), ends, parts.winding).expect("an arc")) }
    };
    let turning_left = |centre: u64, ends: [u64; 2]| ArcParts { centre, ends, winding: Winding::CounterClockwise };
    let turning_right = |centre: u64, ends: [u64; 2]| ArcParts { centre, ends, winding: Winding::Clockwise };
    vec![
        l(10, [6, 7]),
        l(11, [7, 53]),
        l(12, [52, 57]),
        l(13, [56, 6]),
        l(20, [7, 18]),
        l(21, [18, 19]),
        l(22, [44, 37]),
        l(23, [8, 7]),
        l(29, [8, 19]),
        l(30, [45, 49]),
        l(31, [48, 41]),
        l(32, [40, 36]),
        arc(39, turning_left(38, [36, 37])),
        arc(43, turning_right(42, [40, 41])),
        arc(47, turning_left(46, [44, 45])),
        arc(51, turning_right(50, [48, 49])),
        arc(55, turning_right(54, [52, 53])),
        arc(59, turning_right(58, [56, 57])),
        l(138, [52, 8]),
    ]
}

/// The entities bounding every region, each set sorted.
fn faces(entities: &[Entity]) -> Vec<Vec<u64>> {
    let curves: Vec<TaggedCurve<u64>> =
        entities.iter().map(|e| TaggedCurve { curve: e.curve.clone(), tag: e.id }).collect();
    regions(&curves, tol::WELD)
        .list
        .iter()
        .map(|r| {
            let mut ids: Vec<u64> = r.outer.edges().iter().map(|e| e.tag).collect();
            ids.sort_unstable();
            ids.dedup();
            ids
        })
        .collect()
}

#[test]
fn a_line_touching_a_fillet_off_by_a_solve_keeps_the_face_of_the_rectangle() {
    let all = rounded_rectangles();
    let before: Vec<Entity> =
        all.iter().filter(|e| e.id != 138).map(|e| Entity { id: e.id, curve: e.curve.clone() }).collect();
    let rounded = vec![10, 11, 12, 13, 55, 59];
    let first = faces(&before);
    assert!(first.contains(&rounded), "GUARD: the rounded rectangle is a face before the line: {first:?}");
    let after = faces(&all);
    let chip = vec![23, 55, 138];
    assert!(after.contains(&rounded) && after.contains(&chip), "the line along the top lost the faces: {after:?}");
}

#[test]
fn subtracting_a_circle_from_a_square_makes_a_hole_and_two_overlapping_squares_unite_in_one() {
    let square = |low: Point2, side: f64| {
        let sides = rect!(low => p!(low.x + side, low.y + side));
        Contour::new(sides.into_iter().map(|curve| TaggedEdge { curve, tag: 0_u32 }).collect()).expect("a square")
    };
    let disc = Contour::new(vec![TaggedEdge { curve: circle(p!(20.0, 20.0), 8.0), tag: 1_u32 }]).expect("a disc");
    let holed = apply(Operands { first: &[square(p!(0.0, 0.0), 40.0)], second: &[disc] }, Op::Subtract);
    assert!(holed.len() >= 2, "an outer contour and a hole: {holed:?}");
    let united =
        apply(Operands { first: &[square(p!(0.0, 0.0), 20.0)], second: &[square(p!(10.0, 10.0), 20.0)] }, Op::Union);
    assert_eq!(united.len(), 1, "the union of two overlapping squares is one contour: {united:?}");
}

#[test]
fn an_arc_of_an_ellipse_alone_is_an_open_chain_on_the_ellipse() {
    let half = oval(Oval {
        centre: Point2::ORIGIN,
        along_x: 10.0,
        along_y: 4.0,
        start: 0.0,
        sweep: Sweep::Part(Angle::HALF_TURN),
    });
    let got = found(vec![half.clone()]);
    assert!(got.list.is_empty() && got.outlines.is_empty(), "an arc of an ellipse alone bounds nothing: {got:?}");
    let laid = half.polyline(Length::mm(0.005));
    let far = laid.iter().map(|q| ((q.x / 10.0).powi(2) + (q.y / 4.0).powi(2) - 1.0).abs()).fold(0.0, f64::max);
    assert!(far < 1e-9 && laid.iter().all(|q| q.y >= -1e-9), "the chain runs off the upper half by {far:e}");
}
