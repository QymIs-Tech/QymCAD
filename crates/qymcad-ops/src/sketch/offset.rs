//! Curves offset: the chosen curves joined into chains where they meet end to end, each chain laid at the distance to
//! its side ([`qymcad_curve2::Contour::offset`], THE offset), the copies of one chain meeting where their sources met.
//! An offset towards the centre of an arc, a circle or an ellipse by its radius or more is refused, never laid on the
//! other side (#300).
//!
//! A tied offset holds its copies to their sources: a line parallel to its source at the distance, an arc or a circle
//! about its source's centre at the distance from its rim; the copy of an ellipse or a spline, alone or in a chain, is
//! a held offset ([`qymcad_doc::OffsetRec`]) laid again from its source after every solve, cut where the copy of a line
//! of its chain meets it; a joint arc that rounds a convex corner of a chain stands about that corner of the source.
//!
//! A negative distance is the distance to the other side ([`laying`]): the copies and the dimension that holds them
//! are laid as for the positive one there, the formula typed kept negated, so the dimension reads a size.

use qymcad_curve2::weld::chains;
use qymcad_curve2::{Arc2, Closure, Contour, Curve, Offset, OffsetRefusal, OffsetSide as Side, Sweep, TaggedEdge};
use qymcad_doc::{
    AnyId, ConstraintKind, CopyEnd, CurveRef, CurveSide, DimMode, Dimension, EdgeEnd, EdgeSide, Edit, EntityKind,
    EntityRec, Id, LinePoints, OffsetCut, OffsetRec, Refusal, SketchPointRec, SketchRec, StoreEdit, ValueInput,
};
use qymcad_math::{Length, tol};

use super::draw::default_label;
use super::geometry::{ends_of, point_from_line};
use super::lay::{About, Anchors, lay, lay_about};
use super::work::Work;
use crate::{Applied, OffsetItems, OffsetTie};

/// An offset as it is laid: its distance above zero, to the side it lies on.
pub(super) struct Laying {
    /// The request, its side across from the asked one and its value negated when the distance asked is negative.
    pub(super) op: OffsetItems,
    /// The distance, above zero.
    pub(super) distance: f64,
}

/// The offset `op` at the evaluated `distance` as it is laid: a negative distance is the positive one to the other
/// side.
pub(super) fn laying(op: &OffsetItems, distance: f64) -> Laying {
    let mut laid = op.clone();
    if distance >= 0.0 {
        return Laying { op: laid, distance };
    }
    laid.side = op.side.other();
    laid.distance = match &op.distance {
        ValueInput::Literal(n) => ValueInput::Literal(-n),
        ValueInput::Formula(formula) => formula
            .as_literal()
            .map(|n| ValueInput::Literal(-n))
            .or_else(|| formula.negated().map(ValueInput::Formula))
            .unwrap_or(ValueInput::Literal(-distance)),
    };
    Laying { op: laid, distance: -distance }
}

/// The side of the curve's own run a side of the request is.
fn side(side: CurveSide) -> Side {
    match side {
        CurveSide::Left => Side::Left,
        CurveSide::Right => Side::Right,
    }
}

/// The other side.
fn flipped(side: Side) -> Side {
    match side {
        Side::Left => Side::Right,
        Side::Right => Side::Left,
    }
}

/// The chains of the chosen curves, each with the side to lay it to: the side of the request, looking along the
/// first curve of the chain as that curve runs.
pub(super) fn plan(sketch: &SketchRec, op: &OffsetItems, distance: f64) -> Result<Vec<Laid>, OffsetRefusal> {
    let edges: Vec<TaggedEdge<Id<EntityRec>>> = op
        .entities
        .iter()
        .filter_map(|e| sketch.entities.get(*e))
        .filter_map(|e| sketch.curve(e).map(|curve| TaggedEdge { curve, tag: e.id }))
        .collect();
    let mut out = Vec::new();
    for chain in chains(edges, tol::WELD).contours {
        let Some(first) = chain.edges().first() else {
            continue;
        };
        let own = sketch.entities.get(first.tag).and_then(|e| sketch.curve(e));
        let along = own.as_ref().and_then(|c| c.tangent(c.range().from)).map(qymcad_math::Unit2::get);
        let chain_way = first.curve.tangent(first.curve.range().from).map(qymcad_math::Unit2::get);
        let reversed = match (along, chain_way, own.as_ref()) {
            (Some(a), Some(b), Some(c)) if !c.is_closed() => a.dot(b) < 0.0,
            (Some(_) | None, _, _) => false,
        };
        let wanted = if reversed { flipped(side(op.side)) } else { side(op.side) };
        let pieces = chain.offset(Offset { distance: Length::mm(distance), side: wanted })?;
        let single = if chain.edges().len() == 1 { Chain::Single } else { Chain::Many };
        out.push(Laid { single, pieces });
    }
    Ok(out)
}

