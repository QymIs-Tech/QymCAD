//! WHAT A SKETCH REMEMBERS OF ITS RECTANGLES from preparing to preparing: their frames by the points they stand on, and
//! the rectangles left to move at the last look. The one job owned here: the centres put on their middles and the
//! points held for a size, only the rectangles a step reaches read, the answer the same bit for bit as with every
//! rectangle read. Where the log of a store does not tell what was written, every rectangle is read.

use std::collections::{BTreeMap, BTreeSet};

use qymcad_doc::{
    ConstraintRec, FigureRec, FigureShape, Id, RectAnchor, RectFrame, SketchPointRec, SketchRec, Store, StoreEdit,
};
use qymcad_math::tol;
use qymcad_math::work::{WorkKind, did};

use super::super::caught::{Caught, Learns};
use super::super::index::Named;
use super::{PointMove, ring};

/// What is remembered of the rectangles of one sketch.
#[derive(Clone, Debug, Default)]
pub(in crate::sketch) struct KeptRects {
    frames: Option<Caught<FigureRec, Frames>>,
    examined: Option<Examined>,
}

/// The rectangles of one store of figures.
#[derive(Clone, Debug, Default)]
struct Frames {
    by_figure: BTreeMap<Id<FigureRec>, RectFrame>,
    /// The rectangles standing on each point: a corner or the centre.
    by_point: BTreeMap<Id<SketchPointRec>, BTreeSet<Id<FigureRec>>>,
}

/// The sketch the centres were last looked at in, before any was moved.
#[derive(Clone, Debug)]
struct Examined {
    points: Store<SketchPointRec>,
    constraints: Store<ConstraintRec>,
    figures: Store<FigureRec>,
    /// The rectangles whose centre was off its middle there: looked at again always, since the copy they were moved in
    /// may have been dropped (a check's) and the sketch asked about still holds them off.
    due: BTreeSet<Id<FigureRec>>,
}

/// What the points held for a size are read from.
#[derive(Clone, Copy)]
pub(in crate::sketch) struct SizeRead<'r> {
    /// The sketch to solve.
    pub(in crate::sketch) now: &'r SketchRec,
    /// The sketch as the edit found it; `None` for a sketch the edit made.
    pub(in crate::sketch) before: Option<&'r SketchRec>,
    /// The point a drag leads, moved by the pointer though it still stands where it was.
    pub(in crate::sketch) led: Option<Id<SketchPointRec>>,
}

impl SizeRead<'_> {
    /// Whether the edit moved `point`.
    fn moved(self, point: Id<SketchPointRec>) -> bool {
        if self.led == Some(point) {
            return true;
        }
        let now = self.now.point_at(point);
        let was = self.before.and_then(|b| b.points.get(point)).map(|p| p.at);
        matches!((now, was), (Some(n), Some(w)) if n.distance(w) > tol::SAME_POINT.mm)
    }

    /// The points the edit may have moved; `None` where the log does not tell.
    fn reached(self) -> Option<BTreeSet<Id<SketchPointRec>>> {
        let mut points = match self.before {
            Some(before) => self.now.points.written_between(&before.points).known()?,
            None => BTreeSet::new(),
        };
        points.extend(self.led);
        Some(points)
    }
}

impl KeptRects {
    /// THE CENTRE OF A RECTANGLE DRAWN BY ITS CORNERS FOLLOWS THE CORNERS: put on the middle of the diagonal before a
    /// solve, where nothing but the rectangle names it ([`middle_of`]). Left where it stood, it held the corners back -
    /// a side moved from 20 to 30 came out at 28.9, the solve sharing the move between the corners and the centre.
    /// Read are the rectangles standing on a point written since the last look, those of a centre a constraint written
    /// names, those written, and those left to move then.
    pub(in crate::sketch) fn centres_to_middle(&mut self, sketch: &mut SketchRec, named: &Named) {
        let frames = Caught::up_to(&mut self.frames, &sketch.figures).index;
        let read = self
            .examined
            .take()
            .and_then(|was| was.due_in(sketch, frames))
            .unwrap_or_else(|| frames.by_figure.keys().copied().collect());
        did(WorkKind::RecordWalked, read.len());
        let mut due = BTreeSet::new();
        let mut moves = Vec::new();
        for figure in read {
            let Some(frame) = frames.by_figure.get(&figure) else { continue };
            if let Some(step) = middle_of(sketch, frame, named) {
                due.insert(figure);
                moves.push(step);
            }
        }
        self.examined = Some(Examined {
            points: sketch.points.clone(),
            constraints: sketch.constraints.clone(),
            figures: sketch.figures.clone(),
            due,
        });
        let mut points = StoreEdit::over(&mut sketch.points);
        for PointMove { point, to } in moves {
            if let Some(p) = points.get_mut(point) {
                p.at = to;
            }
        }
    }

