//! An offset of lines and arcs held to its source by one constraint for each freedom of the copy and no more: a
//! constraint more is redundant, and one that also holds the source takes its freedoms away.
//!
//! An arc: concentric with its source arc, or, rounding a sharp corner, centred on that corner. A corner of the copy
//! where two lines meet: as far from each source line as the offset. A corner where a line or an arc meets an arc: on
//! the ray from the source arc's centre through the source point they met at (the arc keeps the copy on its circle by
//! itself), the radius of the arc held once by the distance of such a corner from that source point; where a line
//! meets the arc rounding a corner: square to the source line from the corner. A line between such corners runs
//! parallel to its source by itself. Tangency is why the corners are held by rays and squares rather than by "on the
//! line": a point on a line and on a circle the line touches is one condition, not two, and the second was taken from
//! the source - measured, a rounded rectangle's copy took 2 of its source's 4 freedoms. The free ends of a chain stand
//! square to the ends of the source they were offset from: on the line as far as the offset and square to it from
//! that end, or on the ray from the source arc's centre through that end.

use qymcad_curve2::Closure;
use qymcad_doc::{
    ConstraintKind, DimMode, Dimension, DistanceAxis, EntityKind, Id, LinePoints, Refusal, SketchPointRec, ValueInput,
};
use qymcad_math::tol;

use super::draw::default_label;
use super::geometry::{ends_of, point_from_line};
use super::offset::{Chained, Copied};
use super::work::Work;

/// What a copy of an offset of lines and arcs was offset from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Source {
    /// A line.
    Line(LinePoints),
    /// An arc: its centre and its ends.
    Arc {
        /// The centre.
        centre: Id<SketchPointRec>,
        /// One end.
        start: Id<SketchPointRec>,
        /// The other end.
        end: Id<SketchPointRec>,
    },
    /// A sharp corner of the source the copy rounds.
    Corner(Id<SketchPointRec>),
}

/// The source of every copy of a chain, when every copy is a line or an arc offset from a line, an arc or a corner;
/// `None` otherwise (a circle, an ellipse, a spline: held their own way).
pub(super) fn plain_sources(work: &Work<'_, '_>, copies: &[Copied]) -> Option<Vec<Source>> {
    copies
        .iter()
        .map(|c| {
            let copy = &work.sketch.entities.get(c.copy)?.kind;
            if !matches!(copy, EntityKind::Line(_) | EntityKind::Arc(_)) {
                return None;
            }
            if let Some(corner) = c.corner {
                return matches!(copy, EntityKind::Arc(_)).then_some(Source::Corner(corner));
            }
            match work.sketch.entities.get(c.source)?.kind {
                EntityKind::Line(line) => Some(Source::Line(line)),
                EntityKind::Arc(arc) => Some(Source::Arc { centre: arc.centre, start: arc.start, end: arc.end }),
                EntityKind::Circle { .. } | EntityKind::Ellipse { .. } | EntityKind::Spline { .. } => None,
            }
        })
        .collect()
}

/// A joint of the copy: the corner between two copies and the places of the two in the chain.
#[derive(Clone, Copy)]
struct Joint {
    /// The corner.
    at: Id<SketchPointRec>,
    /// The copy before it.
    before: usize,
    /// The copy after it.
    after: usize,
}

/// Holds a chain of copies of lines and arcs to its source.
pub(super) fn hold_plain(
    work: &mut Work<'_, '_>,
    chain: &Chained<'_>,
    sources: &[Source],
    distance: &ValueInput,
) -> Result<(), Refusal> {
    let copies = chain.copies;
    let n = copies.len();
    let ends: Vec<_> =
        copies.iter().filter_map(|c| work.sketch.entities.get(c.copy)).filter_map(|e| ends_of(&e.kind)).collect();
    if ends.len() != n || n == 0 {
        return Ok(());
    }
    arcs_held(work, chain, sources)?;
    let closed = chain.closure == Closure::Closed;
    let joints: Vec<Joint> = if closed {
        (0..n).map(|k| Joint { at: ends[k].start, before: (k + n - 1) % n, after: k }).collect()
    } else {
        (1..n).map(|k| Joint { at: ends[k].start, before: k - 1, after: k }).collect()
    };
    let mut sized = vec![Sized::Not; n];
    for joint in joints {
        joint_held(work, joint, sources, &mut sized, distance)?;
    }
    if closed {
        return Ok(());
    }
    hold_free_ends(work, &FreeEnds { first: ends[0].start, last: ends[n - 1].end, sources, distance }, &mut sized)
}

/// Whether a copy of an arc holds its size as a dimension yet: an arc's copy is sized once, at its first joint or
/// free end.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Sized {
    /// Not sized yet.
    Not,
    /// Sized.
    Done,
}

/// The offset typed, held as a driving dimension.
fn offset_size(distance: &ValueInput) -> Dimension {
    Dimension {
        value: qymcad_doc::Value::typed(distance.clone()),
        mode: DimMode::Driving,
        label: default_label(),
        kept: None,
    }
}

/// The arcs of the copy held about their source's centre, or about the corner they round.
fn arcs_held(work: &mut Work<'_, '_>, chain: &Chained<'_>, sources: &[Source]) -> Result<(), Refusal> {
    for (copied, source) in chain.copies.iter().zip(sources) {
        let Some(EntityKind::Arc(arc)) = work.sketch.entities.get(copied.copy).map(|e| e.kind.clone()) else {
            continue;
        };
        match *source {
            Source::Arc { centre, .. } => {
                work.constraint(ConstraintKind::Concentric { first_centre: centre, second_centre: arc.centre })?;
            }
            Source::Corner(corner) if corner != arc.centre => {
                work.constraint(ConstraintKind::Coincident { first: corner, second: arc.centre })?;
            }
            Source::Corner(_) | Source::Line(_) => {}
        }
    }
    Ok(())
}

