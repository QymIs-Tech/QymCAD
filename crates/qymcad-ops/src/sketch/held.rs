//! The copies of every held offset ([`OffsetRec`]) laid again from their source at the distance its dimension holds,
//! after the solve of every run and inside it, so the copies follow the source within the step that moved it and the
//! new points and curves a laying needs take their ids from the edit.
//!
//! The true offset of an ellipse or a spline is fitted anew each time, and it may come in another number of pieces
//! (the loops it cuts away where it crosses itself) or a piece in another number of nodes. Each piece is laid on the
//! copy that stood nearest it - its ends and its middle, either way round - under the copy's id and on its own points
//! in order: its ends on the copy's ends, so the end of a line of the chain held there follows, a point made past the
//! count of the old ones, the old ones left over going where nothing else stands on them. A piece no copy stood near
//! gets a copy of its own; a copy no piece came onto goes. The copy the dimension of the offset measures to always
//! keeps a piece, so the dimension never loses its curve. Taken in order, the pieces of an offset cut where its loops
//! were came round in another order once the source was dragged, and each copy was laid on the other's piece: one ran
//! 40 mm across the drawing.
//!
//! Where the copies of one offset shared an end and their pieces no longer meet there, the later piece gets an end of
//! its own: one shared point laid on both, a copy ran across the drawing to the end of the other (12 mm off the
//! distance on a closed spline of 12 nodes offset 3 inwards).

use std::collections::{BTreeMap, BTreeSet};

use qymcad_curve2::{Curve, MeetReach, Offset, OffsetSide as Side, Segment2, Span};
use qymcad_doc::{
    AnyId, ConstraintKind, CopyEnd, CurveRef, CurveSide, DimensionValue, EntityKind, EntityRec, EntityUse, Evaluation,
    Id, OffsetCut, OffsetRec, Refusal, SketchPointRec, SketchRec, StoreEdit, ValueKey,
};
use qymcad_math::{Length, Point2, tol};

use super::geometry::whole_line;
use super::lay::{Anchors, lay, spline_ends, spline_node};
use super::work::Work;

/// Lays the copies of every held offset of the sketch again from its source. Answers the copies and points it let go
/// of, for the delete policy once the sketch is put back.
pub(super) fn follow(work: &mut Work<'_, '_>, evaluation: &Evaluation) -> Result<Vec<AnyId>, Refusal> {
    let held: Vec<OffsetRec> = work.sketch.offsets.iter().cloned().collect();
    let mut gone = Vec::new();
    for offset in held {
        let Some(pieces) = pieces_of(&work.sketch, &offset, evaluation) else {
            continue;
        };
        gone.extend(relay(work, &offset, &pieces)?);
    }
    Ok(gone)
}

/// The pieces the offset is laid as now: the true offset of its source at the distance of its dimension, cut where the
/// copy of a line of its chain crosses it. `None` where the offset has no dimension, the dimension has no number or the
/// source cannot be offset that far: the copies stand as they are.
fn pieces_of(sketch: &SketchRec, offset: &OffsetRec, evaluation: &Evaluation) -> Option<Vec<Curve>> {
    let key = ValueKey::Dimension(DimensionValue { sketch: sketch.id, constraint: offset.dimension? });
    let distance = evaluation.number(&key).ok()?;
    let source = sketch.entities.get(offset.source)?;
    let curve = sketch.curve(source)?;
    let side = match offset.side {
        CurveSide::Left => Side::Left,
        CurveSide::Right => Side::Right,
    };
    let mut pieces = curve.offset(Offset { distance: Length::mm(distance), side }).ok()?;
    for cut in &offset.cuts {
        cut_at_line(sketch, &mut pieces, *cut);
    }
    (!pieces.is_empty()).then_some(pieces)
}

