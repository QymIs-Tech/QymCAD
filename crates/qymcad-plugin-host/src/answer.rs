//! The answer of one call of a plugin, between the thread that asked and the plugin's worker. The ticket rule is
//! `qymcad-threads`' ([`qymcad_threads::Ticket`], [`qymcad_threads::Lane`], [`qymcad_threads::Numbers`]): the asker
//! waits at most its budget, a late answer is matched to the call that asked it by its number, and an answer nobody
//! waits for any more (the asker moved on to another input) is dropped - before the call runs when it is still
//! queued, after it when it is running. What is owned here is what a plugin adds to it: a late answer of a hook is
//! kept for the next call of the same input and told by a [`PluginArrived`] event, so the program asks again and gets
//! it at once; a late answer of an action is handed on in the event; and the plugin's [`Board`] counts the calls that
//! went late until its worker is done with them.
//!
//! While any call is behind, the worker is busy with work the frame already stopped waiting for, so a new call queued
//! behind it is not waited for at all: a frame that asks a thinking plugin several hooks pays the budget once, not
//! once per hook.

use std::collections::BTreeMap;
use std::sync::atomic::{AtomicI64, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use qymcad_phrase::PluginId;
use qymcad_threads::{CallNumber, Delivered, IfLate, InLane, Taken, Ticket};
use qymcad_tool::BenchAsk;

use crate::PluginFault;

/// What a late answer brings the program.
#[derive(Clone, Debug, PartialEq)]
pub enum Arrival {
    /// The answer of a hook (of a tool in hand, a claim, a card, a panel) is kept for the next call of the same hook
    /// with the same input: the program refreshes the tool in hand and redraws what the workbench shows.
    Refresh,
    /// The asks of an action or a row event that answered after the frame stopped waiting: the program carries them
    /// out as it would have on time.
    Asks(Vec<BenchAsk>),
}

/// An answer of a plugin that came after the frame stopped waiting for it.
#[derive(Clone, Debug, PartialEq)]
pub struct PluginArrived {
    /// The plugin.
    pub plugin: PluginId,
    /// The call it answers.
    pub ticket: CallNumber,
    /// What it brings.
    pub brings: Arrival,
}

/// A late answer as the slot keeps it until the host is asked: the plugin is the slot's.
pub(crate) struct Arrived {
    /// The call it answers.
    pub(crate) ticket: CallNumber,
    /// What it brings.
    pub(crate) brings: Arrival,
}

/// What one plugin's calls share: the late answers waiting for the host to take them, and how many calls that went
/// late its worker is not done with yet.
pub(crate) struct Board {
    arrived: Mutex<Vec<Arrived>>,
    /// Signed: the worker may settle a call a moment before its asker has counted it late, and the two sum to none.
    behind: AtomicI64,
}

impl Board {
    /// A board with nothing arrived and nothing behind.
    pub(crate) fn new() -> Board {
        Board { arrived: Mutex::new(Vec::new()), behind: AtomicI64::new(0) }
    }

    /// Whether the worker is still busy with a call the frame stopped waiting for: a call queued now runs after it.
    pub(crate) fn thinking(&self) -> bool {
        self.behind.load(Ordering::Acquire) > 0
    }

    /// The late answers that arrived since the last time this was asked.
    pub(crate) fn take_arrived(&self) -> Vec<Arrived> {
        std::mem::take(&mut *self.arrived.lock().unwrap_or_else(PoisonError::into_inner))
    }

    fn push(&self, arrived: Arrived) {
        self.arrived.lock().unwrap_or_else(PoisonError::into_inner).push(arrived);
    }
}

/// The answer of a call: what the work answered, or the fault that ended it.
pub(crate) type Outcome<R> = Result<R, PluginFault>;

/// What a late outcome brings, for a call whose answer is not kept for a next call: `None` brings nothing.
pub(crate) type Handing<R> = fn(Outcome<R>) -> Option<Arrival>;

/// What becomes of an answer that comes after its asker stopped waiting.
pub(crate) enum Late<R> {
    /// It is kept for the asker's next call with the same input; the program is told to ask again.
    Kept,
    /// It is handed to the program in the event, and nothing is kept.
    Handed(Handing<R>),
}

/// How a wait for an answer ended.
pub(crate) enum Waited<R> {
    /// The answer came within the wait.
    Answered(Outcome<R>),
    /// It did not; it is still wanted.
    Late,
}

/// What dropping the asker's end does to a call not answered yet.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Dropped {
    /// It abandons the call: the asker moved on, the answer is stale.
    Abandons,
    /// It lets the call go on: its answer is handed on in the event when it comes.
    LetsGo,
}

