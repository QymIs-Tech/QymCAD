//! A drag held by its gesture ends as a drag applied through the door of every run. Two histories start from the
//! document the session holds: on one every frame of the drag is the request run again on the frame before and
//! settled whole ([`History::gesture_follow`], [`qymcad_ops::run`], [`OpsSettle::following`]), on the other the
//! frame is written by the hold of the gesture ([`History::gesture_hold`], [`DragHold::frame`]); both finish by the
//! same door ([`History::gesture_finish_after`] with [`after_frames`]). Every frame shows the same points to the bit,
//! the same contours and is refused or not alike; the drag ends in the same document (the same key, the same sketches,
//! the same ids handed out) and one step, which undo takes back to the document the drag began on. No drag here grips a
//! second point beside a first one its constraints hold behind the pointer: the hold alone knows how far the pointer
//! went.
//!
//! The documents: a sketch drawn here (a rectangle, a circle in it, a stick dragged through it), the shipped
//! examples, and the private samples where this tree has them (passed over where it has not).

use std::path::{Path, PathBuf};

use qymcad_doc::{
    Committed, ConstraintKind, DimLabel, DimMode, DistanceAxis, DocState, Document, EntityUse, GestureId, History, Id,
    LabelAlong, LabelStand, OpName, Refusal, SketchPointRec, SketchRec, UndoCap, UndoOutcome, ValueInput,
};
use qymcad_math::{Point2, Vec2};
use qymcad_ops::{
    AddDimension, ApplyCtx, CircleBy, DragHold, DragPoints, DrawShape, FrameCtx, HeldSize, LineBy, OpRequest,
    Operation, OpsSettle, RectBy, Shape, SketchOp, Spot, Ties, after_frames, run,
};
use qymcad_session::{FileOutcome, FileRequest, GestureStep, OpOutcome};

use crate::bench::Bench;

/// A drag: the sketch, and at each frame the points gripped and where the pointer is. A frame gripping other points
/// than the one before it is a drag whose point changed in the middle.
pub(crate) struct Drag {
    pub(crate) sketch: Id<SketchRec>,
    pub(crate) frames: Vec<Lead>,
}

/// The points a frame of a drag grips, and where the pointer leads them.
#[derive(Clone)]
pub(crate) struct Lead {
    pub(crate) grip: Vec<Id<SketchPointRec>>,
    pub(crate) to: Point2,
}

impl Drag {
    fn op(&self, lead: &Lead) -> DragPoints {
        DragPoints { sketch: self.sketch, grip: lead.grip.clone(), to: lead.to }
    }
}

/// Which door a twin applies its frames by.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Door {
    /// The request run on the frame before and settled whole.
    Run,
    /// The frame written by the hold of the gesture.
    Hold,
}

/// A history the drag is applied to, and the gesture open on it.
struct Twin {
    door: Door,
    history: History,
    gesture: GestureId,
    hold: Option<DragHold>,
}

/// What a frame of a twin answered: refused or not, and the sketch it shows.
#[derive(Debug)]
struct Shown {
    refused: Option<Refusal>,
    sketch: SketchRec,
}

/// A frame of the drag as the twin run frame by frame shows it, and as the twin held by its gesture shows it.
struct Shows<'s> {
    ran: &'s SketchRec,
    held: &'s SketchRec,
}

impl Shows<'_> {
    /// Where the points of the two shows differ most, in mm; the two hold the same points.
    fn apart(&self) -> f64 {
        let ids = |sketch: &SketchRec| sketch.points.ids().collect::<Vec<_>>();
        assert_eq!(ids(self.ran), ids(self.held), "the same points");
        self.ran.points.iter().zip(self.held.points.iter()).map(|(p, q)| p.at.distance(q.at)).fold(0.0, f64::max)
    }

    /// Whether every point of the two shows stands at the same bits: the split a hold keeps answers as the solve
    /// door does, bit for bit (`qymcad-solver` `kept_layout.rs`).
    fn same_bits(&self) -> bool {
        let bits = |sketch: &SketchRec| -> Vec<u64> {
            sketch.points.iter().flat_map(|p| [p.at.x.to_bits(), p.at.y.to_bits()]).collect()
        };
        bits(self.ran) == bits(self.held)
    }
}

