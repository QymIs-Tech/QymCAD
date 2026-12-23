//! The tangent handles of the splines of the open sketch, laid once on its sheet and both drawn and hit from that one
//! value. The one job owned here: which splines show their handles and how a handle looks at rest, under the pointer
//! and while it is dragged.
//!
//! The handles of a spline show while it is picked by its curve or by one of its nodes:
//! shown on every spline of a sketch they covered the drawing, and one standing under a point
//! took the point's drag. Two curves picked or more show none: they are picked to be moved together, and a drawing of
//! 3 236 curves picked whole stood under its own handles, a press meant to move it bending one spline. A copy an offset
//! holds shows none: it is laid again from the curve offset. A handle is a stem from its node to the end of the tangent
//! the spline leaves the node by and a dot there of 3.5 points with a dark ring; the handle under the pointer is drawn
//! at 5 points in the colour of a preview, the one being dragged at 5 points in the colour of what is moving.

use std::collections::HashSet;

use qymcad_curve2::Curve;
use qymcad_doc::{AnyId, EntityKind, EntityRec, ItemRef, SketchRec};
use qymcad_ops::{NodeTangent, OpRequest, SketchOp};
use qymcad_pick::{Hit, HitLayout, Hover, LayoutElement, LayoutId, Showing, SketchHit, SplineHandle, SplineHandles};
use qymcad_raster::{Anchor, DrawLayout, GlyphPiece, GlyphShape, OverDepth, Overlay, OverlayRole, Stroke};
use qymcad_select::Picked;
use qymcad_view::{ScreenVec, Sheet};

/// The number of the layout of the handles of the splines among the layouts drawn over the view: the tool's handles
/// are 1, the badges 2, the dimensions 3, the notes 4.
pub const SPLINE_HANDLES: LayoutId = LayoutId { number: 5 };

/// The radius of the dot of a handle at rest, logical points.
const DOT: f64 = 3.5;
/// The radius of the dot of a handle under the pointer or dragged, logical points.
const DOT_LIT: f64 = 5.0;
/// The width of the stem of a handle and of the ring about its dot, logical points.
const LINE: f64 = 1.0;

/// What the handles are laid for: the sketch, what is picked, what the pointer is over, and the request of the tool in
/// hand.
#[derive(Clone, Copy)]
pub struct HandlesAsk<'a> {
    /// The open sketch.
    pub sketch: &'a SketchRec,
    /// What is picked.
    pub picked: &'a [Picked],
    /// What the pointer was over in the frame before.
    pub hover: &'a Hover,
    /// The request the tool in hand would apply now: a drag of a handle writes the tangent of its node.
    pub drafted: Option<&'a OpRequest>,
}

/// One handle laid and how it is drawn.
#[derive(Clone, Copy, Debug, PartialEq)]
struct LaidHandle {
    handle: SplineHandle,
    role: OverlayRole,
}

/// THE TANGENT HANDLES of the splines picked in the open sketch, laid on its sheet: the value the pick hits
/// ([`HitLayout`]) and the painters draw ([`DrawLayout`]).
#[derive(Clone, Debug, PartialEq)]
pub struct SketchHandles {
    handles: Vec<LaidHandle>,
    elements: Vec<LayoutElement>,
}

impl SketchHandles {
    /// The handles of the splines `ask` picks, laid on `sheet`.
    #[must_use]
    pub fn lay(ask: &HandlesAsk<'_>, sheet: &Sheet) -> SketchHandles {
        let mut handles = Vec::new();
        let mut elements = Vec::new();
        for spline in with_handles(ask.sketch, ask.picked) {
            let Some(Curve::Spline(curve)) = ask.sketch.curve(spline) else { continue };
            let laid = SplineHandles { layout: SPLINE_HANDLES, id: spline.id, spline: &curve, shown: Showing::Shown }
                .lay(sheet);
            // the elements of several splines are told apart by their role, which names the spline; the number of an
            // element is the node it turns
            for (handle, element) in laid.handles().iter().zip(laid.elements()) {
                handles.push(LaidHandle { handle: *handle, role: role_of(ask, spline, handle.node) });
                elements.push(element.clone());
            }
        }
        SketchHandles { handles, elements }
    }
}

