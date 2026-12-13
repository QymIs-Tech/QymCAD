//! What a cylindrical face of a mesh, or a rim with nothing selected, says about the cylinder: its radius and how
//! round it is, hole or shaft, which way it runs from the rim and how far, and which side of the rim holds the
//! body. One reading in one record, [`CylinderReading`], from one door, [`analyse`]: a thread, a hole or a mate on
//! a mesh body asks it once.

use qymcad_math::{AxisLine, Length, Point3, Relative, Unit3, tol};
use qymcad_phrase::{Arg, Phrase, Said, Tone, key};

use crate::mesh::{Mesh, Triangle3, TriangleIndex};
use qymcad_value::real;

/// The share of the radius within which a point lies on the cylinder when only a rim is known. A tessellated wall
/// strays from its radius by its sag, well under one per cent at the program's sag rule; a 1 mm chamfer on a 20 mm
/// diameter is 10 per cent off. Five per cent takes the wall and leaves the chamfer.
const BAND_SHARE: Relative = Relative::of(0.05);

/// The narrowest band about a small radius: the kernel's own resolution, 1e-3 mm.
const BAND_FLOOR: Length = Length::mm(1e-3);

/// The fewest triangles a reading is taken from. One or two flat pieces lie on endless cylinders; three are the
/// fewest that run round any part of an axis.
const MIN_TRIANGLES: usize = 3;

/// What is analysed.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Around<'a> {
    /// A face the person picked: its triangles and the axis found for it, its origin on the rim the reading starts
    /// from.
    Face {
        /// The triangles of the face.
        triangles: &'a [TriangleIndex],
        /// The axis, its origin on the rim.
        axis: AxisLine,
    },
    /// A rim with no face (all a rebuild has, which knows only the edge): the triangles of the mesh lying on the
    /// cylinder of this radius about the axis are read.
    Rim {
        /// The axis, its origin at the rim's centre.
        axis: AxisLine,
        /// The rim's radius.
        radius: Length,
    },
}

/// Which side of the cylinder the material is on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CylinderSide {
    /// The material lies outside the surface: a bore. Its thread is cut outward.
    Hole,
    /// The material lies inside the surface: a pin. Its thread is cut inward.
    Shaft,
}

/// What a cylindrical face says.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CylinderReading {
    /// The mean distance of the triangles' corners from the axis.
    pub radius: Length,
    /// The largest less the smallest of those distances, as a share of the radius: zero on a true cylinder, about a
    /// tenth on a 1 mm chamfer of a 20 mm diameter. Corners are measured, not triangle centres: a centre averages its
    /// corners and smooths the difference away (a cone from 12 to 8 showed 6 per cent, a small chamfer nothing).
    pub spread: Relative,
    /// Hole or shaft.
    pub side: CylinderSide,
    /// The axis direction turned toward where the face lies from the rim: the way a thread runs into the face.
    pub along: Unit3,
    /// How far the face runs from the rim along [`CylinderReading::along`]: the farthest corner ahead of the rim.
    pub span: Length,
    /// The axis direction turned toward the side of the rim's plane holding more of the body's vertices.
    pub into_material: Unit3,
}

/// Why a face or a rim gave no reading.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CylinderRefusal {
    /// The face names a triangle the mesh does not have.
    TriangleOutOfRange {
        /// The triangle place named.
        triangle: u32,
        /// The number of triangles of the mesh.
        triangles: usize,
    },
    /// Fewer than three triangles lie on the cylinder: one or two flat pieces lie on endless cylinders.
    TooFewTriangles {
        /// How many were found.
        found: usize,
    },
    /// The triangles lie on the axis itself, or the rim has no radius.
    OnTheAxis,
    /// The triangles lie as much behind the rim as ahead of it: no way along the axis can be told.
    NoLength,
}

impl Said for CylinderRefusal {
    fn phrase(&self) -> Phrase {
        match *self {
            CylinderRefusal::TriangleOutOfRange { triangle, triangles } => {
                Phrase::new(key!("mesh-cylinder-triangle-out-of-range"))
                    .with("triangle", Arg::place(triangle))
                    .with("triangles", Arg::count(triangles))
            }
            CylinderRefusal::TooFewTriangles { found } => {
                Phrase::new(key!("mesh-cylinder-too-few-triangles")).with("found", Arg::count(found))
            }
            CylinderRefusal::OnTheAxis => Phrase::new(key!("mesh-cylinder-on-the-axis")),
            CylinderRefusal::NoLength => Phrase::new(key!("mesh-cylinder-no-length")),
        }
    }

    fn tone(&self) -> Tone {
        match self {
            CylinderRefusal::TriangleOutOfRange { .. } => Tone::Error,
            CylinderRefusal::TooFewTriangles { .. } | CylinderRefusal::OnTheAxis | CylinderRefusal::NoLength => {
                Tone::Refusal
            }
        }
    }
}

