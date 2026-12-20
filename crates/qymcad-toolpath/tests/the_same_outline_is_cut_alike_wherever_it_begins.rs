//! THE SAME OUTLINE IS CUT ALIKE WHEREVER IT STANDS AND WHEREVER ITS LIST BEGINS: a rectangle - a square among them -
//! moved anywhere and its sides listed from any of them, as a face picked lists its edges in the order the kernel
//! keeps them, is pocketed and contoured along the very path of the rectangle at the origin listed from its first
//! side, moved by as much. Reported behaviour: two equal pockets of one part, cut by one cutter with one set of
//! values, were cut differently: by the side their lists began at, and - a rectangle 7 x 4 cut by a cutter of 2 at a
//! stepover of 0.8 - by whether the first ring round it clears it to its middle, as deep as four radii of the cutter,
//! where the ring after it stands exactly as narrow as the cutter clears whole.

use proptest::prelude::*;
use qymcad_curve2::arrange::Region;
use qymcad_math::{Point2, Point3, Vec2};
use qymcad_toolpath::{Direction, MoveKind, Side, Stepover, Toolpath};

#[expect(dead_code, reason = "each probe of the toolpath takes what it needs of the shared kit")]
#[path = "common/kit.rs"]
mod kit;

/// How far two paths of one outline may stand apart, mm: the rounding of the offsets at another place.
const ALIKE: f64 = 1e-6;

/// The depth of a rectangle the first ring of the pocket clears to its middle: four radii of the kit's cutter, 6 mm
/// across: 12 mm.
const CLEARED_BY_ONE_RING: f64 = 12.0;

/// A rectangle of `size` (a square where no depth is drawn) with its lower corner at `at`, counter-clockwise, its
/// sides listed from the `first`-th.
#[derive(Clone, Copy, Debug)]
struct Laid {
    at: Point2,
    size: Vec2,
    first: usize,
}

impl Laid {
    /// Its corners, counter-clockwise from the one its first side starts at.
    fn corners(self) -> Vec<Point2> {
        let Laid { at, size, first } = self;
        let corners = [
            Point2 { x: at.x, y: at.y },
            Point2 { x: at.x + size.x, y: at.y },
            Point2 { x: at.x + size.x, y: at.y + size.y },
            Point2 { x: at.x, y: at.y + size.y },
        ];
        (0..4).filter_map(|k| corners.get((k + first) % 4).copied()).collect()
    }
}

/// The path a kind of cut makes of an outline.
#[derive(Clone, Copy, Debug)]
enum Cut {
    /// A pocket, by steps of 2.
    Pocket,
    /// A contour inside it.
    Contour,
}

impl Cut {
    /// The path of `laid`.
    fn of(self, laid: Laid) -> Toolpath {
        let outline = kit::polygon(&laid.corners());
        match self {
            Cut::Pocket => {
                let step = Stepover::new(qymcad_math::Length::mm(2.0)).expect("a stepover");
                let region = Region { outer: outline, holes: Vec::new() };
                kit::pocket(std::slice::from_ref(&region), step).toolpath().expect("a pocket")
            }
            Cut::Contour => {
                let chains = kit::sided(std::slice::from_ref(&outline), Side::Inside);
                kit::job(&chains, Direction::Climb, kit::direct()).toolpath().expect("a contour")
            }
        }
    }
}

/// Every point of the path that cuts or moves, in order.
fn points(path: &Toolpath) -> Vec<Point3> {
    let kinds = [
        MoveKind::Rapid,
        MoveKind::Cut,
        MoveKind::Plunge,
        MoveKind::Ramp,
        MoveKind::LeadIn,
        MoveKind::LeadOut,
        MoveKind::Retract,
    ];
    kit::samples(path, &kinds)
}

proptest! {
    #![proptest_config(ProptestConfig { cases: 48, ..ProptestConfig::default() })]

    #[test]
    fn the_same_outline_is_cut_alike_wherever_it_stands_and_wherever_its_list_begins(
        width in 12.0..60.0f64,
        depth in prop_oneof![Just(None), Just(Some(CLEARED_BY_ONE_RING)), (12.0..60.0f64).prop_map(Some)],
        x in -100.0..100.0f64,
        y in -100.0..100.0f64,
        first in 0..4usize,
        cut in prop_oneof![Just(Cut::Pocket), Just(Cut::Contour)],
    ) {
        let size = Vec2 { x: width, y: depth.unwrap_or(width) };
        let home = cut.of(Laid { at: Point2 { x: 0.0, y: 0.0 }, size, first: 0 });
        let moved = cut.of(Laid { at: Point2 { x, y }, size, first });
        let home = points(&home);
        let moved = points(&moved);
        prop_assert_eq!(home.len(), moved.len(), "{:?}: another count of points", cut);
        for index in 0..home.len() {
            let one = home[index];
            let other = moved[index];
            let back = Point3 { x: other.x - x, y: other.y - y, z: other.z };
            prop_assert!(one.distance(back) < ALIKE, "{:?}: {:?} against {:?}", cut, one, back);
        }
    }
}
