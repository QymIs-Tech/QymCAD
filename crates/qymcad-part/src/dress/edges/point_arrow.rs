//! THE ARROW OF A POINT ALONG AN EDGE of a variable fillet: standing at the point set last, on its edge at the share
//! its field holds, pointing the way the edge runs on, and dragged it moves that point's share - a millimetre along the
//! edge one over the edge's length of it. The one job owned here: this arrow's spec and where it stands.

use qymcad_math::Relative;
use qymcad_tool::{
    Drives, FieldKey, HandleKey, HandleKind, HandlePlace, HandleRate, HandleSpec, SlotKey, ToolRead, ToolState,
};

use crate::common::{PartFault, bare, element_of};

/// The arrow of the point set last along an edge: the handle, the slot of the points and the field of their shares.
pub(super) struct PointArrow {
    handle: HandleKey,
    points: SlotKey,
    share: FieldKey,
}

impl PointArrow {
    /// The arrow `point-arrow` of the points of `points`, driving the share `share` of the last of them.
    pub(super) fn new(points: &SlotKey, share: &FieldKey) -> Result<PointArrow, PartFault> {
        Ok(PointArrow { handle: HandleKey::new("point-arrow")?, points: points.clone(), share: share.clone() })
    }

    /// The spec of the arrow: free of the snap, the share of the last point its drive.
    pub(super) fn spec(&self) -> HandleSpec {
        HandleSpec::of_command(&self.handle, HandleKind::Arrow, Drives::LastItem(self.share.clone()))
    }

    /// Where the arrow stands: on the edge of the point set last, at the share it holds, along the edge. None before
    /// a point is set, or where the edge is not built.
    pub(super) fn places(&self, state: &ToolState, read: &ToolRead<'_>) -> Vec<HandlePlace> {
        let values = state.values(&self.points);
        let Some(last) = values.last() else { return Vec::new() };
        let Some(element) = element_of(last) else { return Vec::new() };
        let Some(item) = values.len().checked_sub(1).and_then(|at| u32::try_from(at).ok()) else { return Vec::new() };
        // the last point's own share where it holds one, else the field's - as the build reads it
        let Some(input) = state.item_input(&self.share, item) else { return Vec::new() };
        let Ok(share) = read.number(input) else { return Vec::new() };
        let Some(on) = read.facts.edge_at(element.sub.body(), &bare(element.sub.name()), Relative::of(share)) else {
            return Vec::new();
        };
        if on.length.mm <= 0.0 {
            return Vec::new();
        }
        vec![HandlePlace {
            handle: self.handle.clone(),
            at: on.at,
            dir: on.along,
            rate: HandleRate::Scaled { per: 1.0 / on.length.mm },
        }]
    }
}