/// Whether a chain is one curve.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Chain {
    /// One curve: an ellipse or a spline of it is held by a held offset.
    Single,
    /// Several curves.
    Many,
}

/// The copies of one chain.
pub(super) struct Laid {
    /// Whether the chain is one curve.
    single: Chain,
    /// The copies, each a chain tagged by the curves its pieces are offset from.
    pieces: Vec<Contour<Id<EntityRec>>>,
}

impl Laid {
    /// The curves of the copies, in the order of their chains: what the write lays, as the ghost of an offset draws it.
    pub(super) fn curves(&self) -> impl Iterator<Item = &Curve> {
        self.pieces.iter().flat_map(|piece| piece.edges().iter().map(|edge| &edge.curve))
    }
}

/// Offsets curves.
pub(super) fn offset(edit: &mut Edit<'_>, op: &OffsetItems, distance: f64) -> Result<Applied, Refusal> {
    let mut work = Work::open(edit, op.sketch)?;
    let laid = plan(&work.sketch, op, distance).map_err(super::refusals::offset)?;
    for chain in laid {
        for piece in &chain.pieces {
            let copies = lay_chain(&mut work, piece, op.tie)?;
            if op.tie == OffsetTie::Tied {
                let chained = Chained { copies: &copies, closure: piece.closure() };
                if let Some(sources) = super::offset_hold::plain_sources(&work, &copies) {
                    super::offset_hold::hold_plain(&mut work, &chained, &sources, &op.distance)?;
                } else {
                    tie(&mut work, chained, op, chain.single)?;
                    if chain.single == Chain::Many {
                        hold_in_chain(&mut work, &copies, op, piece.closure())?;
                    }
                }
            }
        }
    }
    work.close()
}

/// A copy and the curve it is the offset of.
pub(super) struct Copied {
    /// The copy.
    pub(super) copy: Id<EntityRec>,
    /// Its source: for a joint arc, the curve before the corner it rounds.
    pub(super) source: Id<EntityRec>,
    /// The corner of the source a joint arc rounds; `None` for the copy of a curve.
    pub(super) corner: Option<Id<SketchPointRec>>,
}

/// The copies of one chain and whether it closes.
#[derive(Clone, Copy)]
pub(super) struct Chained<'c> {
    /// The copies in the order of the chain.
    pub(super) copies: &'c [Copied],
    /// Whether the chain closes on itself.
    pub(super) closure: Closure,
}

/// The corner of its source a piece of an offset chain rounds: a part of a circle whose centre stands on an end of the
/// curve it is tagged with ([`Contour::offset`] tags a joint arc with the edge before it). The copy of an arc stands
/// about the arc's centre, never about one of its ends.
fn corner_of(work: &Work<'_, '_>, edge: &TaggedEdge<Id<EntityRec>>) -> Option<Id<SketchPointRec>> {
    let Curve::Round(Arc2 { centre, sweep: Sweep::Part(_), .. }) = edge.curve else {
        return None;
    };
    let ends = ends_of(&work.sketch.entities.get(edge.tag)?.kind)?;
    [ends.start, ends.end].into_iter().find(|p| work.at(*p).is_some_and(|at| at.distance(centre) <= tol::WELD.mm))
}