/// The largest distance the points the session's drag ends with may stand from the drag run frame by frame: below
/// the rounding a solve writes points at (`solve.rs`: a move of a millionth of a millionth of a number is not
/// written); the session lays points anew under other ids.
const SAME: f64 = 1e-9;

/// The read of the session a twin's frames take: its facts, its trials and its context.
struct Reading<'s> {
    facts: qymcad_session::Facts,
    trials: qymcad_session::Trials<'s>,
    context: qymcad_ops::ContextPath,
}

impl Twin {
    fn begin(door: Door, start: &Document, name: &OpName, settle: &OpsSettle) -> Twin {
        let mut history = History::new(start.clone(), UndoCap::FACTORY, settle);
        let gesture = history.gesture_begin(name.clone());
        Twin { door, history, gesture, hold: None }
    }

    /// One frame, chosen as the session chooses it: on the frame before where it still holds the points gripped,
    /// else on where the gesture began.
    fn frame(&mut self, op: &DragPoints, read: &Reading<'_>, settle: &OpsSettle) -> Shown {
        let ctx = ApplyCtx { context: &read.context, facts: &read.facts, probe: &read.trials };
        let request = OpRequest::Sketch(SketchOp::DragPoints(op.clone()));
        let follows = self.history.gesture().is_some_and(|g| request.follows_last_frame(g.pending.view()));
        let id = self.gesture;
        let refused = match (follows, self.door) {
            (true, Door::Hold) => {
                let hold = self.hold.get_or_insert_with(|| DragHold::begin(op));
                let frame = FrameCtx { apply: &ctx, settle };
                self.history.gesture_hold(id, &mut |edit| hold.frame(edit, op, frame)).err()
            }
            (true, Door::Run) => {
                let following = settle.following(&read.facts);
                self.history.gesture_follow(id, &following, &mut |edit| run(&request, edit, &ctx)).err()
            }
            (false, Door::Run | Door::Hold) => {
                let reading = settle.reading(&read.facts);
                self.history.gesture_update(id, &reading, &mut |edit| run(&request, edit, &ctx)).err()
            }
        };
        let sketch = self.history.shown().view().sketch(op.sketch).cloned().expect("the sketch shown");
        Shown { refused, sketch }
    }

    /// The finish, as the session finishes a drag whose frames followed one another: the held twin with what its
    /// hold kept, the twin run through the door without.
    fn finish(&mut self, read: &Reading<'_>, settle: &OpsSettle) -> Committed {
        let began: DocState = self.history.gesture().map(|g| g.before.clone()).expect("the gesture open");
        let reading = settle.reading(&read.facts);
        let hold = self.hold.as_ref();
        if let Some(hold) = hold {
            self.history.gesture_hold(self.gesture, &mut |edit| hold.landed(edit)).expect("the last frame written");
        }
        self.history
            .gesture_finish_after(self.gesture, &reading, &mut |edit| after_frames(edit, &began, &read.facts, hold))
    }
}

/// The drag applied by both doors to the document the session shows; every frame and the end compared. Answers the
/// largest distance the points of a frame stood apart.
pub(crate) fn twins(bench: &mut Bench, drag: &Drag) -> f64 {
    let most = twins_of(bench, drag);
    the_session_ends_alike(bench, drag);
    most
}

/// The loops of `sketch` as a rebuild finds them, whatever ids they hold: each by whether it closes, the curves it
/// runs along, the letter it is and the area it bounds to 1e-4, sorted. A contour cut from no curve and no letter
/// waits for its region because a node reads it; which of them still wait mid-gesture depends on the frames gone
/// through (they are put back to those of the gesture's start at its finish), so they are left out.
pub(crate) fn loops_of(sketch: &SketchRec) -> Vec<String> {
    let mut loops: Vec<String> = sketch
        .contours
        .iter()
        .filter(|c| !c.waits())
        .map(|c| {
            let mut curves: Vec<u64> = c.boundary.iter().map(|e| e.raw()).collect();
            curves.sort_unstable();
            let area = sketch.contour_outline(c, qymcad_doc::LaidCurves::Nothing).map(|o| o.signed_area().abs());
            format!("{:?} {curves:?} {:?} {:.4}", c.closure, c.glyph, area.unwrap_or(0.0))
        })
        .collect();
    loops.sort();
    loops
}

