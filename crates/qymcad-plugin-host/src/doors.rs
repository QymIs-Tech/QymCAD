//! What the host reaches outside itself, and the frozen revision a plugin reads. The one job owned here: name every
//! door a plugin's calls end at - the document (its revisions, its checks, its edit door and its gestures), the words,
//! the network, the journal - as traits the program implements over its own owners, so the host holds no session,
//! no catalogue and no socket, and a check hands it fakes.
//!
//! A [`DocSnapshot`] is one revision of the document with the derived data of that same revision, behind `Arc`s: it
//! is `Send`, cheap to clone, and every answer of one snapshot agrees with every other whatever the person does
//! meanwhile.

use std::sync::Arc;

use qymcad_doc::{AnyId, DocRev, DocState, DocView, Document, Id, OpName, Refusal, SketchRec, ValueInput, ValueKey};
use qymcad_ops::{ContextPath, OpRequest};
use qymcad_phrase::{Key, LanguageCode, MessageKey, Phrase, PluginId};
use qymcad_rebuild::Derived;
use qymcad_select::Picked;

/// One revision of the document and the derived data of the same revision, frozen.
#[derive(Clone)]
pub struct DocSnapshot {
    state: DocState,
    derived: Option<Arc<Derived>>,
}

impl DocSnapshot {
    /// The snapshot of `state` with `derived`, kept only when it was derived from that very revision and whole:
    /// derived data of another revision, or of this one with nodes held for a sketch open ([`Derived::whole`]), is
    /// answered as not built yet, never as this revision's.
    #[must_use]
    pub fn of(state: DocState, derived: Arc<Derived>) -> DocSnapshot {
        let same = derived.for_doc() == Some(state.rev) && derived.whole();
        DocSnapshot { state, derived: same.then_some(derived) }
    }

    /// The snapshot of `state` before anything was derived from it.
    #[must_use]
    pub fn underived(state: DocState) -> DocSnapshot {
        DocSnapshot { state, derived: None }
    }

    /// The revision.
    #[must_use]
    pub fn rev(&self) -> DocRev {
        self.state.rev
    }

    /// The revision and what is computed once per revision.
    #[must_use]
    pub fn state(&self) -> &DocState {
        &self.state
    }

    /// The read view of the revision.
    #[must_use]
    pub fn view(&self) -> DocView<'_> {
        self.state.view()
    }

    /// The derived data of this revision, when it is built.
    #[must_use]
    pub fn derived(&self) -> Option<&Derived> {
        self.derived.as_deref()
    }
}

/// What a view handed to a plugin knows besides the document: the selection, the component path worked in and the
/// sketch open, as they stood when the event happened.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ViewContext {
    /// The selection.
    pub selection: Vec<Picked>,
    /// The component path worked in.
    pub path: ContextPath,
    /// The sketch open for editing.
    pub sketch: Option<Id<SketchRec>>,
}

/// What a step of the document landed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Landed {
    /// The revision the head is at after it.
    pub rev: DocRev,
    /// The records it made.
    pub made: Vec<AnyId>,
    /// The records it removed.
    pub removed: Vec<AnyId>,
}

/// One request run as one undo step.
#[derive(Clone, Debug, PartialEq)]
pub struct RunAsk {
    /// The name of the step: `From <plugin>: <what the plugin said>`.
    pub name: OpName,
    /// The request.
    pub request: OpRequest,
}

/// A step of a gesture of the document: the session's gesture door, for a plugin's step that holds several
/// requests ([`DocDoor::gesture`]).
#[derive(Clone, Debug, PartialEq)]
pub enum GestureMove {
    /// The gesture begins with this request, applied at once to the head; the step is named `name`.
    Begin(RunAsk),
    /// The whole request again, applied to the revision the gesture began on.
    Update(OpRequest),
    /// One undo step from where the gesture began to its last update.
    Finish,
    /// The gesture is dropped: the head is as it was when it began.
    Cancel,
}

/// The document, as the program's session gives it to plugins.
pub trait DocDoor: Send + Sync {
    /// The revision whose document `doc` is, with its derived data; the head when no revision the session holds
    /// has it. A hook reads the revision its event happened on through this.
    fn snapshot(&self, doc: &Document) -> DocSnapshot;

    /// The head revision, now.
    fn head(&self) -> DocSnapshot;

    /// What the person has selected, the path worked in and the sketch open, now.
    fn context(&self) -> ViewContext;

    /// Why `request` may not run against the head, or `None`: the operation's own check.
    fn check(&self, request: &OpRequest) -> Option<Refusal>;