/// Lays a chain of copies, consecutive copies sharing their meeting point. Tied, a joint arc is laid about the corner of
/// the source it rounds, so it stays on the corner as the corner moves; on its own centre where the corner is the
/// centre of another curve already (each round curve owns the centre that carries its radius in the solve), held to the
/// corner by a coincidence ([`tie`]).
fn lay_chain(work: &mut Work<'_, '_>, chain: &Contour<Id<EntityRec>>, held: OffsetTie) -> Result<Vec<Copied>, Refusal> {
    let mut out: Vec<Copied> = Vec::new();
    let mut first_start: Option<Id<SketchPointRec>> = None;
    let mut last_end: Option<Id<SketchPointRec>> = None;
    let count = chain.edges().len();
    for (index, edge) in chain.edges().iter().enumerate() {
        let closing = index + 1 == count && chain.closure() == Closure::Closed && count > 1;
        let anchors = Anchors { start: last_end, end: if closing { first_start } else { None } };
        let usage = work.sketch.entities.get(edge.tag).map_or(qymcad_doc::EntityUse::Geometry, |e| e.usage);
        let corner = corner_of(work, edge);
        // a joint arc of a chain of lines and arcs gets a centre of its own, held on the corner: the radius of an arc
        // is kept by its centre
        let plain = |e: &TaggedEdge<Id<EntityRec>>| {
            matches!(work.sketch.entities.get(e.tag).map(|r| &r.kind), Some(EntityKind::Line(_) | EntityKind::Arc(_)))
        };
        let about = corner
            .filter(|c| held == OffsetTie::Tied && !is_centre(work, *c))
            .filter(|_| !chain.edges().iter().all(plain));
        let copy = match about {
            Some(centre) => lay_about(work, &edge.curve, About { centre, anchors }, usage)?,
            None => lay(work, &edge.curve, anchors, usage)?,
        };
        let ends = work.sketch.entities.get(copy).and_then(|e| ends_of(&e.kind));
        if index == 0 {
            first_start = ends.map(|e| e.start);
        }
        last_end = ends.map(|e| e.end);
        out.push(Copied { copy, source: edge.tag, corner });
    }
    Ok(out)
}

/// Whether a point is the centre of a round curve of the sketch.
fn is_centre(work: &Work<'_, '_>, point: Id<SketchPointRec>) -> bool {
    work.sketch.entities.iter().any(|e| e.kind.round_centre() == Some(point))
}

/// Ties the copies to their sources; a joint arc to the corner it rounds ([`tie_joint`]).
fn tie(work: &mut Work<'_, '_>, chain: Chained<'_>, op: &OffsetItems, single: Chain) -> Result<(), Refusal> {
    let held = || Dimension {
        value: qymcad_doc::Value::typed(op.distance.clone()),
        mode: DimMode::Driving,
        label: default_label(),
        kept: None,
    };
    for (index, copied) in chain.copies.iter().enumerate() {
        if let Some(corner) = copied.corner {
            tie_joint(work, chain, Rounding { index, corner })?;
            continue;
        }
        let (Some(copy), Some(source)) =
            (work.sketch.entities.get(copied.copy).cloned(), work.sketch.entities.get(copied.source).cloned())
        else {
            continue;
        };
        match (&source.kind, &copy.kind) {
            (EntityKind::Line(from), EntityKind::Line(to)) => {
                work.constraint(ConstraintKind::Parallel { first: *from, second: *to })?;
                let kind = point_from_line(&work.sketch, to.start, *from);
                work.constraint_with(kind, Some(held()))?;
            }
            (EntityKind::Arc(_) | EntityKind::Circle { .. }, EntityKind::Arc(_) | EntityKind::Circle { .. }) => {
                let (Some(from), Some(to)) = (source.kind.round_centre(), copy.kind.round_centre()) else {
                    continue;
                };
                work.constraint(ConstraintKind::Concentric { first_centre: from, second_centre: to })?;
                let outward = radius(work, &copy.kind) > radius(work, &source.kind);
                let (near, far) = if outward { (from, to) } else { (to, from) };
                let kind = ConstraintKind::EdgeDistance {
                    first: EdgeEnd { centre: near, side: EdgeSide::Near },
                    second: EdgeEnd { centre: far, side: EdgeSide::Far },
                };
                work.constraint_with(kind, Some(held()))?;
            }
            (EntityKind::Ellipse { frame, span, .. }, EntityKind::Spline { .. }) if single == Chain::Single => {
                hold_offset(
                    work,
                    Held {
                        source: copied.source,
                        from: CurveRef::Oval { ellipse: *frame, span: *span },
                        copy: copied.copy,
                        side: op.side,
                    },
                    &op.distance,
                )?;
            }
            (EntityKind::Spline { .. }, EntityKind::Spline { .. }) if single == Chain::Single => {
                hold_offset(
                    work,
                    Held {
                        source: copied.source,
                        from: CurveRef::Spline { curve: copied.source },
                        copy: copied.copy,
                        side: op.side,
                    },
                    &op.distance,
                )?;
            }
            (_, _) => {}
        }
    }
    Ok(())
}