/// The splines of `sketch` whose handles show: picked by their curve or by one of their nodes, no other curve picked
/// beside them, and no copy an offset holds.
fn with_handles<'s>(sketch: &'s SketchRec, picked: &[Picked]) -> Vec<&'s EntityRec> {
    let curves = picked.iter().filter(|p| matches!(p.item, ItemRef::Record(AnyId::Entity(_))));
    if curves.take(2).count() > 1 {
        return Vec::new();
    }
    let picked: HashSet<ItemRef> = picked.iter().map(|p| p.item).collect();
    let chosen = |item: AnyId| picked.contains(&ItemRef::Record(item));
    sketch
        .entities
        .iter()
        .filter(|entity| match &entity.kind {
            EntityKind::Spline { nodes, ends: _ } => {
                !sketch.held_by_offset(entity.id)
                    && (chosen(AnyId::Entity(entity.id))
                        || nodes.iter().any(|node| chosen(AnyId::SketchPoint(node.point))))
            }
            EntityKind::Line(_) | EntityKind::Arc(_) | EntityKind::Circle { .. } | EntityKind::Ellipse { .. } => false,
        })
        .collect()
}

/// How the handle of node `node` of `spline` is drawn: dragged, under the pointer, or at rest.
fn role_of(ask: &HandlesAsk<'_>, spline: &EntityRec, node: u32) -> OverlayRole {
    let node_point = match &spline.kind {
        EntityKind::Spline { nodes, ends: _ } => usize::try_from(node).ok().and_then(|n| nodes.get(n)).map(|n| n.point),
        EntityKind::Line(_) | EntityKind::Arc(_) | EntityKind::Circle { .. } | EntityKind::Ellipse { .. } => None,
    };
    let dragged = matches!(
        ask.drafted,
        Some(OpRequest::Sketch(SketchOp::SetNodeTangent(NodeTangent { spline: held, node: point, .. })))
            if *held == spline.id && Some(*point) == node_point
    );
    let under = matches!(
        ask.hover.hit,
        Some(Hit::Sketch { sketch: _, hit: SketchHit::Handle { spline: lit, node: at } }) if lit == spline.id && at == node
    );
    if dragged {
        OverlayRole::Active
    } else if under {
        OverlayRole::Preview
    } else {
        OverlayRole::SplineHandle
    }
}

impl HitLayout for SketchHandles {
    fn id(&self) -> LayoutId {
        SPLINE_HANDLES
    }

    fn elements(&self) -> &[LayoutElement] {
        &self.elements
    }
}

impl DrawLayout for SketchHandles {
    /// Every handle: its stem, its dot and the ring about the dot.
    fn marks(&self) -> Vec<Overlay> {
        let stroke = Stroke { depth: OverDepth::OnTop, ..Stroke::solid(LINE) };
        let mut marks = Vec::new();
        for laid in &self.handles {
            let stem = laid.handle.stem;
            let radius = if laid.role == OverlayRole::SplineHandle { DOT } else { DOT_LIT };
            marks.push(Overlay::ScreenLines { points: vec![stem.from, stem.to], role: laid.role, stroke });
            let dot = GlyphShape { pieces: vec![GlyphPiece::Disc { centre: ScreenVec::ZERO, radius }] };
            marks.push(Overlay::Glyph {
                at: Anchor::Screen(stem.to),
                glyph: std::sync::Arc::new(dot),
                role: laid.role,
            });
            let ring = GlyphShape { pieces: vec![GlyphPiece::Ring { centre: ScreenVec::ZERO, radius, width: LINE }] };
            marks.push(Overlay::Glyph {
                at: Anchor::Screen(stem.to),
                glyph: std::sync::Arc::new(ring),
                role: OverlayRole::SplineHandleRing,
            });
        }
        marks
    }
}
