//! THE END EACH EDGE OF A BLEND COUNTS ITS SHARES FROM ([`qymcad_doc::CountedFrom`]): the vertex the document names,
//! turned into the way the kernel counts - from the first vertex of the edge as its body walks it. An edge counted from
//! its other end has every share along it turned (`s` to `1 - s`, a span `(s, e)` to `(1 - e, 1 - s)`), so a point
//! stands where it was put whichever way the body walks the edge after a change upstream. The one job owned here: the
//! shares of a fillet or a chamfer laid the way the kernel counts them.

use qymcad_doc::CountedFrom;
use qymcad_kernel_port::{EdgeSpan, FilletAsk, FilletPartial, FilletRadius, NameId};
use qymcad_math::{Relative, tol};
use qymcad_phrase::key;

use crate::ctx::{Ctx, carried, what};
use crate::{BodyKey, Found};

/// The edges of a blend counted from the end the body walks them to, not from.
pub(super) struct Turned {
    edges: Vec<NameId>,
}

/// The edges of a blend on `body` counted from their other end: each edge among `edges`, the edges the blend works,
/// that the document counts from a vertex standing apart from where the body starts it. An entry whose edge or vertex
/// is lost, or whose edge the blend no longer works, is passed over: its edge counts from its start, as the blend
/// itself goes on without an edge lost upstream.
pub(super) fn turned(ctx: &Ctx<'_>, on: TurnedOn<'_>, found: &mut Vec<Found>) -> Turned {
    let TurnedOn { body, counted, edges: rounded, what: edges_are } = on;
    let mut edges = Vec::new();
    for CountedFrom { edge, vertex } in counted {
        let Ok(edge) = ctx.resolve(edge, body, what(edges_are)) else { continue };
        let Ok(vertex) = ctx.resolve(vertex, body, what(key!("rebuild-vertex"))) else { continue };
        let Some(&edge_name) = edge.names.first() else { continue };
        let Some(&vertex_name) = vertex.names.first() else { continue };
        if !rounded.contains(&edge_name) {
            continue;
        }
        let Ok(at) = ctx.vertex_point(body, vertex_name) else { continue };
        let Ok(start) = ctx.edge_start(body, edge_name) else { continue };
        found.extend(carried(&edge));
        found.extend(carried(&vertex));
        if start.distance(at) > tol::HELD.mm {
            edges.push(edge_name);
        }
    }
    Turned { edges }
}

/// The blend whose ends are read: the body it works, the ends its record names and the edges it works.
#[derive(Clone, Copy)]
pub(super) struct TurnedOn<'a> {
    /// The body.
    pub(super) body: BodyKey,
    /// The ends its record names.
    pub(super) counted: &'a [CountedFrom],
    /// The edges it works.
    pub(super) edges: &'a [NameId],
    /// What its edges are called in words ("Fillet edges", "Chamfer edges").
    pub(super) what: qymcad_phrase::Key,
}

impl Turned {
    /// `share` of `edge` as the kernel counts it.
    fn share(&self, edge: NameId, share: Relative) -> Relative {
        if self.edges.contains(&edge) { back(share) } else { share }
    }

    /// `ask` with its shares laid the way the kernel counts them: each point along a turned edge at `1 - s`, its spans
    /// as [`Turned::spans`] lays them.
    pub(super) fn laid(&self, mut ask: FilletAsk) -> FilletAsk {
        if self.edges.is_empty() {
            return ask;
        }
        if let FilletRadius::Varied { along, .. } = &mut ask.radius {
            for point in along.iter_mut() {
                point.share = self.share(point.edge, point.share);
            }
        }
        ask.spans = self.spans(ask.partial, ask.spans);
        ask
    }

    /// The spans of a blend laid the way the kernel counts them: each set of a span of its own split into its turned
    /// and its other edges, the turned ones spanning `(1 - e, 1 - s)`; the turned edges with no span of their own given
    /// the blend's span `partial` turned.
    pub(super) fn spans(&self, partial: FilletPartial, given: Vec<EdgeSpan>) -> Vec<EdgeSpan> {
        if self.edges.is_empty() {
            return given;
        }
        let mut spans = Vec::with_capacity(given.len());
        for set in given {
            let turned: Vec<NameId> = set.edges.iter().copied().filter(|e| self.edges.contains(e)).collect();
            let kept: Vec<NameId> = set.edges.iter().copied().filter(|e| !self.edges.contains(e)).collect();
            if !kept.is_empty() {
                spans.push(EdgeSpan { edges: kept, start: set.start, end: set.end });
            }
            if !turned.is_empty() {
                spans.push(EdgeSpan { edges: turned, start: back(set.end), end: back(set.start) });
            }
        }
        if let FilletPartial::Span { start, end } = partial {
            let alone: Vec<NameId> =
                self.edges.iter().copied().filter(|e| !spans.iter().any(|set| set.edges.contains(e))).collect();
            if !alone.is_empty() {
                spans.push(EdgeSpan { edges: alone, start: back(end), end: back(start) });
            }
        }
        spans
    }
}

/// A share counted from the other end.
fn back(share: Relative) -> Relative {
    Relative::of(1.0 - share.share)
}
