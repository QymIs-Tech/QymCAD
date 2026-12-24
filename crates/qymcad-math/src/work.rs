//! The work done on this thread, counted by kind where it is done. A check reads it before and after a step and says
//! how much the step did - one shape touched or every shape of the sketch - with the same number on any machine.
//!
//! The count is the thread's own: checks run side by side in one process, and a count shared by the process would
//! add their work together. A count is made on the thread that does the work; a map that spreads work over threads
//! hands each thread's count back to the thread that asked ([`took_over`]), as the solve of the parts of a sketch does.
//! A rebuild that runs its nodes on helper threads counts their contours there, so a check reads a whole rebuild only
//! where its nodes run on its thread (the jobs of a bench run in place, one node a wave). An increment of a
//! thread-local number is all a count costs.

use std::cell::Cell;

/// A kind of work counted.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WorkKind {
    /// A point posed to a sketch solve.
    PointPosed,
    /// A part of a sketch solve worked out: neither standing free nor taken from what a solve remembers.
    PartWorked,
    /// A curve handed to the finder of contours.
    CurveArranged,
    /// A curve of a drawing told by its numbers from those of the pass before: it is not the one that stood at its
    /// place.
    CurveTold,
    /// A pair of boxes of curves tried for whether they meet, or a place of a sketch against a point a drag moves.
    PairTried,
    /// A record of a sketch walked by a pass over the whole sketch, or over the parts of it a row is judged on.
    RecordWalked,
    /// A Levenberg-Marquardt run made.
    RunMade,
    /// A step of a Levenberg-Marquardt run tried.
    StepTried,
    /// An entry of a Jacobian laid for a step.
    EntryLaid,
    /// An entry of a row updated by the elimination of a rank.
    EntryEliminated,
    /// An entry of a dense factorisation, the matrix factorised whole where the sparse one could not run.
    DenseEntry,
    /// A thread lane the parts of a solve were spread over.
    LaneSpread,
    /// A blend of a set of edges of a body built by the kernel, built or refused: each fillet or chamfer the door of
    /// blends builds whole - of the edges asked, at a size stepped back, of the edges taken, one on top of another.
    BlendBuilt,
    /// A body copied whole by the kernel's bridge before a work that may write into it.
    BodyCopied,
    /// A pair of stripes of a blend the kernel looked at against each other.
    BlendPairMet,
    /// A curve of a face a blend of the kernel hatched against a line of contact.
    BlendCurveWalked,
    /// A face whose bounds or classifier a blend of the kernel made.
    BlendFaceRead,
    /// A table of the colours of the faces of a body drawn laid: a slot for every triangle of its mesh.
    FaceColoursLaid,
    /// A placement composed into the world pose of an item: one for each step up the chain of its parents.
    PoseComposed,
    /// A row of the tree of the document read: the tree and the cards of the properties read them.
    RowRead,
    /// A vertex of a mesh placed in the world to bound it.
    VertexPlaced,
    /// A mark of the overlays of the view laid on the screen: a line, a fill of a triangle, a disc, a caption.
    MarkLaid,
    /// A curve searched along for its place nearest to a point.
    CurveSearched,
    /// A node of the sides of triangles set out to be walked into loops.
    NodeSetOut,
    /// A face of a body integrated over by the kernel for a rough volume, or to be told a crack or none.
    FaceIntegrated,
    /// A triangle of a mesh placed into the block the scene draws and picks it by.
    TrianglePlaced,
    /// A vertex written into the pieces the graphics card draws.
    VertexWritten,
    /// A record walked by the check of the whole document.
    RecordAudited,
    /// A face of a body the kernel laid display triangles on anew: a face the operation left as it was keeps its own.
    FaceMeshed,
    /// A triangle of a body shown read for whether it is of the faces a selection or a tool lights.
    TriangleSought,
    /// An edge of a body shown read for whether it is the edge a selection or a tool lights.
    EdgeSought,
    /// A text traced from its font into the loops of its letters.
    TextTraced,
    /// The exact shape of a body saved by the kernel as bytes for a copy an add-on keeps or compares.
    ShapeSaved,
    /// An exact shape no document holds as a body read and tessellated for the view: a copy an add-on keeps.
    ShapeDrawn,
    /// A value an add-on derives off the window's thread computed: the path of an operation laid for the view.
    Derived,
    /// An exchange of two legs of a way weighed by the ordering of the holes of a drilling (2-opt).
    LegsWeighed,
    /// A cell of a block of material tried under a cutter swept along a move.
    CellSwept,
    /// A cell read against a swept cutter for how low its bottom passes there: one the cutter may lower.
    CellRead,
    /// The bytes of a section of an add-on read into its data.
    SectionRead,
    /// The file of a library of cutters, holders, materials or templates read into its records.
    LibraryRead,
    /// The file of a machine or of a controller read into its profile.
    KitRead,
    /// The toolpath of an operation computed, at every copy of it.
    PathComputed,
    /// A point of an overlay carried from the frame it is given in to the world to be laid on the screen: one given in
    /// the world is read where it stands.
    PointCarried,
    /// The key of the path of an operation worked out: everything the path is computed from put into its digest.
    PathKeyed,
    /// A row of the work plan walked.
    PlanRowWalked,
    /// A sheet cut by a sketch measured: its boxes and its outline, beside its print.
    SheetMeasured,
    /// An edge of a loop of points sorted into the bands a point is tried against it by.
    EdgeBanded,
    /// A triangle of a part tried under a cutter dropped onto it.
    TriangleTouched,
    /// A box of the triangles of a part asked how high it may hold a cutter dropped over it.
    BoxAsked,
    /// A square of the heights of a part opened in the search of its place nearest to a place of the stock.
    SquareOpened,
    /// A corner of a polygon tried for whether it stops an ear being cut off the polygon.
    CornerTried,
    /// The length of a spline measured by a walk over its spans.
    LengthMeasured,
    /// The area between a spline and the origin measured by a walk over its spans.
    AreaMeasured,
    /// A point or a curve of a sheet measured against the pointer.
    PlaceTried,
    /// A curve of a sketch read: built from its stored points, or taken as its projection lays it.
    CurveRead,
    /// A curve laid as a line of the view: one of a sketch, an arc of a path.
    CurveDrawn,
    /// A point of a line laid projected on the screen and lifted off the bodies.
    PointProjected,
    /// A curve laid as points to bound what is shown.
    CurveBounded,
    /// A curve laid as points for the search of its meetings with others.
    CurveLaid,
    /// A place two curves come near settled onto both by steps.
    StartSettled,
    /// A move of a run looked at for whether the stock at a time is cut by it.
    StretchWalked,
    /// A triangle put into the hierarchy a cutter is lowered onto.
    TriangleBoxed,
    /// An edge of a loop, or a span laid of one, measured against a place: the trace of an offset back to its input,
    /// how far a place stands from a contour.
    EdgeMeasured,
    /// An edge of a loop tried against the line through a place, for whether the place is inside.
    EdgeCrossed,
    /// A byte of a file, or of another long run of bytes, passed over for its digest.
    ByteDigested,
    /// A body, a node, a face or a mesh looked for among those of a pass or of a scene: an entry read on the way to it.
    BodySought,
    /// A region of a sketch read for the curves its outline is cut from, to find the region a contour stands for.
    RegionSought,
    /// A request of a tool checked against the head: every refusal its operation knows asked of the document.
    RequestChecked,
    /// A triangle of a mesh read by its preparation: its corners welded, its sides met, its borders found.
    TrianglePrepared,
}

