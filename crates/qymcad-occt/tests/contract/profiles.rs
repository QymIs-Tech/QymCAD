//! PRISMS OF CURVED PROFILES: an ellipse, a half ellipse closed by its axis, a closed spline through nodes, a ring of a
//! spline round an elliptic hole, and an open spline closed by a line, each pushed into a prism. Seeded over the size
//! (0.5 mm to 500 mm across) and the number of nodes of the spline (4 to 12): every prism lands with one wall per curve
//! of its profile and two caps, of the volume its profile's area times its height, and passes every invariant of a
//! landed body.

use std::f64::consts::{PI, TAU};

use qymcad_curve2::wire::{ProfileWire, encode_curves};
use qymcad_curve2::{BSpline, Closure, Curve, EllipseArc2, Segment2, SplineThrough, Sweep};
use qymcad_kernel_port::{Combine, PrismAsk, PrismReach, Profiles, ToolEnds, ToolSpan, Work};
use qymcad_math::{Angle, Frame3, Length, Point2, Vec2};

use super::fixture::{Ask, Kernel};
use super::invariant::{Neighbours, faults};
use super::kit::{Way, square, square_run, wire};

/// The body every prism lands as.
const PRISM: u64 = 1;

/// How many seeded cases each profile class is built at.
const CASES: u64 = 6;

/// How far the volume may stand from the area times the height, as a share: the area of a spline is summed over its
/// polyline laid at a sag of a millionth of its size, far finer than this.
const VOLUME_SHARE: f64 = 1e-5;

/// A small seeded generator (64-bit linear congruential, the constants of Knuth's MMIX): the cases are the same on
/// every run and every machine.
struct Seeded {
    /// The state.
    state: u64,
}

impl Seeded {
    /// The generator of `seed`.
    fn new(seed: u64) -> Seeded {
        Seeded { state: seed.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407) }
    }

    /// A number in [0, 1).
    fn unit(&mut self) -> f64 {
        self.state = self.state.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
        let top = u32::try_from(self.state >> 32).unwrap_or(u32::MAX);
        f64::from(top) / f64::from(u32::MAX)
    }
}

/// A profile of the seeded case: its wire, how many curves it holds, and its exact or summed area.
struct Profile {
    /// The wire.
    wire: ProfileWire,
    /// The curves of all its loops.
    curves: usize,
    /// Its area, mm^2.
    area: f64,
}

/// The class of a profile.
#[derive(Clone, Copy, Debug)]
enum Class {
    /// A whole ellipse.
    Ellipse,
    /// A half ellipse closed along its major axis.
    HalfEllipse,
    /// A closed spline through nodes.
    Spline,
    /// A closed spline round an elliptic hole.
    SplineRing,
    /// An open spline through five nodes closed by the line between its ends.
    SplineAndLine,
}

/// The semi-axes of an ellipse, along X and along Y, mm.
#[derive(Clone, Copy)]
struct Axes {
    /// Along X.
    a: f64,
    /// Along Y.
    b: f64,
}

/// The ellipse of `axes` about the origin, from its start through `sweep`.
fn ellipse(axes: Axes, sweep: Sweep) -> Curve {
    Curve::Oval(EllipseArc2 {
        centre: Point2::ORIGIN,
        major: Vec2 { x: axes.a, y: 0.0 },
        minor: Vec2 { x: 0.0, y: axes.b },
        start: Angle::ZERO,
        sweep,
    })
}

/// How many points each curve of a loop is sampled at for its area: the area of a sampled closed spline converges
/// as the square of the step, a hundred-thousandth of its size and below at this count.
const SAMPLES: u32 = 20_000;

/// The area a closed loop of curves encloses, summed over points sampled evenly along each curve's parameter.
fn area_of(curves: &[Curve]) -> f64 {
    let points: Vec<Point2> = curves
        .iter()
        .flat_map(|c| {
            let run = c.range();
            (0..SAMPLES).map(move |i| c.at(run.from + (run.to - run.from) * f64::from(i) / f64::from(SAMPLES)))
        })
        .collect();
    qymcad_math::ring_area(&points).abs()
}

/// A closed spline through `nodes` nodes on a circle of radius `r` wobbled by a third.
fn spline(seed: &mut Seeded, nodes: usize, r: f64) -> Curve {
    let count = f64::from(u32::try_from(nodes).expect("a few nodes"));
    let nodes: Vec<Point2> = (0..nodes)
        .map(|i| {
            let t = TAU * f64::from(u32::try_from(i).expect("a few nodes")) / count;
            let rho = r * (1.0 + 0.3 * (seed.unit() - 0.5));
            Point2 { x: rho * t.cos(), y: rho * t.sin() }
        })
        .collect();
    let through = SplineThrough { nodes, handles: Vec::new(), closure: Closure::Closed };
    Curve::Spline(BSpline::through(&through).expect("a closed spline through its nodes"))
}