/// Lays the pieces of one offset on its copies. Answers the copies and points let go of.
fn relay(work: &mut Work<'_, '_>, offset: &OffsetRec, pieces: &[Curve]) -> Result<Vec<AnyId>, Refusal> {
    let onto =
        pairing(&work.sketch, Pairs { copies: &offset.copies, pieces, measured: measured(&work.sketch, offset) });
    let usage =
        offset.copies.first().and_then(|c| work.sketch.entities.get(*c)).map_or(EntityUse::Geometry, |e| e.usage);
    let mut placed: BTreeMap<Id<SketchPointRec>, Point2> = BTreeMap::new();
    let mut kept = Vec::with_capacity(pieces.len());
    let mut loose: Vec<Id<SketchPointRec>> = Vec::new();
    for (piece, copy) in pieces.iter().zip(onto) {
        if let Some(copy) = copy {
            loose.extend(relay_copy(work, Laying { copy, piece }, &mut placed)?);
            kept.push(copy);
        } else {
            kept.push(lay(work, piece, Anchors::default(), usage)?);
        }
    }
    let left: Vec<Id<EntityRec>> = offset.copies.iter().filter(|c| !kept.contains(c)).copied().collect();
    for copy in &left {
        if let Some(e) = work.sketch.entities.get(*copy) {
            loose.extend(e.kind.points());
        }
    }
    if kept != offset.copies
        && let Some(record) = StoreEdit::over(&mut work.sketch.offsets).get_mut(offset.id)
    {
        record.copies = kept;
    }
    let standing: BTreeSet<Id<SketchPointRec>> =
        work.sketch.entities.iter().filter(|e| !left.contains(&e.id)).flat_map(|e| e.kind.points()).collect();
    let loose: BTreeSet<Id<SketchPointRec>> =
        loose.into_iter().filter(|p| !standing.contains(p) && !work.sketch.frame.holds(*p)).collect();
    let mut gone: Vec<AnyId> = left.into_iter().map(AnyId::Entity).collect();
    gone.extend(loose.into_iter().map(AnyId::SketchPoint));
    Ok(gone)
}

/// The copy the dimension of an offset measures to; the first copy where the dimension names none.
fn measured(sketch: &SketchRec, offset: &OffsetRec) -> Option<Id<EntityRec>> {
    if let Some(ConstraintKind::CurveDistance { to: CurveRef::Spline { curve }, .. }) =
        offset.dimension.and_then(|d| sketch.constraints.get(d)).map(|c| &c.kind)
    {
        Some(*curve)
    } else {
        offset.copies.first().copied()
    }
}

/// The copies of an offset, the pieces it is laid as now, and the copy its dimension measures to.
#[derive(Clone, Copy)]
struct Pairs<'p> {
    /// The copies, as the record keeps them.
    copies: &'p [Id<EntityRec>],
    /// The pieces.
    pieces: &'p [Curve],
    /// The copy the dimension measures to.
    measured: Option<Id<EntityRec>>,
}

/// A piece of an offset and a copy it may be laid on, by their places, and how far apart they lie.
#[derive(Clone, Copy)]
struct Pair {
    /// The place of the piece.
    piece: usize,
    /// The place of the copy.
    copy: usize,
    /// How far apart they lie.
    apart: f64,
}

