//! A SCENE WITH WHAT A SCALE CARRIES OF A SKETCH TAKEN TO ITS SIZE. The one job owned here: the curves, the points and
//! the contours a scale typed in the sketch holds and has not written, drawn as many times their size about the zero of
//! their sheet as the scale takes them, everything else as it stands. A turn or a shift of the same curves needs none
//! of it: they are drawn from the lists laid before, moved.

use qymcad_curve2::{Contour, TaggedEdge};
use qymcad_math::Point2;
use qymcad_ops::CarriedSketch;

use crate::sketch::{SceneContour, SceneCurve, SceneSketch};
use crate::{ContourEdge, Scene};

impl Scene {
    /// THE SCENE WITH WHAT `carried` HOLDS OF ITS SKETCH TAKEN TO ITS SIZE ([`CarriedSketch::grown`]) about the zero of
    /// the sheet; where it goes from there ([`CarriedSketch::by`]) is left to who draws it. A curve no spline is made
    /// of at that size stays as it is.
    #[must_use]
    pub fn grown(&self, carried: &CarriedSketch) -> Scene {
        let mut grown = self.clone();
        if let Some(sketch) = grown.sketches.iter_mut().find(|sketch| sketch.sketch == carried.sketch) {
            sketch.grow(carried);
        }
        grown
    }
}

impl SceneSketch {
    /// The curves, the points and the contours `carried` takes, at the size it takes them to.
    fn grow(&mut self, carried: &CarriedSketch) {
        let contours = std::mem::take(&mut self.contours);
        self.contours = contours.into_iter().map(|contour| self.contour_grown(contour, carried)).collect();
        for curve in self.curves.iter_mut().filter(|curve| carried.takes(&curve.points)) {
            if let Some(scaled) = curve.curve.scaled(Point2::ORIGIN, carried.grown) {
                curve.curve = scaled;
            }
        }
        for point in self.points.iter_mut().filter(|point| carried.takes(&[point.id])) {
            point.at = Point2::ORIGIN.lerp(point.at, carried.grown);
        }
    }

    /// `contour` at the size `carried` takes it to, when every curve it runs along goes; else as it stands.
    fn contour_grown(&self, contour: SceneContour, carried: &CarriedSketch) -> SceneContour {
        let goes = |curve: Option<&SceneCurve>| curve.is_some_and(|curve| carried.takes(&curve.points));
        let edges: Option<Vec<TaggedEdge<ContourEdge>>> = contour
            .outline
            .edges()
            .iter()
            .map(|edge| match edge.tag {
                ContourEdge::Curve(curve) if goes(self.curve(curve)) => {
                    let curve = edge.curve.scaled(Point2::ORIGIN, carried.grown)?;
                    Some(TaggedEdge { curve, tag: edge.tag })
                }
                ContourEdge::Curve(_) | ContourEdge::Letter(_) => None,
            })
            .collect();
        match edges.and_then(|edges| Contour::new(edges).ok()) {
            Some(outline) => SceneContour { outline, ..contour },
            None => contour,
        }
    }
}
