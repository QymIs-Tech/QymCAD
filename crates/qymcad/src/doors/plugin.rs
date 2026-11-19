//! THE DOORS A PLUGIN'S CALLS END AT, over the program's own owners: the document ([`DocDoor`]) over the session, the
//! words ([`WordsDoor`]) over the catalogue, the journal ([`JournalDoor`]).
//!
//! A plugin calls from a worker thread of its own, and the session lives on the window's thread. So the document door
//! is a MAILBOX: what reads a revision answers at once from the copy of the shown and head states the frame leaves
//! there each frame; what checks against the derived facts or changes the document is posted as a letter, answered by
//! the window in the prologue of its next frame ([`Mailbox::serve`]), and waited for at most [`DOOR_WAIT`]. The window
//! never waits on a plugin for longer than the plugin host's frame deadline, so the two never wait on each other.

use std::collections::BTreeMap;
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender, SyncSender};
use std::sync::{Mutex, PoisonError};
use std::time::Duration;

use qymcad_doc::{DocState, Document, Refusal, RefusalCode, RefusalPlace, ValueInput, ValueKey};
use qymcad_ops::{ContextPath, OpDoor, OpRequest, OpsSettle};
use qymcad_phrase::{Key, LanguageCode, MessageKey, Notice, Phrase};
use qymcad_plugin_host::{
    DocDoor, DocSnapshot, GestureMove, JournalDoor, Landed, PluginLine, RunAsk, ViewContext, WordsDoor,
};
use qymcad_session::{GestureStep, OpOutcome, Session};
use qymcad_threads::ThreadBudget;
use qymcad_words::Words;

use crate::said::AppSaid;

/// How long a plugin's thread waits for the window to answer a letter: a frame at 10 frames a second, twenty times
/// over. A window that does not draw for two seconds is stuck, and the plugin is told so instead of waiting with it.
const DOOR_WAIT: Duration = Duration::from_secs(2);

/// What the frame leaves in the mailbox for the reads that need no answer of the window.
struct Copied {
    /// The revision shown.
    shown: DocState,
    /// The head revision.
    head: DocState,
    /// Where the person stands.
    context: ViewContext,
}

/// A request a plugin's thread posts for the window to answer.
enum Letter {
    /// A request checked with the real derived facts and trials.
    Check { request: Box<OpRequest>, reply: SyncSender<Option<Refusal>> },
    /// A request run as one step of the history.
    Run { request: Box<OpRequest>, reply: SyncSender<Result<Landed, Refusal>> },
    /// A step of a held edit.
    Gesture { step: Box<GestureMove>, reply: SyncSender<Result<Landed, Refusal>> },
}

/// THE MAILBOX between the plugins' threads and the window.
pub(crate) struct Mailbox {
    copied: Mutex<Copied>,
    post: Mutex<Sender<Letter>>,
    letters: Mutex<Receiver<Letter>>,
    /// The settle whose specs a value is checked against: the program's own, on the program's thread budget.
    specs: OpsSettle,
    /// What wakes the window when a letter is posted, so a window idle between events answers it.
    wake: Mutex<Option<egui::Context>>,
}

impl Mailbox {
    /// A mailbox holding the revisions of `session` as they stand; values are checked by the specs of the settle on
    /// `threads`.
    pub(crate) fn new(session: &Session, threads: ThreadBudget) -> Mailbox {
        let (post, letters) = mpsc::channel();
        let read = session.read();
        let copied = Copied {
            shown: read.state().clone(),
            head: read.head().clone(),
            context: ViewContext { selection: Vec::new(), path: ContextPath::root(), sketch: None },
        };
        Mailbox {
            copied: Mutex::new(copied),
            post: Mutex::new(post),
            letters: Mutex::new(letters),
            specs: OpsSettle::new(threads),
            wake: Mutex::new(None),
        }
    }

    /// The toolkit context that is asked to draw a frame when a letter comes.
    pub(crate) fn wake_with(&self, ctx: &egui::Context) {
        *self.wake.lock().unwrap_or_else(PoisonError::into_inner) = Some(ctx.clone());
    }

    /// THE FRAME'S PART: leave the revisions and the context of this frame, then answer every letter posted since the
    /// last frame through the session's doors.
    pub(crate) fn serve(&self, session: &mut Session, context: ViewContext) {
        {
            let read = session.read();
            let mut copied = self.copied.lock().unwrap_or_else(PoisonError::into_inner);
            copied.shown = read.state().clone();
            copied.head = read.head().clone();
            copied.context = context;
        }
        let letters: Vec<Letter> = {
            let inbox = self.letters.lock().unwrap_or_else(PoisonError::into_inner);
            inbox.try_iter().collect()
        };
        for letter in letters {
            match letter {
                Letter::Check { request, reply } => {
                    let _sent = reply.send(session.check(&request));
                }
                Letter::Run { request, reply } => {
                    let outcome = session.run(&request);
                    let _sent = reply.send(landed(session, outcome));
                }
                Letter::Gesture { step, reply } => {
                    let step = match *step {
                        GestureMove::Begin(ask) => GestureStep::Begin(ask.request),
                        GestureMove::Update(request) => GestureStep::Update(request),
                        GestureMove::Finish => GestureStep::Finish,
                        GestureMove::Cancel => GestureStep::Cancel,
                    };
                    let outcome = session.gesture(step);
                    let _sent = reply.send(landed(session, outcome));
                }
            }
        }
    }

