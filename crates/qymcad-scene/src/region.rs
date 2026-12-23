//! THE REGIONS OF THE CONTOURS OF A SKETCH SHOWN, IN TRIANGLES: a closed contour less the contours standing directly
//! inside it, cut into triangles on the plane of the sketch by the one triangulation ([`triangulate`]), and remembered
//! with the sketch shown. The one job owned here: the area a fill of a region covers.
//!
//! The region is the area an operation takes from a profile: the contour less its direct children, the contours whose
//! parent it is by the nesting the document keeps ([`crate::SceneContour::parent`]). The nesting is read, never guessed
//! from the outlines: the loops of one letter share their text, so a guess by shared edges would take the counter of
//! an "o" for no child of its letter and fill the counter with the letter. Regions told apart so never overlap, so
//! their fills do not add up where contours nest. Reported behaviour: a profile shown only by its outline did not tell
//! a ring from its disc, nor which region a click would take.
//!
//! A region is cut once for a sag: the view is laid several times a frame, and a region of an imported drawing of some
//! 3000 corners was cut at each of them.

use std::collections::BTreeMap;
use std::fmt;
use std::sync::{Arc, Mutex, PoisonError};

use qymcad_doc::{ContourRec, Id};
use qymcad_math::{Length, Point2};
use qymcad_mesh::triangulate;

use crate::SceneSketch;

/// A triangle of a region, in the coordinates of its sketch.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RegionPiece {
    /// The corners, counter-clockwise.
    pub corners: [Point2; 3],
}

/// The regions cut so far of the contours of one sketch shown, each at the sag it was asked with last. A clone starts
/// with none: its contours are its own.
#[derive(Default)]
pub(crate) struct RegionsCut {
    cut: Mutex<BTreeMap<Id<ContourRec>, CutAt>>,
}

/// A region cut at one sag, by the bits of the sag.
struct CutAt {
    sag: u64,
    pieces: Arc<[RegionPiece]>,
}

impl Clone for RegionsCut {
    fn clone(&self) -> RegionsCut {
        RegionsCut::default()
    }
}

impl PartialEq for RegionsCut {
    /// What was cut so far is no part of what a sketch shows.
    fn eq(&self, _other: &RegionsCut) -> bool {
        true
    }
}

impl fmt::Debug for RegionsCut {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("..")
    }
}

impl SceneSketch {
    /// THE TRIANGLES OF THE REGION of `contour`, its outlines laid within `sag`, in the coordinates of the sketch; none
    /// when the contour is not shown, or when the rings of the region cross or touch (the triangulation refuses them,
    /// and a fill of crossing rings would say a region that is not there).
    #[must_use]
    pub fn region(&self, contour: Id<ContourRec>, sag: Length) -> Arc<[RegionPiece]> {
        let bits = sag.mm.to_bits();
        let kept = self.regions.cut.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(found) = kept.get(&contour).filter(|at| at.sag == bits) {
            return Arc::clone(&found.pieces);
        }
        drop(kept);
        let pieces: Arc<[RegionPiece]> = self.region_cut(contour, sag).into();
        let mut kept = self.regions.cut.lock().unwrap_or_else(PoisonError::into_inner);
        kept.insert(contour, CutAt { sag: bits, pieces: Arc::clone(&pieces) });
        pieces
    }

    /// The region of `contour` cut anew.
    fn region_cut(&self, contour: Id<ContourRec>, sag: Length) -> Vec<RegionPiece> {
        let Some(outer) = self.contours.iter().find(|c| c.id == contour) else { return Vec::new() };
        let children = self.contours.iter().filter(|child| child.parent == Some(contour));
        let holes: Vec<Vec<Point2>> = children.map(|child| child.outline.points(sag)).collect();
        let Ok(triangles) = triangulate(&outer.outline.points(sag), &holes) else { return Vec::new() };
        triangles.into_iter().map(|t| RegionPiece { corners: t.corners.map(|c| c.point) }).collect()
    }
}