/// The copy each piece is laid on: the nearest pairs first, each copy taken once; `None` for a piece no copy is left
/// for. The copy the dimension measures to goes on the nearest piece left without a copy where it was not taken, else
/// on the nearest piece of all.
fn pairing(sketch: &SketchRec, pairs: Pairs<'_>) -> Vec<Option<Id<EntityRec>>> {
    let Pairs { copies, pieces, measured } = pairs;
    let was: Vec<Option<Curve>> =
        copies.iter().map(|c| sketch.entities.get(*c).and_then(|e| sketch.curve(e))).collect();
    let mut all: Vec<Pair> = pieces
        .iter()
        .enumerate()
        .flat_map(|(piece, p)| {
            was.iter().enumerate().filter_map(move |(copy, w)| {
                w.as_ref().map(|w| Pair { piece, copy, apart: apart(Two { copy: w, piece: p }) })
            })
        })
        .collect();
    all.sort_by(|a, b| a.apart.total_cmp(&b.apart));
    let mut onto: Vec<Option<usize>> = vec![None; pieces.len()];
    let mut taken: BTreeSet<usize> = BTreeSet::new();
    for pair in &all {
        if let Some(slot) = onto.get_mut(pair.piece)
            && slot.is_none()
            && !taken.contains(&pair.copy)
        {
            *slot = Some(pair.copy);
            taken.insert(pair.copy);
        }
    }
    if let Some(m) = measured.and_then(|m| copies.iter().position(|c| *c == m))
        && !taken.contains(&m)
    {
        let mine = || all.iter().filter(|p| p.copy == m);
        let free = mine().find(|p| onto.get(p.piece).is_some_and(Option::is_none)).map(|p| p.piece);
        let piece = free.or_else(|| mine().next().map(|p| p.piece));
        if let Some(slot) = piece.and_then(|piece| onto.get_mut(piece)) {
            *slot = Some(m);
        }
    }
    onto.into_iter().map(|c| c.and_then(|c| copies.get(c).copied())).collect()
}

/// A copy as it stands and a piece it may be laid on.
#[derive(Clone, Copy)]
struct Two<'c> {
    /// The copy.
    copy: &'c Curve,
    /// The piece.
    piece: &'c Curve,
}

/// The places of a curve a pairing compares.
#[derive(Clone, Copy)]
struct Marks {
    /// Where it starts.
    start: Point2,
    /// Its middle.
    middle: Point2,
    /// Where it ends.
    end: Point2,
}

impl Marks {
    /// The start, the middle and the end of a curve.
    fn of(curve: &Curve) -> Marks {
        let range = curve.range();
        Marks {
            start: curve.at(range.from),
            middle: curve.at(f64::midpoint(range.from, range.to)),
            end: curve.at(range.to),
        }
    }
}

/// How far a copy and a piece lie apart: the distances of their starts, middles and ends added, the piece taken the
/// way round that brings them nearer.
fn apart(two: Two<'_>) -> f64 {
    let a = Marks::of(two.copy);
    let b = Marks::of(two.piece);
    let middle = a.middle.distance(b.middle);
    let along = a.start.distance(b.start) + a.end.distance(b.end);
    let against = a.start.distance(b.end) + a.end.distance(b.start);
    middle + along.min(against)
}

/// A piece to lay on a copy.
#[derive(Clone, Copy)]
struct Laying<'p> {
    /// The copy.
    copy: Id<EntityRec>,
    /// The piece.
    piece: &'p Curve,
}

/// Lays a piece on its copy under the copy's id: the piece turned to run the way the copy runs, its first and last
/// node on the copy's first and last point, the nodes between on the copy's points in order, a point made past their
/// count or where an end shared with another copy of the offset is laid elsewhere by it (`placed`). Answers the points
/// of the copy it no longer stands on.
fn relay_copy(
    work: &mut Work<'_, '_>,
    laying: Laying<'_>,
    placed: &mut BTreeMap<Id<SketchPointRec>, Point2>,
) -> Result<Vec<Id<SketchPointRec>>, Refusal> {
    let Some(EntityKind::Spline { nodes: old, .. }) = work.sketch.entities.get(laying.copy).map(|e| e.kind.clone())
    else {
        return Ok(Vec::new());
    };
    let piece = match work.sketch.entities.get(laying.copy).and_then(|e| work.sketch.curve(e)) {
        Some(was) if runs_against(Over { copy: &was, piece: laying.piece }) => laying.piece.reversed(),
        Some(_) | None => laying.piece.clone(),
    };
    let Curve::Spline(spline) = &piece else {
        return Ok(Vec::new());
    };
    let through = spline.hermite();
    let count = through.nodes.len();
    let mut nodes = Vec::with_capacity(count);
    let mut used = BTreeSet::new();
    for (index, at) in through.nodes.iter().enumerate() {
        let reused = old_point(&old, Place { index, count })
            .filter(|p| !used.contains(p) && placed.get(p).is_none_or(|q| q.distance(*at) <= tol::WELD.mm));
        let point = match reused {
            Some(point) => {
                work.move_point(point, *at);
                point
            }
            None => work.point(*at)?,
        };
        placed.insert(point, *at);
        used.insert(point);
        nodes.push(spline_node(point, through.handles.get(index).copied().flatten()));
    }
    work.reshape(laying.copy, EntityKind::Spline { nodes, ends: spline_ends(&piece) });
    Ok(old.iter().map(|n| n.point).filter(|p| !used.contains(p)).collect())
}

