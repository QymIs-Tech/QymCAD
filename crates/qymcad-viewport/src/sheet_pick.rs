//! WHAT THE SHEET OF THE OPEN SKETCH IS TO ITS PICK: the sketch the scene shows, as the pick and the snap of the flat
//! view read it ([`SheetSketch`]). The one job owned here: lay the scene's sketch out for the sheet's pick, each curve
//! with the points it stands on and its centre, so the snap knows a centre from an end and leaves the curves a drag
//! moves alone. Made from the scene of the frame, so what is picked is what is drawn.

use qymcad_curve2::{Contour, TaggedEdge};
use qymcad_doc::{EntityKind, SketchRec};
use qymcad_pick::{
    PointRole, ReferencePoint, SheetContour, SheetCurve, SheetPoint, SheetReference, SheetSketch, SheetText, Showing,
};
use qymcad_scene::{ContourEdge, SceneItem, SceneSketch, SketchPointRole};
use qymcad_select::SubRef;

/// WHETHER THE EDGES OF THE BODIES ARE LAID ON THE SHEET for the pick and the snap.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BodyEdges {
    /// Laid: the tool in hand takes an edge of a body (the projection).
    Offered,
    /// Not laid: an edge of a body is neither picked nor snapped to until the person projects it into the sketch.
    Withheld,
}

/// The sheet of `shown`, the sketch `record` holds: its points, its curves with the points each stands on, its texts
/// by their boxes, its closed contours by the curves they run along, and - where `edges` offers them - the edges of
/// the bodies of its part laid on it (`references`). A contour running along the letters of a text is taken by the
/// text's box, not as a contour of curves.
#[must_use]
pub fn sheet_sketch(shown: &SceneSketch, record: &SketchRec, items: &[SceneItem], edges: BodyEdges) -> SheetSketch {
    let points = shown
        .points
        .iter()
        .map(|point| SheetPoint {
            id: point.id,
            at: point.at,
            role: match point.role {
                SketchPointRole::Drawn => PointRole::Drawn,
                SketchPointRole::Origin => PointRole::Origin,
            },
        })
        .collect();
    let curves = shown
        .curves
        .iter()
        .map(|curve| {
            let kind = record.entities.get(curve.entity).map(|entity| &entity.kind);
            SheetCurve {
                id: curve.entity,
                curve: curve.curve.clone(),
                usage: curve.usage,
                stands_on: kind.map(EntityKind::points).unwrap_or_default(),
                centre: kind.and_then(centre_of),
            }
        })
        .collect();
    let texts = shown.texts.iter().map(|text| SheetText { id: text.id, bounds: text.bounds }).collect();
    let contours = shown
        .contours
        .iter()
        .filter_map(|contour| {
            let edges: Option<Vec<TaggedEdge<_>>> = contour
                .outline
                .edges()
                .iter()
                .map(|edge| match edge.tag {
                    ContourEdge::Curve(entity) => Some(TaggedEdge { curve: edge.curve.clone(), tag: entity }),
                    ContourEdge::Letter(_) => None,
                })
                .collect();
            let outline = Contour::new(edges?).ok()?;
            Some(SheetContour { id: contour.id, outline })
        })
        .collect();
    let references = match edges {
        BodyEdges::Offered => references(shown, items),
        BodyEdges::Withheld => Vec::new(),
    };
    SheetSketch { sketch: shown.sketch, points, curves, texts, contours, references, axes: Showing::Shown }
}

/// THE EDGES OF THE BODIES OF THE SKETCH'S PART laid on its sheet, each point known on the sheet and in the world: the
/// released sketch drew the edges of its reference body under the sheet, thin and grey, and took them for the
/// projection and the snap (`sketch_ref_edges_2d_ids`). A body of another part is no reference of the sketch but the
/// part whose face it lies on, the one other part the scene shows while a sketch is open (as a ghost, "In context" on);
/// nor is an edge square to the sheet, seen end on as one point of it: the upright edge of a block under a corner of its top
/// offered that corner as an end of its own, and a point put there took in an edge that lays nothing on the sheet.
fn references(shown: &SceneSketch, items: &[SceneItem]) -> Vec<SheetReference> {
    items
        .iter()
        // the part whose face the sketch lies on is the only ghost shown under a sketch open
        .filter(|item| item.owner() == shown.owner || item.standing() == qymcad_scene::Standing::Neighbour)
        // what a workbench lays is no body of the CAD a sketch takes a reference of
        .flat_map(|item| {
            item.body().into_iter().flat_map(move |body| {
                item.edges().map(move |edge| {
                    let laid = |at: &qymcad_math::Point3| ReferencePoint { on_sheet: shown.frame.project(*at), in_world: *at };
                    let points = edge.points().iter().map(laid).collect();
                    SheetReference::new(item.item(), SubRef::edge(body, edge.key().name), points)
                })
            })
        })
        .filter(|reference| {
            let first = reference.points().first().map(|p| p.on_sheet);
            first.is_some_and(|first| {
                reference.points().iter().any(|p| p.on_sheet.distance(first) > qymcad_math::tol::WELD.mm)
            })
        })
        .collect()
}

/// The centre of a round curve: a snap to it is a snap to a centre.
fn centre_of(kind: &EntityKind) -> Option<qymcad_doc::Id<qymcad_doc::SketchPointRec>> {
    match kind {
        EntityKind::Arc(arc) => Some(arc.centre),
        EntityKind::Circle { centre, radius: _ } => Some(*centre),
        EntityKind::Ellipse { frame, span: _, values: _ } => Some(frame.centre),
        EntityKind::Line(_) | EntityKind::Spline { .. } => None,
    }
}
