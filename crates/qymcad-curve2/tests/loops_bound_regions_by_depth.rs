//! LOOPS BOUND REGIONS BY HOW DEEP EACH STANDS IN THE OTHERS, over generated nests of squares and circles laid in any
//! order and turned any way round: the area of the regions is the sum of the areas with the sign of the depth; a place
//! stands in a region exactly when an odd count of the loops hold it; every loop of the answer is one given, turned
//! counter-clockwise; a region in the hole of another comes before it. Loops that cross or stand open are refused; loops that touch, and one given twice, are not.

use proptest::prelude::*;
use qymcad_curve2::arrange::Region;
use qymcad_curve2::{Arc2, Contour, Curve, LoopsRefusal, Segment2, Sweep, TaggedEdge, Winding, regions_by_depth};
use qymcad_math::{Angle, Point2};

/// A square by its centre and half its side.
fn square(centre: Point2, half: f64) -> Contour<u32> {
    let at = |x: f64, y: f64| Point2 { x: centre.x + x * half, y: centre.y + y * half };
    let c = [at(-1.0, -1.0), at(1.0, -1.0), at(1.0, 1.0), at(-1.0, 1.0)];
    let side = |k: usize| TaggedEdge { curve: Curve::Line(Segment2 { from: c[k], to: c[(k + 1) % 4] }), tag: 0 };
    Contour::new((0..4).map(side).collect()).expect("a square")
}

/// A circle by its centre and radius.
fn circle(centre: Point2, radius: f64) -> Contour<u32> {
    let arc = Arc2 { centre, radius, start: Angle::ZERO, sweep: Sweep::Whole };
    Contour::new(vec![TaggedEdge { curve: Curve::Round(arc), tag: 1 }]).expect("a circle")
}

/// A loop of a nest: its place across the sheet, how deep in its nest it stands, its shape and the way round it runs.
#[derive(Clone, Debug)]
struct Drawn {
    nest: u8,
    depth: u8,
    shape: Shape,
    way: Winding,
}

/// The shape of a loop.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Shape {
    Square,
    Circle,
}

/// How far apart the nests stand, and the half of the outermost loop of one; each deeper loop is 0.6 of it.
const APART: f64 = 100.0;
const OUTERMOST: f64 = 40.0;

impl Drawn {
    fn centre(&self) -> Point2 {
        Point2 { x: f64::from(self.nest) * APART, y: 0.0 }
    }

    /// Half the side or the radius: 0.6 a level, so a square fits into the circle round it and a circle into a square.
    fn half(&self) -> f64 {
        OUTERMOST * 0.6f64.powi(i32::from(self.depth))
    }

    fn contour(&self) -> Contour<u32> {
        let laid = match self.shape {
            Shape::Circle => circle(self.centre(), self.half()),
            Shape::Square => square(self.centre(), self.half()),
        };
        laid.canonical(self.way)
    }

    /// How far `p` stands out of the loop, by the measure of its shape; below zero inside.
    fn off(&self, p: Point2) -> f64 {
        let off = p - self.centre();
        let reach = match self.shape {
            Shape::Circle => off.x.hypot(off.y),
            Shape::Square => off.x.abs().max(off.y.abs()),
        };
        reach - self.half()
    }

    fn holds(&self, p: Point2) -> bool {
        self.off(p) < 0.0
    }
}

/// Up to three nests of up to five loops, shuffled.
fn nests() -> impl Strategy<Value = Vec<Drawn>> {
    let shape = || prop_oneof![Just(Shape::Square), Just(Shape::Circle)];
    let way = || prop_oneof![Just(Winding::Clockwise), Just(Winding::CounterClockwise)];
    prop::collection::vec(prop::collection::vec((shape(), way()), 1..6), 1..4).prop_flat_map(|nests| {
        let mut drawn = Vec::new();
        for (nest, loops) in (0u8..).zip(nests) {
            for (depth, (shape, way)) in (0u8..).zip(loops) {
                drawn.push(Drawn { nest, depth, shape, way });
            }
        }
        Just(drawn).prop_shuffle()
    })
}