/// `shown` as a rebuild finds its contours: written over where the drag began on a history of its own, its contours
/// put back to those it began with and found again by the whole pass with no hold ([`after_frames`]).
fn rebuilt(start: &Document, shown: &SketchRec, read: &Reading<'_>, settle: &OpsSettle, name: &OpName) -> SketchRec {
    let mut history = History::new(start.clone(), UndoCap::FACTORY, settle);
    let began: DocState = history.head().clone();
    let gesture = history.gesture_begin(name.clone());
    let reading = settle.reading(&read.facts);
    let written = history.gesture_update(gesture, &reading, &mut |edit| {
        if let Some(slot) = edit.sketches().get_mut(shown.id) {
            *slot = shown.clone();
        }
        after_frames(edit, &began, &read.facts, None)
    });
    assert!(written.is_ok(), "the rebuild of the loops refused: {written:?}");
    history.shown().view().sketch(shown.id).cloned().expect("the sketch rebuilt")
}

/// The twins of [`twins`].
fn twins_of(bench: &Bench, drag: &Drag) -> f64 {
    let read = bench.session.read();
    let start: Document = (*read.head().doc).clone();
    let began_key = read.head().key;
    let reading = Reading { facts: read.facts(), trials: read.trials(), context: read.context().clone() };
    let settle = OpsSettle::new(bench.budget());
    let first = drag.op(&drag.frames[0]);
    let name = OpRequest::Sketch(SketchOp::DragPoints(first)).name(&read.head().view());
    let mut run = Twin::begin(Door::Run, &start, &name, &settle);
    let mut hold = Twin::begin(Door::Hold, &start, &name, &settle);
    let mut most: f64 = 0.0;
    for (k, lead) in drag.frames.iter().enumerate() {
        let op = drag.op(lead);
        let a = run.frame(&op, &reading, &settle);
        let b = hold.frame(&op, &reading, &settle);
        let c = rebuilt(&start, &b.sketch, &reading, &settle, &name);
        assert_eq!(loops_of(&b.sketch), loops_of(&c), "frame {k}: the loops are not those of a rebuild");
        assert_eq!(a.refused, b.refused, "frame {k}: refused alike");
        let frame = Shows { ran: &a.sketch, held: &b.sketch };
        most = most.max(frame.apart());
        assert!(frame.same_bits(), "frame {k}: the points shown are not the same bits, {most} mm apart");
        assert_eq!(a.sketch.contours, b.sketch.contours, "frame {k}: the contours shown");
        assert_eq!(a.sketch.entities, b.sketch.entities, "frame {k}: the curves shown, their radii among them");
        assert_eq!(a.sketch.constraints, b.sketch.constraints, "frame {k}: the constraints and dimensions shown");
        assert_eq!(
            *run.history.shown().evaluation,
            *hold.history.shown().evaluation,
            "frame {k}: the values of every dimension shown"
        );
        let unsolved = |twin: &Twin, sketch: &SketchRec| match qymcad_ops::sketch_freedom(
            sketch,
            &twin.history.shown().evaluation,
            &reading.trials,
        ) {
            qymcad_ops::FreedomAnswer::Counted(freedom) => Some(freedom.unsolved),
            qymcad_ops::FreedomAnswer::Uncounted => None,
        };
        assert_eq!(unsolved(&run, &a.sketch), unsolved(&hold, &b.sketch), "frame {k}: the parts left unsolved");
        let others = |twin: &Twin| -> Vec<SketchRec> {
            twin.history.shown().view().sketches().iter().filter(|s| s.id != drag.sketch).cloned().collect()
        };
        assert_eq!(others(&run), others(&hold), "frame {k}: the other sketches shown");
        let shown = hold.history.shown();
        assert_eq!(
            *shown.evaluation,
            qymcad_doc::evaluate(&shown.doc, &settle),
            "frame {k}: the values a held frame is shown with are the values of what it shows"
        );
    }
    let ran = run.finish(&reading, &settle);
    let kept = hold.finish(&reading, &settle);
    match (&ran, &kept) {
        (
            Committed::Step { name: ran_name, state: ran_state },
            Committed::Step { name: held_name, state: held_state },
        ) => {
            assert_eq!(ran_name, held_name, "the step's name");
            assert_eq!(ran_state.key, held_state.key, "the document the drag ends in");
            for (one, other) in ran_state.view().sketches().iter().zip(held_state.view().sketches().iter()) {
                assert_eq!(one, other, "the sketch {:?} the drag ends with", one.name);
            }
        }
        (Committed::Unchanged, Committed::Unchanged) => {}
        (Committed::Step { .. } | Committed::Unchanged, Committed::Step { .. } | Committed::Unchanged) => {
            panic!("one twin made a step, the other none: {ran:?} / {kept:?}")
        }
    }
    assert_eq!(run.history.ids(), hold.history.ids(), "the same ids handed out");
    assert_eq!(run.history.names().undo, hold.history.names().undo, "one step, the same");
    if matches!(kept, Committed::Step { .. }) {
        assert_eq!(hold.history.names().undo.len(), 1, "one step");
        assert!(matches!(hold.history.undo(), UndoOutcome::Undone { .. }));
        assert_eq!(hold.history.head().key, began_key, "undo takes the drag back whole");
    }
    most
}

