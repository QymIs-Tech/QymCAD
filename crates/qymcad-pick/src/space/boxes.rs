//! A box drawn over the 3D view and what it takes. The one job owned here: [`in_box`], by the [`BoxRule`] the
//! direction of the box gives, over what the scene shows.
//!
//! A box drawn rightwards takes what lies wholly inside it on the screen; one drawn leftwards takes what it touches
//! too. A box takes what it is drawn over whether or not a face hides it, as the box of the sheet does: it names a
//! region of the screen, not what the pointer sees. A face is judged by the triangles of it the view draws (those
//! seen from their front), a body by every triangle of it, an edge by the points it is laid through. Reported
//! behaviour: the box of the 3D view always took bodies wholly inside it whichever way it was drawn, from the corners
//! of every mesh walked anew at each release, while the boxes of the sheet followed the direction.

use std::collections::BTreeMap;

use qymcad_curve2::{Curve, MeetReach, Segment2};
use qymcad_doc::{AnyId, ElementOf, ItemRef, NameId, TopoKind};
use qymcad_math::{Point2, Point3, Span2};
use qymcad_scene::{DatumShape, SceneItem};
use qymcad_select::SubRef;
use qymcad_view::{Facing, ScreenPoint, ScreenRect};

use crate::screen::plane_point;
use crate::space::SpaceScene;
use crate::space::lines::laid_on_screen;
use crate::space::places::{Vertices, vertices_of};
use crate::space::probe::Probe;
use crate::{AxisRef, BoxRule, Hit, PlaneRef, ReachTable, ScreenBox, SketchHit, SketchKind, WantKind, Wants};

/// WHAT A BOX over the 3D view takes, for the tool's wish: per item of the scene in its order, the body, its faces,
/// its edges and its vertices; then the curves, points, texts and contours of the sketches shown; then the datums.
#[must_use]
pub fn in_box(scene: &SpaceScene<'_>, frame: ScreenBox, wants: &Wants) -> Vec<Hit> {
    // A box takes by its rectangle and asks no reach: the probe's radii are never read here.
    let reach = ReachTable { precision: qymcad_settings::PickPrecision::Normal };
    let probe = Probe::new(scene, frame.to, wants, &reach);
    let judge = Judge { rule: frame.rule(), rect: frame.rect() };
    let mut taken = Vec::new();
    for item in scene.scene.items().iter().filter(|i| probe.takes_item(i)) {
        item_hits(&probe, &judge, item, &mut taken);
    }
    sketch_hits(&probe, &judge, &mut taken);
    datum_hits(&probe, &judge, &mut taken);
    taken
}

/// The rule and the rectangle of a box.
struct Judge {
    rule: BoxRule,
    rect: ScreenRect,
}

/// How the points of a drawn thing join.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Joined {
    /// Single points.
    Points,
    /// A run of pieces through them.
    Run,
    /// Triangles, three points each.
    Triangles,
}

impl Judge {
    /// Whether the box takes a drawn thing of the screen points `points` joined as `joined`; `None` among them stands
    /// for a point behind the eye, which a window never holds and a crossing box passes over.
    fn takes(&self, points: &[Option<ScreenPoint>], joined: Joined) -> bool {
        if points.is_empty() {
            return false;
        }
        match self.rule {
            BoxRule::Window => points.iter().all(|p| p.is_some_and(|p| self.rect.contains(p))),
            BoxRule::Crossing => {
                if points.iter().flatten().any(|p| self.rect.contains(*p)) {
                    return true;
                }
                match joined {
                    Joined::Points => false,
                    Joined::Run => points.windows(2).any(|pair| self.piece_crosses([pair[0], pair[1]])),
                    Joined::Triangles => points.as_chunks::<3>().0.iter().any(|c| self.triangle_touched(*c)),
                }
            }
        }
    }

