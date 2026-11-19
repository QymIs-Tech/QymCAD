//! The contours of a sketch, with the ids schema 2 gave them, so a profile picked by id stays picked.
//!
//! Schema 2 kept the contours of the document in one list beside the sketches - the polyline and the exact edges of
//! each, its id, the curves its boundary was cut from, the contour it lies in. Schema 3 keeps in a contour only what
//! keeps its identity: the curves of its boundary, its parent, whether it closes and where its region stands; the
//! geometry is found from the curves again. A loop of the letters of a text had no curves in schema 2; it is found
//! among the outlines of the texts of the sketch by its first point. An open chain schema 2 laid out with no record of
//! its curves gets the curves whose ends it passes through.
//!
//! Where one set of curves bounds several regions (the two pieces a chord cuts off a circle), schema 2 told its
//! contours apart by the loop each stored; such a contour is marked ([`qymcad_doc::RegionMark`]) with the region of its
//! curves nearest its stored loop, so it reads the same region again rather than the first of its curves.

use std::collections::{BTreeMap, BTreeSet};

use qymcad_curve2::{Contour, TaggedEdge};
use qymcad_doc::{ContourClosure, ContourRec, EntityRec, GlyphOf, Id};

use super::super::old::Contour as OldContour;
use qymcad_value::{CellSide, grid_cell};

use super::super::old::sketch::{Ends as Ends2, EntityKind as OldEntity, Sketch};
use super::free::polyline_curves;
use super::{Ctx, id};
use crate::refusal::UpgradeRefusal;

/// How near a point of a contour must stand to the point of a curve or a glyph to be the same, in mm: the polylines
/// of schema 2 copy the points of the curves they were laid from, so only rounding parts them.
const SAME: f64 = 1e-6;

/// The contours of a sketch and the loops schema 2 stored of those that share their curves with another.
pub(crate) struct Contours {
    /// The contours, in the order the sketch lists them, none marked.
    pub(crate) records: Vec<ContourRec>,
    /// The stored loop of each closed contour of curves another closed contour of the sketch shares its curves with:
    /// what tells the regions of those curves apart ([`qymcad_doc::SketchRec::mark_by_loops`]).
    pub(crate) loops: BTreeMap<Id<ContourRec>, Contour<()>>,
}

/// The contours of `sketch`, in the order it lists them.
pub(crate) fn contours(cx: &mut Ctx<'_>, sketch: &Sketch) -> Result<Contours, UpgradeRefusal> {
    let old = cx.old;
    let place: BTreeMap<u64, usize> = old.contour_ids.iter().enumerate().map(|(at, cid)| (*cid, at)).collect();
    let mine: BTreeSet<u64> = sketch.contour_ids.iter().copied().filter(|c| place.contains_key(c)).collect();
    let entities: BTreeSet<u64> = sketch.entities.iter().map(|e| e.id).collect();
    let ends = Ends::of(sketch);
    let mut out = Vec::with_capacity(mine.len());
    let mut closed: BTreeMap<BTreeSet<u64>, Vec<Stored>> = BTreeMap::new();
    for cid in &sketch.contour_ids {
        let Some(contour) = place.get(cid).and_then(|at| old.contours.get(*at)) else { continue };
        let named: Vec<u64> = old
            .contour_ents
            .get(cid)
            .map(|e| e.iter().copied().filter(|e| entities.contains(e)).collect())
            .unwrap_or_default();
        let glyph = if named.is_empty() && contour.closed { glyph_of(sketch, contour)? } else { None };
        // a file that lists no curves of a contour (written before the released program kept them) gives them back by
        // the geometry: the curves whose two ends lie on the contour's polyline, closed or open. Reported behaviour:
        // the closed contours of such a file came out with no curve and every extrusion of them was refused.
        let boundary = if named.is_empty() && glyph.is_none() { ends.chain(contour) } else { named };
        let parent = old.contour_parent.get(cid).copied().filter(|p| mine.contains(p) && p != cid);
        if contour.closed && glyph.is_none() && !boundary.is_empty() {
            let curves: BTreeSet<u64> = boundary.iter().copied().collect();
            let edges = polyline_curves(contour).into_iter().map(|curve| TaggedEdge { curve, tag: () }).collect();
            if let Ok(outline) = Contour::new(edges) {
                closed.entry(curves).or_default().push(Stored { contour: id(*cid)?, outline });
            }
        }
        out.push(ContourRec {
            place: None,
            id: id(*cid)?,
            boundary: boundary.into_iter().map(id::<EntityRec>).collect::<Result<Vec<_>, _>>()?,
            parent: parent.map(id).transpose()?,
            closure: if contour.closed { ContourClosure::Closed } else { ContourClosure::Open },
            glyph,
            mark: None,
        });
    }
    unloop(&mut out);
    let loops = closed
        .into_values()
        .filter(|shared| shared.len() > 1)
        .flatten()
        .map(|stored| (stored.contour, stored.outline))
        .collect();
    Ok(Contours { records: out, loops })
}

