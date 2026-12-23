//! The loops of a level cut into the stretches of the slopes asked. The one job owned here: how steep the part stands
//! beside a loop, and the open pieces a range of slopes leaves of it.
//!
//! The slope is that of the dropped cutter, not of a triangle: how much the tip must rise for a step from the loop into
//! the material. It is the slope of the part at the touch, an upright wall and a rounded edge alike, and a sliver of a
//! mesh under a wide cutter does not turn it over.

use qymcad_curve2::arrange::Region;
use qymcad_curve2::{Closure, Contour, OffsetSide};
use qymcad_math::{Angle, Length, Point2, Unit2, tol};

use super::WaterlineJob;
use crate::closing::{Turn, last_held};
use crate::cut::{Stand, Way, way_round};
use crate::over::Over;
use crate::piece::{Piece, begun_at, begun_mid_longest, pieces_of, place_at, reversed, upto};

/// How far into the material the rise is read, in tolerances: the loop stands within one of its true place, which
/// moves the slope read by a tenth of its tangent.
const INTO: f64 = 10.0;

/// The least distance the rise is read over, mm.
const LEAST_INTO: f64 = 0.02;

/// How near a change of the slope along a loop is found, as a share of the way between two places read.
const EDGE_SHARE: f64 = 1e-3;

/// A stretch of a loop cut at a level, in the order run.
#[derive(Clone, Debug)]
pub(super) struct Stretch {
    /// Its pieces.
    pub(super) pieces: Vec<Piece>,
    /// Whether it is the whole loop.
    pub(super) closure: Closure,
}

/// The stretches of one loop with the gentlest slope among them.
pub(super) struct Steep {
    pub(super) stretches: Vec<Stretch>,
    pub(super) gentlest: Option<Angle>,
}

/// A place read along a loop.
#[derive(Clone, Copy)]
struct Station {
    /// How far along.
    along: f64,
    /// Its slope; `None` for a place not cut: of another slope, or on the edge of the window.
    slope: Option<Angle>,
}

/// A run along a loop, `from` before `to`; `to` past the length of the loop for one over its start.
#[derive(Clone, Copy)]
struct Run {
    from: f64,
    to: f64,
}

