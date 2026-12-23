//! The order the runs of a surface finishing are cut in: from run to run to the nearest beside it, so a patch is cut to
//! its end before the next. The one job owned here.

use qymcad_math::{Best, Length, Point3, tol};

use super::laid::{RowRun, RowSet};
use crate::cut::Way;

/// Which way the runs of rows are cut.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum RowWay {
    /// From whichever end stands nearer.
    Either,
    /// Every one this way of its stations.
    One(Way),
}

/// The runs of a set, and which of them are not cut yet.
struct Waiting<'a> {
    runs: &'a [RowRun],
    left: Vec<bool>,
    /// The first of them not cut yet.
    first: usize,
}

/// A run offered next.
#[derive(Clone, Copy)]
struct Offered {
    at: usize,
    way: Way,
}

impl Waiting<'_> {
    /// The nearest run among `places` to `from`, begun as `way` lets it.
    fn nearest(&self, places: Among, from: Option<Point3>, way: RowWay) -> Best<f64, Offered> {
        let mut best = Best::least();
        for (at, run) in self.runs.iter().enumerate().skip(places.first) {
            if run.offset > places.upto {
                break;
            }
            if !self.left.get(at).copied().unwrap_or(false) {
                continue;
            }
            let mut offer = |begins: Option<&Point3>, way: Way| {
                let Some(begins) = begins else { return };
                best.offer(from.map_or(0.0, |from| from.flat().distance(begins.flat())), Offered { at, way });
            };
            if way != RowWay::One(Way::Against) {
                offer(run.path.first(), Way::Along);
            }
            if way != RowWay::One(Way::Along) {
                offer(run.path.last(), Way::Against);
            }
        }
        best
    }
}

/// The runs looked among: from the place `first` on up to the offset `upto`.
#[derive(Clone, Copy)]
struct Among {
    first: usize,
    upto: f64,
}

/// THE RUNS OF `set` IN THE ORDER CUT, each the way it is cut: from the end of one to the nearest begun within a row of
/// it and within `most`, so a patch of the surface is cut to its end before the next one; where none is near, on to the
/// lowest row not cut yet.
pub(crate) fn in_order(set: &RowSet, way: RowWay, most: Length) -> Vec<Vec<Point3>> {
    let mut waiting = Waiting { runs: &set.runs, left: vec![true; set.runs.len()], first: 0 };
    let mut out = Vec::with_capacity(set.runs.len());
    let mut stands: Option<Point3> = None;
    let mut offset = f64::NEG_INFINITY;
    let row = set.apart + tol::SAME_POINT.mm;
    loop {
        while waiting.left.get(waiting.first) == Some(&false) {
            waiting.first += 1;
        }
        let Some(lowest) = set.runs.get(waiting.first) else { return out };
        let first = set.runs.partition_point(|run| run.offset < offset - row).max(waiting.first);
        let beside = waiting.nearest(Among { first, upto: offset + row }, stands, way);
        let near = beside.measure().is_some_and(|off| *off <= most.mm);
        let next = if near {
            beside.found()
        } else {
            let upto = lowest.offset + tol::SAME_POINT.mm;
            waiting.nearest(Among { first: waiting.first, upto }, stands, way).found()
        };
        let Some(Offered { at, way: cut }) = next else { return out };
        let (Some(run), Some(left)) = (set.runs.get(at), waiting.left.get_mut(at)) else { return out };
        *left = false;
        offset = run.offset;
        let path: Vec<Point3> = match cut {
            Way::Along => run.path.clone(),
            Way::Against => run.path.iter().rev().copied().collect(),
        };
        stands = path.last().copied();
        out.push(path);
    }
}