/// The drag made through the session's own door (the gesture of a tool): the points it ends with are the points the
/// drag run frame by frame ends with, it makes one step, and undo takes it back.
fn the_session_ends_alike(bench: &mut Bench, drag: &Drag) {
    let read = bench.session.read();
    let start: Document = (*read.head().doc).clone();
    let began_key = read.head().key;
    let steps = read.names().undo.len();
    let reading = Reading { facts: read.facts(), trials: read.trials(), context: read.context().clone() };
    let settle = OpsSettle::new(bench.budget());
    let name = OpRequest::Sketch(SketchOp::DragPoints(drag.op(&drag.frames[0]))).name(&read.head().view());
    let mut run = Twin::begin(Door::Run, &start, &name, &settle);
    for lead in &drag.frames {
        let _shown = run.frame(&drag.op(lead), &reading, &settle);
    }
    let ran = run.finish(&reading, &settle);
    drop(reading);
    for (k, lead) in drag.frames.iter().enumerate() {
        let request = OpRequest::Sketch(SketchOp::DragPoints(drag.op(lead)));
        let step = if k == 0 { GestureStep::Begin(request) } else { GestureStep::Update(request) };
        let _framed = bench.session.gesture(step);
    }
    let finished = bench.session.gesture(GestureStep::Finish);
    let read = bench.session.read();
    match ran {
        Committed::Step { .. } => {
            assert!(matches!(finished, OpOutcome::Done { .. }), "the session's drag makes a step: {finished:?}");
            // one step more, the oldest dropped past the cap the bench keeps (the factory's)
            let cap = usize::from(UndoCap::FACTORY.steps.get());
            assert_eq!(read.names().undo.len(), (steps + 1).min(cap), "one step");
            let ended = read.doc().sketch(drag.sketch).cloned().expect("the sketch");
            let expected = run.history.head().view().sketch(drag.sketch).cloned().expect("the sketch");
            // the session's ids run on past the ids its earlier steps and refused drafts took, so the points a settle
            // laid anew carry other ids: the points are compared in the order of their ids
            assert_eq!(ended.points.len(), expected.points.len(), "the points the session's drag ends with");
            let most =
                ended.points.iter().zip(expected.points.iter()).map(|(p, q)| p.at.distance(q.at)).fold(0.0, f64::max);
            assert!(most <= SAME, "the points the session's drag ends with stand {most} mm apart");
            assert!(matches!(bench.session.undo(), UndoOutcome::Undone { .. }));
            assert_eq!(bench.session.read().head().key, began_key, "undo takes the session's drag back whole");
        }
        Committed::Unchanged => assert!(matches!(finished, OpOutcome::Unchanged), "{finished:?}"),
    }
}

/// Whether the drag made at once to its last frame moves its first point more than 1 mm; undone after.
fn moves(bench: &mut Bench, drag: &Drag) -> bool {
    let last = drag.frames.last().expect("a frame");
    let point = last.grip[0];
    let was = bench.sketch_held(drag.sketch).point_at(point);
    let outcome = bench.outcome(&OpRequest::Sketch(SketchOp::DragPoints(drag.op(last))));
    let now = bench.sketch_held(drag.sketch).point_at(point);
    if matches!(outcome, OpOutcome::Done { .. }) {
        assert!(matches!(bench.session.undo(), UndoOutcome::Undone { .. }), "the drag at once undone");
    }
    matches!((was, now), (Some(was), Some(now)) if was.distance(now) > 1.0)
}

