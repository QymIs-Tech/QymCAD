//! THE ARROWS OF THE POINTS ALONG AN EDGE of a variable fillet: one standing at each point set, on its edge at the
//! share its field holds, pointing the way the edge runs on, and dragged it moves that point's share - a millimetre
//! along the edge one over the edge's length of it. The one job owned here: these arrows' spec and where they stand.

use qymcad_math::Relative;
use qymcad_tool::{
    Drives, FieldKey, HandleItem, HandleKey, HandleKind, HandlePlace, HandleRate, HandleSpec, SlotKey, ToolRead,
    ToolState,
};

use crate::common::{PartFault, bare, element_of};

/// The arrows of the points along an edge: the handle, the slot of the points and the field of their shares.
pub(super) struct PointArrow {
    handle: HandleKey,
    points: SlotKey,
    share: FieldKey,
}

impl PointArrow {
    /// The arrows `point-arrow` of the points of `points`, each driving the share `share` of its point.
    pub(super) fn new(points: &SlotKey, share: &FieldKey) -> Result<PointArrow, PartFault> {
        Ok(PointArrow { handle: HandleKey::new("point-arrow")?, points: points.clone(), share: share.clone() })
    }

    /// The spec of the arrows: free of the snap, the share of each point their drive.
    pub(super) fn spec(&self) -> HandleSpec {
        HandleSpec::of_command(&self.handle, HandleKind::Arrow, Drives::EachItem(self.share.clone()))
    }

    /// Where the arrows stand: one at each point set, on its edge at the share it holds, along the edge, standing for
    /// that point's value. None where the edge of a point is not built.
    pub(super) fn places(&self, state: &ToolState, read: &ToolRead<'_>) -> Vec<HandlePlace> {
        points_on(state, read, &self.points, &self.share)
            .into_iter()
            .filter(|point| point.on.length.mm > 0.0)
            .map(|point| HandlePlace {
                handle: self.handle.clone(),
                at: point.on.at,
                dir: point.on.along,
                rate: HandleRate::Scaled { per: 1.0 / point.on.length.mm },
                item: HandleItem::Item { at: point.item },
            })
            .collect()
    }
}

/// A point along an edge as it stands: its place in the slot of the points, its edge, its share and where that is.
pub(super) struct PointOn {
    /// The place of the point in its slot.
    pub(super) item: u32,
    /// Its edge.
    pub(super) edge: qymcad_select::SubRef,
    /// Its share along the edge.
    pub(super) share: f64,
    /// Where it stands.
    pub(super) on: qymcad_ops::EdgeAt,
}

/// THE POINTS OF `points` AS THEY STAND: each on its edge at the share `share` holds for it (its own, else the
/// field's, as the build reads it). A point whose edge is not built is left out.
pub(super) fn points_on(state: &ToolState, read: &ToolRead<'_>, points: &SlotKey, share: &FieldKey) -> Vec<PointOn> {
    let mut out = Vec::new();
    for (item, value) in (0_u32..).zip(state.values(points)) {
        let Some(element) = element_of(value) else { continue };
        let Some(input) = state.item_input(share, item) else { continue };
        let Ok(share) = read.number(input) else { continue };
        let edge = element.sub;
        let Some(on) = read.facts.edge_at(edge.body(), &bare(edge.name()), Relative::of(share)) else { continue };
        out.push(PointOn { item, edge, share, on });
    }
    out
}