/// The profile of `class` for one seeded case of size `r`.
fn profile(class: Class, seed: &mut Seeded, r: f64) -> Profile {
    let (a, b) = (r, r * (0.3 + 0.6 * seed.unit()));
    match class {
        Class::Ellipse => {
            Profile { wire: wire(&[ellipse(Axes { a, b }, Sweep::Whole)], &[]), curves: 1, area: PI * a * b }
        }
        Class::HalfEllipse => {
            let half = ellipse(Axes { a, b }, Sweep::Part(Angle::radians(PI)));
            let chord = Curve::Line(Segment2 { from: Point2 { x: -a, y: 0.0 }, to: Point2 { x: a, y: 0.0 } });
            Profile { wire: wire(&[half, chord], &[]), curves: 2, area: 0.5 * PI * a * b }
        }
        Class::Spline => {
            let nodes = 4 + usize::try_from(seed.state % 9).expect("a few");
            let outer = spline(seed, nodes, r);
            let area = area_of(std::slice::from_ref(&outer));
            Profile { wire: wire(&[outer], &[]), curves: 1, area }
        }
        Class::SplineRing => {
            let nodes = 4 + usize::try_from(seed.state % 9).expect("a few");
            let outer = spline(seed, nodes, r);
            let hole = ellipse(Axes { a: 0.3 * r, b: 0.2 * r }, Sweep::Whole);
            let area = area_of(std::slice::from_ref(&outer)) - PI * 0.3 * r * 0.2 * r;
            Profile { wire: wire(&[outer], &[vec![hole]]), curves: 2, area }
        }
        Class::SplineAndLine => {
            // five nodes over the top of a circle of `r`, wobbled, from (r, 0) round to (-r, 0)
            let nodes: Vec<Point2> = (0..5)
                .map(|i| {
                    let t = PI * f64::from(i) / 4.0;
                    let rho = if i == 0 || i == 4 { r } else { r * (1.0 + 0.3 * (seed.unit() - 0.5)) };
                    Point2 { x: rho * t.cos(), y: rho * t.sin() }
                })
                .collect();
            let first = nodes[0];
            let last = nodes[4];
            let through = SplineThrough { nodes, handles: Vec::new(), closure: Closure::Open };
            let arch = Curve::Spline(BSpline::through(&through).expect("an open spline through its nodes"));
            let base = Curve::Line(Segment2 { from: last, to: first });
            let area = area_of(&[arch.clone(), base.clone()]);
            Profile { wire: wire(&[arch, base], &[]), curves: 2, area }
        }
    }
}

#[test]
fn every_curved_profile_pushes_into_a_prism_of_its_area_and_one_wall_per_curve() {
    let mut faults_found = Vec::new();
    for class in [Class::Ellipse, Class::HalfEllipse, Class::Spline, Class::SplineRing, Class::SplineAndLine] {
        for case in 0..CASES {
            let mut seed = Seeded::new(case * 7919 + 13);
            let r = 10f64.powf(3.0 * seed.unit() - 0.3);
            let height = 0.7 * r;
            let shape = profile(class, &mut seed, r);
            let reach =
                PrismReach::Span(ToolSpan { start: Length::mm(0.0), length: Length::mm(height), ends: ToolEnds::Kept });
            let profiles = Profiles { plane: Frame3::WORLD, regions: vec![shape.wire] };
            let work = Work::Prism(PrismAsk { profiles, reach, combine: Combine::NewBody });
            let what = format!("{class:?} case {case}, {r:.3} mm across");
            let mut k = Kernel::new();
            let landed = match k.apply(Ask::new_body(PRISM, work)) {
                Ok(landed) => landed,
                Err(refusal) => {
                    faults_found.push(format!("{what}: refused {:?}; noted {:?}", refusal.reason, k.notes()));
                    continue;
                }
            };
            let faces = k.faces(PRISM).len();
            if faces != shape.curves + 2 {
                faults_found.push(format!("{what}: {faces} faces, not {} walls and two caps", shape.curves));
            }
            let volume = k.volume(PRISM);
            let want = shape.area * height;
            if (volume - want).abs() > VOLUME_SHARE * want {
                faults_found.push(format!("{what}: volume {volume}, the area times the height {want}"));
            }
            faults_found
                .extend(faults(&k, &landed, Neighbours::OneFacePerSurface).into_iter().map(|f| format!("{what}: {f}")));
        }
    }
    assert!(faults_found.is_empty(), "prisms of curved profiles:\n{}", faults_found.join("\n"));
}

/// One flawed drawing and the solid it stands for.
struct Flawed {
    name: String,
    regions: Vec<ProfileWire>,
    faces: usize,
    edges: usize,
    area: f64,
}

/// The height every flawed drawing is pushed to, mm.
const FLAWED_HEIGHT: f64 = 5.0;

