//! A CUTTER SWEPT ALONG A MOVE IS READ EXACTLY over any point: held against the cutter stamped at a thousand places of
//! the same move. The stamps stand on the true sweep, so none is lower than the answer, and the answer is no lower than
//! the nearest stamp by more than the move goes between two of them.

use proptest::prelude::*;
use qymcad_curve2::Winding;
use qymcad_math::{Box2, Length, Point2, Point3};
use qymcad_toolpath::{ArcTo, Bottom, Course, CutterSwept, Helix, Sweep3};

/// How many places of a move the cutter is stamped at.
const STAMPS: u32 = 1000;

/// A straight move with ends in a box of 40 x 40 x 10, or a turn of any sweep about the origin.
fn course() -> impl Strategy<Value = Course> {
    let place = || (-20.0..20.0, -20.0..20.0, -10.0..0.0).prop_map(|(x, y, z)| Point3 { x, y, z });
    let straight = (place(), place()).prop_map(|(from, to)| Course::Straight { from, to });
    let down = (place(), -10.0..0.0).prop_map(|(from, z)| Course::Straight { from, to: Point3 { z, ..from } });
    let turn = (0.5..15.0, 0.0..360.0, 5.0..355.0, any::<bool>(), -10.0..0.0, -10.0..0.0).prop_map(
        |(radius, start, sweep, counter, low, high)| {
            let centre = Point2 { x: 1.0, y: -2.0 };
            let way = if counter { 1.0 } else { -1.0 };
            let end = |angle: f64, z: f64| {
                let angle = angle.to_radians();
                Point3 { x: centre.x + radius * angle.cos(), y: centre.y + radius * angle.sin(), z }
            };
            let turn = if counter { Winding::CounterClockwise } else { Winding::Clockwise };
            let arc = ArcTo { to: end(start + way * sweep, high), centre, turn };
            Course::Round(Helix::new(end(start, low), &arc).expect("a turn"))
        },
    );
    // a level move as often as a sloping one: engraving and every pass of a contour are level
    let level = (place(), place()).prop_map(|(from, to)| Course::Straight { from, to: Point3 { z: from.z, ..to } });
    prop_oneof![3 => straight, 1 => down, 2 => level, 4 => turn]
}

/// A cutter of any bottom: a radius, and a corner, a flat of the tip as shares of it.
fn cutter() -> impl Strategy<Value = CutterSwept> {
    let bottom = prop_oneof![
        2 => Just(Shape::Flat),
        2 => (0.05..=1.0).prop_map(|corner| Shape::Rounded { corner }),
        2 => (prop_oneof![Just(0.0), 0.0..0.9], 0.1..3.0).prop_map(|(tip, rise)| Shape::Pointed { tip, rise }),
        2 => (prop_oneof![Just(0.0), 0.0..0.4], 0.05..0.5, 0.1..8.0)
            .prop_map(|(flat, corner, rise)| Shape::Tapered { flat, corner, rise }),
    ];
    (0.5..8.0, bottom).prop_map(|(radius, shape)| CutterSwept {
        radius: Length::mm(radius),
        bottom: match shape {
            Shape::Flat => Bottom::Flat,
            Shape::Rounded { corner } => Bottom::Rounded { corner: Length::mm(corner * radius) },
            Shape::Pointed { tip, rise } => Bottom::Pointed { tip: Length::mm(tip * radius), rise },
            Shape::Tapered { flat, corner, rise } => {
                Bottom::Tapered { flat: Length::mm(flat * radius), corner: Length::mm(corner * radius), rise }
            }
        },
    })
}

/// A bottom with its sizes as shares of the radius.
#[derive(Clone, Copy, Debug)]
enum Shape {
    Flat,
    Rounded { corner: f64 },
    Pointed { tip: f64, rise: f64 },
    Tapered { flat: f64, corner: f64, rise: f64 },
}

/// `cutter` with every place of its bottom `by` mm farther from the axis: over a point it stands no higher than
/// `cutter` does from a place `by` nearer.
fn wider(cutter: CutterSwept, by: f64) -> CutterSwept {
    CutterSwept {
        radius: Length::mm(cutter.radius.mm + by),
        bottom: match cutter.bottom {
            Bottom::Pointed { tip, rise } => Bottom::Pointed { tip: Length::mm(tip.mm + by), rise },
            Bottom::Tapered { flat, corner, rise } => Bottom::Tapered { flat: Length::mm(flat.mm + by), corner, rise },
            Bottom::Flat | Bottom::Rounded { .. } => cutter.bottom,
        },
    }
}

/// A cutter carried along a way up to a share of it.
#[derive(Clone, Copy, Debug)]
struct Carried {
    course: Course,
    cutter: CutterSwept,
    upto: f64,
}

