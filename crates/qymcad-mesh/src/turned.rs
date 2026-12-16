//! A body turned about Z made a closed mesh from its outline: a cutter drawn with no kernel behind it. The one job owned
//! here: rings of corners joined band by band, each facing out.

use std::f64::consts::TAU;

use qymcad_math::{Angle, ArcSteps, Point2, Point3, Unit3, Vec3};

use crate::{Mesh, MeshRefusal, Triangle};

/// The fewest sides a turned body has.
const FEWEST_SIDES: u32 = 3;

impl Mesh {
    /// THE BODY `outline` MAKES TURNED ABOUT Z, in `sides` flats: `x` of a point of the outline is how far it stands
    /// from the axis, `y` its height. Walked from the bottom of the axis to the top, the outline closes the body, and
    /// its triangles face out.
    ///
    /// # Errors
    ///
    /// [`MeshRefusal`] for a point no mesh holds, or more corners than it counts.
    pub fn turned(outline: &[Point2], sides: u32) -> Result<Mesh, MeshRefusal> {
        let sides = sides.max(FEWEST_SIDES);
        let mut verts = Vec::new();
        for at in outline {
            let ring = ArcSteps {
                centre: Point3 { x: 0.0, y: 0.0, z: at.y },
                from: Vec3 { x: at.x, y: 0.0, z: 0.0 },
                axis: Unit3::Z,
                sweep: Angle::radians(TAU),
                pieces: sides,
            };
            // the last point of a whole turn is its first again
            verts.extend(ring.points().into_iter().take(usize::try_from(sides).unwrap_or(usize::MAX)));
        }
        let mut triangles = Vec::new();
        for (ends, low) in outline.windows(2).zip((0_u32..).step_by(usize::try_from(sides).unwrap_or(usize::MAX))) {
            let [below, above] = ends else { continue };
            for side in 0..sides {
                let next = (side + 1) % sides;
                let high = low.saturating_add(sides);
                // a ring on the axis is one place: the triangle along it has no area
                if below.x > 0.0 {
                    triangles.push(Triangle::from([low + side, low + next, high + next]));
                }
                if above.x > 0.0 {
                    triangles.push(Triangle::from([low + side, high + next, high + side]));
                }
            }
        }
        Mesh::new(verts, triangles)
    }
}