/// The asker's end of a call.
pub(crate) struct Waiter<R> {
    ticket: Option<Ticket<Outcome<R>>>,
    board: Arc<Board>,
    dropped: Dropped,
}

impl<R> Waiter<R> {
    /// The answer, waiting for it at most `within`. A call that was already late is not waited for again: a frame
    /// that asks the same question each frame pays the budget once, not once a frame.
    pub(crate) fn wait(&mut self, within: Duration) -> Waited<R> {
        let Some(ticket) = self.ticket.as_mut() else { return Waited::Answered(Err(PluginFault::NoInstance)) };
        let was_late = ticket.is_late();
        let taken = if was_late { ticket.try_take() } else { ticket.wait(within) };
        match taken {
            Taken::Done(outcome) => Waited::Answered(outcome),
            Taken::Pending => {
                if !was_late {
                    self.board.behind.fetch_add(1, Ordering::AcqRel);
                }
                Waited::Late
            }
            // The worker is gone; an answer taken is never waited for again.
            Taken::Panicked | Taken::Dropped | Taken::Gone => Waited::Answered(Err(PluginFault::NoInstance)),
        }
    }

    /// Lets the call go on without its asker: its answer, late, is handed on in the event; nothing is abandoned.
    pub(crate) fn let_go(mut self) {
        self.dropped = Dropped::LetsGo;
    }
}

impl<R> Drop for Waiter<R> {
    fn drop(&mut self) {
        if let (Dropped::Abandons, Some(ticket)) = (self.dropped, self.ticket.take()) {
            ticket.abandon();
        }
    }
}

/// The worker's end of a call: written once. Dropped without an answer, the asker hears the worker is gone.
pub(crate) struct Reply<R> {
    end: Option<qymcad_threads::Reply<Outcome<R>>>,
    number: CallNumber,
    late: Late<R>,
    board: Arc<Board>,
}

impl<R> Reply<R> {
    /// Whether the asker moved on: the call is then not run at all.
    pub(crate) fn abandoned(&self) -> bool {
        self.end.as_ref().is_none_or(qymcad_threads::Reply::abandoned)
    }

    /// The worker is done with the call: answered, dropped unrun, or lost. Settled before its arrival is pushed, so a
    /// frame that hears the arrival finds the worker free of it.
    fn settle(&self, reply: &qymcad_threads::Reply<Outcome<R>>) {
        if reply.went_late() {
            self.board.behind.fetch_sub(1, Ordering::AcqRel);
        }
    }

    /// Writes the answer. Awaited, it wakes the asker; late, it is kept or handed on and told as arrived; abandoned,
    /// it is dropped.
    pub(crate) fn answer(mut self, outcome: Outcome<R>) {
        let Some(reply) = self.end.take() else { return };
        self.settle(&reply);
        let if_late = match self.late {
            Late::Kept => IfLate::Kept,
            Late::Handed(_) => IfLate::HandedBack,
        };
        let brings = match (reply.deliver(outcome, if_late), &self.late) {
            (Delivered::KeptLate, _) => Some(Arrival::Refresh),
            (Delivered::HandedBack(outcome), Late::Handed(hand)) => hand(outcome),
            (Delivered::HandedBack(_), Late::Kept) | (Delivered::OnTime | Delivered::Unwanted, _) => None,
        };
        if let Some(brings) = brings {
            self.board.push(Arrived { ticket: self.number, brings });
        }
    }
}

impl<R> Drop for Reply<R> {
    fn drop(&mut self) {
        if let Some(reply) = self.end.take() {
            self.settle(&reply);
        }
    }
}

