//! A boring and a thread milling of the Machining's section as a request names them: the holes picked on a copy - the
//! wall of a hole or the circle of its rim ([`crate::drills::holes_read`]) - the cutter's diameter, the pitch, the size
//! of a thread and its passes in their fields, what a boring takes out and the hand of a thread chosen. The one job
//! owned here: a request read into the boring or the thread milling it asks - the one reading of the operation of the
//! section and of the preview of the tool.

use qymcad_cam::{BoreRecord, CamTool, OperationKind, ThreadKept, ThreadRecord};
use qymcad_curve2::thread::{Hand, ThreadSide, metric_coarse_pitch};
use qymcad_doc::Refusal;
use qymcad_math::Length;
use qymcad_phrase::{Phrase, Said, Tone, key};
use qymcad_tool::SectionRequest;
use qymcad_toolpath::BoreClear;
use qymcad_value::{CountRange, count_of};

use crate::card_fields::{Choosable, Offered};
use crate::chain::ChainRead;
use crate::cuts::{CutSaid, DIAMETER, OperationAsked};
use crate::drills::{HolesRead, HolesSaid, holes_read};
use crate::named::OperationSort;
use crate::op_choice::OpChoice;
use crate::section::{told, typed};

/// The field of how far down one turn goes: the helix of a boring, the pitch of a thread.
pub(crate) const PITCH: &str = "pitch";
/// The field of the major diameter of a thread.
pub(crate) const THREAD_SIZE: &str = "thread-size";
/// The field of the passes a thread is milled in.
pub(crate) const PASSES: &str = "thread-passes";

/// The cuts that go round a hole on a helix.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum HelicalSort {
    /// A boring with an end mill.
    Bore,
    /// A thread milled with a thread mill.
    Thread,
}

impl HelicalSort {
    /// Every sort, in the order of the bar.
    pub(crate) const ALL: [HelicalSort; 2] = [HelicalSort::Bore, HelicalSort::Thread];

    /// The sort of the operations it makes.
    pub(crate) fn operation(self) -> OperationSort {
        match self {
            HelicalSort::Bore => OperationSort::Bore,
            HelicalSort::Thread => OperationSort::Thread,
        }
    }

    /// The cutter a fresh one cuts holes of `hole` with: the fresh end mill, or the fresh thread mill of the hole.
    pub(crate) fn fresh_tool(self, hole: Length) -> CamTool {
        match self {
            HelicalSort::Bore => CamTool::fresh_end_mill(),
            HelicalSort::Thread => CamTool::fresh_thread_mill(hole),
        }
    }
}

/// THE WAY A BORING TAKES ITS HOLES: the whole hole until the wall alone is chosen.
pub(crate) const CLEAR: OpChoice<BoreClear> = OpChoice {
    group: "clear",
    caption: key!("cam-bore-clear"),
    all: &[
        Offered::new(BoreClear::Whole, Choosable { code: "whole", word: key!("cam-bore-clear-whole") }),
        Offered::new(BoreClear::Wall, Choosable { code: "wall", word: key!("cam-bore-clear-wall") }),
    ],
    usual: BoreClear::Whole,
};

/// THE HAND OF A THREAD: right until left is chosen.
pub(crate) const HAND: OpChoice<Hand> = OpChoice {
    group: "hand",
    caption: key!("cam-thread-hand"),
    all: &[
        Offered::new(Hand::Right, Choosable { code: "right", word: key!("cam-lib-hand-right") }),
        Offered::new(Hand::Left, Choosable { code: "left", word: key!("cam-lib-hand-left") }),
    ],
    usual: Hand::Right,
};

/// WHERE A THREAD IS CUT: in a hole until a rod is chosen.
pub(crate) const THREAD_SIDE: OpChoice<ThreadSide> = OpChoice {
    group: "thread-side",
    caption: key!("cam-thread-side"),
    all: &[
        Offered::new(ThreadSide::Internal, Choosable { code: "in-hole", word: key!("cam-thread-side-hole") }),
        Offered::new(ThreadSide::External, Choosable { code: "on-rod", word: key!("cam-thread-side-rod") }),
    ],
    usual: ThreadSide::Internal,
};

/// Why a thread milling names no thread.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ThreadSaid {
    /// The hole is drilled for no metric coarse thread, and no size is typed.
    NoSize,
}

