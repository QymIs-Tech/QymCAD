//! A run of spans of an answer put back on the curve it was laid along: the pieces of the exact curves between its ends,
//! the arcs that close it where it runs all the way round. The one job owned here: which piece of which curve a run is.

use qymcad_math::{Length, Point2, tol};

use super::joint::{Aside, OwnEnds, closing_arcs};
use crate::bulge::arcs_joined;
use crate::{Curve, Span, TaggedEdge};

/// How far the spans laid for an offset may stand off the exact offset they are of: the sag of the laying grows with the
/// distance on the outside of a bend, to 0.0107 mm round a bulb offset by 1.4. Another lobe of the offset stands off by
/// the size of a lobe.
const LOBE_GAP: Length = Length::mm(0.05);

/// Whether a run of an answer goes all the way round it.
#[derive(Clone, Copy)]
pub(super) enum Cover {
    AllRound,
    /// A part of it, between the ends the joints beside it gave, and where it gave none, the run's own.
    Part(OwnEnds),
}

/// The exact curves a run may go along, and how much of them it takes.
pub(super) struct Exact<'a> {
    pub(super) candidates: &'a [Curve],
    pub(super) cover: Cover,
}

/// The curves of the run `spans` of the edge `source`: the pieces of its exact curves, closed where the run goes all the
/// way round ([`closing_arcs`]); with none, the spans as they were laid, the arcs of one circle joined.
pub(super) fn laid_along<T: Copy>(source: &TaggedEdge<T>, spans: &[&Curve], exact: &Exact<'_>) -> Vec<Curve> {
    if let Some(mut pieces) = pieces_along(spans, exact.candidates, exact.cover) {
        if matches!(exact.cover, Cover::AllRound)
            && let [whole] = pieces.as_slice()
        {
            let closing = closing_arcs(Aside { source: &source.curve, offset: whole });
            pieces.extend(closing);
        }
        // the exact offset drops a lobe between two places the curve comes near itself: a loop laid there has no piece
        // of it, and the piece of another lobe is no answer for it
        let on = |at: Point2| pieces.iter().any(|piece| piece.nearest(at).point.distance(at) <= LOBE_GAP.mm);
        if matches!(exact.cover, Cover::Part(_)) || spans.iter().all(|span| on(span.at(0.5))) {
            // a run whose both ends stand by one place of the exact curve has no piece of it: its neighbours meet
            return pieces.into_iter().filter(|piece| piece.length() > tol::WELD.mm).collect();
        }
    }
    let laid: Vec<Curve> = spans.iter().map(|span| (*span).clone()).collect();
    if matches!(source.curve, Curve::Round(_)) { arcs_joined(laid) } else { laid }
}

/// The stretch of a run along one candidate curve.
struct Stretch<'a, 'b> {
    target: &'a Curve,
    spans: Vec<&'b Curve>,
}

/// The pieces of the candidate curves a run of spans goes along, in order: one, or one for every candidate where the
/// offset of the curve is cut into pieces at the corners of its loops, the pieces meeting at those corners. `None`
/// where there is no candidate.
fn pieces_along(run: &[&Curve], candidates: &[Curve], cover: Cover) -> Option<Vec<Curve>> {
    let mut stretches: Vec<Stretch<'_, '_>> = Vec::new();
    for span in run {
        let middle = span.at(0.5);
        let off = |candidate: &Curve| candidate.nearest(middle).point.distance(middle);
        let target = match candidates {
            [only] => only,
            several => several.iter().min_by(|a, b| off(a).total_cmp(&off(b)))?,
        };
        // by a corner the nearest piece changes back and forth: a piece come back to takes in what lay between
        if let Some(back) = stretches.iter().position(|s| core::ptr::eq(s.target, target)) {
            let between: Vec<&Curve> = stretches.drain(back + 1..).flat_map(|s| s.spans).collect();
            if let Some(stretch) = stretches.get_mut(back) {
                stretch.spans.extend(between);
                stretch.spans.push(span);
            }
        } else {
            stretches.push(Stretch { target, spans: vec![span] });
        }
    }
    let last = stretches.len().checked_sub(1)?;
    stretches
        .iter()
        .enumerate()
        .map(|(k, stretch)| {
            let Cover::Part(own) = cover else { return piece_along(stretch, cover) };
            let corners = stretch.target.ends();
            let start = if k == 0 { own.start } else { corners.map(|e| e.start) };
            let end = if k == last { own.end } else { corners.map(|e| e.end) };
            piece_along(stretch, Cover::Part(OwnEnds { start, end }))
        })
        .collect()
}

/// The piece of the curve of a stretch between the stretch's ends and in its way; the whole curve where the run goes
/// all the way round a closed answer - of an open curve too, whose ends are closed by [`closing_arcs`]: read off
/// the one corner of the run, both ends of the piece were one place and the piece a point.
fn piece_along(stretch: &Stretch<'_, '_>, cover: Cover) -> Option<Curve> {
    let Stretch { target, spans } = stretch;
    let first = spans.first()?;
    let last = spans.last()?;
    let own = match cover {
        Cover::AllRound => {
            let way = first.tangent(0.5)?.get();
            let on = target.nearest(first.at(0.5)).t;
            let with = target.tangent(on).is_some_and(|u| u.get().dot(way) >= 0.0);
            return Some(if with { (*target).clone() } else { target.reversed() });
        }
        Cover::Part(own) => own,
    };
    let from = target.nearest(own.start.unwrap_or(first.at(0.0))).t;
    let to = target.nearest(own.end.unwrap_or(last.at(1.0))).t;
    let way = first.tangent(0.0)?.get();
    let forward = target.tangent(from).is_some_and(|u| u.get().dot(way) >= 0.0);
    Some(if forward { target.piece(Span { from, to }) } else { target.piece(Span { from: to, to: from }).reversed() })
}
