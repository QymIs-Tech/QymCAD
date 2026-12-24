//! The recognition handed out: every region a face, every edge with its curve, as plain records the kernel builds
//! faces from without asking anything more of this crate.
//!
//! BESIDE A REGION LEFT AS MESH THE EDGE IS CUT INTO THE MESH'S OWN SIDES, and it ends in the mesh's own corners. Such
//! a region goes in as its triangles, so on its side of the seam stand as many short sides as the mesh has, while the
//! face beside it would bring one long edge through the same corners: the geometry agrees, the topology does not, and
//! the sewing leaves both free. Measured on a set of printed gears: every side left free lay on such an edge - one
//! gear had 36 of them, each an edge of seven points. The corners are the mesh's own, not the ones placed on the
//! surfaces: a crumb's surface may be nonsense, and the corner placed on it stood as far as 0.4 mm from the mesh
//! corner its triangles keep.

use qymcad_math::measure::Cylinder;
use qymcad_math::{Angle, AxisLine, Length, Point3};
use qymcad_mesh::Triangle3;

use crate::boundary::{Beyond, Boundaries, Edge};
use crate::curve::Traced;
use crate::partition::Partition;
use crate::prep::Prepared;
use crate::surface::{Screw as ScrewShape, Surface};
use crate::{
    AngleSpan, CoilFace, Cone, EdgeCurve, EdgeEnds, EdgeSide, EdgeUse, FaceLoop, Facing, FreeForm, HelixFace, Hold,
    LengthSpan, MeshPatch, RecognisedEdge, RecognisedFace, RecognisedSurface, Recognition, RoundHelixFace, Screw,
    Sphere, Stop, Stopped, SurfaceFace, Torus, Way, heard,
};

/// A free form hands the kernel the middles of its triangles, at most this many, evenly picked.
const FREE_SAMPLES: usize = 400;

/// What the recognition found, phase by phase.
pub(crate) struct Found<'a> {
    pub(crate) prepared: &'a Prepared,
    pub(crate) partition: &'a Partition,
    pub(crate) bounds: &'a Boundaries,
    pub(crate) traced: &'a [Traced],
}

/// The recognition of what was found. The regions are numbered from zero with no gap, so a region's place is its
/// face's.
pub(crate) fn recognition(found: &Found<'_>, stop: &dyn Stop) -> Result<Recognition, Stopped> {
    let mut vertices = found.bounds.vertices.clone();
    let mut edges = Vec::new();
    let mut pieces: Vec<Vec<usize>> = Vec::with_capacity(found.bounds.edges.len());
    for (edge, traced) in found.bounds.edges.iter().zip(found.traced) {
        heard(stop)?;
        let made = edges_of(found, edge, traced, &mut vertices);
        pieces.push((edges.len()..edges.len() + made.len()).collect());
        edges.extend(made);
    }
    let mut faces = Vec::with_capacity(found.partition.places());
    for region in 0..found.partition.places() {
        heard(stop)?;
        faces.push(face_of(found, region, &pieces));
    }
    Ok(Recognition {
        faces,
        edges,
        vertices,
        prepared: found.prepared.report.clone(),
        broken_walks: qymcad_value::count32(found.bounds.broken),
    })
}

/// Whether the side of an edge is a region left as mesh, or nothing.
fn as_mesh(found: &Found<'_>, side: Beyond) -> bool {
    match side {
        Beyond::Region(r) => found.partition.surface(r).is_none(),
        Beyond::Open => true,
    }
}

/// The face across an edge, as a record.
fn side_of(side: Beyond) -> EdgeSide {
    match side {
        Beyond::Region(r) => EdgeSide::Face(r),
        Beyond::Open => EdgeSide::Open,
    }
}