impl Said for ThreadSaid {
    fn phrase(&self) -> Phrase {
        match self {
            ThreadSaid::NoSize => Phrase::new(key!("cam-thread-no-size")),
        }
    }

    fn tone(&self) -> Tone {
        match self {
            ThreadSaid::NoSize => Tone::Refusal,
        }
    }
}

/// THE BORING OR THE THREAD MILLING `request` ASKS of `sort`: the holes its picks name ([`holes_read`]), cut in the
/// setup chosen, the cutter chosen or the fresh one of the diameter typed; a boring the pitch typed (a tenth of the
/// cutter, no more than 1 mm, untyped), what it takes out chosen and what its finishing pass takes where switched; a
/// thread the size typed (the metric coarse one the hole is drilled for, or as wide as the rod, untyped), its pitch
/// (the coarse one of the size untyped), its hand chosen and its passes typed (one untyped; past
/// [`qymcad_toolpath::ThreadMillJob::MOST_PASSES`] the path refuses them); conventional where switched; the rest the
/// defaults of a fresh one.
///
/// # Errors
///
/// The picks name no hole of a copy, its part is in no setup, a value is a formula over names, a count is no whole
/// number, a hole drilled for no thread and no size typed.
pub(crate) fn helical_asked(
    request: &SectionRequest,
    read: ChainRead<'_>,
    sort: HelicalSort,
) -> Result<OperationAsked, Refusal> {
    let HolesRead { taken: holes, setup, lone } = holes_read(request, read)?;
    // a bore and a thread go round a circle of a size; a lone point has none
    if !lone.is_empty() {
        return Err(told(&crate::sketch_holes::SpotsSaid::NoCircle));
    }
    let number = |field| typed(request, field, &CutSaid::NotNumber);
    let first = holes.holes.first().map(|hole| hole.diameter).ok_or_else(|| told(&HolesSaid::NotAHole))?;
    let tool = match crate::tools::chosen(request, read)? {
        Some(tool) => tool,
        None => sort.fresh_tool(first).typed(number(DIAMETER)?.map(Length::mm)),
    };
    let direction = crate::wall_fields::direction_asked(request);
    let kind = match sort {
        HelicalSort::Bore => {
            let mut record = BoreRecord::of(holes, &tool).ok_or_else(|| told(&HolesSaid::NotAHole))?;
            record.pitch = number(PITCH)?.map_or(record.pitch, Length::mm);
            record.clear = CLEAR.asked(request);
            record.finish = crate::wall_fields::finish_asked(request)?;
            record.direction = direction;
            OperationKind::Bore(record)
        }
        HelicalSort::Thread => {
            let side = THREAD_SIDE.asked(request);
            let nominal = match (number(THREAD_SIZE)?.map(Length::mm), side) {
                (Some(nominal), ThreadSide::Internal | ThreadSide::External) => nominal,
                (None, ThreadSide::External) => ThreadKept::for_rod(first).nominal,
                (None, ThreadSide::Internal) => {
                    ThreadKept::for_hole(first).ok_or_else(|| told(&ThreadSaid::NoSize))?.nominal
                }
            };
            let pitch = number(PITCH)?.map_or_else(|| metric_coarse_pitch(nominal), Length::mm);
            let thread = ThreadKept { nominal, pitch, hand: HAND.asked(request), side };
            let mut record = ThreadRecord::of(holes, thread).ok_or_else(|| told(&HolesSaid::NotAHole))?;
            record.passes = match number(PASSES)? {
                None => record.passes,
                // past the most passes the path refuses the count in its own words
                Some(passes) => {
                    count_of(passes, CountRange { min: 1, max: u32::MAX }).ok_or_else(|| told(&CutSaid::NotNumber))?
                }
            };
            record.direction = direction;
            OperationKind::Thread(record)
        }
    };
    Ok(OperationAsked {
        setup,
        tool,
        kind,
        coolant: crate::op_coolant::COOLANT.asked(request),
        turn: crate::op_spindle::SPINDLE_TURN.asked(request),
        zero: qymcad_cam::OpZero::AsSetup,
        part_at: None,
        beside: Vec::new(),
        neighbours: Vec::new(),
        bottom: None,
        said: Vec::new(),
    })
}