impl WorkKind {
    /// Every kind, in the order of their places.
    pub const ALL: [WorkKind; KINDS] = [
        WorkKind::PointPosed,
        WorkKind::PartWorked,
        WorkKind::CurveArranged,
        WorkKind::CurveTold,
        WorkKind::PairTried,
        WorkKind::RecordWalked,
        WorkKind::RunMade,
        WorkKind::StepTried,
        WorkKind::EntryLaid,
        WorkKind::EntryEliminated,
        WorkKind::DenseEntry,
        WorkKind::LaneSpread,
        WorkKind::BlendBuilt,
        WorkKind::BodyCopied,
        WorkKind::BlendPairMet,
        WorkKind::BlendCurveWalked,
        WorkKind::BlendFaceRead,
        WorkKind::FaceColoursLaid,
        WorkKind::PoseComposed,
        WorkKind::RowRead,
        WorkKind::VertexPlaced,
        WorkKind::MarkLaid,
        WorkKind::TrianglePlaced,
        WorkKind::VertexWritten,
        WorkKind::RecordAudited,
        WorkKind::FaceMeshed,
        WorkKind::TriangleSought,
        WorkKind::EdgeSought,
        WorkKind::TextTraced,
        WorkKind::ShapeSaved,
        WorkKind::ShapeDrawn,
        WorkKind::Derived,
        WorkKind::LegsWeighed,
        WorkKind::CellSwept,
        WorkKind::SectionRead,
        WorkKind::LibraryRead,
        WorkKind::KitRead,
        WorkKind::PathComputed,
        WorkKind::PointCarried,
        WorkKind::PathKeyed,
        WorkKind::PlanRowWalked,
        WorkKind::SheetMeasured,
        WorkKind::EdgeBanded,
        WorkKind::TriangleTouched,
        WorkKind::SquareOpened,
        WorkKind::CornerTried,
        WorkKind::LengthMeasured,
        WorkKind::AreaMeasured,
        WorkKind::PlaceTried,
        WorkKind::CurveRead,
        WorkKind::CurveDrawn,
        WorkKind::PointProjected,
        WorkKind::CurveBounded,
        WorkKind::CurveLaid,
        WorkKind::StartSettled,
        WorkKind::StretchWalked,
        WorkKind::TriangleBoxed,
        WorkKind::EdgeMeasured,
        WorkKind::EdgeCrossed,
        WorkKind::CellRead,
        WorkKind::BoxAsked,
        WorkKind::ByteDigested,
        WorkKind::BodySought,
        WorkKind::RegionSought,
        WorkKind::RequestChecked,
        WorkKind::TrianglePrepared,
        WorkKind::NodeSetOut,
        WorkKind::CurveSearched,
        WorkKind::FaceIntegrated,
    ];