/// A closed contour and the loop schema 2 stored of it.
struct Stored {
    contour: Id<ContourRec>,
    outline: Contour<()>,
}

/// The loop of a text a contour of no curves is: the outline of a text of the sketch starting where it starts.
fn glyph_of(sketch: &Sketch, contour: &OldContour) -> Result<Option<GlyphOf>, UpgradeRefusal> {
    let Some(first) = contour.points.first() else { return Ok(None) };
    for text in sketch.texts.iter().filter(|t| !t.construction) {
        for (place, glyph) in text.glyphs.iter().enumerate() {
            let starts_here = glyph.first().is_some_and(|g| (g.x - first.x).hypot(g.y - first.y) <= SAME);
            if starts_here {
                let outline = u32::try_from(place).map_err(|_| super::broken(text.id))?;
                return Ok(Some(GlyphOf { text: id(text.id)?, outline }));
            }
        }
    }
    Ok(None)
}

/// The cell of a point on the grid points of a chain are told apart on.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct Cell {
    x: i64,
    y: i64,
}

/// The side of the cells points of a chain and of curves are matched in: the polylines of schema 2 copy the points of
/// the curves they were laid from, so the same point falls into the same cell.
const CELL: f64 = 1e-5;

/// The cell `at` falls into.
fn cell(at: qymcad_math::Point2) -> Option<Cell> {
    let side = CellSide::new(CELL)?;
    Some(Cell { x: grid_cell(at.x, side)?, y: grid_cell(at.y, side)? })
}

/// The ends of the open curves of a sketch, each curve with the cells of its two ends, and its whole circles.
struct Ends {
    curves: Vec<CurveEnds>,
    rounds: Vec<Round>,
}

/// A whole circle of a sketch: the curve, its centre and its radius.
struct Round {
    entity: u64,
    centre: qymcad_math::Point2,
    radius: f64,
}

/// One open curve, the cells of its ends, and a point inside it where it can be told: the middle of a line, the
/// point of an arc halfway round; none for a curve read by its ends alone.
struct CurveEnds {
    entity: u64,
    from: Cell,
    to: Cell,
    inside: Option<Inside>,
}

/// A point inside a curve and how far off a chain may pass it and still run along the curve: nothing for a line, whose
/// middle is a point of the chain, a share of the chord for an arc, which the chain cuts across in short chords.
#[derive(Clone, Copy)]
struct Inside {
    at: qymcad_math::Point2,
    reach: f64,
}

impl Ends {
    /// The ends of every geometry curve of `sketch` that has two.
    fn of(sketch: &Sketch) -> Ends {
        let at: BTreeMap<u64, Option<Cell>> =
            sketch.points.iter().map(|p| (p.id, cell(qymcad_math::Point2 { x: p.x, y: p.y }))).collect();
        let cell_of = |point: u64| at.get(&point).copied().flatten();
        let mut curves = Vec::new();
        let mut rounds = Vec::new();
        for entity in sketch.entities.iter().filter(|e| !e.construction) {
            if let OldEntity::Circle { center, r } = &entity.kind {
                if let Some(p) = sketch.points.iter().find(|p| p.id == *center) {
                    rounds.push(Round {
                        entity: entity.id,
                        centre: qymcad_math::Point2 { x: p.x, y: p.y },
                        radius: *r,
                    });
                }
                continue;
            }
            let ends = match &entity.kind {
                OldEntity::Line { a, b } | OldEntity::Arc { a, b, .. } => Some([*a, *b]),
                OldEntity::Spline { nodes, ends: Ends2::Open, .. } => {
                    nodes.first().zip(nodes.last()).map(|(a, b)| [*a, *b])
                }
                OldEntity::Ellipse { span: Some(span), .. } => Some([span.from, span.to]),
                OldEntity::Spline { .. } | OldEntity::Circle { .. } | OldEntity::Ellipse { .. } => None,
            };
            let Some([from, to]) = ends else { continue };
            if let (Some(from), Some(to)) = (cell_of(from), cell_of(to)) {
                curves.push(CurveEnds { entity: entity.id, from, to, inside: inside_of(sketch, &entity.kind) });
            }
        }
        Ends { curves, rounds }
    }

