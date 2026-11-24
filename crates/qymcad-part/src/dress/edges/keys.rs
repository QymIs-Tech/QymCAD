//! THE KEYS A FILLET READS ITS POINTS AND THEIR ENDS BY: whether its points are offered and the clicks put them, and
//! the keys the ends its shares count from read and write. The one job owned here: these readings of a fillet's state.

use qymcad_tool::{Lit, ToolState};

use super::{Fillet, count_end, point_click};

impl Fillet {
    /// The keys the ends the shares count from read and write ([`count_end`]).
    pub(super) fn end_keys(&self, state: &ToolState) -> count_end::EndKeys<'_> {
        count_end::EndKeys {
            edges: &self.edges,
            point_slot: &self.points,
            points: if self.points_offered(state) { count_end::Offered::Yes } else { count_end::Offered::No },
            share: &self.at_point.share,
            span: &self.span.switch,
            span_per_edge: &self.span.per_edge,
            own_start: &self.span.own_start,
            own_end: &self.span.own_end,
        }
    }

    /// Whether the clicks on edges put points: "Add a point" pressed, and its button still offered - the fillet by the
    /// radius, its edges picked one by one and taking no radius of their own; a switch or a mode that hides the button
    /// hands the clicks back to the edges.
    pub(super) fn points_armed(&self, state: &ToolState) -> bool {
        state.memo.bytes() == [point_click::POINT_NEXT] && self.points_offered(state)
    }

    /// Whether points along the edges are offered: the fillet by the radius, its edges picked one by one and taking no
    /// radius of their own - where "Add a point" is offered.
    fn points_offered(&self, state: &ToolState) -> bool {
        self.rule.picks_in(state)
            && state.choice(&self.by.group) == Some(&self.by.radius)
            && state.lit(&self.per_edge) == Lit::Off
    }
}