    fn place(self) -> usize {
        match self {
            WorkKind::PointPosed => 0,
            WorkKind::PartWorked => 1,
            WorkKind::CurveArranged => 2,
            WorkKind::PairTried => 3,
            WorkKind::RecordWalked => 4,
            WorkKind::RunMade => 5,
            WorkKind::StepTried => 6,
            WorkKind::EntryLaid => 7,
            WorkKind::EntryEliminated => 8,
            WorkKind::DenseEntry => 9,
            WorkKind::LaneSpread => 10,
            WorkKind::BlendBuilt => 11,
            WorkKind::BodyCopied => 12,
            WorkKind::BlendPairMet => 13,
            WorkKind::BlendCurveWalked => 14,
            WorkKind::BlendFaceRead => 15,
            WorkKind::FaceColoursLaid => 16,
            WorkKind::PoseComposed => 17,
            WorkKind::RowRead => 18,
            WorkKind::VertexPlaced => 19,
            WorkKind::MarkLaid => 20,
            WorkKind::TrianglePlaced => 21,
            WorkKind::VertexWritten => 22,
            WorkKind::RecordAudited => 23,
            WorkKind::FaceMeshed => 24,
            WorkKind::TriangleSought => 25,
            WorkKind::EdgeSought => 26,
            WorkKind::TextTraced => 27,
            WorkKind::ShapeSaved => 28,
            WorkKind::ShapeDrawn => 29,
            WorkKind::Derived => 30,
            WorkKind::LegsWeighed => 31,
            WorkKind::CellSwept => 32,
            WorkKind::SectionRead => 33,
            WorkKind::LibraryRead => 34,
            WorkKind::KitRead => 35,
            WorkKind::PathComputed => 36,
            WorkKind::PointCarried => 37,
            WorkKind::PathKeyed => 38,
            WorkKind::PlanRowWalked => 39,
            WorkKind::SheetMeasured => 40,
            WorkKind::EdgeBanded => 41,
            WorkKind::TriangleTouched => 42,
            WorkKind::SquareOpened => 43,
            WorkKind::CornerTried => 44,
            WorkKind::LengthMeasured => 45,
            WorkKind::PointProjected => 46,
            WorkKind::CurveBounded => 47,
            WorkKind::CurveLaid => 48,
            WorkKind::StartSettled => 49,
            WorkKind::AreaMeasured => 50,
            WorkKind::PlaceTried => 51,
            WorkKind::CurveRead => 52,
            WorkKind::CurveDrawn => 53,
            WorkKind::StretchWalked => 54,
            WorkKind::TriangleBoxed => 55,
            WorkKind::EdgeMeasured => 56,
            WorkKind::EdgeCrossed => 57,
            WorkKind::CellRead => 58,
            WorkKind::BoxAsked => 59,
            WorkKind::ByteDigested => 60,
            WorkKind::BodySought => 61,
            WorkKind::RegionSought => 62,
            WorkKind::RequestChecked => 63,
            WorkKind::TrianglePrepared => 64,
            WorkKind::NodeSetOut => 65,
            WorkKind::CurveSearched => 66,
            WorkKind::FaceIntegrated => 67,
            WorkKind::CurveTold => 68,
        }
    }
}

/// How many kinds of work are counted.
const KINDS: usize = 69;

/// The work of every kind done on a thread so far, or between two readings ([`WorkDone::since`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct WorkDone {
    /// The amount of each kind, at the place of the kind.
    amounts: [u64; KINDS],
}

impl Default for WorkDone {
    /// No work of any kind.
    fn default() -> WorkDone {
        WorkDone { amounts: [0; KINDS] }
    }
}