/// The two ends of one call.
pub(crate) struct Pair<R> {
    /// The asker's.
    pub(crate) waiter: Waiter<R>,
    /// The worker's.
    pub(crate) reply: Reply<R>,
}

/// A call numbered `number`, awaited; a late answer of it goes as `late` says, its arrival and its count behind onto
/// `board`.
pub(crate) fn pair<R>(number: CallNumber, late: Late<R>, board: Arc<Board>) -> Pair<R> {
    let call = qymcad_threads::call();
    Pair {
        waiter: Waiter { ticket: Some(call.ticket), board: Arc::clone(&board), dropped: Dropped::Abandons },
        reply: Reply { end: Some(call.reply), number, late, board },
    }
}

/// What a call answered the frame: the answer, or that the plugin is still thinking.
pub(crate) enum Heard<R> {
    /// The answer, within the budget.
    Now(Outcome<R>),
    /// Not within the budget. `last` is the last answer the lane heard on time, for a hook that keeps showing it
    /// while it thinks (the derived state of a tool).
    Thinking {
        /// The last answer heard.
        last: Option<R>,
    },
}

/// Whether a lane keeps its last answer for the frames its next answer is late.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Recall {
    /// It does: the tool keeps showing its last derived state.
    Last,
    /// It does not.
    Nothing,
}

/// The call awaited in a lane and the input it was asked for.
pub(crate) type Asked<K, R> = qymcad_threads::Asked<K, Waiter<R>>;

/// One hook of one tool or workbench, as the frame asks it: the call awaited ([`qymcad_threads::Lane`]) and the last
/// answer heard.
pub(crate) struct Lane<K, R> {
    recall: Recall,
    calls: qymcad_threads::Lane<K, Waiter<R>>,
    last: Mutex<Option<R>>,
}

impl<K: PartialEq, R: Clone> Lane<K, R> {
    /// An empty lane.
    pub(crate) fn new(recall: Recall) -> Lane<K, R> {
        Lane { recall, calls: qymcad_threads::Lane::new(), last: Mutex::new(None) }
    }

    /// The call awaited for `input`, when the lane awaits one for it; the call awaited for another input is dropped,
    /// which abandons it.
    pub(crate) fn take_same(&self, input: &K) -> Option<Asked<K, R>> {
        match self.calls.take_same(input) {
            InLane::Same(asked) => Some(asked),
            InLane::Other(stale) => {
                drop(stale);
                None
            }
            InLane::Empty => None,
        }
    }

    /// The call heard on time: its answer is the last heard.
    pub(crate) fn heard(&self, answer: &R) {
        if self.recall == Recall::Last {
            *self.last.lock().unwrap_or_else(PoisonError::into_inner) = Some(answer.clone());
        }
    }

    /// The call is late: it stays awaited unless a newer call took the lane meanwhile. Answers the last heard.
    pub(crate) fn late(&self, asked: Asked<K, R>) -> Option<R> {
        drop(self.calls.keep(asked));
        self.last.lock().unwrap_or_else(PoisonError::into_inner).clone()
    }
}

/// The lanes of one hook asked for several things at once, one lane each: the cards or the panels of a workbench,
/// all drawn in one frame. One lane for them all would let each drop the call awaited for the other, so none of
/// them would ever be answered while the plugin thinks.
pub(crate) struct LaneSet<C, K, R> {
    recall: Recall,
    lanes: Mutex<BTreeMap<C, Arc<Lane<K, R>>>>,
}

impl<C: Ord + Clone, K: PartialEq, R: Clone> LaneSet<C, K, R> {
    /// No lane yet.
    pub(crate) fn new(recall: Recall) -> LaneSet<C, K, R> {
        LaneSet { recall, lanes: Mutex::new(BTreeMap::new()) }
    }

    /// The lane of `code`, made the first time it is asked. The codes are the plugin's registered cards or panels,
    /// so the set holds no more lanes than the plugin registered.
    pub(crate) fn lane(&self, code: &C) -> Arc<Lane<K, R>> {
        let mut lanes = self.lanes.lock().unwrap_or_else(PoisonError::into_inner);
        Arc::clone(lanes.entry(code.clone()).or_insert_with(|| Arc::new(Lane::new(self.recall))))
    }
}
