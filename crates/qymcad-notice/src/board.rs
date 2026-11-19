//! The board: the one door every message to the person goes through, and what the status line, the rebuild line, the
//! faults window and the tests read from it.
//!
//! The frame opens a new event at each action of the person ([`NoticeBoard::new_event`]). Everything said until the
//! next one belongs to that event and is kept ordered by tone, heaviest first, so the status line - the first notice
//! of the latest event - is the heaviest thing said since the person last acted. A lower tone said later in the same
//! event stands behind it and never takes its place. An action that says nothing leaves the line as it stood: the
//! last words stay until new ones are said, as the released status line kept them (a click that selects nothing does
//! not wipe the refusal the person is reading).
//!
//! Reported behaviour: a warning that the autosave copy is newer than the file was overwritten on the very next line
//! by the information that the project is loaded, so the person never saw the warning.

use std::collections::VecDeque;

use qymcad_phrase::{Phrase, Tone, key};

use qymcad_rebuild::RebuildReport;

use crate::{Notice, Source};

/// How many notices the history keeps for the faults window; the oldest goes when one more is said. A long session
/// says a few notices per action, so this holds the last hundred or so actions, more than the window shows.
pub const HISTORY_LIMIT: usize = 256;

/// How many notices one event keeps. A loop that says a notice per item (a file of thousands of bodies, each refused)
/// would otherwise grow one event without bound; past this the lightest notice of the event goes, which is never the
/// one the status line shows.
const EVENT_LIMIT: usize = 64;

/// The number of an action of the person, counted from the start of the board. Notices of the history carry it, so
/// the faults window can group what one action said.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct EventNo {
    number: u64,
}

impl EventNo {
    /// The number.
    #[must_use]
    pub fn number(self) -> u64 {
        self.number
    }
}

/// Whether the tool said its own words of a step in the current action.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum StepSaid {
    /// Not yet.
    #[default]
    No,
    /// It did.
    Yes,
}

/// Which says the status line: the heaviest of the current action, or the rebuild that ended after it said anything.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum LineSays {
    /// The current action, or what stood before it.
    #[default]
    Action,
    /// The last rebuild: what it said stands until the person's next action says something, as the released line
    /// showed "Operations that did not build" after the rebuild until the next words.
    Rebuild,
}

/// A notice as the history keeps it: what was said, who said it and in which action of the person.
#[derive(Clone, Debug, PartialEq)]
pub struct Told {
    /// What was said.
    pub notice: Notice,
    /// Who said it.
    pub source: Source,
    /// The action it belongs to.
    pub event: EventNo,
}

/// The one door every message to the person goes through, and what it keeps.
#[derive(Clone, Debug, Default)]
pub struct NoticeBoard {
    /// The current action of the person.
    event: EventNo,
    /// What was said in the current action except by the rebuild, heaviest first; among notices of one tone the latest
    /// first.
    frame: Vec<Notice>,
    /// What the status line showed when the current action began: it stands until the current action says something.
    standing: Option<Notice>,
    /// The document's word of the step made in the current action ("Done: Move"), while it stands in [`Self::frame`]:
    /// the tool's own words of the step ([`Source::Step`]) take its place.
    step_done: Option<Notice>,
    /// Whether the tool said its own words of a step in the current action: a word of the document's said after them
    /// goes to the history alone.
    step_said: StepSaid,
    /// What the last rebuild said; it stays until the next rebuild says something.
    rebuild: Option<Notice>,
    /// Whether the status line shows the rebuild's words or the action's.
    line: LineSays,
    /// Everything said, the oldest first, at most [`HISTORY_LIMIT`].
    history: VecDeque<Told>,
    /// How many notices were ever said, the ones the history let go counted too.
    told: u64,
    /// [`Self::told`] when the last rebuild ended: nothing was said since while the two are equal.
    told_at_rebuild: u64,
}

impl NoticeBoard {
    /// An empty board in its first event.
    #[must_use]
    pub fn new() -> NoticeBoard {
        NoticeBoard::default()
    }