    /// Whether the piece between two screen points crosses an edge of the box. The ends are alike in meaning and order,
    /// so they come as one array; an end off the screen crosses nothing.
    fn piece_crosses(&self, ends: [Option<ScreenPoint>; 2]) -> bool {
        let [Some(one), Some(other)] = ends else { return false };
        let piece = Curve::Line(Segment2 { from: plane_point(one), to: plane_point(other) });
        self.edges().iter().any(|edge| !piece.meet(edge, MeetReach::Touch).is_empty())
    }

    /// Whether a triangle on the screen crosses an edge of the box or holds the box, its corners in their order.
    fn triangle_touched(&self, corners: [Option<ScreenPoint>; 3]) -> bool {
        let [a, b, c] = corners;
        if self.piece_crosses([a, b]) || self.piece_crosses([b, c]) || self.piece_crosses([c, a]) {
            return true;
        }
        let [Some(a), Some(b), Some(c)] = corners else { return false };
        holds(Corners { a, b, c }, self.rect.centre())
    }

    /// The four edges of the box, as lines of the screen read as a plane.
    fn edges(&self) -> Vec<Curve> {
        let ScreenRect { min, max } = self.rect;
        let corners = [
            Point2 { x: min.x, y: min.y },
            Point2 { x: max.x, y: min.y },
            Point2 { x: max.x, y: max.y },
            Point2 { x: min.x, y: max.y },
        ];
        (0..corners.len()).map(|k| Curve::Line(Segment2 { from: corners[k], to: corners[(k + 1) % 4] })).collect()
    }
}

/// The corners of a triangle on the screen.
#[derive(Clone, Copy)]
struct Corners {
    a: ScreenPoint,
    b: ScreenPoint,
    c: ScreenPoint,
}

/// Whether the triangle holds `p`: on the same side of all three of its sides.
fn holds(t: Corners, p: ScreenPoint) -> bool {
    let side = |from: ScreenPoint, to: ScreenPoint| {
        let run = to.since(from);
        let off = p.since(from);
        run.x * off.y - run.y * off.x
    };
    let sides = [side(t.a, t.b), side(t.b, t.c), side(t.c, t.a)];
    sides.iter().all(|s| *s >= 0.0) || sides.iter().all(|s| *s <= 0.0)
}

/// The body, the faces, the edges and the vertices of one item the box takes.
fn item_hits(probe: &Probe<'_>, judge: &Judge, item: &SceneItem, taken: &mut Vec<Hit>) {
    let wants = probe.wants;
    if wants.takes(WantKind::Body) && body_taken(probe, judge, item) {
        taken.push(Hit::Body { item: item.item() });
    }
    // what is picked whole only (the table a workbench lays) gives no face, edge or vertex
    let Some(of) = item.element_of() else { return };
    let boxed = Boxed { probe, judge, item, of };
    if wants.takes(WantKind::Face) {
        taken.extend(face_hits(&boxed));
    }
    if wants.takes(WantKind::Edge) {
        taken.extend(edge_hits(&boxed));
    }
    if wants.takes(WantKind::Corner)
        && let Some(body) = Probe::vertex_body(item)
    {
        for vertex in vertices_of(item, Vertices::of(probe)) {
            if judge.takes(&[probe.screen_of(vertex.at)], Joined::Points) {
                let vertex_ref = SubRef::vertex(body, vertex.name);
                taken.push(Hit::Corner { item: item.item(), vertex: vertex_ref, at: vertex.at });
            }
        }
    }
}

/// One item of the scene under a box, with what its elements belong to.
struct Boxed<'a, 'p> {
    probe: &'a Probe<'p>,
    judge: &'a Judge,
    item: &'a SceneItem,
    of: ElementOf,
}