/// A joint of the copy held to its sources: between two lines the offset from each; at an arc on the ray from its
/// centre through the source point they met at; at a corner rounded square to the line beside it. An arc's copy is
/// sized once (`sized`), by the offset from that source point.
fn joint_held(
    work: &mut Work<'_, '_>,
    joint: Joint,
    sources: &[Source],
    sized: &mut [Sized],
    distance: &ValueInput,
) -> Result<(), Refusal> {
    let v = joint.at;
    let (prev, next) = (sources[joint.before], sources[joint.after]);
    let mut size = |work: &mut Work<'_, '_>, arc_at: usize, from: Id<SketchPointRec>| {
        if sized[arc_at] == Sized::Done {
            return Ok(());
        }
        sized[arc_at] = Sized::Done;
        let kind = ConstraintKind::Distance { first: from, second: v, axis: DistanceAxis::Aligned };
        work.constraint_with(kind, Some(offset_size(distance))).map(|_| ())
    };
    match (prev, next) {
        (Source::Line(first), Source::Line(second)) => {
            let kind = point_from_line(&work.sketch, v, first);
            work.constraint_with(kind, Some(offset_size(distance)))?;
            let kind = point_from_line(&work.sketch, v, second);
            work.constraint_with(kind, Some(offset_size(distance)))?;
        }
        (Source::Arc { centre, start, end }, other) | (other, Source::Arc { centre, start, end }) => {
            let arc_at =
                if matches!(prev, Source::Arc { centre: c, .. } if c == centre) { joint.before } else { joint.after };
            // the source point the two met at: the arc's end the other source shares
            let shared = match other {
                Source::Line(line) => [start, end].into_iter().find(|e| *e == line.start || *e == line.end),
                Source::Arc { start: s, end: e, .. } => [start, end].into_iter().find(|x| *x == s || *x == e),
                Source::Corner(c) => Some(c),
            };
            if let Some(s) = shared {
                work.constraint(ConstraintKind::PointOnLine { point: v, line: LinePoints { start: centre, end: s } })?;
                size(work, arc_at, s)?;
            }
        }
        (Source::Corner(c), other) | (other, Source::Corner(c)) => {
            let arc_at = if matches!(prev, Source::Corner(_)) { joint.before } else { joint.after };
            if let Source::Line(line) = other {
                work.constraint(ConstraintKind::Perpendicular {
                    first: LinePoints { start: c, end: v },
                    second: line,
                })?;
                size(work, arc_at, c)?;
            }
        }
    }
    Ok(())
}

/// The free ends of an open chain of copies and what they are held by.
struct FreeEnds<'s> {
    /// The start of the first copy.
    first: Id<SketchPointRec>,
    /// The end of the last copy.
    last: Id<SketchPointRec>,
    /// The source of every copy.
    sources: &'s [Source],
    /// The distance of the offset.
    distance: &'s ValueInput,
}

/// THE FREE ENDS OF A CHAIN, each square to the end of its source it was offset from where that end is known: on the
/// line as far as the offset and square to it from that end, or on the ray from the source arc's centre through that
/// end, the offset away.
fn hold_free_ends(work: &mut Work<'_, '_>, free: &FreeEnds<'_>, sized: &mut [Sized]) -> Result<(), Refusal> {
    let length = super::check::number(super::work::numbers(work.edit).as_ref(), free.distance).map_or(0.0, f64::abs);
    let source_ends = chain_ends(free.sources);
    let end_of = |work: &Work<'_, '_>, v: Id<SketchPointRec>| {
        let at = work.at(v)?;
        source_ends.iter().copied().find(|e| {
            work.at(*e).is_some_and(|q| (q.distance(at) - length).abs() < tol::SAME_POINT.mm * (1.0 + length))
        })
    };
    let last = free.sources.len().saturating_sub(1);
    for end in [FreeEnd { copy: 0, point: free.first }, FreeEnd { copy: last, point: free.last }] {
        let v = end.point;
        let Some(src) = end_of(work, v) else { continue };
        match free.sources[end.copy] {
            Source::Line(line) => {
                let kind = point_from_line(&work.sketch, v, line);
                work.constraint_with(kind, Some(offset_size(free.distance)))?;
                work.constraint(ConstraintKind::Perpendicular {
                    first: LinePoints { start: src, end: v },
                    second: line,
                })?;
            }
            Source::Arc { centre, .. } => {
                work.constraint(ConstraintKind::PointOnLine {
                    point: v,
                    line: LinePoints { start: centre, end: src },
                })?;
                if sized[end.copy] == Sized::Not {
                    sized[end.copy] = Sized::Done;
                    let kind = ConstraintKind::Distance { first: src, second: v, axis: DistanceAxis::Aligned };
                    work.constraint_with(kind, Some(offset_size(free.distance)))?;
                }
            }
            Source::Corner(_) => {}
        }
    }
    Ok(())
}

/// A free end of a chain: the copy it ends and the point.
struct FreeEnd {
    copy: usize,
    point: Id<SketchPointRec>,
}

/// The ends of the source chain: the ends of its lines and arcs that no other of them shares.
fn chain_ends(sources: &[Source]) -> Vec<Id<SketchPointRec>> {
    let all: Vec<Id<SketchPointRec>> = sources
        .iter()
        .flat_map(|s| match *s {
            Source::Line(line) => vec![line.start, line.end],
            Source::Arc { start, end, .. } => vec![start, end],
            Source::Corner(_) => Vec::new(),
        })
        .collect();
    all.iter().copied().filter(|p| all.iter().filter(|q| *q == p).count() == 1).collect()
}
