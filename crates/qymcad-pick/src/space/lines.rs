//! The lines of the 3D view a pick takes: the edges of bodies (a straight one also as an axis; an edge ranked a point
//! farther while axes are taken), the datum axes and the curves of the sketches shown. The one job owned here: the line
//! the pointer takes in space, measured on the screen from the pieces the scene lays. An edge and a datum axis hidden
//! by a face are not taken; a curve of a sketch is taken over the bodies, where it is drawn.

use qymcad_curve2::Curve;
use qymcad_doc::{AnyId, EntityUse, ItemRef, TopoKind};
use qymcad_math::work::{WorkKind, did};
use qymcad_math::{Best, Point2, Point3};
use qymcad_scene::{DatumShape, DrawnPiece, EdgesNear, SceneSketch};
use qymcad_select::SubRef;
use qymcad_view::ScreenPoint;

use crate::screen::ScreenSegment;
use crate::sheet::CONSTRUCTION_YIELDS;
use crate::space::probe::{Candidate, Probe, Seen, nearest_seen};
use crate::{AxisRef, Hit, Reach, SketchHit, SketchKind, WantKind};

/// How much farther, in points, every edge - taken as an edge or as an axis - is ranked than it stands while the pick
/// takes axes, against the datum axes and the curves of sketches: a datum axis laid along an edge is drawn on it, the
/// two a fraction of a point apart, and the datum axis is what the person laid to be picked. Reported behaviour: the
/// circular pattern clicked on a datum axis along an edge of the block took the edge, and its bar said "selected: 1"
/// instead of the name of the axis.
const EDGE_YIELDS_TO_AXIS: f64 = 1.0;

/// The line the pointer takes, the nearest within the reach of a curve that no face hides.
pub(crate) fn line(probe: &Probe<'_>) -> Option<Hit> {
    let within = probe.reach.px(Reach::Curve).points;
    let mut candidates: Vec<Candidate<Hit>> = Vec::new();
    edges(probe, within, &mut candidates);
    datum_axes(probe, within, &mut candidates);
    sketch_curves(probe, within, &mut candidates);
    nearest_seen(probe, candidates)
}

/// The edges of the bodies within reach, as edges, or as the axes the straight ones run along.
fn edges(probe: &Probe<'_>, within: f64, out: &mut Vec<Candidate<Hit>>) {
    let as_edge = probe.wants.takes(WantKind::Edge);
    let as_axis = probe.wants.takes(WantKind::Axis);
    if !as_edge && !as_axis {
        return;
    }
    let near: EdgesNear = probe.scene.edges_near(probe.edge_probe(Reach::Curve));
    for segment in &near.segments {
        let Some(item) = probe.item(segment.edge.item).filter(|i| probe.takes_item(i)) else { continue };
        let junction = || probe.scene.edge(segment.edge).map(|e| e.junction());
        if as_edge && probe.wants.sharp_edges_only() && junction().is_some_and(|j| !j.is_sharp()) {
            continue;
        }
        let at = probe.nearest_on_piece(DrawnPiece { from: segment.from, to: segment.to });
        let Some(off) = piece_off(probe, DrawnPiece { from: segment.from, to: segment.to }) else { continue };
        if off > within {
            continue;
        }
        // what is picked whole only (a stock or a clamp a workbench lays) is never taken by an edge
        let Some(of) = item.element_of() else { continue };
        let sub = SubRef::on(of, TopoKind::Edge, segment.edge.name);
        let straight = || probe.scene.edge(segment.edge).is_none_or(|e| e.is_straight());
        let hit = if as_edge {
            Hit::Edge { item: item.item(), edge: sub, at }
        } else if straight() {
            Hit::Axis { axis: AxisRef::Edge(sub) }
        } else {
            continue;
        };
        let ranked = if as_axis { off + EDGE_YIELDS_TO_AXIS } else { off };
        out.push(Candidate { off: ranked, seen: Seen::Unless(at), what: hit });
    }
}

/// How far the pointer is from the piece on the screen; `None` when an end stands behind the eye.
pub(crate) fn piece_off(probe: &Probe<'_>, piece: DrawnPiece) -> Option<f64> {
    let from = probe.screen_of(piece.from)?;
    let to = probe.screen_of(piece.to)?;
    Some(ScreenSegment { from, to }.distance_to(probe.at))
}

