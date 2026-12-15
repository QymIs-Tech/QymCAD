//! The one door to the operating system around the program: open a file, show a folder, open a page, choose a file,
//! put up a message box.
//!
//! The program asks through the [`Os`] trait. The window's implementation lives with the window (it puts up the
//! system's file chooser); a run driven from outside uses [`Recording`], which starts nothing and puts up nothing, only
//! writes down what was asked and waits for the run to answer. Reported behaviour: a check that put up a real file
//! chooser hung on a machine without a desktop and popped a window up on a developer's; one that opened a folder
//! started a file manager.

use std::path::PathBuf;
use std::process::Command;
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Mutex, PoisonError};

use qymcad_phrase::{Arg, Notice, Phrase, key};

use crate::Refusal;

/// The system the program runs on.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Platform {
    /// Linux and the other free systems with a freedesktop session.
    Linux,
    /// Windows.
    Windows,
    /// macOS.
    Mac,
}

impl Platform {
    /// Every system the program is built for.
    pub const ALL: [Platform; 3] = [Platform::Linux, Platform::Windows, Platform::Mac];

    /// The system this build runs on.
    #[must_use]
    pub const fn current() -> Platform {
        if cfg!(target_os = "macos") {
            Platform::Mac
        } else if cfg!(target_os = "windows") {
            Platform::Windows
        } else {
            Platform::Linux
        }
    }
}

/// What the program asks the system to open.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum OsTarget {
    /// A file, in the program the system opens it with.
    File {
        /// The file.
        path: PathBuf,
    },
    /// A folder, in the file manager.
    Folder {
        /// The folder.
        path: PathBuf,
    },
    /// A web page, in the browser.
    Page {
        /// The address.
        url: String,
    },
}

/// A program of the system and its arguments.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OsCommand {
    /// The program.
    pub program: &'static str,
    /// Its arguments.
    pub args: Vec<String>,
}

/// The command that opens `target` on `platform`. On every system "open this with whatever is proper" is one command
/// that works out the rest for itself: `xdg-open` across freedesktop environments, `open` on macOS, `explorer` on
/// Windows.
#[must_use]
pub fn command_for(target: &OsTarget, platform: Platform) -> OsCommand {
    let arg = match target {
        OsTarget::File { path } | OsTarget::Folder { path } => path.display().to_string(),
        OsTarget::Page { url } => url.clone(),
    };
    let program = match platform {
        Platform::Linux => "xdg-open",
        Platform::Windows => "explorer",
        Platform::Mac => "open",
    };
    OsCommand { program, args: vec![arg] }
}

/// Start a command of the system and leave it running. For the window's own [`Os`]; a run driven from outside never
/// calls it.
///
/// # Errors
///
/// A refusal naming the program when it cannot be started (not installed, not allowed).
pub fn start_on_system(command: &OsCommand) -> Result<(), Refusal> {
    Command::new(command.program).args(&command.args).spawn().map(|_| ()).map_err(|_| {
        Refusal::new(Phrase::new(key!("home-os-start-failed")).with("program", Arg::Text(command.program.to_owned())))
    })
}

/// Which chooser of the system is asked for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Chooser {
    /// Choose an existing file.
    Open,
    /// Choose where to write.
    Save,
    /// Choose a folder to write several files into.
    Folder,
}

/// A group of file types a chooser offers, with its name for the person.
#[derive(Clone, Debug, PartialEq)]
pub struct FileFilter {
    /// The name of the group ("Documents").
    pub name: Phrase,
    /// The extensions, without the dot.
    pub extensions: Vec<String>,
}

/// A question for the system's file chooser.
#[derive(Clone, Debug, PartialEq)]
pub struct FileAsk {
    /// Open, save or a folder.
    pub chooser: Chooser,
    /// The folder it opens in; none leaves it to the system.
    pub folder: Option<PathBuf>,
    /// The file name offered in a save chooser.
    pub file_name: Option<String>,
    /// The groups of file types offered.
    pub filters: Vec<FileFilter>,
}

/// The answer of a file chooser.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Chosen {
    /// The person chose this file, or this folder of a chooser of a folder.
    Path(PathBuf),
    /// The person closed the chooser without choosing.
    Nothing,
}

/// The operating system as the program asks it.
pub trait Os: Send + Sync {
    /// Open a file, a folder or a page with what the system opens it with.
    ///
    /// # Errors
    ///
    /// A refusal when the system cannot start what opens it.
    fn open(&self, target: &OsTarget) -> Result<(), Refusal>;

    /// Put up a file chooser. The answer arrives on the returned channel when the person answers, so the frame never
    /// waits for it.
    fn choose(&self, ask: FileAsk) -> Receiver<Chosen>;

    /// Put up a message box of the system, for what must be said when the program's own window cannot say it (a
    /// failed start).
    fn tell(&self, message: Notice);
}

/// Whether an answer reached a chooser.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Answered {
    /// The chooser asked last got the answer.
    Sent,
    /// No chooser was waiting.
    NobodyAsked,
}

/// The system as a run driven from outside stands in for it: nothing is started and nothing is put up. What was asked
/// is written down, and a chooser waits for [`Recording::answer`].
#[derive(Debug, Default)]
pub struct Recording {
    state: Mutex<Record>,
}

/// What a recording holds.
#[derive(Debug, Default)]
struct Record {
    /// Everything asked to be opened, in order.
    opened: Vec<OsTarget>,
    /// Every chooser asked for, in order.
    asked: Vec<FileAsk>,
    /// Where the answer of the last chooser goes.
    waiting: Option<Sender<Chosen>>,
    /// Every message box, in order.
    told: Vec<Notice>,
}

impl Recording {
    /// A recording with nothing asked yet.
    #[must_use]
    pub fn new() -> Recording {
        Recording::default()
    }

    /// Everything asked to be opened so far.
    #[must_use]
    pub fn opened(&self) -> Vec<OsTarget> {
        self.lock(|record| record.opened.clone())
    }

    /// Every chooser asked for so far.
    #[must_use]
    pub fn asked(&self) -> Vec<FileAsk> {
        self.lock(|record| record.asked.clone())
    }

    /// Every message box put up so far.
    #[must_use]
    pub fn told(&self) -> Vec<Notice> {
        self.lock(|record| record.told.clone())
    }

    /// Answer the chooser asked last.
    #[must_use]
    pub fn answer(&self, chosen: Chosen) -> Answered {
        self.lock(|record| match record.waiting.take() {
            Some(sender) if sender.send(chosen).is_ok() => Answered::Sent,
            Some(_) | None => Answered::NobodyAsked,
        })
    }

    /// Work on the record. A panic while it was held leaves a record that is still whole (every change is one push),
    /// so a poisoned lock is taken over rather than refused.
    fn lock<R>(&self, work: impl FnOnce(&mut Record) -> R) -> R {
        let mut record = self.state.lock().unwrap_or_else(PoisonError::into_inner);
        work(&mut record)
    }
}

impl Os for Recording {
    fn open(&self, target: &OsTarget) -> Result<(), Refusal> {
        self.lock(|record| record.opened.push(target.clone()));
        Ok(())
    }

    fn choose(&self, ask: FileAsk) -> Receiver<Chosen> {
        let (sender, receiver) = mpsc::channel();
        self.lock(|record| {
            record.asked.push(ask);
            record.waiting = Some(sender);
        });
        receiver
    }

    fn tell(&self, message: Notice) {
        self.lock(|record| record.told.push(message));
    }
}