impl Carried {
    fn swept(self) -> Sweep3 {
        Sweep3::new(self.course, self.cutter).upto(self.upto)
    }

    /// The lowest of the stamps that cover `at`.
    fn stamped(self, at: Point2) -> Option<f64> {
        (0..=STAMPS)
            .map(|k| self.course.at(self.upto * f64::from(k) / f64::from(STAMPS)))
            .filter(|place| place.flat().distance(at) <= self.cutter.radius.mm)
            .map(|place| place.z + self.cutter.over(place.flat().distance(at)))
            .reduce(f64::min)
    }
}

/// Any cutter along any move, gone any share of it.
fn carried() -> impl Strategy<Value = Carried> {
    (course(), cutter(), prop_oneof![Just(1.0), 0.0..=1.0]).prop_map(|(course, cutter, upto)| Carried {
        course,
        cutter,
        upto,
    })
}

proptest! {
    #![proptest_config(ProptestConfig { cases: 2048, ..ProptestConfig::default() })]

    #[test]
    fn a_cutter_passes_over_a_point_as_low_as_its_stamps_and_no_lower(
        carried in carried(),
        x in -30.0..30.0,
        y in -30.0..30.0,
    ) {
        let at = Point2 { x, y };
        let exact = carried.swept().lowest_over(at);
        if let Some(stamp) = carried.stamped(at) {
            let exact = exact.expect("a stamp covers the point and the sweep does not");
            prop_assert!(exact <= stamp + 1e-6, "the sweep is higher than a stamp: {exact} over {stamp}");
        }
        if let Some(exact) = exact {
            // how far the move goes between two stamps, and how much it drops on the way: the stamp next to the lowest
            // place stands no farther than that from it
            let step = carried.course.length() / f64::from(STAMPS);
            let drop = (carried.course.to().z - carried.course.from().z).abs() / f64::from(STAMPS);
            let stamp = Carried { cutter: wider(carried.cutter, step), ..carried }.stamped(at);
            let stamp = stamp.expect("the sweep covers a point no stamp of a hair wider cutter does");
            prop_assert!(stamp <= exact + drop + 1e-9, "no stamp goes as low as {exact}: {stamp}");
        }
    }

    #[test]
    fn what_a_cutter_covers_lies_in_its_box_and_in_the_runs_of_its_line(
        carried in carried(),
        x in -30.0..30.0,
        y in -30.0..30.0,
    ) {
        let swept = carried.swept();
        if swept.lowest_over(Point2 { x, y }).is_some() {
            let Box2::Spanned(span) = swept.bounds() else { panic!("a sweep with a point has a box") };
            prop_assert!(span.min.x - 1e-9 <= x && x <= span.max.x + 1e-9, "x {x} out of {span:?}");
            prop_assert!(span.min.y - 1e-9 <= y && y <= span.max.y + 1e-9, "y {y} out of {span:?}");
            let runs: Vec<_> = swept.reaching().at(y).collect();
            prop_assert!(runs.iter().any(|run| run.from - 1e-9 <= x && x <= run.to + 1e-9), "x {x} out of {runs:?}");
        }
    }

    /// A drill going straight down leaves its cone: the lowest over a point is the tip raised by the slope of the
    /// point.
    #[test]
    fn a_pointed_cutter_straight_down_leaves_its_cone(radius in 0.5..8.0_f64, rise in 0.1..1.5_f64, off in 0.0..1.0_f64) {
        let from = Point3 { x: 3.0, y: 4.0, z: 5.0 };
        let course = Course::Straight { from, to: Point3 { z: -6.0, ..from } };
        let cutter = CutterSwept { radius: Length::mm(radius), bottom: Bottom::Pointed { tip: Length::mm(0.0), rise } };
        let swept = Sweep3::new(course, cutter);
        let away = off * radius * 0.999;
        let over = swept.lowest_over(Point2 { x: 3.0 + away, y: 4.0 }).expect("under the drill");
        prop_assert!((over - (-6.0 + rise * away)).abs() < 1e-9, "{over}");
    }

    #[test]
    fn a_course_begins_and_ends_at_its_ends_and_is_as_long_as_its_chords(course in course()) {
        prop_assert!(course.at(0.0).distance(course.from()) < 1e-9);
        prop_assert!(course.at(1.0).distance(course.to()) < 1e-9);
        let place = |k: u32| course.at(f64::from(k) / f64::from(STAMPS));
        let chords: f64 = (0..STAMPS).map(|k| place(k).distance(place(k + 1))).sum();
        prop_assert!((course.length() - chords).abs() <= 1e-4 * chords + 1e-9, "{} against {chords}", course.length());
    }
}
