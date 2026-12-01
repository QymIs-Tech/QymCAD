//! THE INSTANCES OF A PATTERN ALONG A PATH: where each copy stands on the chain of curves its path names, from the
//! place of the path nearest the source, one spacing apart or spread over the path, carried or turned as the path
//! turns. The way along the path is read from what the person sees, never from how the curves were drawn: an open
//! path runs from its end nearer the source to its far end, a closed one counter-clockwise; "Flip" runs it the other
//! way. Read after every solve, so the copies follow the path when it changes. The one job owned here: the rigid maps
//! of a pattern along a path.

use qymcad_curve2::{Closure, Contour, Map2, Station, Winding};
use qymcad_doc::{EntityRec, Id, PathFill, PathPattern, PathTurn, PatternRec, RowWay, SketchRec};
use qymcad_math::{Box2, Point2, tol};

/// The numbers of a pattern along a path, once its values are worked out.
#[derive(Clone, Copy, Debug)]
pub(super) struct PathNumbers {
    /// How many instances, the source counted.
    pub(super) count: usize,
    /// The distance along the path between two instances, read when the copies are one spacing apart.
    pub(super) spacing: f64,
}

/// The run of the copies along the path: from where, how far apart, which way, and how far they may go.
#[derive(Clone, Copy, Debug)]
struct Run {
    /// The place of the path nearest the source.
    start: Station,
    /// The distance along the path between two instances.
    step: f64,
    /// One along the path as it is laid, minus one against it.
    sign: f64,
    /// How far from the start the copies may stand: to the end of an open path and a touch past it, short of a whole
    /// turn of a closed one by as much.
    reach: f64,
    /// Whether the path closes.
    closure: Closure,
}

/// THE RIGID MAP OF EVERY INSTANCE OF A PATTERN ALONG A PATH, the source (the identity) first. The copies stop where
/// the path does: past the end of an open path, or a whole turn round a closed one, no copy is laid. `None` when a
/// curve of the path is gone, or the path is not one chain.
pub(super) fn path_maps(
    sketch: &SketchRec,
    pattern: &PatternRec,
    path: &PathPattern,
    numbers: PathNumbers,
) -> Option<Vec<Map2>> {
    let contour = chain_of(sketch, &path.path)?;
    let run = run_of(&contour, anchor(sketch, pattern)?, path, numbers)?;
    let mut maps = Vec::with_capacity(numbers.count);
    for k in 0..numbers.count.max(1) {
        let Some(station) = station_at(&contour, run, k) else { break };
        maps.push(map_at(run, station, path.turn));
    }
    Some(maps)
}

/// The way the person sees a path run: an open path from its end nearer the start, a closed one counter-clockwise -
/// one along the path as it is laid, minus one against it.
fn seen_way(contour: &Contour<Id<EntityRec>>, start: Station) -> f64 {
    let total = contour.length();
    let along = match contour.closure() {
        Closure::Open => start.along <= total - start.along,
        Closure::Closed => contour.signed_area() >= 0.0,
    };
    if along { 1.0 } else { -1.0 }
}

/// How the copies run along `contour` from the place nearest `anchor`.
fn run_of(contour: &Contour<Id<EntityRec>>, anchor: Point2, path: &PathPattern, numbers: PathNumbers) -> Option<Run> {
    let total = contour.length();
    let start = contour.nearest_station(anchor)?;
    let closure = contour.closure();
    let sign = match path.way {
        RowWay::Along => seen_way(contour, start),
        RowWay::Against => -seen_way(contour, start),
    };
    let room = if sign > 0.0 { total - start.along } else { start.along };
    let count = f64::from(u32::try_from(numbers.count.max(1)).ok()?);
    let step = match (path.fill, closure) {
        (PathFill::Spacing, _) => numbers.spacing,
        (PathFill::Whole, Closure::Closed) => total / count,
        (PathFill::Whole, Closure::Open) => room / (count - 1.0).max(1.0),
    };
    let reach = match closure {
        Closure::Open => room + tol::SAME_POINT.mm,
        Closure::Closed => total - tol::SAME_POINT.mm,
    };
    Some(Run { start, step, sign, reach, closure })
}

/// Where instance `k` stands; `None` past what the path reaches.
fn station_at(contour: &Contour<Id<EntityRec>>, run: Run, k: usize) -> Option<Station> {
    let gone = run.step * f64::from(u32::try_from(k).ok()?);
    if gone > run.reach {
        return None;
    }
    let along = run.start.along + run.sign * gone;
    let along = match run.closure {
        Closure::Closed => along.rem_euclid(contour.length()),
        Closure::Open => along,
    };
    contour.at_length(along)
}

/// The map of the instance at `station`: carried there from the start of `run`, and turned about the start as much as
/// the path turns between them when the copies turn with it. Where the path has no tangent (a cusp) the copy is
/// carried.
fn map_at(run: Run, station: Station, turn: PathTurn) -> Map2 {
    let start = run.start;
    let shift = Map2::shift(station.at.point - start.at.point);
    match (turn, start.tangent, station.tangent) {
        (PathTurn::AlongPath, Some(from), Some(to)) => {
            Map2::turn(start.at.point, from.get().turn_to(to.get())).then(shift)
        }
        (PathTurn::AlongPath | PathTurn::Kept, _, _) => shift,
    }
}

/// Whether the curves of a path make one chain of curves of the sketch, none of them a copy a pattern laid
/// ([`SketchRec::laid_by_pattern`]).
pub(super) fn is_a_path(sketch: &SketchRec, path: &[Id<EntityRec>]) -> bool {
    !path.is_empty() && !path.iter().any(|curve| sketch.laid_by_pattern(*curve)) && chain_of(sketch, path).is_some()
}

/// The curves of a path joined end to end into one chain ([`SketchRec::chains_of`]), a closed one turned
/// counter-clockwise; `None` when a curve is gone or they make no single chain.
fn chain_of(sketch: &SketchRec, path: &[Id<EntityRec>]) -> Option<Contour<Id<EntityRec>>> {
    if path.iter().any(|curve| !sketch.entities.contains(*curve)) {
        return None;
    }
    let laid = sketch.chains_of(path);
    match (laid.contours.as_slice(), laid.left.is_empty()) {
        ([one], true) => Some(match one.closure() {
            Closure::Closed => one.canonical(Winding::CounterClockwise),
            Closure::Open => one.clone(),
        }),
        _ => None,
    }
}

/// The place the source stands at, which the path is read from: the middle of the box of its curves, as laid, and of
/// its points standing alone - the centre of a circle, not a point of its rim.
fn anchor(sketch: &SketchRec, pattern: &PatternRec) -> Option<Point2> {
    let curves = pattern
        .source
        .iter()
        .filter_map(|id| sketch.entities.get(*id).and_then(|e| sketch.curve(e)))
        .flat_map(|curve| curve.polyline(tol::SAG_MAX));
    let points = pattern.points.iter().filter_map(|id| sketch.point_at(*id));
    Box2::of_points(curves.chain(points)).centre()
}
