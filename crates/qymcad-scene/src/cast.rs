//! The questions the pick asks of a scene: the nearest surface a ray meets, and the edge segments within reach of a
//! ray. One walk of the hierarchy of items, then of the hierarchy of each block met; the pick turns what comes back
//! into a hit of the kind the tool wants.
//!
//! Budget: a pick under 2 ms on a document of 138 bodies and half a million triangles. A box or a triangle test costs
//! about 20 ns, so the budget holds 100 000 of them; a walk visits tens of nodes and a handful of triangles, which
//! [`Visited`] counts so a check measures the walk and not the clock.

use qymcad_doc::{ElementOf, ItemRef, NameId};
use qymcad_math::{AxisLine, Length, Point3, Relative, Span3, Unit3, tol};
use qymcad_mesh::{Triangle3, TriangleIndex};

use crate::bvh::Line;
use crate::{EdgeKey, Pass, Scene, SceneItem};

/// Where along its line a ray starts.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum RayStart {
    /// Nowhere: the whole line. The ray of an orthographic view starts in the plane of the centre and reaches parts in
    /// front of it as well as behind.
    WholeLine,
    /// At `t` millimetres along the line: the near plane of a view from an eye.
    From {
        /// The distance from the line's origin.
        t: f64,
    },
}

/// A ray into the scene: the camera's ray under the pointer.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SceneRay {
    /// The line: the eye or the plane of the centre, and the direction of sight.
    pub line: AxisLine,
    /// Where along it the ray starts.
    pub start: RayStart,
}

impl SceneRay {
    /// The line as the hierarchy walks it.
    fn walked(&self) -> Line {
        let from = match self.start {
            RayStart::WholeLine => f64::NEG_INFINITY,
            RayStart::From { t } => t,
        };
        Line { origin: self.line.origin, dir: self.line.direction.get(), from }
    }
}

/// How much was looked at to answer a question: nodes of the hierarchies walked and triangles or segments tested.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct Visited {
    /// Nodes of the hierarchies, of the scene and of the blocks.
    pub nodes: u32,
    /// Triangles or segments tested.
    pub tests: u32,
}

/// The nearest surface a ray meets.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SurfaceHit {
    /// The item of the scene met.
    pub item: ItemRef,
    /// What its faces belong to when they are picked one by one ([`crate::SceneItem::element_of`]): the item's body of
    /// the CAD (a copy of a pattern is a body of its own), or the copy a workbench lays; `None` for what is picked
    /// whole only.
    pub of: Option<ElementOf>,
    /// The face met; `None` for a triangle in no face.
    pub face: Option<NameId>,
    /// The triangle of the mesh met.
    pub triangle: TriangleIndex,
    /// How far along the ray, in mm from its origin.
    pub t: f64,
    /// Where, in the world.
    pub at: Point3,
    /// The triangle met, in the world, its corners in winding order: what the camera's one back-face rule judges.
    pub corners: Triangle3,
    /// The triangle's own normal, out of the body; `None` for a triangle with no area.
    pub normal: Option<Unit3>,
    /// The pass the item is drawn in: a ghost is met as well, and the pick decides whether the tool takes it.
    pub pass: Pass,
}

/// The answer of [`Scene::cast`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Cast {
    /// The nearest surface taken.
    pub hit: Option<SurfaceHit>,
    /// What the walk looked at.
    pub visited: Visited,
}

/// How far from a ray an edge is still within reach, in the world: a cone round the ray, since a reach of so many
/// pixels covers more millimetres the deeper it looks in a view from an eye.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ConeReach {
    /// The reach at the ray's origin.
    pub at_origin: Length,
    /// How much it grows per millimetre along the ray; zero in an orthographic view.
    pub spread: Relative,
}

/// A question for the edges near a ray.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct EdgeProbe {
    /// The ray.
    pub ray: SceneRay,
    /// The reach round it.
    pub reach: ConeReach,
}

/// One segment of an edge within reach.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct EdgeNear {
    /// The edge.
    pub edge: EdgeKey,
    /// Where the segment starts.
    pub from: Point3,
    /// Where it ends.
    pub to: Point3,
    /// The pass the item is drawn in.
    pub pass: Pass,
}

/// The answer of [`Scene::edges_near`]: every segment within reach (a superset; the pick measures each on screen).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct EdgesNear {
    /// The segments.
    pub segments: Vec<EdgeNear>,
    /// What the walk looked at.
    pub visited: Visited,
}

/// Where a line meets a triangle, as `t` along it; `None` when it misses or runs along it.
///
/// The test of Moller and Trumbore: a triangle seen edge-on (the line in its plane, the determinant under
/// [`tol::DIRECTION`] of the product of its sides) is no surface to meet.
pub(crate) fn meet_triangle(line: &Line, triangle: &Triangle3) -> Option<f64> {
    let [first, second, third] = triangle.corners;
    let side = second - first;
    let other = third - first;
    let across = line.dir.cross(other);
    let det = side.dot(across);
    if det.abs() <= tol::DIRECTION * side.length() * other.length() {
        return None;
    }
    let inv = 1.0 / det;
    let from_first = line.origin - first;
    let along_side = from_first.dot(across) * inv;
    if !(0.0..=1.0).contains(&along_side) {
        return None;
    }
    let turned = from_first.cross(side);
    let along_other = line.dir.dot(turned) * inv;
    if along_other < 0.0 || along_side + along_other > 1.0 {
        return None;
    }
    let t = other.dot(turned) * inv;
    (t >= line.from).then_some(t)
}

