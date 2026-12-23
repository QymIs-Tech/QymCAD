//! The rows of a surface finishing as they are laid, and what they take off: whether a place over the part is cut by
//! one of them. The one job owned here.

use qymcad_curve2::Span;
use qymcad_math::{Point3, Vec2, Vec3};

use super::frame::{RowFrame, RowPlace};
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
    /// The set with `more` laid among its rows.
    pub(crate) fn with(mut self, more: Vec<RowRun>) -> RowSet {
        self.runs.extend(more);
        self.runs.sort_by(|one, other| {
            one.offset.total_cmp(&other.offset).then(one.stations.from.total_cmp(&other.stations.from))
        });
        self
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
        let first = self.runs.partition_point(|run| run.offset < tip.offset - reach);
        let mut near = self.runs.iter().skip(first).take_while(|run| run.offset <= tip.offset + reach);
        near.any(|run| {
            let shift = (run.offset - tip.offset) * lean;
            [tip.station, tip.station + shift].into_iter().any(|station| {
                run.height(self.frame, station).is_some_and(|height| {
                    let at = self.frame.at(RowPlace { station, offset: run.offset });
                    let off = at.distance(weighed.over.flat());
                    off <= reach && height + form.over(off) <= weighed.over.z
                })
            })
        })
    }
}