/// A PROFILE COMES IN AS IT IS DRAWN, its flaws cleaned: a side of no length in a loop, a loop whose end misses its
/// start by a tenth of a micron (under the weld of a profile, 1e-3 mm), an outer loop run clockwise, a hole of each of
/// the four windings of it and its outer loop, two squares drawn side by side as two regions; two rings whose regions
/// meet - 100 round 60 and 60 round 20 - fuse keeping the centre hole of 20, 9 600 mm^2 and not the 10 000 of a solid
/// slab; an island of 10 in the hole of the ring stays an island, 6 400 + 100 mm^2. Each lands as the solid it stands
/// for - a block whose sides are one face each, the hole a hole - of its area times its height.
#[test]
fn a_profile_with_the_flaws_of_a_drawing_lands_as_the_solid_it_stands_for() {
    let p = |x: f64, y: f64| Point2 { x, y };
    let line = |from: Point2, to: Point2| Curve::Line(Segment2 { from, to });
    let mut with_a_dot = square(p(0.0, 0.0), 10.0);
    with_a_dot.insert(1, line(p(10.0, 0.0), p(10.0, 0.0)));
    let mut open_by_a_micron = square(p(0.0, 0.0), 10.0);
    open_by_a_micron[3] = line(p(0.0, 10.0), p(0.0, 0.0001));
    let ring = |outer: f64, hole: f64| {
        let inset = (outer - hole) / 2.0;
        let start = (100.0 - outer) / 2.0;
        wire(&square(p(start, start), outer), &[square(p(start + inset, start + inset), hole)])
    };
    let mut rows = vec![
        Flawed {
            name: "a side of no length".into(),
            regions: vec![encode_curves(&with_a_dot)],
            faces: 6,
            edges: 12,
            area: 100.0,
        },
        Flawed {
            name: "a loop open by a tenth of a micron".into(),
            regions: vec![encode_curves(&open_by_a_micron)],
            faces: 6,
            edges: 12,
            area: 100.0,
        },
        Flawed {
            name: "the outer loop run clockwise".into(),
            regions: vec![encode_curves(&square_run(p(0.0, 0.0), 10.0, Way::Clockwise))],
            faces: 6,
            edges: 12,
            area: 100.0,
        },
        Flawed {
            name: "two squares side by side".into(),
            regions: vec![encode_curves(&square(p(0.0, 0.0), 10.0)), encode_curves(&square(p(10.0, 0.0), 10.0))],
            faces: 6,
            edges: 12,
            area: 200.0,
        },
        Flawed {
            name: "two rings fused round the centre hole".into(),
            regions: vec![ring(100.0, 60.0), ring(60.0, 20.0)],
            faces: 10,
            edges: 24,
            area: 9600.0,
        },
        Flawed {
            name: "an island in the hole of a ring".into(),
            regions: vec![ring(100.0, 60.0), encode_curves(&square(p(45.0, 45.0), 10.0))],
            faces: 16,
            edges: 36,
            area: 6500.0,
        },
    ];
    for outer in [Way::CounterClockwise, Way::Clockwise] {
        for hole in [Way::CounterClockwise, Way::Clockwise] {
            let wire = wire(&square_run(p(0.0, 0.0), 10.0, outer), &[square_run(p(3.0, 3.0), 4.0, hole)]);
            let name = format!("a hole run {hole:?} in an outer loop run {outer:?}");
            rows.push(Flawed { name, regions: vec![wire], faces: 10, edges: 24, area: 84.0 });
        }
    }
    let mut found = Vec::new();
    for row in rows {
        let reach = PrismReach::Span(ToolSpan {
            start: Length::mm(0.0),
            length: Length::mm(FLAWED_HEIGHT),
            ends: ToolEnds::Kept,
        });
        let profiles = Profiles { plane: Frame3::WORLD, regions: row.regions };
        let work = Work::Prism(PrismAsk { profiles, reach, combine: Combine::NewBody });
        let mut k = Kernel::new();
        let landed = match k.apply(Ask::new_body(PRISM, work)) {
            Ok(landed) => landed,
            Err(refusal) => {
                found.push(format!("{}: refused {:?}", row.name, refusal.reason));
                continue;
            }
        };
        found.extend(
            faults(&k, &landed, Neighbours::OneFacePerSurface).into_iter().map(|f| format!("{}: {f}", row.name)),
        );
        let faces = k.faces(PRISM).len();
        let edges = k.edges(PRISM).len();
        let volume = k.volume(PRISM);
        let want = row.area * FLAWED_HEIGHT;
        if faces != row.faces || edges != row.edges || (volume - want).abs() > VOLUME_SHARE * want {
            found.push(format!(
                "{}: {faces} faces, {edges} edges, {volume:.6} mm^3; not {}, {} and {want}",
                row.name, row.faces, row.edges
            ));
        }
    }
    assert!(found.is_empty(), "flawed drawings:\n{}", found.join("\n"));
}