/// The edges one found edge becomes: itself with its curve, or - beside a region left as mesh - the mesh's own sides
/// along it, new corners pushed onto `vertices`.
fn edges_of(found: &Found<'_>, edge: &Edge, traced: &Traced, vertices: &mut Vec<Point3>) -> Vec<RecognisedEdge> {
    let beside = as_mesh(found, Beyond::Region(edge.left)) || as_mesh(found, edge.right);
    let mesh_corner = |v: usize| found.prepared.points[found.bounds.corners[v]];
    let mut points = edge.points.clone();
    if beside && let EdgeEnds::Between { start, end } = edge.ends {
        if let Some(first) = points.first_mut() {
            *first = mesh_corner(start);
        }
        if let Some(last) = points.last_mut() {
            *last = mesh_corner(end);
        }
    }
    let right = side_of(edge.right);
    if beside && points.len() > 2 {
        let count = points.len();
        let at: Vec<usize> = (0..count)
            .map(|k| match edge.ends {
                EdgeEnds::Between { start, .. } if k == 0 => start,
                EdgeEnds::Between { end, .. } if k + 1 == count => end,
                EdgeEnds::Between { .. } | EdgeEnds::Closed => {
                    vertices.push(points[k]);
                    vertices.len() - 1
                }
            })
            .collect();
        let sides = if edge.ends == EdgeEnds::Closed { count } else { count - 1 };
        return (0..sides)
            .map(|k| {
                let next = (k + 1) % count;
                RecognisedEdge {
                    left: edge.left,
                    right,
                    ends: EdgeEnds::Between { start: at[k], end: at[next] },
                    curve: EdgeCurve::Polyline,
                    points: vec![points[k], points[next]],
                }
            })
            .collect();
    }
    let curve = if beside { EdgeCurve::Polyline } else { curve_of(found, edge, traced) };
    vec![RecognisedEdge { left: edge.left, right, ends: edge.ends, curve, points }]
}

/// The curve of an edge between two faces on surfaces.
///
/// AN EDGE OF A FITTED WALL RUNS THROUGH ITS POINTS AS THEY ARE: a region's border follows the sides of its triangles
/// in a zigzag, and a smooth curve held within four tolerances of it swung off the wall - measured on a smooth handle,
/// 80 edges of walls ran up to 45 times the wall's own width away from it. AN EDGE OF A HELIX HOLDS CLOSE TO ITS
/// POINTS ([`Hold::Close`]); not every edge: on a mesh of quads the tighter curves took its body from 5.0 s to 24.7 s.
fn curve_of(found: &Found<'_>, edge: &Edge, traced: &Traced) -> EdgeCurve {
    let sides = [Beyond::Region(edge.left), edge.right];
    let any = |test: &dyn Fn(&Surface) -> bool| {
        sides.iter().any(|side| match side {
            Beyond::Region(r) => found.partition.surface(*r).is_some_and(test),
            Beyond::Open => false,
        })
    };
    match traced {
        Traced::Line(line) => EdgeCurve::Line(*line),
        Traced::Circle(circle) => EdgeCurve::Circle(*circle),
        Traced::Ellipse(ellipse) => EdgeCurve::Ellipse(*ellipse),
        Traced::Drawn => EdgeCurve::Through(Hold::Close),
        Traced::Unfitted if any(&|s| matches!(s, Surface::Spline(_))) => EdgeCurve::Polyline,
        Traced::Unfitted if any(&|s| matches!(s, Surface::Helix(_))) => EdgeCurve::Through(Hold::Close),
        Traced::Unfitted => EdgeCurve::Through(Hold::Loose),
    }
}

/// The face of region `region`.
fn face_of(found: &Found<'_>, region: usize, pieces: &[Vec<usize>]) -> RecognisedFace {
    let p = found.prepared;
    let tris = found.partition.tris(region);
    let mesh = || {
        RecognisedFace::Mesh(MeshPatch {
            triangles: tris.iter().map(|&t| Triangle3 { corners: p.corners(t) }).collect(),
        })
    };
    let Some(surface) = found.partition.surface(region) else { return mesh() };
    let Some(record) = record_of(p, tris, surface) else { return mesh() };
    let loops = found.bounds.loops.get(region).map_or(&[][..], Vec::as_slice);
    let loops = loops
        .iter()
        .map(|walk| FaceLoop {
            uses: walk
                .uses
                .iter()
                .flat_map(|used| {
                    let mut made: Vec<EdgeUse> =
                        pieces[used.edge].iter().map(|&edge| EdgeUse { edge, way: used.way }).collect();
                    if used.way == Way::Against {
                        made.reverse();
                    }
                    made
                })
                .collect(),
        })
        .collect();
    let facing = if matches!(surface, Surface::Spline(_) | Surface::Free { .. }) || looks_out(p, tris, surface) {
        Facing::Out
    } else {
        Facing::In
    };
    let region_area = tris.iter().map(|&t| p.area(t)).sum();
    RecognisedFace::Surface(Box::new(SurfaceFace {
        surface: record,
        loops,
        inside: amid(p, tris),
        facing,
        region_area,
    }))
}