    /// Why `input` may not be the value under `key`, or `None`: the document's own check of a value.
    fn check_value(&self, key: &ValueKey, input: &ValueInput) -> Option<Refusal>;

    /// Runs one request as one undo step: the session's edit door.
    ///
    /// # Errors
    ///
    /// The refusal of the operation; nothing changed.
    fn run(&self, ask: RunAsk) -> Result<Landed, Refusal>;

    /// One move of a gesture: the session's gesture door.
    ///
    /// # Errors
    ///
    /// The refusal of the request; the gesture stays where it was before the move.
    fn gesture(&self, step: GestureMove) -> Result<Landed, Refusal>;
}

/// The program's words: the keys of its catalogue a plugin may name, and, for a plugin granted
/// [`crate::Capability::Words`], phrases turned into text.
pub trait WordsDoor: Send + Sync {
    /// The key of the program's catalogue spelled `key`, when the catalogue has it. A plugin names the program's words
    /// by text; the program's keys are fixed when it is built, so the catalogue answers the one it holds.
    fn builtin(&self, key: &str) -> Option<Key>;

    /// The language words are said in.
    fn language(&self) -> LanguageCode;

    /// A phrase in the person's language.
    fn say(&self, phrase: &Phrase) -> String;

    /// Whether the catalogue holds `key` in English.
    fn has(&self, key: &MessageKey) -> bool;
}

/// The method of a request out.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum NetMethod {
    /// GET.
    Get,
    /// HEAD.
    Head,
    /// POST.
    Post,
    /// PUT.
    Put,
    /// PATCH.
    Patch,
    /// DELETE.
    Delete,
}

/// One header line.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NetHeader {
    /// Its name.
    pub name: String,
    /// Its value.
    pub value: String,
}

/// A request out, to an origin the manifest lists and the person allowed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NetRequest {
    /// The method.
    pub method: NetMethod,
    /// The absolute URL.
    pub url: String,
    /// The headers.
    pub headers: Vec<NetHeader>,
    /// The body.
    pub body: Vec<u8>,
}

/// The answer.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NetAnswer {
    /// The status.
    pub status: u16,
    /// The headers.
    pub headers: Vec<NetHeader>,
    /// The body.
    pub body: Vec<u8>,
}

/// Why a request out got no answer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NetFailure {
    /// The answer grew past the cap, in bytes.
    TooBig {
        /// The cap.
        bytes: u64,
    },
    /// No answer within the wait.
    TimedOut {
        /// The wait, in seconds.
        seconds: u32,
    },
    /// The connection or the TLS handshake failed.
    Failed,
}

/// The network, for a plugin granted [`crate::Capability::Net`]: the program's own client. The host has checked the
/// origin against the manifest and the person's decision before it asks; the client cuts an answer at
/// [`crate::NET_ANSWER_BYTES`] and waits at most [`crate::NET_WAIT_SECONDS`], with no cookies and no stored
/// credentials.
pub trait NetDoor: Send + Sync {
    /// Makes `request` and waits for its answer.
    ///
    /// # Errors
    ///
    /// Why no answer came.
    fn fetch(&self, request: &NetRequest) -> Result<NetAnswer, NetFailure>;
}

/// A program with no network client: every request fails.
#[derive(Clone, Copy, Debug, Default)]
pub struct NoNet;

impl NetDoor for NoNet {
    fn fetch(&self, _request: &NetRequest) -> Result<NetAnswer, NetFailure> {
        Err(NetFailure::Failed)
    }
}

/// How much a line of a plugin's journal matters.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum LogLevel {
    /// Trace.
    Trace,
    /// Debug.
    Debug,
    /// Info.
    Info,
    /// Warn.
    Warn,
    /// Error.
    Error,
}

/// One line a plugin wrote to the journal, stamped with the plugin.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PluginLine {
    /// The plugin.
    pub plugin: PluginId,
    /// How much it matters.
    pub level: LogLevel,
    /// The text, cut at [`crate::LINE_BYTES`].
    pub text: String,
    /// How many lines of this plugin were dropped before this one for going past the rate.
    pub dropped_before: u64,
}

/// The program's journal, for a plugin granted [`crate::Capability::Log`].
pub trait JournalDoor: Send + Sync {
    /// Writes one line.
    fn write(&self, line: PluginLine);
}

/// Every door a plugin's calls end at.
#[derive(Clone)]
pub struct Doors {
    /// The document.
    pub docs: Arc<dyn DocDoor>,
    /// The words.
    pub words: Arc<dyn WordsDoor>,
    /// The network.
    pub net: Arc<dyn NetDoor>,
    /// The journal.
    pub journal: Arc<dyn JournalDoor>,
}
