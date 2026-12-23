//! The outlines of the pieces of the drawing given to the regions they stand in as holes.

use qymcad_math::Box2;
use rustc_hash::FxHashMap;

use super::super::boxes::{BoxGrid, typical_side};
use super::{Contour, Face};

/// The faces a walk of the graph found: its regions and the outlines of the pieces of the drawing.
#[derive(Clone, Copy)]
pub(super) struct FacesFound<'a, T: Copy> {
    pub(super) inner: &'a [Face<T>],
    pub(super) outer: &'a [Face<T>],
}

/// How many outlines past which the regions that may hold one are found on a grid of their boxes ([`holes_of`]):
/// below it the regions are walked whole for each outline, their boxes laid only for those that pass the cheaper
/// tests. Walked whole for each of the 4096 outlines of a sketch of 4096 rectangles, the holes took 67 ms a pass.
const OUTLINES_ON_A_GRID: usize = 16;

/// What the outlines gave the regions: the holes of each, and the region each stands in a hole of.
pub(super) struct Placed<T: Copy> {
    /// The holes of every region, by its place.
    pub(super) holes: Vec<Vec<Contour<T>>>,
    /// The region whose hole every region stands in, by its place: the outline of its piece of the drawing is that hole.
    pub(super) stands_in: Vec<Option<usize>>,
}

/// THE HOLES OF THE REGIONS `inner`: each outline of `outer` goes to the smallest region of another piece of the
/// drawing, larger than it, that holds its sample point - of regions of one area, the first. Past
/// [`OUTLINES_ON_A_GRID`] outlines only the regions whose boxes may hold the sample are asked, found on a grid of
/// their boxes, in their order: the same region as the walk of all of them gives.
pub(super) fn holes_of<T: Copy>(found: FacesFound<'_, T>) -> Placed<T> {
    let FacesFound { inner, outer } = found;
    let mut holes: Vec<Vec<Contour<T>>> = vec![Vec::new(); inner.len()];
    // the box of each region, laid once and only for a region that may hold an outline (of another piece of the
    // drawing, larger than it): a region holds a sample only within its box. Laid again for every outline, the regions
    // of a grid of 32 x 32 frames each round an island took 15 s a frame of a drag in a build for checks; laid for every
    // region, the boxes were 70 % of the regions of a sketch of eleven lines and circles with one outline
    let mut boxes: Vec<Option<Box2>> = vec![None; inner.len()];
    let grid = (outer.len() > OUTLINES_ON_A_GRID).then(|| {
        let laid: Vec<Box2> = inner.iter().map(|face| face.contour.bounds()).collect();
        let mut grid: BoxGrid<usize> = BoxGrid::new(typical_side(&laid));
        // a region of no box is asked for every outline, as the walk of all of them asks it
        let mut unboxed = Vec::new();
        for (k, b) in laid.iter().enumerate() {
            match b {
                Box2::Empty => unboxed.push(k),
                Box2::Spanned(_) => grid.put(k, *b),
            }
            if let Some(slot) = boxes.get_mut(k) {
                *slot = Some(*b);
            }
        }
        Held { grid, unboxed }
    });
    // the region each piece of the drawing stands in, by the piece
    let mut lies_in: FxHashMap<usize, usize> = FxHashMap::default();
    for outline in outer {
        let mut home: Option<usize> = None;
        let at_sample = Box2::of_points([outline.sample]);
        let asked: Vec<usize> = match &grid {
            Some(held) => {
                let mut near = held.grid.near(at_sample);
                near.extend(&held.unboxed);
                near.sort_unstable();
                near
            }
            None => (0..inner.len()).collect(),
        };
        for k in asked {
            let Some(face) = inner.get(k) else { continue };
            let smaller = home.and_then(|h| inner.get(h)).is_none_or(|best| face.area < best.area);
            // Only a larger region holds an outline: a sample point on the boundary of a smaller one may read inside
            // it. A rectangle of 40 x 30 mm 11.6 mm from a circle of 48 m (inside its touch distance of 48 mm) took
            // the circle's outline as its hole, and the two regions stood each inside the other.
            if face.component == outline.component || !smaller || face.area <= outline.area {
                continue;
            }
            let held = boxes.get_mut(k).is_none_or(|b| {
                let b = *b.get_or_insert_with(|| face.contour.bounds());
                b == Box2::Empty || b.meets(at_sample)
            });
            if held && face.contour.contains(outline.sample) {
                home = Some(k);
            }
        }
        if let Some(home) = home
            && let Some(list) = holes.get_mut(home)
        {
            list.push(outline.contour.clone());
            let _first = lies_in.insert(outline.component, home);
        }
    }
    let stands_in = inner.iter().map(|face| lies_in.get(&face.component).copied()).collect();
    Placed { holes, stands_in }
}

/// The boxes of the regions on a grid, and the regions of no box.
struct Held {
    grid: BoxGrid<usize>,
    unboxed: Vec<usize>,
}