/// The reading of a cylindrical face or of a rim (see [`Around`] and [`CylinderReading`]).
///
/// Hole or shaft is decided per triangle, by whether its own normal looks away from the axis or toward it, weighted
/// by area. The mean normal of the whole face cannot decide it: on a whole cylinder the normals cancel and the
/// centroid lands on the axis, and a 30 mm shaft was taken for a hole, its thread cut outward, removing 2 cm^3
/// instead of 12. The way along is decided by where the face lies from the rim, never by where most of the body
/// lies: with a chamfer at the end, most vertices of a boss on a plate lie on the chamfer's side and the thread ran
/// into thin air.
///
/// # Errors
///
/// A [`CylinderRefusal`]: a triangle out of range, too few triangles on the cylinder, triangles on the axis, or no
/// way along it.
pub fn analyse(mesh: &Mesh, around: Around<'_>) -> Result<CylinderReading, CylinderRefusal> {
    let axis = match around {
        Around::Face { axis, .. } | Around::Rim { axis, .. } => axis,
    };
    let chosen: Vec<Triangle3> = match around {
        Around::Face { triangles, .. } => face_triangles(mesh, triangles)?,
        Around::Rim { radius, .. } => {
            if radius.mm <= tol::SAME_POINT.mm {
                return Err(CylinderRefusal::OnTheAxis);
            }
            let band = band_of(radius.mm);
            let on = |p: &Point3| (axis.distance(*p) - radius.mm).abs() <= band;
            mesh.placed_triangles().filter(|t| t.corners.iter().all(&on)).collect()
        }
    };
    if chosen.len() < MIN_TRIANGLES {
        return Err(CylinderRefusal::TooFewTriangles { found: chosen.len() });
    }
    let roundness = roundness(&chosen, axis)?;
    let along = along_of(&chosen, axis)?;
    let band = band_of(roundness.radius);
    let ahead = |p: &Point3| (*p - axis.origin).dot(along.get());
    let span = chosen.iter().flat_map(|t| t.corners).map(|p| ahead(&p)).filter(|t| *t >= -band).fold(0.0, f64::max);
    Ok(CylinderReading {
        radius: Length::mm(roundness.radius),
        spread: Relative::of(roundness.spread),
        side: side_of(&chosen, axis),
        along,
        span: Length::mm(span),
        into_material: into_material(mesh, axis),
    })
}

fn band_of(radius: f64) -> f64 {
    (BAND_SHARE.share * radius).max(BAND_FLOOR.mm)
}

fn face_triangles(mesh: &Mesh, triangles: &[TriangleIndex]) -> Result<Vec<Triangle3>, CylinderRefusal> {
    triangles
        .iter()
        .map(|&at| {
            mesh.placed(at)
                .ok_or(CylinderRefusal::TriangleOutOfRange { triangle: at.get(), triangles: mesh.triangles().len() })
        })
        .collect()
}

/// The mean radius and the relative spread of the corners about the axis.
struct Roundness {
    radius: f64,
    spread: f64,
}

fn roundness(chosen: &[Triangle3], axis: AxisLine) -> Result<Roundness, CylinderRefusal> {
    let radii: Vec<f64> = chosen.iter().flat_map(|t| t.corners).map(|p| axis.distance(p)).collect();
    let mean = radii.iter().sum::<f64>() / real(radii.len());
    if mean.is_nan() || mean <= tol::SAME_POINT.mm {
        return Err(CylinderRefusal::OnTheAxis);
    }
    let largest = radii.iter().copied().fold(f64::NEG_INFINITY, f64::max);
    let smallest = radii.iter().copied().fold(f64::INFINITY, f64::min);
    Ok(Roundness { radius: mean, spread: (largest - smallest) / mean })
}

/// Hole when the triangles' normals look toward the axis, weighted by area.
fn side_of(chosen: &[Triangle3], axis: AxisLine) -> CylinderSide {
    let score: f64 = chosen
        .iter()
        .copied()
        .map(Triangle3::facet)
        .filter_map(|facet| {
            let outward = (facet.centroid - axis.nearest(facet.centroid)).unit()?;
            Some(facet.normal?.get().dot(outward.get()) * facet.area)
        })
        .sum();
    if score < 0.0 { CylinderSide::Hole } else { CylinderSide::Shaft }
}

/// The axis direction turned toward where the triangles lie from the rim, weighted by area.
fn along_of(chosen: &[Triangle3], axis: AxisLine) -> Result<Unit3, CylinderRefusal> {
    let mut moment = 0.0;
    let mut area = 0.0;
    for facet in chosen.iter().copied().map(Triangle3::facet) {
        moment += (facet.centroid - axis.origin).dot(axis.direction.get()) * facet.area;
        area += facet.area;
    }
    if !moment.is_finite() || moment.abs() <= tol::SAME_POINT.mm * area {
        return Err(CylinderRefusal::NoLength);
    }
    Ok(if moment < 0.0 { axis.direction.reversed() } else { axis.direction })
}

/// The axis direction turned toward the side of the rim's plane that holds more of the mesh's vertices. Counting
/// vertices is steadier than a centroid on an L-shaped or lopsided body.
fn into_material(mesh: &Mesh, axis: AxisLine) -> Unit3 {
    let depth = |p: &Point3| (*p - axis.origin).dot(axis.direction.get());
    let ahead = mesh.vertices().iter().filter(|p| depth(p) > tol::SAME_POINT.mm).count();
    let behind = mesh.vertices().iter().filter(|p| depth(p) < -tol::SAME_POINT.mm).count();
    if behind > ahead { axis.direction.reversed() } else { axis.direction }
}

/// HOLE OR SHAFT OF THE ROUND FACE `name` of `built`, by the one reading of a cylinder ([`analyse`]) over the face's own
/// triangles about the axis the kernel read, in the frame of the body: the side is the same in any frame. `None` when
/// the face has too few triangles off its axis to tell.
#[must_use]
pub fn side_of_face<T: PartialEq>(built: &crate::Built<T>, name: &T, axis: AxisLine) -> Option<CylinderSide> {
    let triangles: Vec<TriangleIndex> = built
        .faces()
        .iter()
        .filter(|face| face.name == *name)
        .flat_map(|face| face.face.triangles().iter().copied())
        .collect();
    analyse(built.mesh(), Around::Face { triangles: &triangles, axis }).ok().map(|reading| reading.side)
}
