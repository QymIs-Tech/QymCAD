//! The two largest sketches of the document dragged as the person drags a point: the press begins a gesture of the
//! session with the drag of the sketch ([`qymcad_ops::SketchOp::DragPoints`], the request the drag tool of the sketch
//! sends), every frame updates it, and the release finishes it into one step. The point is the one in the middle of the
//! sketch's list, moved 0.05 mm a frame for twenty frames, as the released program's measure moved it.
//!
//! What a frame costs is the gesture's own door, on the window's thread: the solve and the contours of the sketch. The
//! tick after it, which starts the rebuild of what stands on the sketch on the workers, is measured apart.

use std::time::{Duration, Instant};

use qymcad_doc::{Id, SketchPointRec, SketchRec};
use qymcad_math::Point2;
use qymcad_ops::{DragPoints, OpRequest, SketchOp};
use qymcad_session::{GestureStep, OpOutcome};

use crate::meter::Meter;
use crate::{Area, Bench, cost_row, load_row, ms, row};

/// The time the calling thread has spent on the CPU, from `/proc/thread-self/stat` (user and system, in the ticks of
/// the kernel's clock, 100 a second): what a loop of frames costs its own thread on a machine others load, where the
/// time on the wall counts the waits for a core too. None where the file cannot be read.
fn thread_cpu() -> Option<Duration> {
    let stat = std::fs::read_to_string("/proc/thread-self/stat").ok()?;
    let after = stat.rsplit_once(')')?.1;
    let fields: Vec<&str> = after.split_whitespace().collect();
    // after the name: state is field 3 of the file, utime 14 and stime 15
    let user: u64 = fields.get(11)?.parse().ok()?;
    let system: u64 = fields.get(12)?.parse().ok()?;
    Some(Duration::from_millis((user + system) * 10))
}

/// A frame in milliseconds to the hundredth: the frames of the small sketches are tenths of a millisecond.
fn fine(d: Duration) -> String {
    format!("{:.2}", d.as_secs_f64() * 1000.0)
}

/// How far a point moves each frame, in mm.
const STEP: f64 = 0.05;

/// The frames of a drag.
const FRAMES: u32 = 20;

/// How long the drag of a profile lasts.
const PROFILE_SPAN: Duration = Duration::from_secs(20);

/// The sketch and the point a drag takes.
struct Grip {
    sketch: Id<SketchRec>,
    point: Id<SketchPointRec>,
    at: Point2,
    tag: String,
}

/// The sketches of the document, the largest first by their curves, each with the point in the middle of the list of
/// the points a person can drag.
fn grips(bench: &Bench) -> Vec<Grip> {
    let read = bench.session.read();
    let mut sketches: Vec<&SketchRec> = read.doc().sketches().iter().collect();
    sketches.sort_by_key(|s| std::cmp::Reverse(s.entities.len()));
    sketches
        .into_iter()
        .filter_map(|s| {
            // the points a person can drag: a point the sketch holds itself (its frame, a projection, a fixed one)
            // does not move under the pointer
            let held = qymcad_ops::held_points(s);
            let points: Vec<&SketchPointRec> = s.points.iter().filter(|p| !held.contains(&p.id)).collect();
            let middle = points.get(points.len() / 2)?;
            Some(Grip {
                sketch: s.id,
                point: middle.id,
                at: middle.at,
                tag: format!(
                    "sketch {:?} ({} entities, {} points, {} constraints)",
                    s.name,
                    s.entities.len(),
                    s.points.len(),
                    s.constraints.len()
                ),
            })
        })
        .collect()
}

fn drag_to(grip: &Grip, k: u32) -> OpRequest {
    let d = STEP * f64::from(k);
    OpRequest::Sketch(SketchOp::DragPoints(DragPoints {
        sketch: grip.sketch,
        grip: vec![grip.point],
        to: Point2 { x: grip.at.x + d, y: grip.at.y + d },
    }))
}

fn said(outcome: &OpOutcome) -> &'static str {
    match outcome {
        OpOutcome::Done { .. } => "done",
        OpOutcome::Unchanged => "unchanged",
        OpOutcome::Pending => "pending",
        OpOutcome::Refused(_) => "refused",
        OpOutcome::Busy => "busy",
    }
}