/// A joint arc of a chain and the corner of the source it rounds.
#[derive(Clone, Copy)]
struct Rounding {
    /// The place of the joint arc in the chain.
    index: usize,
    /// The corner.
    corner: Id<SketchPointRec>,
}

/// Ties a joint arc to the corner of the source it rounds: its centre is the corner, or held on it by a coincidence
/// where it has a centre of its own. Its radius is held by the copy of a line beside it: the end the two share stands
/// square to the source line from the corner, which puts it the offset away from the corner, as the copy of the line
/// stands the offset away from its source. Beside the copy of an ellipse or a spline, whose points are laid after the
/// solve, the radius is left to the shared ends: held square there as well, the solve before the laying would ask the
/// laid end to stand where the moved corner puts it and refuse the step.
fn tie_joint(work: &mut Work<'_, '_>, chain: Chained<'_>, rounding: Rounding) -> Result<(), Refusal> {
    let Rounding { index, corner } = rounding;
    let Some(EntityKind::Arc(arc)) =
        chain.copies.get(index).and_then(|c| work.sketch.entities.get(c.copy)).map(|e| e.kind.clone())
    else {
        return Ok(());
    };
    if arc.centre != corner {
        work.constraint(ConstraintKind::Coincident { first: corner, second: arc.centre })?;
    }
    let count = chain.copies.len();
    let closed = chain.closure == Closure::Closed;
    let before = match index.checked_sub(1) {
        Some(i) => chain.copies.get(i),
        None if closed => chain.copies.last(),
        None => None,
    };
    let after = match chain.copies.get(index + 1) {
        Some(c) => Some(c),
        None if closed && count > 1 => chain.copies.first(),
        None => None,
    };
    let laid_later = |c: Option<&Copied>| {
        c.and_then(|c| work.sketch.entities.get(c.copy)).is_some_and(|e| matches!(e.kind, EntityKind::Spline { .. }))
    };
    if laid_later(before) || laid_later(after) {
        return Ok(());
    }
    let beside = [before, after].into_iter().flatten().find_map(|c| {
        let EntityKind::Line(copy) = work.sketch.entities.get(c.copy)?.kind else {
            return None;
        };
        let EntityKind::Line(source) = work.sketch.entities.get(c.source)?.kind else {
            return None;
        };
        let shared = [copy.start, copy.end].into_iter().find(|p| *p == arc.start || *p == arc.end)?;
        Some(ConstraintKind::Perpendicular { first: LinePoints { start: corner, end: shared }, second: source })
    });
    if let Some(square) = beside {
        work.constraint(square)?;
    }
    Ok(())
}

/// The radius of a round curve as it stands.
fn radius(work: &Work<'_, '_>, kind: &EntityKind) -> f64 {
    match kind {
        EntityKind::Circle { radius, .. } => radius.mm,
        EntityKind::Arc(arc) => match (work.at(arc.start), work.at(arc.centre)) {
            (Some(s), Some(c)) => s.distance(c),
            (Some(_) | None, _) => 0.0,
        },
        EntityKind::Line(_) | EntityKind::Ellipse { .. } | EntityKind::Spline { .. } => 0.0,
    }
}