    /// A RECTANGLE CHANGES ITS SIZE FROM WHERE IT WAS DRAWN: the points a solve holds still, where the sketch solves
    /// with them held, in the order of the rectangles ([`held_of`]). The solve alone spreads a change over every point
    /// it may move, so a width typed grew a rectangle about wherever the least travel lay. A rectangle the edit moved
    /// no point of holds its anchor ([`anchor_of`]), its record not read.
    pub(in crate::sketch) fn held_for_size(&mut self, size: SizeRead<'_>, named: &Named) -> Vec<Id<SketchPointRec>> {
        let frames = Caught::up_to(&mut self.frames, &size.now.figures).index;
        let read = size.reached().map(|points| frames.standing_on(&points));
        did(WorkKind::RecordWalked, read.as_ref().map_or(frames.by_figure.len(), BTreeSet::len));
        frames
            .by_figure
            .iter()
            .filter_map(|(figure, frame)| {
                if read.as_ref().is_some_and(|read| !read.contains(figure)) {
                    return Some(anchor_of(frame));
                }
                size.now.figures.get(*figure).and_then(|record| held_of(size, Placed { record, frame }, named))
            })
            .filter(|point| size.now.points.contains(*point))
            .collect()
    }
}

impl Examined {
    /// The rectangles to look at again in `sketch`; `None` where a log does not tell what was written.
    fn due_in(self, sketch: &SketchRec, frames: &Frames) -> Option<BTreeSet<Id<FigureRec>>> {
        let mut points = sketch.points.written_between(&self.points).known()?;
        let constraints = sketch.constraints.written_between(&self.constraints).known()?;
        let figures = sketch.figures.written_between(&self.figures).known()?;
        did(WorkKind::RecordWalked, points.len() + constraints.len() + figures.len());
        for store in [&self.constraints, &sketch.constraints] {
            for record in constraints.iter().filter_map(|id| store.get(*id)) {
                record.kind.each_point(&mut |point| {
                    points.insert(point);
                });
            }
        }
        let mut read = frames.standing_on(&points);
        read.extend(figures);
        read.extend(self.due);
        Some(read)
    }
}

impl Learns<FigureRec> for Frames {
    fn learn(&mut self, record: &FigureRec) {
        let FigureShape::Rectangle(frame) = &record.shape else { return };
        self.by_figure.insert(record.id, *frame);
        for point in ring(frame.corners).into_iter().chain([frame.centre]) {
            self.by_point.entry(point).or_default().insert(record.id);
        }
    }

    fn forget(&mut self, record: &FigureRec) {
        let Some(frame) = self.by_figure.remove(&record.id) else { return };
        for point in ring(frame.corners).into_iter().chain([frame.centre]) {
            if let Some(standing) = self.by_point.get_mut(&point) {
                standing.remove(&record.id);
                if standing.is_empty() {
                    self.by_point.remove(&point);
                }
            }
        }
    }
}

impl Frames {
    /// The rectangles standing on any of `points`.
    fn standing_on(&self, points: &BTreeSet<Id<SketchPointRec>>) -> BTreeSet<Id<FigureRec>> {
        points.iter().filter_map(|point| self.by_point.get(point)).flatten().copied().collect()
    }
}

/// Where the centre of the rectangle of `frame` goes: the middle of the diagonal, where nothing but the rectangle names
/// it and it does not stand there to the bit. A centre a rectangle was drawn from is its anchor and stays; a centre a
/// constraint of its own names is solved with it. A centre in its middle is not written: written, it names the point
/// in the log of the store, and a step among 4 096 rectangles read every centre as written.
fn middle_of(sketch: &SketchRec, frame: &RectFrame, named: &Named) -> Option<PointMove> {
    if frame.anchor == RectAnchor::Centre || named.count(frame.centre) != 1 {
        return None;
    }
    let to = sketch.points.get(frame.corners.first)?.at.lerp(sketch.points.get(frame.corners.third)?.at, 0.5);
    let stands = sketch.points.get(frame.centre).is_some_and(|p| p.at.same_bits(to));
    (!stands).then_some(PointMove { point: frame.centre, to })
}

/// The point a rectangle grows from.
fn anchor_of(frame: &RectFrame) -> Id<SketchPointRec> {
    match frame.anchor {
        RectAnchor::Centre => frame.centre,
        RectAnchor::Corner(corner) => corner,
    }
}

/// A rectangle: its record and its frame.
#[derive(Clone, Copy)]
struct Placed<'p> {
    record: &'p FigureRec,
    frame: &'p RectFrame,
}

/// The point the rectangle `placed` holds for a size: its anchor - the centre of one drawn from its centre, the first
/// corner of one drawn by its corners. A corner the edit moved alone (a drag) holds the corner across from it instead,
/// or the centre where something else holds the centre; a centre the edit moved holds nothing, the rectangle goes with
/// it.
fn held_of(size: SizeRead<'_>, placed: Placed<'_>, named: &Named) -> Option<Id<SketchPointRec>> {
    let Placed { record, frame } = placed;
    if frame.anchor == RectAnchor::Centre {
        return (!size.moved(frame.centre)).then_some(frame.centre);
    }
    let corners = ring(frame.corners);
    let dragged: Vec<usize> = (0..4).filter(|k| size.moved(corners[*k])).collect();
    let [k] = dragged.as_slice() else { return Some(anchor_of(frame)) };
    let centre_held = named.naming(frame.centre).any(|c| !record.own.contains(&c));
    Some(if centre_held { frame.centre } else { corners[(k + 2) % 4] })
}
