//! The level floors of a part: the heights of its faces that lie flat and look up. The one job owned here: triangles
//! -> the heights a cutter is stopped at to leave a floor clean.

use qymcad_math::tol;
use qymcad_mesh::Triangle3;

use super::Surface;

/// A floor of a part.
#[derive(Clone, Copy)]
struct Floor {
    z: f64,
    /// Its area, mm^2.
    area: f64,
}

impl Surface {
    /// THE HEIGHTS OF THE LEVEL FLOORS looking up, each of `least` mm^2 at least, from the lowest: triangles lying
    /// level are taken together where each stands within [`tol::OFFSET`] of the one before.
    #[must_use]
    pub fn floors(&self, least: f64) -> Vec<f64> {
        let level = |one: &&Triangle3| one.area_vector().unit().is_some_and(|way| way.get().z >= 1.0 - tol::SAME_WAY);
        let mut faces: Vec<Floor> = self
            .triangles
            .iter()
            .map(|one| &one.triangle)
            .filter(level)
            .map(|one| Floor { z: one.centroid().z, area: one.area() })
            .collect();
        faces.sort_by(|one, other| one.z.total_cmp(&other.z));
        let mut floors: Vec<Floor> = Vec::new();
        for one in faces {
            match floors.last_mut().filter(|floor| one.z - floor.z <= tol::OFFSET.mm) {
                // the highest of them: what is left on a floor is left on all of it
                Some(floor) => *floor = Floor { z: one.z, area: floor.area + one.area },
                None => floors.push(one),
            }
        }
        floors.into_iter().filter(|floor| floor.area >= least).map(|floor| floor.z).collect()
    }
}