fn area(region: &Region<u32>) -> f64 {
    region.outer.signed_area() - region.holes.iter().map(Contour::signed_area).sum::<f64>()
}

proptest! {
    #[test]
    fn loops_nested_to_any_depth_come_back_as_regions_whose_areas_add_up(drawn in nests(), look in 0.0..1.0f64) {
        let loops: Vec<Contour<u32>> = drawn.iter().map(Drawn::contour).collect();
        let regions = regions_by_depth(&loops).expect("nested loops bound regions");
        let signed = |one: &Drawn| {
            let size = one.contour().signed_area().abs();
            if one.depth.is_multiple_of(2) { size } else { -size }
        };
        let wanted: f64 = drawn.iter().map(signed).sum();
        let got: f64 = regions.iter().map(area).sum();
        prop_assert!((got - wanted).abs() < 1e-6 * OUTERMOST * OUTERMOST, "{got} of {wanted}");
        prop_assert_eq!(regions.iter().map(|one| one.holes.len() + 1).sum::<usize>(), loops.len(), "every loop once");
        for (place, region) in regions.iter().enumerate() {
            // what stands in a hole of a region comes before it
            let late = regions[place..].iter().any(|later| region.holes.iter().any(|hole| hole.holds_whole(&later.outer)));
            prop_assert!(!late, "a region in the hole of another comes after it");
            let turned = region.holes.iter().chain([&region.outer]).all(|one| one.signed_area() > 0.0);
            prop_assert!(turned, "a loop runs clockwise");
        }
        // a place along a line through each nest, not on an edge
        for nest in 0..4u8 {
            let off = look * OUTERMOST;
            let p = Point2 { x: f64::from(nest) * APART + off, y: off * 0.3 };
            let near = drawn.iter().any(|one| one.off(p).abs() < 0.1);
            let odd = drawn.iter().filter(|one| one.holds(p)).count() % 2 == 1;
            let inside = regions.iter().filter(|region| region.contains(p)).count();
            prop_assert!(near || inside == usize::from(odd), "{p:?} stands in {inside} regions");
        }
    }
}

#[test]
fn loops_that_touch_are_told_apart_and_one_given_twice_bounds_one_region() {
    let at = |x: f64| Point2 { x, y: 0.0 };
    // side by side with a common side; one inside the other against its side
    let beside = regions_by_depth(&[square(at(0.0), 10.0), square(at(20.0), 10.0)]).expect("side by side");
    assert_eq!(beside.iter().map(|one| one.holes.len()).collect::<Vec<_>>(), [0, 0]);
    let against = regions_by_depth(&[square(at(5.0), 5.0), square(at(0.0), 10.0)]).expect("against the side");
    assert_eq!(against.iter().map(|one| one.holes.len()).collect::<Vec<_>>(), [1]);
    let twice = regions_by_depth(&[square(at(0.0), 10.0), square(at(0.0), 10.0)]).expect("given twice");
    assert_eq!(twice.len(), 1);
    let round = regions_by_depth(&[circle(at(0.0), 10.0), circle(at(0.0), 10.0)]).expect("a circle given twice");
    assert_eq!(round.iter().map(|one| one.holes.len()).collect::<Vec<_>>(), [0]);
    assert_eq!(regions_by_depth::<u32>(&[]).map(|regions| regions.len()), Ok(0), "no loop bounds no region");
}

#[test]
fn loops_that_cross_or_stand_open_are_refused() {
    let at = |x: f64| Point2 { x, y: 0.0 };
    assert_eq!(regions_by_depth(&[square(at(0.0), 10.0), circle(at(9.0), 5.0)]), Err(LoopsRefusal::Crossing));
    let line = Curve::Line(Segment2 { from: at(0.0), to: at(5.0) });
    let open = Contour::new(vec![TaggedEdge { curve: line, tag: 0u32 }]).expect("a line");
    assert_eq!(regions_by_depth(&[open]), Err(LoopsRefusal::Open));
}