    /// The curves a chain runs along: every curve both of whose ends are points of the chain, in the order their
    /// first ends stand along it; for a closed chain on no such curve, the whole circle it lies on.
    fn chain(&self, contour: &OldContour) -> Vec<u64> {
        let mut place: BTreeMap<Cell, usize> = BTreeMap::new();
        for (at, p) in contour.points.iter().enumerate() {
            if let Some(c) = cell(qymcad_math::Point2 { x: p.x, y: p.y }) {
                place.entry(c).or_insert(at);
            }
        }
        let mut found: Vec<Along> = self
            .curves
            .iter()
            .filter_map(|c| Some(Along { entity: c.entity, first: *place.get(&c.from)?.min(place.get(&c.to)?) }))
            .collect();
        found.sort_by_key(|a| a.first);
        if contour.closed && found.is_empty() {
            // a closed contour that is one whole circle: the circle every point of its polyline lies on
            let on = |round: &&Round| {
                !contour.points.is_empty()
                    && contour
                        .points
                        .iter()
                        .all(|p| ((p.x - round.centre.x).hypot(p.y - round.centre.y) - round.radius).abs() <= CELL)
            };
            let lying: Vec<&Round> = self.rounds.iter().filter(on).collect();
            return match lying.as_slice() {
                [one] => vec![one.entity],
                [] | [_, _, ..] => Vec::new(),
            };
        }
        // a closed chain takes a curve whose ends are corners of it only where the curve runs along it: a diagonal of a
        // square, or a diameter of a disc cut in two, joins two corners and is no side of the loop
        if contour.closed {
            found.retain(|a| {
                self.curves
                    .iter()
                    .find(|c| c.entity == a.entity)
                    .and_then(|c| c.inside)
                    .is_none_or(|inside| near_chain(contour, inside))
            });
        }
        found.into_iter().map(|a| a.entity).collect()
    }
}

/// The point inside the line or the arc `kind` of `sketch`; none for another curve or a point not found.
fn inside_of(sketch: &Sketch, kind: &OldEntity) -> Option<Inside> {
    let point = |id: u64| sketch.points.iter().find(|p| p.id == id).map(|p| qymcad_math::Point2 { x: p.x, y: p.y });
    match kind {
        OldEntity::Line { a, b } => {
            let from = point(*a)?;
            let to = point(*b)?;
            Some(Inside { at: from.lerp(to, 0.5), reach: CELL })
        }
        OldEntity::Arc { center, a, b, ccw } => {
            let c = point(*center)?;
            let a = point(*a)?;
            let b = point(*b)?;
            let radius = (a.x - c.x).hypot(a.y - c.y);
            let start = (a.y - c.y).atan2(a.x - c.x);
            let end = (b.y - c.y).atan2(b.x - c.x);
            let mut sweep = end - start;
            if *ccw && sweep <= 0.0 {
                sweep += std::f64::consts::TAU;
            }
            if !*ccw && sweep >= 0.0 {
                sweep -= std::f64::consts::TAU;
            }
            let half = start + 0.5 * sweep;
            let at = qymcad_math::Point2 { x: c.x + radius * half.cos(), y: c.y + radius * half.sin() };
            // the chain cuts the arc in chords: their sag is under a hundredth of the radius
            Some(Inside { at, reach: 0.01 * radius + CELL })
        }
        OldEntity::Circle { .. } | OldEntity::Spline { .. } | OldEntity::Ellipse { .. } => None,
    }
}

/// Whether the polyline of `contour` passes within the reach of `inside`.
fn near_chain(contour: &OldContour, inside: Inside) -> bool {
    let points: Vec<qymcad_math::Point2> =
        contour.points.iter().map(|p| qymcad_math::Point2 { x: p.x, y: p.y }).collect();
    let next = points.iter().skip(1).chain(points.first());
    points
        .iter()
        .zip(next)
        .any(|(from, to)| qymcad_curve2::Segment2 { from: *from, to: *to }.distance(inside.at) <= inside.reach)
}

/// A curve found along a chain and where along it its first end stands.
struct Along {
    entity: u64,
    first: usize,
}

/// A contour whose parents lead back to itself stands outermost: schema 3 refuses a loop of nesting.
fn unloop(contours: &mut [ContourRec]) {
    let parents: BTreeMap<Id<ContourRec>, Option<Id<ContourRec>>> = contours.iter().map(|c| (c.id, c.parent)).collect();
    for contour in contours.iter_mut() {
        let mut at = contour.parent;
        for _ in 0..parents.len() {
            match at {
                Some(parent) if parent == contour.id => {
                    contour.parent = None;
                    break;
                }
                Some(parent) => at = parents.get(&parent).copied().flatten(),
                None => break,
            }
        }
    }
}