/// A point of the region itself: the middle of its widest triangle.
fn amid(p: &Prepared, tris: &[usize]) -> Point3 {
    tris.iter().copied().max_by(|a, b| p.area(*a).total_cmp(&p.area(*b))).map_or(Point3::ORIGIN, |t| p.centroid(t))
}

/// Whether the surface's own normal points the way the region's triangles face, out of the body: summed over the
/// triangles, weighted by area.
fn looks_out(p: &Prepared, tris: &[usize], surface: &Surface) -> bool {
    let sum: f64 = tris
        .iter()
        .filter_map(|&t| surface.normal_at(p.centroid(t)).map(|own| own.get().dot(p.normals[t].get()) * p.area(t)))
        .sum();
    sum > 0.0
}

/// The least and greatest of some numbers.
struct Range {
    low: f64,
    high: f64,
}

fn range_of(values: impl Iterator<Item = f64>) -> Range {
    values.fold(Range { low: f64::MAX, high: f64::MIN }, |r, v| Range { low: r.low.min(v), high: r.high.max(v) })
}

fn angles(range: &Range) -> AngleSpan {
    AngleSpan { from: Angle::radians(range.low), to: Angle::radians(range.high) }
}

fn screw_record(screw: ScrewShape) -> Screw {
    Screw { axis: AxisLine { origin: screw.on, direction: screw.axis }, reference: screw.reference, rise: screw.rise }
}

/// A surface as a record, trimmed to its region where it is a screw surface; `None` for a cylinder too thin to be one.
fn record_of(p: &Prepared, tris: &[usize], surface: &Surface) -> Option<RecognisedSurface> {
    let corners = move || tris.iter().flat_map(move |&t| p.triangles[t].iter().map(move |&i| p.points[i]));
    let places = move || corners().filter_map(move |q| surface.screw_place(q));
    Some(match surface {
        Surface::Plane(plane) => RecognisedSurface::Plane(*plane),
        Surface::Cylinder { axis, radius } => RecognisedSurface::Cylinder(Cylinder::new(*axis, Length::mm(*radius))?),
        Surface::Sphere { centre, radius } => {
            RecognisedSurface::Sphere(Sphere { centre: *centre, radius: Length::mm(*radius) })
        }
        Surface::Cone { apex, axis, half_angle } => {
            RecognisedSurface::Cone(Cone { apex: *apex, axis: *axis, half_angle: Angle::radians(*half_angle) })
        }
        Surface::Torus { centre, axis, major, minor } => RecognisedSurface::Torus(Torus {
            centre: *centre,
            axis: *axis,
            major: Length::mm(*major),
            minor: Length::mm(*minor),
        }),
        Surface::Helix(helix) => {
            let turn = range_of(places().map(|at| at.turn));
            let reach = range_of(places().map(|at| at.across));
            RecognisedSurface::Helix(HelixFace {
                screw: screw_record(helix.screw),
                radial: helix.radial,
                axial: helix.axial,
                offset: Length::mm(helix.offset),
                turn: angles(&turn),
                reach: LengthSpan { from: Length::mm(reach.low), to: Length::mm(reach.high) },
            })
        }
        Surface::RoundHelix(helix) => {
            // round the circle about the corners' mean way, so that a piece across the angle's jump stays one piece
            let sin: f64 = places().map(|at| at.across.sin()).sum();
            let cos: f64 = places().map(|at| at.across.cos()).sum();
            let mean = sin.atan2(cos);
            let circle = range_of(places().map(|at| mean + Angle::radians(at.across - mean).signed().to_radians()));
            let turn = range_of(places().map(|at| at.turn));
            RecognisedSurface::RoundHelix(RoundHelixFace {
                screw: screw_record(helix.screw),
                middle: Length::mm(helix.middle),
                height: Length::mm(helix.height),
                round: Length::mm(helix.round),
                turn: angles(&turn),
                circle: angles(&circle),
            })
        }
        Surface::Coil(coil) => RecognisedSurface::Coil(CoilFace {
            screw: screw_record(coil.screw),
            radius: Length::mm(coil.radius),
            lift: Length::mm(coil.lift),
            wire: Length::mm(coil.wire),
            turn: angles(&range_of(places().map(|at| at.turn))),
        }),
        Surface::Spline(wall) => RecognisedSurface::Spline((**wall).clone()),
        Surface::Free { normal } => {
            let every = tris.len().div_ceil(FREE_SAMPLES).max(1);
            let samples = tris.iter().step_by(every).map(|&t| p.centroid(t)).collect();
            RecognisedSurface::Free(FreeForm { normal: *normal, samples })
        }
    })
}