/// The datum axes within reach, as the scene draws them: the piece either way from the origin.
fn datum_axes(probe: &Probe<'_>, within: f64, out: &mut Vec<Candidate<Hit>>) {
    if !probe.wants.takes(WantKind::Axis) {
        return;
    }
    for datum in probe.scene.datums().iter().filter(|d| probe.takes_pass(d.look.pass)) {
        let (DatumShape::Piece(piece), ItemRef::Record(AnyId::Axis(id))) = (datum.shape, datum.item) else { continue };
        let Some(off) = piece_off(probe, piece) else { continue };
        if off <= within {
            let at = probe.nearest_on_piece(piece);
            out.push(Candidate { off, seen: Seen::Unless(at), what: Hit::Axis { axis: AxisRef::Datum(id) } });
        }
    }
}

/// The curves of the sketches shown within reach, a construction curve yielding to geometry. A curve is taken over
/// a face that hides it: the drawing lays the lines of a sketch over the bodies.
fn sketch_curves(probe: &Probe<'_>, within: f64, out: &mut Vec<Candidate<Hit>>) {
    if !probe.wants.takes_sketch(SketchKind::Curve) {
        return;
    }
    for sketch in probe.scene.sketches().iter().filter(|s| probe.takes_pass(s.look.pass)) {
        for item in &sketch.curves {
            let Some(near) = nearest_on_curve(probe, On { sketch, curve: &item.curve }, within) else { continue };
            let ranked = match item.usage {
                EntityUse::Geometry => near.off,
                EntityUse::Construction => near.off + CONSTRUCTION_YIELDS,
            };
            let hit = SketchHit::Curve { curve: item.entity, at: near.on_sheet };
            out.push(Candidate {
                off: ranked,
                seen: Seen::OverBodies,
                what: Hit::Sketch { sketch: sketch.sketch, hit },
            });
        }
    }
}

/// A curve of a sketch shown.
#[derive(Clone, Copy)]
pub(crate) struct On<'a> {
    /// The sketch.
    pub(crate) sketch: &'a SceneSketch,
    /// The curve, in its units.
    pub(crate) curve: &'a Curve,
}

/// The place of a sketch's curve nearest the pointer on the screen.
pub(crate) struct CurveNear {
    /// How far from the pointer, in logical points.
    pub(crate) off: f64,
    /// The place on the curve, in sketch units.
    pub(crate) on_sheet: Point2,
}

/// The place of `curve` of `sketch` nearest the pointer on the screen: the curve laid as the view draws it (within the
/// sag of its scale), the nearest of its pieces on the screen, and the place of the exact curve nearest the point of
/// that piece; `None` where the curve passes farther than `within` logical points off, its exact place not asked.
pub(crate) fn nearest_on_curve(probe: &Probe<'_>, on: On<'_>, within: f64) -> Option<CurveNear> {
    let On { sketch, curve } = on;
    // a curve that cannot come near is not laid: a drawing of 3 236 curves was laid whole at every move of the pointer
    if probe.passes_by(sketch, curve.held_in(), within) {
        return None;
    }
    let laid: Vec<Point3> = curve.polyline(probe.sag()).into_iter().map(|p| sketch.lift(p)).collect();
    did(WorkKind::PointProjected, laid.len());
    let mut best = Best::least();
    for pair in laid.windows(2) {
        let piece = DrawnPiece { from: pair[0], to: pair[1] };
        let Some(off) = piece_off(probe, piece) else { continue };
        best.offer(off, piece);
    }
    let off = *best.measure().filter(|off| **off <= within)?;
    let near = probe.nearest_on_piece(best.found()?);
    Some(CurveNear { off, on_sheet: curve.nearest(sketch.frame.project(near)).point })
}

/// The pieces of a sketch's curve on the screen, for the boxes: `None` when a point stands behind the eye.
pub(crate) fn laid_on_screen(probe: &Probe<'_>, sketch: &SceneSketch, curve: &Curve) -> Option<Vec<ScreenPoint>> {
    curve.polyline(probe.sag()).into_iter().map(|p| probe.screen_of(sketch.lift(p))).collect()
}
