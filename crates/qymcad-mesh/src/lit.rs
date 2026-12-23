//! THE WALLS OF A FIELD OF HEIGHTS LIT AS THE OUTLINE THEY ARE THE STEPS OF: a round side cut in square cells is a
//! stair of walls along X and Y, each facing its own way, and lit by its own way it is striped. The one job owned here:
//! the way the outline faces at a corner of such a step, laid as the normal the light is read by; no corner is moved.

use qymcad_math::{Point2, Unit3, Vec3, pack_direction};
use qymcad_value::CellSide;

use crate::{Mesh, MeshRefusal};

/// How many cells about a corner tell the way the outline faces there: within 9 deg of round for a round side 100 to
/// 400 cells in radius, 14 deg at 30 cells, where the step itself is up to 88 deg off.
const ABOUT: u32 = 5;
/// The longest wall read as a step of an outline, in cells: a longer one is a flat side, or lies along the round, and
/// keeps its own way.
const LONGEST_STEP: f64 = 10.0;

/// The heights about a mesh of a field of heights: past the sides of the field too, so two fields laid side by side
/// are lit alike where they meet.
#[derive(Clone, Copy)]
pub struct HeightsAbout<'a> {
    /// The side of a cell of the grid the heights stand on.
    pub cell: CellSide,
    /// The height over a place; `None` off the grid.
    pub over: &'a dyn Fn(Point2) -> Option<f32>,
}

impl Mesh {
    /// THE MESH OF A FIELD OF HEIGHTS ([`Mesh::of_heights`]) WITH ITS SHORT WALLS LIT ROUND: the normal at each end of
    /// a wall no longer than a step is the way the outline of what stands over the middle of the wall faces there, by
    /// the heights `about` it; every other corner keeps the way its triangle faces. A thing thinner than the cells
    /// looked at, whose outline would face into the wall, keeps the way of the wall.
    ///
    /// # Errors
    ///
    /// [`MeshRefusal::NormalsMismatched`] never but for a fault of this function.
    pub fn walls_lit(self, about: &HeightsAbout<'_>) -> Result<Mesh, MeshRefusal> {
        let mut normals = vec![pack_direction(None); self.vertices().len()];
        for (indexed, placed) in self.triangles().iter().zip(self.placed_triangles()) {
            let facing = placed.area_vector().unit();
            let level = step_level(&placed.corners, facing, about.cell);
            for (corner, at) in indexed.corners.iter().zip(placed.corners) {
                let round = level.and_then(|level| about.outward(Point2 { x: at.x, y: at.y }, level));
                let lit = round.filter(|way| facing.is_some_and(|own| own.get().dot(way.get()) > 0.0)).or(facing);
                if let Some(slot) = normals.get_mut(corner.slot()) {
                    *slot = pack_direction(lit);
                }
            }
        }
        self.with_normals(normals)
    }
}

/// The height the outline a triangle of a wall is a step of is read at, the middle of the wall; `None` for a triangle
/// of a top or a floor and for a wall longer than a step.
fn step_level(corners: &[qymcad_math::Point3; 3], facing: Option<Unit3>, cell: CellSide) -> Option<f64> {
    let upright = facing?.get().z.abs() < 0.5;
    let first = corners.first()?;
    let long = corners.iter().map(|at| (at.x - first.x).hypot(at.y - first.y)).fold(0.0, f64::max);
    let low = corners.iter().map(|at| at.z).fold(f64::INFINITY, f64::min);
    let high = corners.iter().map(|at| at.z).fold(f64::NEG_INFINITY, f64::max);
    (upright && long <= LONGEST_STEP * cell.size()).then(|| f64::midpoint(low, high))
}

impl HeightsAbout<'_> {
    /// THE WAY THE OUTLINE OF WHAT STANDS OVER `level` FACES at the corner `at` of the grid: away from the middle of
    /// the cells about it that stand over it. `None` where they stand all round it, or none does.
    fn outward(&self, at: Point2, level: f64) -> Option<Unit3> {
        let side = self.cell.size();
        let step = |count: u32| (f64::from(count) + 0.5 - f64::from(ABOUT)) * side;
        let mut away = Vec3::ZERO;
        for row in 0..2 * ABOUT {
            for column in 0..2 * ABOUT {
                let by = Vec3 { x: step(column), y: step(row), z: 0.0 };
                let height = (self.over)(Point2 { x: at.x + by.x, y: at.y + by.y });
                if height.is_some_and(|height| f64::from(height) > level) {
                    away -= by;
                }
            }
        }
        (away.length() > side / 2.0).then(|| away.unit()).flatten()
    }
}