impl WaterlineJob<'_> {
    /// The loops round `region`, a region of the free places, each run the way round the direction asks: the outline
    /// has the air on its left counter-clockwise, a hole on its right.
    pub(super) fn loops<T: Copy>(&self, region: &Region<T>) -> Option<Vec<Vec<Piece>>> {
        let run = |along: &Contour<T>, side| {
            let pieces = pieces_of(along)?;
            let pieces = match way_round(self.direction, self.spindle, Stand::Beside(side)) {
                Way::Along => pieces,
                Way::Against => reversed(&pieces)?,
            };
            begun_mid_longest(pieces, Closure::Closed)
        };
        let outline = run(&region.outer, OffsetSide::Left);
        std::iter::once(outline).chain(region.holes.iter().map(|hole| run(hole, OffsetSide::Right))).collect()
    }

    /// THE STRETCHES of the loop `along` at the level `z` whose slope is asked, each gone on by the overlap at both
    /// ends; the whole loop where they leave nothing of it. `None` never for lines and arcs.
    pub(super) fn steep(&self, along: &[Piece], over: Over<'_>, z: f64) -> Option<Steep> {
        let beside = Beside { over, z, air: self.air(), into: (INTO * self.tolerance.mm).max(LEAST_INTO) };
        let read = |at, way| self.taken(beside, Facing { at, way });
        // near enough that no wall as wide as the corner of a cutter is passed over
        let apart = (self.over.cutter().radius.mm / 4.0).clamp(self.tolerance.mm, 1.0);
        let mut stations: Vec<Station> = Vec::new();
        let mut before = 0.0;
        for piece in along {
            let long = piece.length();
            let count = (long / apart).ceil().max(1.0);
            let mut place = 0.5;
            while place < count {
                let far = before + long * place / count;
                if stations.last().is_none_or(|last| far - last.along >= apart / 2.0) {
                    let t = place / count;
                    let slope = piece.curve().tangent(t).and_then(|way| read(piece.curve().at(t), way));
                    stations.push(Station { along: far, slope });
                }
                place += 1.0;
            }
            before += long;
        }
        let slopes = stations.iter().filter_map(|one| one.slope);
        let gentlest = slopes.min_by(|one, other| one.to_radians().total_cmp(&other.to_radians()));
        let taken = |far: f64| {
            let place = place_at(along, far)?;
            let way = along.get(place.index()).and_then(|piece| piece.curve().tangent(place.share()))?;
            read(place.point, way)
        };
        let runs = self.runs(&stations, before, |far| taken(far).is_some());
        let stretches = runs.into_iter().map(|run| cut_out(along, run, before)).collect::<Option<Vec<_>>>()?;
        Some(Steep { stretches, gentlest })
    }

    /// The slope at a place of a loop where it is cut.
    fn taken(&self, beside: Beside<'_>, facing: Facing) -> Option<Angle> {
        if self.on_the_edge(facing.at) {
            return None;
        }
        Some(beside.slope(facing)).filter(|slope| self.slopes.takes(*slope))
    }

    /// Whether `at` stands on the edge of the window, which is no wall.
    fn on_the_edge(&self, at: Point2) -> bool {
        let near = |one: f64, other: f64| (one - other).abs() <= tol::WELD.mm;
        let (min, max) = (self.window.min, self.window.max);
        near(at.x, min.x) || near(at.x, max.x) || near(at.y, min.y) || near(at.y, max.y)
    }

    /// The runs of the loop `long` long the `stations` taken stand in, each end found by halving between two of them
    /// and moved out by the overlap; those that meet made one.
    fn runs(&self, stations: &[Station], long: f64, taken: impl Fn(f64) -> bool) -> Vec<Run> {
        let count = stations.len();
        if stations.iter().all(|one| one.slope.is_some()) {
            return if count == 0 { Vec::new() } else { vec![Run { from: 0.0, to: long }] };
        }
        // begun at a place not taken, so no run goes over the start of the walk
        let Some(first) = stations.iter().position(|one| one.slope.is_none()) else { return Vec::new() };
        let edge = |out: f64, inside: f64| {
            let within = (inside - out).abs() * EDGE_SHARE;
            last_held(Turn { holds: inside, not: out }, within, |along| taken(along.rem_euclid(long)))
        };
        let at = |step: usize| {
            let place = first + step;
            let lap = if place >= count { long } else { 0.0 };
            stations.get(place % count).map(|one| Station { along: one.along + lap, ..*one })
        };
        let mut runs: Vec<Run> = Vec::new();
        let mut open: Option<f64> = None;
        for step in 1..=count {
            let (Some(one), Some(next)) = (at(step - 1), at(step)) else { continue };
            match (one.slope, next.slope, open) {
                (None, Some(_), _) => open = Some(edge(one.along, next.along)),
                (Some(_), None, Some(from)) => {
                    runs.push(Run { from, to: edge(next.along, one.along) });
                    open = None;
                }
                (None | Some(_), None, _) | (Some(_), Some(_), _) => {}
            }
        }
        self.joined(&runs, long)
    }

    /// `runs`, in their order, gone on by the overlap, those that meet made one; the whole loop where nothing is left
    /// between them.
    fn joined(&self, runs: &[Run], long: f64) -> Vec<Run> {
        let mut out: Vec<Run> = Vec::new();
        for run in runs {
            let wide = Run { from: run.from - self.overlap.mm, to: run.to + self.overlap.mm };
            match out.last_mut() {
                Some(last) if wide.from <= last.to => last.to = wide.to,
                Some(_) | None => out.push(wide),
            }
        }
        // the last may meet the first over the start of the loop
        if let (Some(first), Some(last)) = (out.first().copied(), out.last().copied())
            && last.to - long >= first.from
        {
            if out.len() == 1 {
                return vec![Run { from: 0.0, to: long }];
            }
            out.remove(0);
            if let Some(last) = out.last_mut() {
                last.to = first.to + long;
            }
        }
        out
    }
}

/// A place of a loop and the way it runs there.
#[derive(Clone, Copy)]
struct Facing {
    at: Point2,
    way: Unit2,
}

/// What the slopes beside the loops of a level are read by.
#[derive(Clone, Copy)]
struct Beside<'a> {
    over: Over<'a>,
    z: f64,
    /// The side of the way the air is on.
    air: OffsetSide,
    /// How far into the material the rise is read, mm.
    into: f64,
}

impl Beside<'_> {
    /// How steep the tip climbs from the loop into the material. The rise is told from where the tip rests on the loop
    /// itself, so how near the loop stands to its true place does not matter; on the foot of an upright wall, where the
    /// place read may stand on either side of the jump, from the level.
    fn slope(&self, facing: Facing) -> Angle {
        let left = facing.way.left().get();
        let into = match self.air {
            OffsetSide::Left => left * -self.into,
            OffsetSide::Right => left * self.into,
        };
        let low = self.over.height(facing.at).map_or(self.z, |low| low.min(self.z));
        let high = self.over.height(facing.at + into).unwrap_or(low);
        Angle::radians((high - low).max(0.0).atan2(self.into))
    }
}

/// The run `run` of the loop `along`, `long` long, as a stretch.
fn cut_out(along: &[Piece], run: Run, long: f64) -> Option<Stretch> {
    let far = run.to - run.from;
    if far >= long - tol::SAME_POINT.mm {
        return Some(Stretch { pieces: along.to_vec(), closure: Closure::Closed });
    }
    let begun = begun_at(along, place_at(along, run.from.rem_euclid(long))?)?;
    Some(Stretch { pieces: upto(&begun, Length::mm(far))?, closure: Closure::Open })
}
