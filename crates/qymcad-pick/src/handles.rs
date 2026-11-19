//! The tangent handles of a spline as they stand on the screen. The one job owned here: lay out the handles of a
//! spline once, as the [`HandleLayout`] the drawing paints (a stem from the node, a dot at its end) and the pick hits
//! (the dot), so the handle lit under the pointer is the handle a drag takes.
//!
//! Reported behaviour: the handle lit under the pointer and the handle a drag took were found by two copies of one
//! rule.

use qymcad_curve2::{BSpline, Closure};
use qymcad_doc::{EntityRec, Id};
use qymcad_math::{Point2, Vec2};
use qymcad_view::Sheet;

use crate::{ElementId, ElementRole, HitLayout, HitShape, LayoutElement, LayoutId, Reach, ScreenSegment, Showing};

/// The factor between the step from an end of a cubic Bezier piece to the control point beside it and the tangent of
/// the piece there: the derivative of a cubic Bezier over its own span [0, 1] at an end is three times that step. The
/// tangent a node of the sketch's Hermite spline leaves by is that derivative.
const BEZIER_TO_HERMITE: f64 = 3.0;

/// The handles of one spline to lay out.
#[derive(Clone, Copy, Debug)]
pub struct SplineHandles<'a> {
    /// The layout they become.
    pub layout: LayoutId,
    /// The spline, by its record.
    pub id: Id<EntityRec>,
    /// The spline, as its exact curve stands.
    pub spline: &'a BSpline,
    /// Whether the handles are drawn: they are, for a spline picked.
    pub shown: Showing,
}

/// One handle on the screen: the node it turns the spline about and the end a person takes it by.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SplineHandle {
    /// The stem from the node to the end of the handle.
    pub stem: ScreenSegment,
    /// The spline.
    pub spline: Id<EntityRec>,
    /// Where the node stands in the spline, from the first: the element of the handle has this number.
    pub node: u32,
}

/// The handles of a spline laid out on the screen: what the drawing paints and the pick hits.
#[derive(Clone, Debug, PartialEq)]
pub struct HandleLayout {
    id: LayoutId,
    handles: Vec<SplineHandle>,
    elements: Vec<LayoutElement>,
}

impl HandleLayout {
    /// The handles, a stem each, in the order of the nodes.
    #[must_use]
    pub fn handles(&self) -> &[SplineHandle] {
        &self.handles
    }
}

impl HitLayout for HandleLayout {
    fn id(&self) -> LayoutId {
        self.id
    }

    fn elements(&self) -> &[LayoutElement] {
        &self.elements
    }
}

impl SplineHandles<'_> {
    /// The handles laid out on `sheet`: at every node the tangent the spline leaves it by, and at the last node of an
    /// open spline the tangent it arrives by. The end of a handle is taken within the reach of a point, the reach a
    /// node of the spline is taken by, so a handle is never harder to catch than the node beside it.
    #[must_use]
    pub fn lay(&self, sheet: &Sheet) -> HandleLayout {
        let pieces = self.spline.beziers();
        let mut stems: Vec<Stem> = pieces
            .iter()
            .map(|piece| Stem { node: piece.start, way: (piece.start_pull - piece.start) * BEZIER_TO_HERMITE })
            .collect();
        if self.spline.closure() == Closure::Open
            && let Some(last) = pieces.last()
        {
            stems.push(Stem { node: last.end, way: (last.end - last.end_pull) * BEZIER_TO_HERMITE });
        }
        let mut handles = Vec::new();
        let mut elements = Vec::new();
        for (index, stem) in stems.into_iter().enumerate() {
            let node = qymcad_value::count32(index);
            let laid = ScreenSegment { from: sheet.project(stem.node), to: sheet.project(stem.node + stem.way) };
            handles.push(SplineHandle { stem: laid, spline: self.id, node });
            elements.push(LayoutElement {
                id: ElementId { number: node },
                shape: HitShape::Dot(laid.to),
                reach: Reach::Point,
                shown: self.shown,
                role: ElementRole::SplineHandle(self.id),
            });
        }
        HandleLayout { id: self.layout, handles, elements }
    }
}

/// A node and the tangent at it.
struct Stem {
    node: Point2,
    way: Vec2,
}
