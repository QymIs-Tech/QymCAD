//! The places of a point in the 3D view: the vertices of bodies, the datum points, the points of the sketches shown
//! and the middles and quadrants of their curves. The one job owned here: the place of a point the pointer takes in
//! space.
//!
//! A vertex is offered only at a corner ([`VertexKind::Corner`]: the end of an edge that is neither closed, nor smooth,
//! nor standing where a closed edge has its seam) unless the tool asks for any vertex; the scene lays the vertices with
//! the block of the body, under the names the kernel gives them. Reported behaviour: the rim of a hole took a
//! "vertex" where its seam starts, and a pattern axis took no seam vertex at all because two pickers with different
//! rules were both asked.

use std::collections::BTreeSet;

use qymcad_curve2::Curve;
use qymcad_doc::{AnyId, ItemRef, TopoKind};
use qymcad_scene::{DatumShape, SceneItem, SceneVertex, SketchPointRole, VertexKind};
use qymcad_select::SubRef;

use crate::sheet::quadrant_side;
use crate::space::probe::{Candidate, Probe, Seen, nearest_seen};
use crate::{Hit, Reach, SketchHit, SketchKind, WantKind};

/// The place of a point the pointer takes, the nearest within the reach of a point that no face hides.
pub(crate) fn place(probe: &Probe<'_>) -> Option<Hit> {
    let within = probe.reach.px(Reach::Point).points;
    let mut candidates: Vec<Candidate<Hit>> = Vec::new();
    corners(probe, within, &mut candidates);
    datum_points(probe, within, &mut candidates);
    sketch_places(probe, within, &mut candidates);
    nearest_seen(probe, candidates)
}

/// Which vertices a tool takes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Vertices {
    /// The corners alone.
    Corners,
    /// Every vertex, the seams of closed edges among them.
    Any,
}

impl Vertices {
    /// What the tool's wish takes.
    pub(crate) fn of(probe: &Probe<'_>) -> Vertices {
        if probe.wants.takes(WantKind::AnyVertex) { Vertices::Any } else { Vertices::Corners }
    }

    /// Whether a vertex of `kind` is taken.
    fn takes(self, kind: VertexKind) -> bool {
        match (self, kind) {
            (Vertices::Any, VertexKind::Corner | VertexKind::Seam | VertexKind::Smooth)
            | (Vertices::Corners, VertexKind::Corner) => true,
            (Vertices::Corners, VertexKind::Seam | VertexKind::Smooth) => false,
        }
    }
}

/// The vertices of `item` the rule `which` offers, as the scene laid them.
pub(crate) fn vertices_of(item: &SceneItem, which: Vertices) -> impl Iterator<Item = SceneVertex> + '_ {
    item.vertices().filter(move |v| which.takes(v.kind))
}

/// The vertices of the bodies within reach: of the items an edge near the pointer belongs to.
fn corners(probe: &Probe<'_>, within: f64, out: &mut Vec<Candidate<Hit>>) {
    if !probe.wants.takes(WantKind::Corner) {
        return;
    }
    let which = Vertices::of(probe);
    let near = probe.scene.edges_near(probe.edge_probe(Reach::Point));
    let items: BTreeSet<ItemRef> = near.segments.iter().map(|s| s.edge.item).collect();
    for item in items.into_iter().filter_map(|i| probe.item(i)).filter(|i| probe.takes_item(i)) {
        // what is picked whole only (the table a workbench lays) offers no vertex
        let Some(of) = item.element_of() else { continue };
        for vertex in vertices_of(item, which) {
            let Some(off) = probe.off(vertex.at) else { continue };
            if off <= within {
                let hit = Hit::Corner {
                    item: item.item(),
                    vertex: SubRef::on(of, TopoKind::Vertex, vertex.name),
                    at: vertex.at,
                };
                out.push(Candidate { off, seen: Seen::Unless(vertex.at), what: hit });
            }
        }
    }
}

/// The datum points within reach.
fn datum_points(probe: &Probe<'_>, within: f64, out: &mut Vec<Candidate<Hit>>) {
    if !probe.wants.takes(WantKind::DatumPoint) {
        return;
    }
    for datum in probe.scene.datums().iter().filter(|d| probe.takes_pass(d.look.pass)) {
        let (DatumShape::Dot(at), ItemRef::Record(AnyId::Point(point))) = (datum.shape, datum.item) else { continue };
        if let Some(off) = probe.off(at).filter(|off| *off <= within) {
            out.push(Candidate { off, seen: Seen::Unless(at), what: Hit::DatumPoint { point, at } });
        }
    }
}

/// The points, the middles of lines and the quadrants of round curves of the sketches shown, within reach. The origin
/// of a sketch yields to a place of the person's own drawing within reach: it is ranked a whole reach further off. A
/// place of a sketch is taken over a face that hides it, as the sketch is drawn over the bodies.
fn sketch_places(probe: &Probe<'_>, within: f64, out: &mut Vec<Candidate<Hit>>) {
    let points = probe.wants.takes_sketch(SketchKind::Point);
    let middles = probe.wants.takes_sketch(SketchKind::Midpoint);
    let quadrants = probe.wants.takes_sketch(SketchKind::Quadrant);
    if !points && !middles && !quadrants {
        return;
    }
    for sketch in probe.scene.sketches().iter().filter(|s| probe.takes_pass(s.look.pass)) {
        let mut offer = |hit: SketchHit, at: qymcad_math::Point2, yields: f64| {
            let world = sketch.lift(at);
            if let Some(off) = probe.off(world).filter(|off| *off <= within) {
                out.push(Candidate {
                    off: off + yields,
                    seen: Seen::OverBodies,
                    what: Hit::Sketch { sketch: sketch.sketch, hit },
                });
            }
        };
        if points {
            for point in &sketch.points {
                let yields = match point.role {
                    SketchPointRole::Drawn => 0.0,
                    SketchPointRole::Origin => within,
                };
                offer(SketchHit::Point(point.id), point.at, yields);
            }
        }
        for item in &sketch.curves {
            if middles && matches!(item.curve, Curve::Line(_)) {
                let at = item.curve.half_way().point;
                offer(SketchHit::Midpoint { line: item.entity, at }, at, 0.0);
            }
            if quadrants {
                for found in item.curve.quadrants() {
                    if let Some(side) = quadrant_side(&item.curve, found.point) {
                        let at = found.point;
                        offer(SketchHit::Quadrant { curve: item.entity, side, at }, at, 0.0);
                    }
                }
            }
        }
    }
}
