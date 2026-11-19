//! THE CONTOURS OF A SKETCH LAID AND TAKEN APART CURVE BY CURVE ARE THOSE OF THE SAME CURVES DRAWN AFRESH: a half disc
//! of 48 segments closed by its diameter, laid one segment at a time as a person draws it, then every third segment
//! deleted one at a time; after each step the contours of the sketch are those of a new sketch holding the same lines
//! drawn the other way round, compared by how each closes and where its curves stand, and only the whole half disc
//! closes.
//!
//! Reported behaviour: the revolve of a half disc drawn segment by segment found no closed profile. The diameter drawn
//! last was laid in a window with only the two segments beside its ends; the walk round them was left out, and the
//! half disc with it.

use qymcad_doc::{ContourClosure, Id, SketchRec};
use qymcad_math::Point2;
use qymcad_ops::{DeleteItems, OpRequest, SketchItems, SketchOp};

use crate::bench::Bench;
use crate::kit::{Leg, lines};

/// The radius of the half disc.
const RADIUS: f64 = 10.0;

/// The segments of its round.
const SEGMENTS: u32 = 48;

/// The half disc on the X axis: its round from (-10, 0) over the top to (10, 0), then its diameter back.
fn half_disc() -> Vec<Leg> {
    let on_round = |k: u32| {
        let turn = std::f64::consts::PI * f64::from(k) / f64::from(SEGMENTS);
        Point2 { x: -RADIUS * turn.cos(), y: RADIUS * turn.sin() }
    };
    let mut legs: Vec<Leg> = (0..SEGMENTS).map(|k| Leg { from: on_round(k), to: on_round(k + 1) }).collect();
    legs.push(Leg { from: Point2 { x: RADIUS, y: 0.0 }, to: Point2 { x: -RADIUS, y: 0.0 } });
    legs
}

/// A contour as compared across sketches: how it closes and the middles of its curves, sorted.
#[derive(Clone, Debug)]
pub(crate) struct Seen {
    closure: ContourClosure,
    mids: Vec<Point2>,
}

/// How far two middles of one curve laid in two sketches may stand apart, mm.
const SAME_MIDDLE: f64 = 1e-9;

/// The contours of the sketch compared and of the sketch drawn afresh.
pub(crate) struct Compared<'a> {
    pub(crate) made: &'a [Seen],
    pub(crate) fresh: &'a [Seen],
}

/// Whether the two lists are the same contours: each closing alike over curves whose middles stand together.
pub(crate) fn same(compared: &Compared<'_>) -> bool {
    let Compared { made, fresh } = *compared;
    made.len() == fresh.len()
        && made.iter().zip(fresh).all(|(a, b)| {
            a.closure == b.closure
                && a.mids.len() == b.mids.len()
                && a.mids.iter().zip(&b.mids).all(|(p, q)| p.distance(*q) < SAME_MIDDLE)
        })
}

/// The contours of `sketch` as compared, in a fixed order.
pub(crate) fn seen(bench: &Bench, sketch: Id<SketchRec>) -> Vec<Seen> {
    let held = bench.sketch_held(sketch);
    let mut out: Vec<Seen> = held
        .contours
        .iter()
        .map(|contour| {
            let mut mids: Vec<Point2> = contour
                .boundary
                .iter()
                .filter_map(|id| held.entities.get(*id).and_then(|entity| held.curve(entity)))
                .map(|curve| curve.at(0.5))
                .collect();
            mids.sort_by(|a, b| a.x.total_cmp(&b.x).then(a.y.total_cmp(&b.y)));
            Seen { closure: contour.closure, mids }
        })
        .collect();
    // by every middle in turn, then by the count: two contours sharing their first curve stand in one order whatever
    // order the sketch keeps them in
    out.sort_by(|a, b| {
        let by_mids = a.mids.iter().zip(&b.mids).map(|(p, q)| p.x.total_cmp(&q.x).then(p.y.total_cmp(&q.y)));
        by_mids.fold(core::cmp::Ordering::Equal, core::cmp::Ordering::then).then(a.mids.len().cmp(&b.mids.len()))
    });
    out
}

/// The contours of a new sketch holding `legs` drawn the other way round, the last first: a history unlike the one
/// the sketch compared was laid by.
fn afresh(bench: &mut Bench, legs: &[Leg]) -> Vec<Seen> {
    let sketch = bench.sketch();
    let backwards: Vec<Leg> = legs.iter().rev().copied().collect();
    let _drawn = lines(bench, sketch, &backwards);
    seen(bench, sketch)
}

/// How many of `contours` close.
fn closed(contours: &[Seen]) -> usize {
    contours.iter().filter(|c| c.closure == ContourClosure::Closed).count()
}

#[test]
fn a_sketch_laid_and_taken_apart_curve_by_curve_has_the_contours_of_its_curves_drawn_afresh() {
    let mut bench = Bench::new("ported-contours-by-steps");
    let sketch = bench.sketch();
    let legs = half_disc();
    let mut faults = Vec::new();
    let mut laid = Vec::new();
    for (k, leg) in legs.iter().enumerate() {
        laid.extend(lines(&mut bench, sketch, std::slice::from_ref(leg)));
        let made = seen(&bench, sketch);
        let fresh = afresh(&mut bench, &legs[..=k]);
        if !same(&Compared { made: &made, fresh: &fresh }) {
            faults.push(format!("segment {k} laid: {} contours against {} drawn afresh", made.len(), fresh.len()));
        }
        let wanted = usize::from(k + 1 == legs.len());
        if closed(&made) != wanted {
            faults.push(format!("segment {k} laid: {} closed contours, not {wanted}", closed(&made)));
        }
    }
    let mut left: Vec<Leg> = legs.clone();
    for k in (0..legs.len() - 1).step_by(3).rev() {
        let request = OpRequest::Sketch(SketchOp::DeleteItems(DeleteItems {
            sketch,
            items: SketchItems { entities: vec![laid[k]], ..SketchItems::default() },
        }));
        let _deleted = bench.run(&request);
        let _gone = left.remove(k);
        let made = seen(&bench, sketch);
        let fresh = afresh(&mut bench, &left);
        if !same(&Compared { made: &made, fresh: &fresh }) {
            faults.push(format!("segment {k} deleted: {} contours against {} drawn afresh", made.len(), fresh.len()));
        }
    }
    assert!(faults.is_empty(), "the contours by steps and drawn afresh differ:\n{}", faults.join("\n"));
}