impl WorkDone {
    /// The amount of `work`.
    #[must_use]
    pub fn of(&self, work: WorkKind) -> u64 {
        self.amounts[work.place()]
    }

    /// The work done since `before`, a reading taken earlier on the same thread.
    #[must_use]
    pub fn since(&self, before: WorkDone) -> WorkDone {
        let mut amounts = [0; KINDS];
        for work in WorkKind::ALL {
            amounts[work.place()] = self.of(work).saturating_sub(before.of(work));
        }
        WorkDone { amounts }
    }

    /// This work and `other` together.
    #[must_use]
    pub fn plus(&self, other: WorkDone) -> WorkDone {
        let mut amounts = [0; KINDS];
        for work in WorkKind::ALL {
            amounts[work.place()] = self.of(work).saturating_add(other.of(work));
        }
        WorkDone { amounts }
    }

    /// Every kind of which this work did more than `times` times what `smaller` did, with both amounts: the work of a
    /// step among many shapes against the same step among few, where work in proportion to what the step touches
    /// stays within the bound and work growing with the whole grows as many times as the whole is bigger. A kind
    /// `smaller` did none of and this did some of has grown. The lanes a solve was spread over are how the work went,
    /// not how much of it: a big solve spreads over two threads where a small one runs on its own, and they are left
    /// out.
    #[must_use]
    pub fn grown_past(&self, smaller: WorkDone, times: u64) -> Vec<Grown> {
        WorkKind::ALL
            .into_iter()
            .filter(|work| *work != WorkKind::LaneSpread)
            .filter(|work| self.of(*work) > smaller.of(*work).saturating_mul(times))
            .map(|work| Grown { work, larger: self.of(work), smaller: smaller.of(work) })
            .collect()
    }
}

/// A kind of work that grew past its bound ([`WorkDone::grown_past`]), with the two amounts.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Grown {
    /// The kind.
    pub work: WorkKind,
    /// What the larger work did of it.
    pub larger: u64,
    /// What the smaller work did of it.
    pub smaller: u64,
}

thread_local! {
    static DONE: Cell<WorkDone> = const { Cell::new(WorkDone { amounts: [0; KINDS] }) };
    static HANDED: Cell<WorkDone> = const { Cell::new(WorkDone { amounts: [0; KINDS] }) };
}

/// Counts `amount` of `work` done on this thread.
pub fn did(work: WorkKind, amount: usize) {
    DONE.with(|done| {
        let mut now = done.get();
        let place = work.place();
        now.amounts[place] = now.amounts[place].saturating_add(u64::try_from(amount).unwrap_or(u64::MAX));
        done.set(now);
    });
}

/// Counts on this thread `work` another thread did for it: what a map spreading its items over threads hands back
/// from each thread, so the thread that asked counts the whole of what it asked.
pub fn took_over(work: WorkDone) {
    DONE.with(|done| {
        let mut now = done.get();
        for kind in WorkKind::ALL {
            let place = kind.place();
            now.amounts[place] = now.amounts[place].saturating_add(work.of(kind));
        }
        done.set(now);
    });
}

/// Counts on this thread the `work` a job did on another and hands over with what it found: a part of [`done_here`],
/// for the thread asked for it, and no part of [`spent_here`], for it did not wait.
pub fn handed_over(work: WorkDone) {
    took_over(work);
    HANDED.with(|handed| handed.set(handed.get().plus(work)));
}

/// What `work` answers, and the work it did on this thread.
pub struct Counted<R> {
    /// What it answered.
    pub answer: R,
    /// The work it did.
    pub work: WorkDone,
}

/// Runs `work` and counts what it did on this thread: the reading after it since the one before.
pub fn counted<R>(work: impl FnOnce() -> R) -> Counted<R> {
    let before = done_here();
    let answer = work();
    Counted { answer, work: done_here().since(before) }
}

/// The work of every kind done on this thread so far.
#[must_use]
pub fn done_here() -> WorkDone {
    DONE.with(Cell::get)
}

/// The work of every kind this thread did itself or waited for so far: [`done_here`] without what jobs handed over.
#[must_use]
pub fn spent_here() -> WorkDone {
    done_here().since(HANDED.with(Cell::get))
}

/// WHETHER THIS RUN HOLDS WORK TO THE CLOCK: the tier of time (`QYMCAD_TIER=time`) of a release build, the run made
/// on one known machine at the end of a part of the work. A check of time below it says it passes over; a check that
/// can count its work counts it instead and runs everywhere.
#[must_use]
pub fn measures_time() -> bool {
    std::env::var("QYMCAD_TIER").is_ok_and(|tier| tier == "time") && !cfg!(debug_assertions)
}