/// Whether a box can hold a point within `reach` of `line`: its centre's distance from the line, less half its
/// diagonal, within the reach at the depth of its far side. Conservative: it never drops a box that holds one.
fn box_near(span: &Span3, line: &Line, reach: ConeReach) -> bool {
    let centre = span.min.lerp(span.max, 0.5);
    let half = (span.max - span.min).length() * 0.5;
    let along = (centre - line.origin).dot(line.dir).max(line.from);
    let foot = line.origin + line.dir * along;
    let far = (along + half).max(0.0);
    centre.distance(foot) - half <= reach.at_origin.mm + reach.spread.share * far
}

impl Scene {
    /// THE NEAREST SURFACE `ray` meets that `keep` takes: one walk of the items' hierarchy, then of the hierarchy of
    /// each block whose box the ray enters before the nearest hit found. `keep` is the pick's rule (the camera's one
    /// back-face rule over [`SurfaceHit::corners`], the scope of the tool); a triangle it refuses lets the walk go on
    /// behind it.
    #[must_use]
    pub fn cast(&self, ray: SceneRay, keep: &dyn Fn(&SurfaceHit) -> bool) -> Cast {
        let line = ray.walked();
        let mut visited = Visited::default();
        let mut hit: Option<SurfaceHit> = None;
        self.tree.walk_ray(&line, &mut visited, &mut |slot, limit, visited| {
            let item = self.items.get(usize::try_from(slot).ok()?)?;
            let found = cast_item(item, &line, limit, visited, keep)?;
            let t = found.t;
            hit = Some(found);
            Some(t)
        });
        Cast { hit, visited }
    }

    /// EVERY EDGE SEGMENT within reach of a ray: the segments of every block whose box the cone round the ray can
    /// reach, found by the hierarchies. The pick measures each on screen and keeps the nearest.
    #[must_use]
    pub fn edges_near(&self, probe: EdgeProbe) -> EdgesNear {
        let line = probe.ray.walked();
        let near = |span: &Span3| box_near(span, &line, probe.reach);
        let mut out = EdgesNear::default();
        let mut items: Vec<u32> = Vec::new();
        self.tree.walk_near(&near, &mut out.visited, &mut |slot| items.push(slot));
        for slot in items {
            let Some(item) = usize::try_from(slot).ok().and_then(|i| self.items.get(i)) else { continue };
            // the block stands in the frame of its body: the line is carried into it, the reach of a cone round a line
            // is kept by a rigid placement, and what is found is carried back into the world
            let block = item.block();
            let world = item.world();
            let local = line.moved(world.inverse());
            let near_here = |span: &Span3| box_near(span, &local, probe.reach);
            let mut found: Vec<u32> = Vec::new();
            block.edge_tree.walk_near(&near_here, &mut out.visited, &mut |segment| found.push(segment));
            for segment in found {
                let Some(s) = usize::try_from(segment).ok().and_then(|i| block.segments.get(i)) else { continue };
                out.visited.tests = out.visited.tests.saturating_add(1);
                let Some(edge) = usize::try_from(s.edge).ok().and_then(|i| block.edges.get(i)) else { continue };
                let span = crate::bvh::span_of([s.from, s.to]);
                if span.is_some_and(|b| near_here(&b)) {
                    let from = world.point(s.from);
                    let to = world.point(s.to);
                    out.segments.push(EdgeNear { edge: edge.key(), from, to, pass: item.look().pass });
                }
            }
        }
        out
    }
}

/// The nearest triangle of one item the line meets before `limit` that `keep` takes.
fn cast_item(
    item: &SceneItem,
    line: &Line,
    limit: f64,
    visited: &mut Visited,
    keep: &dyn Fn(&SurfaceHit) -> bool,
) -> Option<SurfaceHit> {
    // the block stands in the frame of its body: the line is carried into it, and `t` along it is `t` along the line
    // of the world, a rigid placement keeping lengths; the triangle met is carried back into the world
    let block = item.block();
    let world = item.world();
    let local = line.moved(world.inverse());
    let mut best: Option<SurfaceHit> = None;
    block.tree.walk_ray(&local, visited, &mut |slot, inner, visited| {
        visited.tests = visited.tests.saturating_add(1);
        let triangle = block.triangles.get(usize::try_from(slot).ok()?)?;
        let t = meet_triangle(&local, &triangle.corners)?;
        if t > inner.min(limit) {
            return None;
        }
        let corners = Triangle3 { corners: triangle.corners.corners.map(|p| world.point(p)) };
        let [a, b, c] = corners.corners;
        let found = SurfaceHit {
            item: item.item(),
            of: item.element_of(),
            face: triangle.face,
            triangle: triangle.from,
            t,
            at: line.origin + line.dir * t,
            corners,
            normal: (b - a).cross(c - a).unit(),
            pass: item.look().pass,
        };
        if !keep(&found) {
            return None;
        }
        best = Some(found);
        Some(t)
    });
    best
}