/// The faces of the item the box takes: every face by the triangles of it seen from their front.
fn face_hits(boxed: &Boxed<'_, '_>) -> Vec<Hit> {
    let Boxed { probe, judge, item, of } = *boxed;
    let mut faces: BTreeMap<NameId, Vec<Point3>> = BTreeMap::new();
    for triangle in item.triangles() {
        let [a, b, c] = triangle.corners.corners;
        let front = probe.camera.facing_triangle(triangle.corners) == Facing::Front;
        if front && let Some(face) = triangle.face {
            faces.entry(face).or_default().extend([a, b, c]);
        }
    }
    let mut taken = Vec::new();
    for (name, corners) in faces {
        let points: Vec<Option<ScreenPoint>> = corners.iter().map(|p| probe.screen_of(*p)).collect();
        if judge.takes(&points, Joined::Triangles) {
            let at = corners.first().copied().unwrap_or(Point3::ORIGIN);
            taken.push(Hit::Face { item: item.item(), face: SubRef::on(of, TopoKind::Face, name), at });
        }
    }
    taken
}

/// The edges of the item the box takes: a window takes an edge every piece of which it holds, a crossing box one any
/// piece of which it meets.
fn edge_hits(boxed: &Boxed<'_, '_>) -> Vec<Hit> {
    let Boxed { probe, judge, item, of } = *boxed;
    let mut edges: BTreeMap<NameId, Vec<Vec<Point3>>> = BTreeMap::new();
    let sharp_only = probe.wants.sharp_edges_only();
    for edge in item.edges().filter(|e| !sharp_only || e.junction().is_sharp()) {
        edges.entry(edge.key().name).or_default().push(edge.points().to_vec());
    }
    let mut taken = Vec::new();
    for (name, pieces) in edges {
        let piece_taken = |piece: &Vec<Point3>| {
            let points: Vec<Option<ScreenPoint>> = piece.iter().map(|p| probe.screen_of(*p)).collect();
            judge.takes(&points, Joined::Run)
        };
        let took = match judge.rule {
            BoxRule::Window => pieces.iter().all(piece_taken),
            BoxRule::Crossing => pieces.iter().any(piece_taken),
        };
        if took {
            let at = pieces.first().and_then(|p| p.first()).copied().unwrap_or(Point3::ORIGIN);
            taken.push(Hit::Edge { item: item.item(), edge: SubRef::on(of, TopoKind::Edge, name), at });
        }
    }
    taken
}

/// Whether the box takes the whole body of `item`: first by its box, which a window holds wholly or a box misses
/// altogether, and only between the two by its triangles.
fn body_taken(probe: &Probe<'_>, judge: &Judge, item: &SceneItem) -> bool {
    if let Some(span) = item.bounds() {
        let corners: Vec<Option<ScreenPoint>> = span.corners().into_iter().map(|p| probe.screen_of(p)).collect();
        if corners.iter().all(|p| p.is_some_and(|p| judge.rect.contains(p))) {
            return true;
        }
        if corners.iter().all(Option::is_some) && !overlaps(&corners, judge.rect) {
            return false;
        }
    }
    let points: Vec<Option<ScreenPoint>> =
        item.triangles().flat_map(|t| t.corners.corners).map(|p| probe.screen_of(p)).collect();
    judge.takes(&points, Joined::Triangles)
}

/// Whether the screen rectangle round `points` overlaps `rect`.
fn overlaps(points: &[Option<ScreenPoint>], rect: ScreenRect) -> bool {
    let seen: Vec<ScreenPoint> = points.iter().flatten().copied().collect();
    let Some(first) = seen.first() else { return false };
    let mut low = *first;
    let mut high = *first;
    for p in &seen {
        low = ScreenPoint { x: low.x.min(p.x), y: low.y.min(p.y) };
        high = ScreenPoint { x: high.x.max(p.x), y: high.y.max(p.y) };
    }
    ScreenRect { min: low, max: high }.overlaps(rect)
}

