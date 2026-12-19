//! TABS STAND ON THE STRAIGHT SIDES, off the corners: round a rectangle of generated size with its corners rounded -
//! by arcs, or by the short chords a spline is laid as - the cutter crosses every tab, outside and inside, along a
//! straight side, never round a corner. Reported behaviour: the tabs of a contour round a rounded rectangle stood
//! at random places, some on the corners.

use proptest::prelude::*;
use qymcad_curve2::Contour;
use qymcad_math::{Length, Point2, Vec2, tol};
use qymcad_toolpath::{Direction, MoveKind, ProfileJob, Side, Start, Tabs, TabsSpec, Toolpath};

#[expect(dead_code, reason = "each probe of the toolpath takes what it needs of the shared kit")]
#[path = "common/kit.rs"]
mod kit;

/// In how many chords a corner laid as a spline is drawn.
const CHORDS: u32 = 12;

/// How the corners of the rectangle are rounded.
#[derive(Clone, Copy, Debug)]
enum Corners {
    /// By arcs.
    Arcs,
    /// By short chords, as a spline is laid.
    Chords,
}

/// A rectangle about the origin with its corners rounded.
#[derive(Clone, Copy, Debug)]
struct Rounded {
    size: Vec2,
    radius: f64,
    corners: Corners,
}

impl Rounded {
    /// Its outline, counter-clockwise.
    fn outline(self) -> Contour<usize> {
        let Rounded { size, radius, corners } = self;
        match corners {
            Corners::Arcs => kit::rounded_rectangle(size, radius),
            Corners::Chords => {
                let w = 0.5 * size.x - radius;
                let h = 0.5 * size.y - radius;
                let centres =
                    [Point2 { x: w, y: -h }, Point2 { x: w, y: h }, Point2 { x: -w, y: h }, Point2 { x: -w, y: -h }];
                let mut points = Vec::new();
                for quarter in 0..4u32 {
                    let Some(centre) = usize::try_from(quarter).ok().and_then(|at| centres.get(at)) else { continue };
                    for k in 0..=CHORDS {
                        let turn = f64::from(quarter * CHORDS + k) / f64::from(4 * CHORDS);
                        let angle = (turn - 0.25) * std::f64::consts::TAU;
                        points.push(Point2 { x: centre.x + radius * angle.cos(), y: centre.y + radius * angle.sin() });
                    }
                }
                kit::polygon(&points)
            }
        }
    }

    /// Whether `p` stands round a corner: past the straight stretch of both sides that meet there.
    fn round_a_corner(self, p: Point2) -> bool {
        let w = 0.5 * self.size.x - self.radius;
        let h = 0.5 * self.size.y - self.radius;
        p.x.abs() > w + tol::WELD.mm && p.y.abs() > h + tol::WELD.mm
    }
}

/// Every place the cutter is fed along at `top`, the end of each such move.
fn over_tabs(path: &Toolpath, top: f64) -> Vec<Point2> {
    let mut found = Vec::new();
    for leg in path.legs() {
        let Start::At(from) = leg.start else { continue };
        let to = leg.step.to();
        let level = (from.z - top).abs() < tol::SAME_POINT.mm && (to.z - top).abs() < tol::SAME_POINT.mm;
        if leg.step.kind() == MoveKind::Cut && level {
            found.extend([from.flat(), to.flat()]);
        }
    }
    found
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(64))]

    #[test]
    fn tabs_round_a_rounded_rectangle_stand_on_its_straight_sides(
        width in 50.0..90.0f64,
        depth in 50.0..90.0f64,
        radius in 4.0..8.0f64,
        corners in prop_oneof![Just(Corners::Arcs), Just(Corners::Chords)],
        side in prop_oneof![Just(Side::Outside), Just(Side::Inside)],
        count in 1..=4u16,
        tab in 1.0..4.0f64,
        // the steps of 2 mm stand at -6 and -7: tops between them are crossed by no whole pass
        height in 0.2..0.8f64,
    ) {
        let rounded = Rounded { size: Vec2 { x: width, y: depth }, radius, corners };
        let tabs = Tabs::new(TabsSpec { count, width: Length::mm(tab), height: Length::mm(height) }).expect("tabs");
        let laid = kit::sided(&[rounded.outline()], side);
        let job = ProfileJob { tabs: Some(tabs), ..kit::job(&laid, Direction::Climb, kit::direct()) };
        let path = job.toolpath().expect("a contour");
        let over = over_tabs(&path, kit::heights().bottom() + height);
        prop_assert!(!over.is_empty(), "no tab crossed");
        for p in over {
            prop_assert!(!rounded.round_a_corner(p), "a tab crossed round a corner at {:?}", p);
        }
    }
}

/// A D: a flat of 60 mm along X and the half circle over it, counter-clockwise from the right end of the flat.
fn d_shape() -> Contour<usize> {
    let vertices = [
        qymcad_curve2::Bulge { at: Point2 { x: 30.0, y: 0.0 }, bulge: 1.0 },
        qymcad_curve2::Bulge { at: Point2 { x: -30.0, y: 0.0 }, bulge: 0.0 },
    ];
    Contour::of_bulges(&vertices, qymcad_curve2::Closure::Closed).expect("a D is a contour")
}

/// TABS ROUND A D ARE NOT ALL LAID ON ITS FLAT: three tabs there would hold the part from one side only; they spread
/// over the half circle too.
#[test]
fn tabs_round_a_d_are_spread_over_its_half_circle_too() {
    let tabs = Tabs::new(TabsSpec { count: 3, width: Length::mm(1.0), height: Length::mm(0.5) }).expect("tabs");
    let laid = kit::sided(&[d_shape()], Side::Outside);
    let job = ProfileJob { tabs: Some(tabs), ..kit::job(&laid, Direction::Climb, kit::direct()) };
    let over = over_tabs(&job.toolpath().expect("a contour"), kit::heights().bottom() + 0.5);
    let on_round = over.iter().filter(|p| p.y > 1.0).count();
    assert!(!over.is_empty(), "no tab crossed");
    assert!(on_round > 0, "every tab stands on the flat: {over:?}");
}