    fn post<T>(&self, letter: impl FnOnce(SyncSender<T>) -> Letter) -> Result<T, Refusal> {
        let (reply, answer) = mpsc::sync_channel(1);
        let sent = self.post.lock().unwrap_or_else(PoisonError::into_inner).send(letter(reply));
        if sent.is_err() {
            return Err(timed_out());
        }
        if let Some(ctx) = self.wake.lock().unwrap_or_else(PoisonError::into_inner).as_ref() {
            ctx.request_repaint();
        }
        answer.recv_timeout(DOOR_WAIT).map_err(|why| match why {
            RecvTimeoutError::Timeout | RecvTimeoutError::Disconnected => timed_out(),
        })
    }

    fn copied<T>(&self, read: impl FnOnce(&Copied) -> T) -> T {
        read(&self.copied.lock().unwrap_or_else(PoisonError::into_inner))
    }
}

/// The refusal of a letter the window did not answer in time.
fn timed_out() -> Refusal {
    Refusal { cause: RefusalCode::Said(Notice::of(&AppSaid::DocDoorTimedOut)), at: RefusalPlace::Whole }
}

/// A step of the session as a plugin is told it.
fn landed(session: &Session, outcome: OpOutcome) -> Result<Landed, Refusal> {
    let rev = session.read().head().rev;
    match outcome {
        OpOutcome::Done { name: _, made } => Ok(Landed { rev, made, removed: Vec::new() }),
        OpOutcome::Unchanged | OpOutcome::Pending => Ok(Landed { rev, made: Vec::new(), removed: Vec::new() }),
        OpOutcome::Refused(refusal) => Err(refusal),
        OpOutcome::Busy => Err(timed_out()),
    }
}

/// THE DOCUMENT DOOR of the plugins, over the mailbox.
pub(crate) struct PluginDocs {
    mailbox: std::sync::Arc<Mailbox>,
}

impl PluginDocs {
    /// The door over `mailbox`.
    pub(crate) fn new(mailbox: std::sync::Arc<Mailbox>) -> PluginDocs {
        PluginDocs { mailbox }
    }
}

impl DocDoor for PluginDocs {
    fn snapshot(&self, doc: &Document) -> DocSnapshot {
        self.mailbox.copied(|copied| {
            // The revision whose document is the one asked for; a document of neither is an older revision the
            // plugin kept, and the head is what it can read now.
            let state = if std::ptr::eq(copied.shown.doc.as_ref(), doc) { &copied.shown } else { &copied.head };
            DocSnapshot::underived(state.clone())
        })
    }

    fn head(&self) -> DocSnapshot {
        self.mailbox.copied(|copied| DocSnapshot::underived(copied.head.clone()))
    }

    fn context(&self) -> ViewContext {
        self.mailbox.copied(|copied| copied.context.clone())
    }

    fn check(&self, request: &OpRequest) -> Option<Refusal> {
        let request = Box::new(request.clone());
        self.mailbox.post(|reply| Letter::Check { request, reply }).unwrap_or_else(Some)
    }

    fn check_value(&self, key: &ValueKey, input: &ValueInput) -> Option<Refusal> {
        let head = self.mailbox.copied(|copied| copied.head.clone());
        qymcad_ops::value_checked(head.view(), key, input, &self.mailbox.specs).err()
    }

    fn run(&self, ask: RunAsk) -> Result<Landed, Refusal> {
        let request = Box::new(ask.request);
        self.mailbox.post(|reply| Letter::Run { request, reply })?
    }

    fn gesture(&self, step: GestureMove) -> Result<Landed, Refusal> {
        self.mailbox.post(|reply| Letter::Gesture { step: Box::new(step), reply })?
    }
}

/// THE WORDS DOOR of the plugins, over the catalogue.
pub(crate) struct PluginWords {
    words: Mutex<Words>,
    /// The keys of the English catalogue, each kept for the life of the program: a plugin names a key by text, and a
    /// key of the program is a `'static` spelling. The catalogue is fixed when the program is built, so this is the
    /// one copy, made once.
    keys: BTreeMap<String, Key>,
}

impl PluginWords {
    /// The door over `words`.
    pub(crate) fn new(words: Words) -> PluginWords {
        let keys = words
            .catalogue()
            .entries(&LanguageCode::english())
            .iter()
            .map(|entry| {
                let kept: &'static str = Box::leak(entry.key.clone().into_boxed_str());
                (entry.key.clone(), Key::new(kept))
            })
            .collect();
        PluginWords { words: Mutex::new(words), keys }
    }

    /// The words change with the language of the program.
    pub(crate) fn speak(&self, words: Words) {
        *self.words.lock().unwrap_or_else(PoisonError::into_inner) = words;
    }
}

impl WordsDoor for PluginWords {
    fn builtin(&self, key: &str) -> Option<Key> {
        self.keys.get(key).copied()
    }

    fn language(&self) -> LanguageCode {
        self.words.lock().unwrap_or_else(PoisonError::into_inner).language().clone()
    }

    fn say(&self, phrase: &Phrase) -> String {
        self.words.lock().unwrap_or_else(PoisonError::into_inner).say(phrase)
    }

    fn has(&self, key: &MessageKey) -> bool {
        let words = self.words.lock().unwrap_or_else(PoisonError::into_inner);
        let english = LanguageCode::english();
        match key {
            MessageKey::Builtin(key) => self.keys.contains_key(key.as_str()),
            MessageKey::Plugin(key) => words.say_in(&english, &Phrase::of_plugin(key.clone())).is_some(),
        }
    }
}

/// THE JOURNAL DOOR of the plugins. The run journal has no event for a line of a plugin, so a line is let go here;
/// the plugin host already counts what it drops.
pub(crate) struct PluginJournal;

impl JournalDoor for PluginJournal {
    fn write(&self, line: PluginLine) {
        drop(line);
    }
}