/// The curves, the points, the texts and the closed contours of the sketches shown the box takes: a curve by the
/// pieces it is laid through, a point by where it stands, a text by its box, a contour by its outline.
fn sketch_hits(probe: &Probe<'_>, judge: &Judge, taken: &mut Vec<Hit>) {
    let wants = probe.wants;
    for sketch in probe.scene.sketches().iter().filter(|s| probe.takes_pass(s.look.pass)) {
        let on_sketch = |hit: SketchHit| Hit::Sketch { sketch: sketch.sketch, hit };
        let laid = |curve: &Curve| -> Vec<Option<ScreenPoint>> {
            match laid_on_screen(probe, sketch, curve) {
                Some(laid) => laid.into_iter().map(Some).collect(),
                None => vec![None],
            }
        };
        if wants.takes_sketch(SketchKind::Curve) {
            for item in &sketch.curves {
                if judge.takes(&laid(&item.curve), Joined::Run) {
                    let at = item.curve.at(item.curve.range().from);
                    taken.push(on_sketch(SketchHit::Curve { curve: item.entity, at }));
                }
            }
        }
        if wants.takes_sketch(SketchKind::Point) {
            for point in &sketch.points {
                if judge.takes(&[probe.screen_of(sketch.lift(point.at))], Joined::Points) {
                    taken.push(on_sketch(SketchHit::Point(point.id)));
                }
            }
        }
        if wants.takes_sketch(SketchKind::Text) {
            for text in &sketch.texts {
                let Span2 { min, max } = text.bounds;
                let corners = [min, Point2 { x: max.x, y: min.y }, max, Point2 { x: min.x, y: max.y }, min];
                let points: Vec<Option<ScreenPoint>> =
                    corners.iter().map(|p| probe.screen_of(sketch.lift(*p))).collect();
                if judge.takes(&points, Joined::Run) {
                    taken.push(on_sketch(SketchHit::Text(text.id)));
                }
            }
        }
        if wants.takes(WantKind::Contour) {
            for contour in &sketch.contours {
                let points: Vec<Option<ScreenPoint>> =
                    contour.outline.edges().iter().flat_map(|edge| laid(&edge.curve)).collect();
                if judge.takes(&points, Joined::Run) {
                    taken.push(Hit::Contour { sketch: sketch.sketch, contour: contour.id });
                }
            }
        }
    }
}

/// The datums the box takes, by the shape the scene draws each as: a point by where it stands, an axis by its piece,
/// a plane by its square.
fn datum_hits(probe: &Probe<'_>, judge: &Judge, taken: &mut Vec<Hit>) {
    let wants = probe.wants;
    for datum in probe.scene.datums().iter().filter(|d| probe.takes_pass(d.look.pass)) {
        match (datum.shape, datum.item) {
            (DatumShape::Dot(at), ItemRef::Record(AnyId::Point(point))) if wants.takes(WantKind::DatumPoint) => {
                if judge.takes(&[probe.screen_of(at)], Joined::Points) {
                    taken.push(Hit::DatumPoint { point, at });
                }
            }
            (DatumShape::Piece(piece), ItemRef::Record(AnyId::Axis(id))) if wants.takes(WantKind::Axis) => {
                if judge.takes(&[probe.screen_of(piece.from), probe.screen_of(piece.to)], Joined::Run) {
                    taken.push(Hit::Axis { axis: AxisRef::Datum(id) });
                }
            }
            (DatumShape::Square(square), ItemRef::Record(AnyId::Plane(id))) if wants.takes(WantKind::DatumPlane) => {
                let [a, b, c, d] = square.corners();
                let corners: Vec<Option<ScreenPoint>> =
                    [a, b, c, a, c, d].iter().map(|p| probe.screen_of(*p)).collect();
                if judge.takes(&corners, Joined::Triangles) {
                    taken.push(Hit::Plane { plane: PlaneRef::Datum(id), at: square.frame.origin });
                }
            }
            (DatumShape::Dot(_) | DatumShape::Piece(_) | DatumShape::Square(_), _) => {}
        }
    }
}
