//! Which contour is a hole of which, read off the regions a sketch encloses: of three nested rectangles each takes the
//! nearest enclosing one as its parent, not the outermost; a tab pressed against the boundary of the outer one is no
//! hole of it but a part of its boundary; contours side by side have no parent; an outer one drawn around a lone
//! contour afterwards takes it as its hole.
//!
//! The released program kept the relation as a field of the contour records of a sketch (`contour_parent`); here it is
//! the hole list of a region (`Region::holes`), the one place the sketch reads it from.

use qymcad_curve2::Curve;
use qymcad_curve2::Segment2;
use qymcad_curve2::arrange::{Region, TaggedCurve, regions};
use qymcad_curve2::polygon::{Loops, touches};
use qymcad_math::{Point2, tol};

#[macro_use]
#[expect(dead_code, reason = "each probe of the curves takes what it needs of the shared kit")]
#[path = "common/kit.rs"]
mod kit;

/// A rectangle by its lower and upper corners.
#[derive(Clone, Copy)]
struct Rect {
    low: Point2,
    high: Point2,
}

impl Rect {
    fn corners(self) -> [Point2; 4] {
        [self.low, p!(self.high.x, self.low.y), self.high, p!(self.low.x, self.high.y)]
    }

    fn sides(self) -> Vec<Curve> {
        let c = self.corners();
        (0..4).map(|k| Curve::Line(Segment2 { from: c[k], to: c[(k + 1) % 4] })).collect()
    }

    fn area(self) -> f64 {
        (self.high.x - self.low.x) * (self.high.y - self.low.y)
    }
}

/// The regions of the rectangles, each side tagged by the place of its rectangle, largest outer boundary first.
fn regions_of(rects: &[Rect]) -> Vec<Region<usize>> {
    let curves: Vec<TaggedCurve<usize>> = rects
        .iter()
        .enumerate()
        .flat_map(|(tag, r)| r.sides().into_iter().map(move |curve| TaggedCurve { curve, tag }))
        .collect();
    let mut list = regions(&curves, tol::WELD).list;
    list.sort_by(|a, b| b.outer.signed_area().total_cmp(&a.outer.signed_area()));
    list
}

/// The areas of the holes of a region.
fn hole_areas(region: &Region<usize>) -> Vec<f64> {
    region.holes.iter().map(|h| h.signed_area().abs()).collect()
}

#[test]
fn nesting_points_to_the_closest_parent() {
    let rects = [
        Rect { low: p!(0.0, 0.0), high: p!(100.0, 100.0) },
        Rect { low: p!(10.0, 10.0), high: p!(90.0, 90.0) },
        Rect { low: p!(20.0, 20.0), high: p!(80.0, 80.0) },
    ];
    let found = regions_of(&rects);
    assert_eq!(found.len(), 3, "{found:#?}");
    let near = |got: &[f64], want: f64| got.len() == 1 && (got[0] - want).abs() < 1e-6;
    assert!(near(&hole_areas(&found[0]), rects[1].area()), "the only hole of the outer one is the middle one");
    assert!(near(&hole_areas(&found[1]), rects[2].area()), "the hole of the middle one is the inner one");
    assert!(found[2].holes.is_empty(), "the inner one has no holes");
}

#[test]
fn a_contour_touching_the_boundary_is_not_a_hole() {
    // an outer 100 x 100 and a 10 x 20 tab pressed against its boundary by its left side, at x = 0
    let outer = Rect { low: p!(0.0, 0.0), high: p!(100.0, 100.0) };
    let tab = Rect { low: p!(0.0, 40.0), high: p!(10.0, 60.0) };
    assert!(touches(Loops { outer: &outer.corners(), inner: &tab.corners() }), "GUARD: the tab touches the outer one");
    let found = regions_of(&[outer, tab]);
    assert!(found.iter().all(|r| r.holes.is_empty()), "a touching contour entered the holes: {found:#?}");
    let mut got: Vec<f64> = found.iter().map(|r| r.outer.signed_area()).collect();
    got.sort_by(f64::total_cmp);
    let want = [tab.area(), outer.area() - tab.area()];
    assert!(got.len() == 2 && got.iter().zip(want).all(|(g, w)| (g - w).abs() < 1e-6), "regions of {got:?}");
}

#[test]
fn disjoint_contours_have_no_parent() {
    let found = regions_of(&[
        Rect { low: p!(0.0, 0.0), high: p!(10.0, 10.0) },
        Rect { low: p!(50.0, 50.0), high: p!(60.0, 60.0) },
    ]);
    assert_eq!(found.len(), 2);
    assert!(found.iter().all(|r| r.holes.is_empty()), "a standalone contour holds another: {found:#?}");
}

#[test]
fn nesting_follows_sketch_edits() {
    let small = Rect { low: p!(10.0, 10.0), high: p!(20.0, 20.0) };
    let alone = regions_of(&[small]);
    assert!(alone.len() == 1 && alone[0].holes.is_empty(), "while it stands alone it holds nothing");
    let found = regions_of(&[small, Rect { low: p!(0.0, 0.0), high: p!(100.0, 100.0) }]);
    let holes = hole_areas(&found[0]);
    assert!(holes.len() == 1 && (holes[0] - small.area()).abs() < 1e-6, "the small one is a hole of the new outer one");
}
