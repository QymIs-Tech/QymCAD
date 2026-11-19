//! What the host of tools and the command registry say themselves, as typed causes with their phrase and tone. The
//! one job owned here: every word of the frame that is not a refusal of an operation has one cause, one key and one
//! tone, so no call site picks a tone.

use qymcad_doc::{Refusal, RefusalCode, RefusalPlace};
use qymcad_notice::Notice;
use qymcad_phrase::{Arg, Phrase, Said, Tone, key};

/// What the frame says of itself.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum HostSaid {
    /// A pick no shown slot of the tool takes.
    PickNotTaken,
    /// A slot that holds as many values as it takes.
    SlotFull { count: usize },
    /// A number typed for a value a slot does not hold.
    NoSuchItem { count: usize },
    /// Enter while a field waits for a value.
    WantsValue { caption: Phrase },
    /// What a slot of the tool held is gone from the document (undo took it away): the picks were let go, and this is
    /// what to pick now.
    PicksGone { ask: Phrase },
    /// Enter on a tool that makes nothing (a measure).
    NothingToApply,
    /// An Apply that changed nothing.
    NothingChanged,
    /// An Apply while a document is being opened.
    SessionBusy,
    /// A step asked while Apply is running.
    Applying,
    /// A tool asked for that the registry does not hold.
    NotRegistered,
    /// A draft of a kind the tool's spec does not declare: a fault of the tool.
    ProductMismatch,
    /// An event naming a key the tool's spec does not declare: a fault of the caller.
    UnknownKey { key: String },
    /// A request on a section with no add-on section door behind it.
    NoSection,
    /// A command the registry does not hold.
    CommandUnknown,
    /// A command of a sketch outside an open sketch.
    NeedsSketch,
    /// A command of a part outside a part.
    NeedsPart,
    /// A command of an assembly outside an assembly.
    NeedsAssembly,
    /// A command that acts on the selection with nothing it takes selected.
    NeedsPick,
    /// An action of a workbench that is not on.
    BenchOff,
    /// The key of a button pressed while no tool in hand shows that button.
    PressWithoutTool,
    /// Enter while the trial build of a tool's value runs: nothing is applied until the body answers.
    Checking,
}

impl Said for HostSaid {
    fn phrase(&self) -> Phrase {
        match self {
            HostSaid::PickNotTaken => Phrase::new(key!("tool-pick-not-taken")),
            HostSaid::SlotFull { count } => Phrase::new(key!("tool-slot-full")).with("count", Arg::count(*count)),
            HostSaid::NoSuchItem { count } => Phrase::new(key!("tool-no-such-item")).with("count", Arg::count(*count)),
            HostSaid::WantsValue { caption } => {
                Phrase::new(key!("tool-wants-value")).with("field", Arg::Phrase(Box::new(caption.clone())))
            }
            HostSaid::PicksGone { ask } => {
                Phrase::new(key!("cmd-picks-gone")).with("ask", Arg::Phrase(Box::new(ask.clone())))
            }
            HostSaid::NothingToApply => Phrase::new(key!("tool-nothing-to-apply")),
            HostSaid::NothingChanged => Phrase::new(key!("tool-nothing-changed")),
            HostSaid::SessionBusy => Phrase::new(key!("tool-session-busy")),
            HostSaid::Applying => Phrase::new(key!("tool-applying")),
            HostSaid::NotRegistered => Phrase::new(key!("tool-not-registered")),
            HostSaid::ProductMismatch => Phrase::new(key!("tool-product-mismatch")),
            HostSaid::UnknownKey { key } => Phrase::new(key!("tool-unknown-key")).with("key", Arg::Text(key.clone())),
            HostSaid::NoSection => Phrase::new(key!("tool-no-section")),
            HostSaid::CommandUnknown => Phrase::new(key!("cmd-unknown")),
            HostSaid::NeedsSketch => Phrase::new(key!("cmd-needs-sketch")),
            HostSaid::NeedsPart => Phrase::new(key!("cmd-needs-part")),
            HostSaid::NeedsAssembly => Phrase::new(key!("cmd-needs-assembly")),
            HostSaid::NeedsPick => Phrase::new(key!("cmd-needs-pick")),
            HostSaid::BenchOff => Phrase::new(key!("cmd-bench-off")),
            HostSaid::PressWithoutTool => Phrase::new(key!("cmd-press-without-tool")),
            HostSaid::Checking => Phrase::new(key!("cmd-trial-checking")),
        }
    }

    fn tone(&self) -> Tone {
        match self {
            HostSaid::PickNotTaken
            | HostSaid::SlotFull { .. }
            | HostSaid::NoSuchItem { .. }
            | HostSaid::WantsValue { .. }
            | HostSaid::PicksGone { .. }
            | HostSaid::NeedsSketch
            | HostSaid::NeedsPart
            | HostSaid::NeedsAssembly
            | HostSaid::NeedsPick
            | HostSaid::PressWithoutTool => Tone::Refusal,
            HostSaid::NothingToApply
            | HostSaid::NothingChanged
            | HostSaid::SessionBusy
            | HostSaid::Applying
            | HostSaid::Checking => Tone::Info,
            HostSaid::NotRegistered
            | HostSaid::ProductMismatch
            | HostSaid::UnknownKey { .. }
            | HostSaid::NoSection
            | HostSaid::CommandUnknown
            | HostSaid::BenchOff => Tone::Error,
        }
    }
}

/// A refusal of the tool as a whole with this cause.
pub(crate) fn refusal(cause: &HostSaid) -> Refusal {
    Refusal { cause: RefusalCode::Said(Notice::of(cause)), at: RefusalPlace::Whole }
}

/// The notice of this cause.
pub(crate) fn notice(cause: &HostSaid) -> Notice {
    Notice::of(cause)
}