/// A piece laid over the copy of the curve it replaces.
#[derive(Clone, Copy)]
struct Over<'a> {
    /// The copy of the curve.
    copy: &'a Curve,
    /// The piece laid over it.
    piece: &'a Curve,
}

/// Whether the piece runs against the copy: its ends nearer the copy's ends taken the other way round. A closed curve
/// runs as it is laid.
fn runs_against(over: Over<'_>) -> bool {
    let (Some(a), Some(b)) = (over.copy.ends(), over.piece.ends()) else {
        return false;
    };
    let along = a.start.distance(b.start) + a.end.distance(b.end);
    let against = a.start.distance(b.end) + a.end.distance(b.start);
    against < along
}

/// The place of a node among the nodes of a piece.
#[derive(Clone, Copy)]
struct Place {
    /// Its place.
    index: usize,
    /// How many nodes the piece has.
    count: usize,
}

/// The point of the copy a node of the piece is laid on: the first on the first, the last on the last, the ones between
/// on the copy's points in order; `None` past the copy's points.
fn old_point(old: &[qymcad_doc::SplineNode], place: Place) -> Option<Id<SketchPointRec>> {
    let Place { index, count } = place;
    let len = old.len();
    if index == 0 {
        old.first().map(|n| n.point)
    } else if index + 1 == count && len >= 2 {
        old.last().map(|n| n.point)
    } else if index + 1 < len {
        old.get(index).map(|n| n.point)
    } else {
        None
    }
}

/// Cuts the end `cut.end` names of the pieces of an offset where the copy of its line crosses it: at the crossing on
/// the half of the end piece at that end, nearest the end. Nothing where the two no longer cross there.
fn cut_at_line(sketch: &SketchRec, pieces: &mut [Curve], cut: OffsetCut) {
    let Some(EntityKind::Line(line)) = sketch.entities.get(cut.line).map(|e| e.kind.clone()) else {
        return;
    };
    let (Some(from), Some(to)) = (sketch.points.get(line.start), sketch.points.get(line.end)) else {
        return;
    };
    let Some(straight) = whole_line(Segment2 { from: from.at, to: to.at }) else {
        return;
    };
    let index = match cut.end {
        CopyEnd::Start => 0,
        CopyEnd::Finish => pieces.len().saturating_sub(1),
    };
    let Some(piece) = pieces.get(index) else {
        return;
    };
    let range = piece.range();
    let middle = f64::midpoint(range.from, range.to);
    let place = piece
        .meet(&straight, MeetReach::Stitch)
        .into_iter()
        .map(|m| m.on_first)
        .filter(|t| match cut.end {
            CopyEnd::Start => *t < middle,
            CopyEnd::Finish => *t > middle,
        })
        .max_by(|a, b| (a - middle).abs().total_cmp(&(b - middle).abs()));
    let Some(t) = place else {
        return;
    };
    let kept = match cut.end {
        CopyEnd::Start => piece.piece(Span { from: t, to: range.to }),
        CopyEnd::Finish => piece.piece(Span { from: range.from, to: t }),
    };
    if let Some(slot) = pieces.get_mut(index) {
        *slot = kept;
    }
}
