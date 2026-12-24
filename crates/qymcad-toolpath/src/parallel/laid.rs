//! The rows of a surface finishing as they are laid, and what they take off: whether a place over the part is cut by
//! one of them. The one job owned here.

use qymcad_curve2::Span;
use qymcad_math::{Point3, Vec2, Vec3};

use super::frame::{RowFrame, RowPlace};
use crate::plain::Plain;
use crate::sweep::CutterSwept;

/// A run of a row: the places of the tip from its lower station up, two at least.
#[derive(Clone, Debug)]
pub(crate) struct RowRun {
    /// Where the row stands across the rows, mm.
    pub(crate) offset: f64,
    /// The stations it covers.
    pub(crate) stations: Span,
    /// The tip, corner by corner.
    pub(crate) path: Vec<Point3>,
}

/// The rows of one way, by their offsets, the runs of one offset by their stations.
#[derive(Clone, Debug)]
pub(crate) struct RowSet {
    /// The way they run.
    pub(crate) frame: RowFrame,
    /// How far apart the rows laid first stand, mm.
    pub(crate) apart: f64,
    /// The runs.
    pub(crate) runs: Vec<RowRun>,
    /// The runs of every offset, by the offsets.
    rows: Vec<Row>,
}

/// The runs of one offset: their places among all.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Row {
    offset: f64,
    first: usize,
    past: usize,
}

/// A place over the part weighed against rows: the place itself, and the place and the way of the surface under the tip
/// that touches there.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Weighed {
    /// The place, over the touch by the ridge allowed.
    pub(crate) over: Point3,
    /// The tip of the cutter touching the surface there.
    pub(crate) tip: Point3,
    /// The way the surface looks there.
    pub(crate) normal: Vec3,
}

impl RowRun {
    /// The height of the tip at `station`; `None` off the run.
    fn height(&self, frame: RowFrame, station: f64) -> Option<f64> {
        if !(self.stations.from..=self.stations.to).contains(&station) {
            return None;
        }
        let along = |tip: &Point3| frame.of(tip.flat()).station;
        let next = self.path.partition_point(|tip| along(tip) < station);
        let after = self.path.get(next).or(self.path.last())?;
        let before = self.path.get(next.saturating_sub(1))?;
        let run = along(after) - along(before);
        // a drop down a wall stands at one station: the lower end of it is the one the next look reads
        let share = if run > 0.0 { ((station - along(before)) / run).clamp(0.0, 1.0) } else { 0.0 };
        Some(before.z + (after.z - before.z) * share)
    }
}

impl RowSet {
    /// The set of `runs`, in any order, along `frame`, those laid first `apart` from each other.
    pub(crate) fn of(frame: RowFrame, apart: f64, mut runs: Vec<RowRun>) -> RowSet {
        runs.sort_by(|one, other| {
            one.offset.total_cmp(&other.offset).then(one.stations.from.total_cmp(&other.stations.from))
        });
        let mut rows: Vec<Row> = Vec::new();
        for (first, run) in runs.iter().enumerate() {
            match rows.last_mut().filter(|row| row.offset.total_cmp(&run.offset).is_eq()) {
                Some(row) => row.past = first + 1,
                None => rows.push(Row { offset: run.offset, first, past: first + 1 }),
            }
        }
        RowSet { frame, apart, runs, rows }
    }

    /// The set with `more` laid among its rows.
    pub(crate) fn with(self, more: Vec<RowRun>) -> RowSet {
        let RowSet { frame, apart, mut runs, .. } = self;
        runs.extend(more);
        RowSet::of(frame, apart, runs)
    }

    /// The runs of `row` that may cover `station`: the last begun before it, and the one before that where the two
    /// meet - the runs of a row do not overlap.
    fn beside(&self, row: Row, station: f64) -> &[RowRun] {
        let runs = self.runs.get(row.first..row.past).unwrap_or(&[]);
        let past = runs.partition_point(|run| run.stations.from <= station);
        runs.get(past.saturating_sub(2)..past).unwrap_or(&[])
    }

    /// WHETHER A ROW TAKES OFF the place weighed: the cutter `form` passes through it. Each row is read where it comes
    /// nearest: at the station of the touch, and where a cutter on the slope of the surface there stands square to it -
    /// on a slope askew to the rows the two part by up to the distance of the rows.
    pub(crate) fn takes(&self, weighed: Weighed, form: CutterSwept) -> bool {
        let tip = self.frame.of(weighed.tip.flat());
        let RowPlace { station: along, offset: across } =
            self.frame.seen(Vec2 { x: weighed.normal.x, y: weighed.normal.y });
        let up = weighed.normal.z;
        let steep = up * up + along * along;
        let lean = if steep > 0.0 { -along * across / steep } else { 0.0 };
        let reach = form.radius.mm;
        let takes = |row: &Row| {
            let shift = (row.offset - tip.offset) * lean;
            [tip.station, tip.station + shift].into_iter().any(|station| {
                let at = self.frame.at(RowPlace { station, offset: row.offset });
                let off = (weighed.over.flat() - at).long();
                if off > reach {
                    return false;
                }
                let low = weighed.over.z - form.over(off);
                let mut runs = self.beside(*row, station).iter();
                runs.any(|run| run.height(self.frame, station).is_some_and(|height| height <= low))
            })
        };
        // the nearest rows first: one of the two beside the place takes it off, if any does, all but always
        let (under, over) = self.rows.split_at(self.rows.partition_point(|row| row.offset < tip.offset));
        let mut under = under.iter().rev().take_while(|row| row.offset >= tip.offset - reach);
        let mut over = over.iter().take_while(|row| row.offset <= tip.offset + reach);
        loop {
            let beside = [under.next(), over.next()];
            if beside.iter().flatten().any(|row| takes(row)) {
                return true;
            }
            if beside == [None; 2] {
                return false;
            }
        }
    }
}