    /// Tells the person something: the only way to do it outside a field. A notice of the rebuild becomes the rebuild
    /// line; any other joins the current event in its place by tone. Every notice enters the history.
    pub fn say(&mut self, notice: Notice, source: Source) {
        if self.history.len() >= HISTORY_LIMIT {
            self.history.pop_front();
        }
        self.history.push_back(Told { notice: notice.clone(), source, event: self.event });
        self.told = self.told.saturating_add(1);
        match source {
            Source::Rebuild => {
                self.rebuild = Some(notice);
                self.line = LineSays::Rebuild;
            }
            Source::Document | Source::Tool | Source::File | Source::Window | Source::Program | Source::Step => {
                self.line = LineSays::Action;
                if source == Source::Step
                    && let Some(done) = self.step_done.take()
                    && let Some(at) = self.frame.iter().position(|said| *said == done)
                {
                    self.frame.remove(at);
                }
                let document_done = source == Source::Document && notice.tone == Tone::Done;
                if document_done && self.step_said == StepSaid::Yes {
                    return;
                }
                if document_done {
                    self.step_done = Some(notice.clone());
                }
                if source == Source::Step {
                    self.step_said = StepSaid::Yes;
                }
                let place = self.frame.iter().position(|said| said.tone <= notice.tone).unwrap_or(self.frame.len());
                self.frame.insert(place, notice);
                self.frame.truncate(EVENT_LIMIT);
            }
        }
    }

    /// Says how a rebuild ended: the notice [`crate::rebuild_said`] makes of `report`, as the rebuild line; for a
    /// rebuild that built something and has nothing to say, "Done" on the line when nothing but the rebuild itself
    /// spoke since the last rebuild ended, as the released line read "Done" after a rebuild no words of an operation
    /// stood before. The words of an operation the rebuild ran for stay on the line, and a run that built nothing (the
    /// first of a new document, bodies read from a file) says nothing. "Done" is the line's and not a thing told: the
    /// history does not keep it.
    pub fn rebuild_ended(&mut self, report: &RebuildReport) {
        let only_rebuild = self.told_since(self.told_at_rebuild).all(|told| told.source == Source::Rebuild);
        match crate::rebuild_said(report) {
            Some(notice) => self.say(notice, Source::Rebuild),
            None if only_rebuild && report.built > 0 => {
                self.rebuild = Some(Notice { tone: Tone::Done, phrase: Phrase::new(key!("io-ready")) });
                self.line = LineSays::Rebuild;
            }
            None => {}
        }
        self.told_at_rebuild = self.told;
    }

    /// Starts a new event: called by the frame at each action of the person. What the previous action said leaves the
    /// event; the status line keeps showing it until the new action says something. The rebuild line and the history
    /// stay.
    pub fn new_event(&mut self) {
        self.event = EventNo { number: self.event.number.saturating_add(1) };
        if let Some(shown) = self.frame.first() {
            self.standing = Some(shown.clone());
        }
        self.frame.clear();
        self.step_done = None;
        self.step_said = StepSaid::No;
    }

    /// The status line: what the last rebuild said, when it ended after anything else was said; else the heaviest
    /// notice of the latest event, the latest of them when several weigh the same; when the latest event said nothing,
    /// what the line showed before it; `None` when nothing was ever said.
    #[must_use]
    pub fn status(&self) -> Option<&Notice> {
        match self.line {
            LineSays::Rebuild => self.rebuild.as_ref(),
            LineSays::Action => self.frame.first().or(self.standing.as_ref()),
        }
    }

    /// The rebuild line: what the last rebuild said, whichever event it ended in.
    #[must_use]
    pub fn rebuild_line(&self) -> Option<&Notice> {
        self.rebuild.as_ref()
    }

    /// Everything said in the latest event except by the rebuild, heaviest first: what a test reads, by key and tone.
    #[must_use]
    pub fn last_event(&self) -> &[Notice] {
        &self.frame
    }

    /// The current event.
    #[must_use]
    pub fn event(&self) -> EventNo {
        self.event
    }

    /// Everything said, the oldest first, at most [`HISTORY_LIMIT`] notices.
    pub fn history(&self) -> impl Iterator<Item = &Told> {
        self.history.iter()
    }

    /// How many notices were ever said on this board, the ones the history let go counted too: a reader that remembers
    /// the count finds what was said since in [`NoticeBoard::told_since`].
    #[must_use]
    pub fn told(&self) -> u64 {
        self.told
    }

    /// What was said after the board had told `count` notices, the oldest first; what the history let go is not there.
    pub fn told_since(&self, count: u64) -> impl Iterator<Item = &Told> {
        let new = usize::try_from(self.told.saturating_sub(count)).unwrap_or(usize::MAX);
        self.history.iter().skip(self.history.len().saturating_sub(new))
    }
}
