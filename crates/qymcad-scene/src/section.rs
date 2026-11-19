//! The section view: triangles and edge segments cut by the plane, and the caps that close the cut. The one job owned
//! here is "what the section leaves and how the cut is closed", read by the blocks (so what is drawn and what is
//! picked is cut alike) and by the caps.
//!
//! The cap is computed from the mesh, not by a boolean of the kernel. Reported behaviour: no cap and hollow bodies
//! inside; the boolean needed a live exact body, which is not there right after opening a bundle and never for a mesh
//! file, and took minutes over a thousand bodies. A mesh is always there and is cut in milliseconds.

use qymcad_math::{Plane, Point3, Span3};
use qymcad_mesh::Triangle3;

use crate::{ItemRef, Pass, Scene, SectionPlane};

/// What the section does to a triangle.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Clip {
    /// Nothing: it lies wholly on the side kept.
    Whole,
    /// It is cut: the part kept, as one or two triangles, wound as the triangle was.
    Cut(Vec<Triangle3>),
    /// It lies wholly on the side cut away.
    Gone,
}

/// A triangle cut by the section, exactly along the plane (no slivers left standing past it).
pub(crate) fn clip_triangle(section: Option<SectionPlane>, triangle: &Triangle3) -> Clip {
    let Some(section) = section else { return Clip::Whole };
    let depths = triangle.corners.map(|corner| section.depth(corner));
    let kept = depths.iter().filter(|depth| **depth <= 0.0).count();
    if kept == 3 {
        return Clip::Whole;
    }
    if kept == 0 {
        return Clip::Gone;
    }
    let mut polygon: Vec<Point3> = Vec::with_capacity(4);
    for here in 0..3 {
        let next = (here + 1) % 3;
        if depths[here] <= 0.0 {
            polygon.push(triangle.corners[here]);
        }
        if (depths[here] <= 0.0) != (depths[next] <= 0.0) {
            // The point exactly on the plane.
            let share = depths[here] / (depths[here] - depths[next]);
            polygon.push(triangle.corners[here].lerp(triangle.corners[next], share));
        }
    }
    let fan = (1..polygon.len().saturating_sub(1))
        .map(|k| Triangle3 { corners: [polygon[0], polygon[k], polygon[k + 1]] })
        .collect();
    Clip::Cut(fan)
}

/// The pieces of a polyline the section keeps.
pub(crate) fn clip_polyline(section: Option<SectionPlane>, points: &[Point3]) -> Vec<Vec<Point3>> {
    let Some(section) = section else { return vec![points.to_vec()] };
    let mut pieces: Vec<Vec<Point3>> = Vec::new();
    let mut current: Vec<Point3> = Vec::new();
    for pair in points.windows(2) {
        let (from, to) = (pair[0], pair[1]);
        let (df, dt) = (section.depth(from), section.depth(to));
        match (df <= 0.0, dt <= 0.0) {
            (true, true) => {
                if current.is_empty() {
                    current.push(from);
                }
                current.push(to);
            }
            (true, false) => {
                if current.is_empty() {
                    current.push(from);
                }
                current.push(from.lerp(to, df / (df - dt)));
                pieces.push(std::mem::take(&mut current));
            }
            (false, true) => {
                current.push(from.lerp(to, df / (df - dt)));
                current.push(to);
            }
            (false, false) => {}
        }
    }
    if current.len() >= 2 {
        pieces.push(current);
    }
    pieces.retain(|piece| piece.len() >= 2);
    pieces
}

/// The cap of the section through one item, in the world.
#[derive(Clone, Debug, PartialEq)]
pub struct CapMesh {
    /// The item the cap closes.
    pub item: ItemRef,
    /// The triangles of the cap, facing along the normal of the plane (towards the side cut away, where the eye
    /// looking into the cut stands), moved off the plane by a hair (see [`section_caps`]).
    pub triangles: Vec<Triangle3>,
    /// How many walks along the cut did not close: the mesh is open where the plane cuts it. Zero for a solid.
    pub open_chains: usize,
    /// How many regions of the cut could not be cut into triangles; their area is missing from the cap.
    pub refused: usize,
}

/// The cap is moved this share of the size of the caps into the side cut away. It cannot lie exactly in the plane:
/// the turns of a thread run almost tangent to the cut, their clipped triangles stand in the plane and win the depth
/// test against the cap. Reported behaviour: the bottom of a part filled, the thread empty, while the cap itself
/// covered 99.8% of the outline. A thousandth of the size moves nothing a person can see.
const CAP_NUDGE: f64 = 1.0e-3;

/// The least size the nudge is taken of, in mm: a cap of a body smaller than a millimetre is still moved off.
const CAP_NUDGE_FLOOR_MM: f64 = 1.0;

/// THE CAPS OF A SECTION: the slice `plane` cuts through every solid item of `scene` the plane crosses, from its mesh,
/// in the world. A ghost gets no cap: it is a neighbour seen through, not a body cut.
#[must_use]
pub fn section_caps(scene: &Scene, plane: &SectionPlane) -> Vec<CapMesh> {
    let mut caps: Vec<CapMesh> = Vec::new();
    for item in scene.items().iter().filter(|i| i.look().pass == Pass::Solid) {
        let Some(bounds) = item.full_bounds() else { continue };
        if !crosses(plane.plane, &bounds) {
            continue;
        }
        let world = item.world();
        let back = world.inverse();
        let local =
            Plane { origin: back.point(plane.plane.origin), normal: back.rotation.apply_unit(plane.plane.normal) };
        let cut = item.built().mesh().section(local);
        if cut.triangles.is_empty() {
            continue;
        }
        let triangles =
            cut.triangles.iter().map(|t| Triangle3 { corners: t.corners.map(|p| world.point(p)) }).collect();
        caps.push(CapMesh { item: item.item(), triangles, open_chains: cut.open_chains, refused: cut.refused.len() });
    }
    let size = caps
        .iter()
        .filter_map(|c| crate::bvh::span_of(c.triangles.iter().flat_map(|t| t.corners)))
        .map(|s| {
            let d = s.max - s.min;
            d.x.max(d.y).max(d.z)
        })
        .fold(0.0_f64, f64::max)
        .max(CAP_NUDGE_FLOOR_MM);
    let off = plane.plane.normal.get() * (size * CAP_NUDGE);
    for cap in &mut caps {
        for t in &mut cap.triangles {
            t.corners = t.corners.map(|p| p + off);
        }
    }
    caps
}

/// Whether a plane crosses a box: the distance of the box's centre from the plane is within the reach of its half
/// sides along the normal.
pub(crate) fn crosses(plane: Plane, span: &Span3) -> bool {
    let n = plane.normal.get();
    let centre = span.min.lerp(span.max, 0.5);
    let half = (span.max - span.min) * 0.5;
    let reach = n.x.abs() * half.x + n.y.abs() * half.y + n.z.abs() * half.z;
    plane.depth(centre).abs() <= reach
}
