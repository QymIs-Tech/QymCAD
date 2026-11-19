//! THE REGION OF A CONTOUR OF A SKETCH, in triangles: a closed contour of a sketch shown less the contours standing
//! directly inside it, cut into triangles on the sketch's plane by the one triangulation ([`triangulate`]). The one job
//! owned here: the triangles a fill of a region ([`crate::Overlay::Region`]) lays, from the contours the scene shows,
//! so a tool names the region and the painters lay the same triangles.
//!
//! The region is the area an operation takes from a profile: the contour less its direct children, the contours whose
//! parent it is by the nesting the document keeps ([`qymcad_scene::SceneContour::parent`]). The nesting is read, never
//! guessed from the outlines: the loops of one letter share their text, so a guess by shared edges would take the
//! counter of an "o" for no child of its letter and fill the counter with the letter. Regions told apart so never
//! overlap, so their fills do not add up where contours nest. Reported behaviour: a profile shown only by its outline
//! did not tell a ring from its disc, nor which region a click would take.

use qymcad_doc::{ContourRec, Id, SketchRec};
use qymcad_math::{Point2, Point3};
use qymcad_mesh::triangulate;
use qymcad_scene::Scene;

/// A triangle of a region in the world.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct RegionTriangle {
    /// The corners, in the world.
    pub(crate) corners: [Point3; 3],
}

/// A closed contour of a sketch, the region a fill lays.
#[derive(Clone, Copy, Debug)]
pub(crate) struct RegionOf {
    /// The sketch.
    pub(crate) sketch: Id<SketchRec>,
    /// The contour.
    pub(crate) contour: Id<ContourRec>,
}

/// THE TRIANGLES OF THE REGION of `contour` of `sketch` in the world; none when the sketch or the contour is not
/// shown, or when the rings of the region cross or touch (the triangulation refuses them, and a fill of crossing rings
/// would say a region that is not there).
pub(crate) fn region_triangles(scene: &Scene, region: RegionOf, sag: qymcad_math::Length) -> Vec<RegionTriangle> {
    let RegionOf { sketch, contour } = region;
    let Some(shown) = scene.sketch(sketch) else { return Vec::new() };
    let Some(outer) = shown.contours.iter().find(|c| c.id == contour) else { return Vec::new() };
    let holes: Vec<Vec<Point2>> = shown
        .contours
        .iter()
        .filter(|child| child.parent == Some(contour))
        .map(|child| child.outline.points(sag))
        .collect();
    let Ok(triangles) = triangulate(&outer.outline.points(sag), &holes) else { return Vec::new() };
    triangles.into_iter().map(|t| RegionTriangle { corners: t.corners.map(|c| shown.lift(c.point)) }).collect()
}