/// A point of a sketch and where it stands.
pub(crate) struct Grip {
    pub(crate) sketch: Id<SketchRec>,
    pub(crate) point: Id<SketchPointRec>,
    pub(crate) at: Point2,
}

impl Grip {
    /// The leads of the point by `step` at every frame, `frames` times.
    pub(crate) fn leads(&self, step: Vec2, frames: u32) -> Vec<Lead> {
        (1..=frames).map(|k| Lead { grip: vec![self.point], to: self.at + step * f64::from(k) }).collect()
    }

    /// The drag of the point by `step` along both axes at every frame, `frames` times.
    pub(crate) fn drag(&self, step: f64, frames: u32) -> Drag {
        Drag { sketch: self.sketch, frames: self.leads(Vec2 { x: step, y: step }, frames) }
    }
}

/// The sketches of the document, the largest first, each with the point in the middle of its list: what the speed
/// bench drags.
fn largest(bench: &Bench, count: usize) -> Vec<Grip> {
    let read = bench.session.read();
    let mut sketches: Vec<&SketchRec> = read.doc().sketches().iter().collect();
    sketches.sort_by_key(|s| std::cmp::Reverse(s.entities.len()));
    sketches
        .into_iter()
        .filter_map(|s| {
            let points: Vec<_> = s.points.iter().collect();
            let middle = points.get(points.len() / 2)?;
            Some(Grip { sketch: s.id, point: middle.id, at: middle.at })
        })
        .take(count)
        .collect()
}

/// The point of `sketch` standing nearest `near`.
pub(crate) fn nearest(bench: &Bench, sketch: Id<SketchRec>, near: Point2) -> Grip {
    let read = bench.session.read();
    let held = read.doc().sketch(sketch).expect("the sketch");
    let point = held
        .points
        .iter()
        .filter(|p| !held.frame.holds(p.id))
        .min_by(|a, b| a.at.distance(near).total_cmp(&b.at.distance(near)))
        .expect("a point");
    Grip { sketch, point: point.id, at: point.at }
}

fn draw(bench: &mut Bench, sketch: Id<SketchRec>, shape: Shape) {
    let draw = DrawShape { sketch, shape, usage: EntityUse::Geometry, ties: Ties::Auto };
    let _drawn = bench.run(&OpRequest::Sketch(SketchOp::Draw(draw)));
}

/// Opens `path` in the session and lets it land.
fn open(bench: &mut Bench, path: &Path) {
    assert!(matches!(bench.session.file(FileRequest::Open(path.to_path_buf())), FileOutcome::Started(_)));
    bench.settle();
}

/// The two largest sketches of the document at `path`, each dragged at its middle point by the speed bench's steps
/// (twenty frames of 0.05 mm) and by long ones (six frames of 1.5 mm). Answers the largest distance apart.
fn document(bench: &mut Bench, path: &Path) -> f64 {
    open(bench, path);
    let mut most: f64 = 0.0;
    for grip in largest(bench, 2) {
        most = most.max(twins(bench, &grip.drag(0.05, 20)));
        most = most.max(twins(bench, &grip.drag(1.5, 6)));
    }
    most
}

/// A rectangle, a circle in it and a stick above it: the corner of the rectangle dragged out, the centre of the circle
/// dragged across, and the stick (both its ends) dragged down through the rectangle and out below it, cutting it in
/// two and leaving it whole again.
#[test]
fn a_drag_held_by_its_gesture_ends_as_the_drag_run_frame_by_frame() {
    let mut bench = Bench::new("held-drawn");
    let sketch = bench.sketch();
    let corner = Point2 { x: 10.0, y: 10.0 };
    draw(
        &mut bench,
        sketch,
        Shape::Rect(RectBy::Corners { first: Spot::At(Point2 { x: -10.0, y: -10.0 }), opposite: corner }),
    );
    draw(
        &mut bench,
        sketch,
        Shape::Circle(CircleBy::Centre { centre: Spot::At(Point2 { x: 3.0, y: 2.0 }), rim: Point2 { x: 7.0, y: 2.0 } }),
    );
    let stick = LineBy { from: Spot::At(Point2 { x: -15.0, y: 15.0 }), to: Spot::At(Point2 { x: 15.0, y: 15.0 }) };
    draw(&mut bench, sketch, Shape::Line(stick));
    bench.settle();
    let corner = nearest(&bench, sketch, corner);
    let mut most = twins(&mut bench, &corner.drag(0.7, 8));
    let centre = nearest(&bench, sketch, Point2 { x: 3.0, y: 2.0 });
    most = most.max(twins(&mut bench, &centre.drag(-1.1, 5)));
    let left = nearest(&bench, sketch, Point2 { x: -15.0, y: 15.0 });
    let right = nearest(&bench, sketch, Point2 { x: 15.0, y: 15.0 });
    let downs = [4.0, 9.0, 14.0, 19.0, 24.0, 29.0, 34.0];
    let both = vec![left.point, right.point];
    let through = Drag {
        sketch,
        frames: downs
            .iter()
            .map(|d| Lead { grip: both.clone(), to: Point2 { x: left.at.x, y: left.at.y - d } })
            .collect(),
    };
    most = most.max(twins(&mut bench, &through));
    println!("the points of a held frame and of a frame run stood at most {most:e} mm apart");
}