/// The two largest sketches: an edit that solves the sketch, twenty frames of a drag, the release.
pub(crate) fn largest(bench: &mut Bench) {
    for grip in grips(bench).iter().take(2) {
        load_row(&format!("before {}", grip.tag));
        // the solve of an edit: the point set where it stands, run as one step and taken back
        let mut best = Duration::MAX;
        for _ in 0..3 {
            let t = Instant::now();
            let outcome = bench.session.run(&drag_to(grip, 0));
            best = best.min(t.elapsed());
            if matches!(outcome, OpOutcome::Done { .. }) {
                let _undone = bench.session.undo();
            }
            bench.settle();
            if let OpOutcome::Refused(refusal) = &outcome {
                row(Area::Sketch, &format!("{}: the edit refused", grip.tag), format!("{refusal:?}"));
            }
        }
        row(Area::Sketch, &format!("{}: an edit solving the sketch, best of 3 (ms)", grip.tag), ms(best));
        let mut frames = Vec::new();
        let mut ticks = Duration::ZERO;
        for k in 1..=FRAMES {
            let request = drag_to(grip, k);
            let step = if k == 1 { GestureStep::Begin(request) } else { GestureStep::Update(request) };
            let t = Instant::now();
            let outcome = bench.session.gesture(step);
            frames.push(t.elapsed());
            if let OpOutcome::Refused(refusal) = &outcome {
                row(Area::Sketch, &format!("{}: frame {k} refused", grip.tag), format!("{refusal:?}"));
            }
            let t = Instant::now();
            let _tick = bench.tick();
            ticks += t.elapsed();
        }
        let first = frames.first().copied().unwrap_or_default();
        let rest = frames.get(1..).unwrap_or_default();
        let count = u32::try_from(rest.len()).unwrap_or(1).max(1);
        let mean = rest.iter().sum::<Duration>() / count;
        let max = rest.iter().max().copied().unwrap_or_default();
        row(Area::Sketch, &format!("{}: drag frame 1 (ms)", grip.tag), fine(first));
        row(
            Area::Sketch,
            &format!("{}: drag frames 2-20 mean / max (ms)", grip.tag),
            format!("{} / {}", fine(mean), fine(max)),
        );
        row(Area::Sketch, &format!("{}: ticks after the frames, mean (ms)", grip.tag), ms(ticks / FRAMES));
        let t = Instant::now();
        let finished = bench.session.gesture(GestureStep::Finish);
        row(Area::Sketch, &format!("{}: release (ms) -> {}", grip.tag, said(&finished)), fine(t.elapsed()));
        let meter = Meter::start();
        bench.settle();
        cost_row(Area::Sketch, &format!("{}: the rebuild after the release", grip.tag), meter.cost());
        if matches!(finished, OpOutcome::Done { .. }) {
            let _undone = bench.session.undo();
            bench.settle();
        }
    }
}

/// The largest sketch dragged back and forth for twenty seconds: what a profile samples. `SPEED_SKETCH=<name>` takes
/// the sketch of that name instead.
pub(crate) fn drag_only(bench: &mut Bench) {
    let wanted = std::env::var("SPEED_SKETCH").ok();
    let all = grips(bench);
    let chosen = match &wanted {
        Some(name) => all.into_iter().find(|g| g.tag.contains(&format!("{name:?}"))),
        None => all.into_iter().next(),
    };
    let Some(grip) = chosen else { return };
    let began = Instant::now();
    let cpu = thread_cpu();
    let mut k = 0u32;
    let _begun = bench.session.gesture(GestureStep::Begin(drag_to(&grip, 1)));
    while began.elapsed() < PROFILE_SPAN {
        k += 1;
        let _moved = bench.session.gesture(GestureStep::Update(drag_to(&grip, k % 40)));
        let _tick = bench.tick();
    }
    row(Area::Sketch, &format!("{}: drag frames in 20 s", grip.tag), k);
    if let (Some(from), Some(to)) = (cpu, thread_cpu()) {
        let each = to.saturating_sub(from) / k.max(1);
        row(Area::Sketch, &format!("{}: a frame and its tick on the CPU of its thread (ms)", grip.tag), fine(each));
    }
}

/// The largest sketch (or `SPEED_SKETCH`) dragged two frames and released, and the step taken back, again and again for
/// twenty seconds: what a profile of the release samples.
pub(crate) fn release_only(bench: &mut Bench) {
    let wanted = std::env::var("SPEED_SKETCH").ok();
    let all = grips(bench);
    let chosen = match &wanted {
        Some(name) => all.into_iter().find(|g| g.tag.contains(&format!("{name:?}"))),
        None => all.into_iter().next(),
    };
    let Some(grip) = chosen else { return };
    let began = Instant::now();
    let cpu = thread_cpu();
    let mut releases = Duration::ZERO;
    let mut k = 0u32;
    while began.elapsed() < PROFILE_SPAN {
        k += 1;
        let _begun = bench.session.gesture(GestureStep::Begin(drag_to(&grip, 1)));
        let _moved = bench.session.gesture(GestureStep::Update(drag_to(&grip, 2)));
        let t = Instant::now();
        let finished = bench.session.gesture(GestureStep::Finish);
        releases += t.elapsed();
        if matches!(finished, OpOutcome::Done { .. }) {
            let _undone = bench.session.undo();
        }
    }
    row(Area::Sketch, &format!("{}: releases in 20 s", grip.tag), k);
    row(Area::Sketch, &format!("{}: release mean (ms)", grip.tag), fine(releases / k.max(1)));
    if let (Some(from), Some(to)) = (cpu, thread_cpu()) {
        let each = to.saturating_sub(from) / k.max(1);
        row(Area::Sketch, &format!("{}: a loop of two frames and a release on the CPU (ms)", grip.tag), fine(each));
    }
}