/// Holds the copies of the ellipses and splines of a chain as held offsets ([`OffsetRec`]): the consecutive spline
/// copies of one source make one record, and where a copy meets the copy of a line of the chain at its first or last
/// end, the record keeps that cut ([`OffsetCut`]), so the copy is cut there again and the end of the line follows it
/// each time the offset is laid.
fn hold_in_chain(
    work: &mut Work<'_, '_>,
    copies: &[Copied],
    op: &OffsetItems,
    closure: Closure,
) -> Result<(), Refusal> {
    let curved = |work: &Work<'_, '_>, c: &Copied| {
        let source = work.sketch.entities.get(c.source).map(|e| &e.kind);
        let copy = work.sketch.entities.get(c.copy).map(|e| &e.kind);
        matches!(source, Some(EntityKind::Ellipse { .. } | EntityKind::Spline { .. }))
            && matches!(copy, Some(EntityKind::Spline { .. }))
    };
    let count = copies.len();
    let mut index = 0;
    while index < count {
        if !copies.get(index).is_some_and(|c| curved(work, c)) {
            index += 1;
            continue;
        }
        let source = copies[index].source;
        let start = index;
        while index < count && copies.get(index).is_some_and(|c| c.source == source && curved(work, c)) {
            index += 1;
        }
        let group: Vec<Id<EntityRec>> = copies[start..index].iter().map(|c| c.copy).collect();
        let closed = closure == Closure::Closed;
        let before = if start > 0 {
            copies.get(start - 1)
        } else if closed {
            copies.last()
        } else {
            None
        };
        let after = if index < count {
            copies.get(index)
        } else if closed {
            copies.first()
        } else {
            None
        };
        let mut cuts = Vec::new();
        if let (Some(first), Some(line)) = (group.first(), before) {
            cuts.extend(cut_with(work, Joint { copy: *first, end: CopyEnd::Start, line: line.copy }));
        }
        if let (Some(last), Some(line)) = (group.last(), after) {
            cuts.extend(cut_with(work, Joint { copy: *last, end: CopyEnd::Finish, line: line.copy }));
        }
        let from = match work.sketch.entities.get(source).map(|e| &e.kind) {
            Some(EntityKind::Ellipse { frame, span, .. }) => CurveRef::Oval { ellipse: *frame, span: *span },
            Some(EntityKind::Line(_) | EntityKind::Arc(_) | EntityKind::Circle { .. } | EntityKind::Spline { .. })
            | None => CurveRef::Spline { curve: source },
        };
        let Some(first) = group.first().copied() else {
            continue;
        };
        let record = hold_offset(work, Held { source, from, copy: first, side: op.side }, &op.distance)?;
        let mut offsets = StoreEdit::over(&mut work.sketch.offsets);
        if let Some(held) = offsets.get_mut(record) {
            held.copies = group;
            held.cuts = cuts;
        }
    }
    Ok(())
}

/// The end of a copy and the copy of a line of the chain next to it.
#[derive(Clone, Copy)]
struct Joint {
    /// The copy of the ellipse or spline.
    copy: Id<EntityRec>,
    /// Its end next to the line.
    end: CopyEnd,
    /// The copy of the line.
    line: Id<EntityRec>,
}

/// The cut at a joint: where the copy of a line shares the end of the copy, the end of the line held there.
fn cut_with(work: &Work<'_, '_>, joint: Joint) -> Option<OffsetCut> {
    let EntityKind::Line(line) = work.sketch.entities.get(joint.line)?.kind else {
        return None;
    };
    let ends = ends_of(&work.sketch.entities.get(joint.copy)?.kind)?;
    let point = match joint.end {
        CopyEnd::Start => ends.start,
        CopyEnd::Finish => ends.end,
    };
    (line.start == point || line.end == point).then_some(OffsetCut { end: joint.end, line: joint.line, point })
}

/// A held offset to make.
struct Held {
    /// The curve offset.
    source: Id<EntityRec>,
    /// The curve as the dimension measures it.
    from: CurveRef,
    /// The copy.
    copy: Id<EntityRec>,
    /// The side.
    side: CurveSide,
}

/// Makes a held offset: the dimension of its distance and the record that lays the copy again after every solve.
fn hold_offset(work: &mut Work<'_, '_>, held: Held, distance: &ValueInput) -> Result<Id<OffsetRec>, Refusal> {
    let kind = ConstraintKind::CurveDistance { from: held.from, to: CurveRef::Spline { curve: held.copy } };
    let dimension = Dimension {
        value: qymcad_doc::Value::typed(distance.clone()),
        mode: DimMode::Driving,
        label: default_label(),
        kept: None,
    };
    let dimension = work.constraint_with(kind, Some(dimension))?;
    let id = work.edit.new_id();
    StoreEdit::over(&mut work.sketch.offsets).insert(OffsetRec {
        id,
        source: held.source,
        dimension: Some(dimension),
        side: held.side,
        copies: vec![held.copy],
        cuts: Vec::new(),
    })?;
    work.made(AnyId::Offset(id));
    Ok(id)
}