/// RECTANGLES DRAWN BY THE TOOL, ONE OF THEM HELD BY A REFERENCE: twelve rectangles 20 x 12 in a grid of 30, one drawn
/// from its centre at (200, 0), and a reference dimension across the diagonal of the first; a corner of the first and
/// the centre of the one drawn from its centre dragged: the points alike frame by frame, the end the same document.
#[test]
fn rectangles_with_a_reference_dragged_by_a_corner_and_by_the_centre_end_as_the_drag_run_frame_by_frame() {
    let mut bench = Bench::new("held-rectangles");
    let sketch = bench.sketch();
    for k in 0..12_u32 {
        let first = Point2 { x: f64::from(k % 4) * 30.0, y: f64::from(k / 4) * 30.0 };
        let opposite = Point2 { x: first.x + 20.0, y: first.y + 12.0 };
        draw(&mut bench, sketch, Shape::Rect(RectBy::Corners { first: Spot::At(first), opposite }));
    }
    let centre = Point2 { x: 200.0, y: 0.0 };
    draw(
        &mut bench,
        sketch,
        Shape::Rect(RectBy::Centre { centre: Spot::At(centre), corner: Point2 { x: 210.0, y: 6.0 } }),
    );
    let low = nearest(&bench, sketch, Point2::ORIGIN);
    let high = nearest(&bench, sketch, Point2 { x: 20.0, y: 12.0 });
    let reference = AddDimension {
        sketch,
        kind: ConstraintKind::Distance { first: low.point, second: high.point, axis: DistanceAxis::Aligned },
        value: ValueInput::Literal(1.0),
        mode: DimMode::Driven,
        label: DimLabel { stand: LabelStand::Default, along: LabelAlong::Default },
        name: None,
        if_held: HeldSize::Reference,
    };
    let _laid = bench.run(&OpRequest::Sketch(SketchOp::Dimension(reference)));
    bench.settle();
    let corner = high.drag(1.0, 5);
    assert!(moves(&mut bench, &corner), "GUARD: the drag of the corner moves it");
    let mut most = twins(&mut bench, &corner);
    let middle = nearest(&bench, sketch, centre).drag(-1.0, 5);
    assert!(moves(&mut bench, &middle), "GUARD: the drag of the centre moves it");
    most = most.max(twins(&mut bench, &middle));
    println!("the points of a held frame and of a frame run stood at most {most:e} mm apart");
}

/// The shipped examples: the case and the propeller.
#[test]
fn a_drag_held_by_its_gesture_ends_as_the_drag_run_frame_by_frame_on_the_examples() {
    let examples = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../examples");
    for name in ["QymBoxPc-Case.qcad", "propeller.qcad"] {
        let mut bench = Bench::new(&format!("held-{name}"));
        let most = document(&mut bench, &examples.join(name));
        println!("{name}: the points of a held frame and of a frame run stood at most {most:e} mm apart");
    }
}

/// The private samples the speed bench drags, where they are in this tree.
#[test]
fn a_drag_held_by_its_gesture_ends_as_the_drag_run_frame_by_frame_on_the_samples() {
    for name in ["sketch_line_test.qcad", "from-778e2bb/коробочка.qcad", "spline_geometry_extrude.qcad"] {
        let Some(path) = crate::bench::sample(name) else { continue };
        let mut bench = Bench::new("held-sample");
        let most = document(&mut bench, &path);
        println!("{name}: the points of a held frame and of a frame run stood at most {most:e} mm apart");
    }
}
