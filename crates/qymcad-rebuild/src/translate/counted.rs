//! THE END EACH EDGE OF A FILLET COUNTS ITS SHARES FROM ([`qymcad_doc::CountedFrom`]): the vertex the document names,
//! turned into the way the kernel counts - from the first vertex of the edge as its body walks it. An edge counted from
//! its other end has every share along it turned (`s` to `1 - s`, a span `(s, e)` to `(1 - e, 1 - s)`), so a point
//! stands where it was put whichever way the body walks the edge after a change upstream. The one job owned here: the
//! shares of a fillet laid the way the kernel counts them.

use qymcad_doc::{CountedFrom, FilletFeature};
use qymcad_kernel_port::{EdgeSpan, FilletAsk, FilletPartial, FilletRadius, NameId};
use qymcad_math::{Relative, tol};
use qymcad_phrase::key;

use crate::ctx::{Ctx, carried, what};
use crate::{BodyKey, Found};

/// The edges of a fillet counted from the end the body walks them to, not from.
pub(super) struct Turned {
    edges: Vec<NameId>,
}

/// The edges of `fillet` on `body` counted from their other end: each edge among `edges`, the edges the fillet
/// rounds, that the document counts from a vertex standing apart from where the body starts it. An entry whose edge or
/// vertex is lost, or whose edge the fillet no longer rounds, is passed over: its edge counts from its start, as the
/// fillet itself goes on without an edge lost upstream.
pub(super) fn turned(ctx: &Ctx<'_>, on: TurnedOn<'_>, found: &mut Vec<Found>) -> Turned {
    let TurnedOn { body, fillet, edges: rounded } = on;
    let mut edges = Vec::new();
    for CountedFrom { edge, vertex } in &fillet.counted_from {
        let Ok(edge) = ctx.resolve(edge, body, what(key!("rebuild-what-fillet-edges"))) else { continue };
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

/// The fillet whose ends are read: the body it rounds, its record and the edges it rounds.
#[derive(Clone, Copy)]
pub(super) struct TurnedOn<'a> {
    /// The body.
    pub(super) body: BodyKey,
    /// The record.
    pub(super) fillet: &'a FilletFeature,
    /// The edges it rounds.
    pub(super) edges: &'a [NameId],
}

impl Turned {
    /// `share` of `edge` as the kernel counts it.
    fn share(&self, edge: NameId, share: Relative) -> Relative {
        if self.edges.contains(&edge) { back(share) } else { share }
    }

    /// `ask` with its shares laid the way the kernel counts them: each point along a turned edge at `1 - s`; each set
    /// of a span of its own split into its turned and its other edges, the turned ones spanning `(1 - e, 1 - s)`; the
    /// turned edges with no span of their own given the fillet's span turned.
    pub(super) fn laid(&self, mut ask: FilletAsk) -> FilletAsk {
        if self.edges.is_empty() {
            return ask;
        }
        if let FilletRadius::Varied { along, .. } = &mut ask.radius {
            for point in along.iter_mut() {
                point.share = self.share(point.edge, point.share);
            }
        }
        let mut spans = Vec::with_capacity(ask.spans.len());
        for set in ask.spans {
            let turned: Vec<NameId> = set.edges.iter().copied().filter(|e| self.edges.contains(e)).collect();
            let kept: Vec<NameId> = set.edges.iter().copied().filter(|e| !self.edges.contains(e)).collect();
            if !kept.is_empty() {
                spans.push(EdgeSpan { edges: kept, start: set.start, end: set.end });
            }
            if !turned.is_empty() {
                spans.push(EdgeSpan { edges: turned, start: back(set.end), end: back(set.start) });
            }
        }
        if let FilletPartial::Span { start, end } = ask.partial {
            let alone: Vec<NameId> =
                self.edges.iter().copied().filter(|e| !spans.iter().any(|set| set.edges.contains(e))).collect();
            if !alone.is_empty() {
                spans.push(EdgeSpan { edges: alone, start: back(end), end: back(start) });
            }
        }
        ask.spans = spans;
        ask
    }
}

/// A share counted from the other end.
fn back(share: Relative) -> Relative {
    Relative::of(1.0 - share.share)
}
