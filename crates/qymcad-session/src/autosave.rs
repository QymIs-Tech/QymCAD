//! The autosave of the open document and the offers of recovery.
//!
//! The committed head is written as a bundle beside the file the document belongs to, `<name>.autosave.qcad`, as the
//! released program wrote it; a document never saved writes it into the run's own folder,
//! `Home::folder(Autosave)/<run id>/document.qcad`. Every run keeps a manifest (`manifest.ron`) in its folder naming the
//! run, the file the document belongs to (none for a document never saved), where the autosave was written, the key of
//! the revision written and when. Reported behaviour: every running copy of the program autosaved its unnamed document
//! into one fixed file in the system's temporary folder, each overwrote the others, and a reboot cleared it.
//!
//! A save, a discard and a clean end remove the folder and the autosave its manifest names; a crash leaves them. What is left in another run's folder is
//! therefore work a run did not end cleanly with, and it is offered back as a dialog: at the start of the program, and
//! when the file it belongs to is opened while the autosave is newer than the file. Reported behaviour: the warning
//! that an autosave was newer than the file was written on the status line and overwritten on the next line by the
//! information that the project was loaded, so the person never saw it.
//!
//! A folder of a run that is still going - another window of the program - holds that run's work, not work left: it
//! is not offered. Which runs are alive is told by the program ([`RunsSeen`]) from the lock every run holds beside its
//! journal while its process runs ([`qymcad_diag::RunJournals`]).
//!
//! The disk is touched only inside jobs; this module holds the rules and the paths.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant, UNIX_EPOCH};

use qymcad_diag::RunLife;
use qymcad_doc::DocKey;
use qymcad_home::{Folder, Home, RunId, UnixSecs};
use qymcad_settings::AutosaveEvery;
use serde::{Deserialize, Serialize};

/// The name of the autosaved bundle inside a run's folder.
const DOCUMENT_FILE: &str = "document.qcad";

/// The name of the manifest inside a run's folder.
const MANIFEST_FILE: &str = "manifest.ron";

/// The folder of a run's autosave.
pub(crate) fn run_folder(home: &Home, run: &RunId) -> PathBuf {
    home.folder(Folder::Autosave).join(run.as_str())
}

/// The bundle of an autosave folder.
pub(crate) fn document_in(folder: &Path) -> PathBuf {
    folder.join(DOCUMENT_FILE)
}

/// The suffix of an autosave written beside its file, in place of the file's extension.
const BESIDE_SUFFIX: &str = ".autosave.qcad";

/// THE AUTOSAVE BESIDE A FILE: `<name>.autosave.qcad` in the file's folder, made from the file's stem. Reported
/// behaviour: `format!("{path}.autosave.qcad")` wrote the extension twice, `Filter-v2.qcad.autosave.qcad`.
#[must_use]
pub fn beside(document: &Path) -> PathBuf {
    let mut name = document.with_extension("").into_os_string();
    name.push(BESIDE_SUFFIX);
    PathBuf::from(name)
}

/// Where the autosave of a document is written: beside its file, or in the run's folder for a document never saved.
pub(crate) fn autosave_file(home: &Home, run: &RunId, document: Option<&Path>) -> PathBuf {
    document.map_or_else(|| document_in(&run_folder(home, run)), beside)
}

/// The manifest of an autosave folder.
pub(crate) fn manifest_in(folder: &Path) -> PathBuf {
    folder.join(MANIFEST_FILE)
}

/// What an autosave folder says about the work in it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AutosaveManifest {
    /// The run that wrote it, as its folder is named.
    pub run: String,
    /// The file the document belongs to; `None` for a document never saved.
    pub document: Option<PathBuf>,
    /// Where the autosave was written: beside the file, or in the run's folder.
    pub autosave: PathBuf,
    /// The key of the revision written.
    pub key: DocKey,
    /// When it was written.
    pub written: UnixSecs,
}

/// The manifest as the file holds it: the key as 32 hexadecimal digits, which every reader of the format takes.
#[derive(Serialize, Deserialize)]
struct ManifestFile {
    run: String,
    document: Option<PathBuf>,
    autosave: PathBuf,
    key: String,
    written: UnixSecs,
}

impl AutosaveManifest {
    /// The text of the manifest file.
    ///
    /// # Errors
    ///
    /// The serialiser's error, which a manifest of these fields never meets.
    pub(crate) fn to_text(&self) -> Result<String, ron::Error> {
        let file = ManifestFile {
            run: self.run.clone(),
            document: self.document.clone(),
            autosave: self.autosave.clone(),
            key: format!("{:032x}", self.key.bits()),
            written: self.written,
        };
        ron::to_string(&file)
    }

    /// The manifest read from the text of a manifest file; `None` when the text is not a manifest.
    #[must_use]
    pub fn of_text(text: &str) -> Option<AutosaveManifest> {
        let file: ManifestFile = ron::from_str(text).ok()?;
        let bits = u128::from_str_radix(&file.key, 16).ok()?;
        Some(AutosaveManifest {
            run: file.run,
            document: file.document,
            autosave: file.autosave,
            key: DocKey::from_bits(bits),
            written: file.written,
        })
    }
}

/// Which runs of the program are alive: told by the program from the journals and the locks of its runs, so the
/// session neither reads a journal nor tries a lock. The answer is the diagnostics' own [`RunLife`]: an alive run's
/// autosave is its own work in progress and is not offered.
pub trait RunsSeen: Send + Sync {
    /// Whether the run named `run` (its autosave folder's name) is alive.
    fn seen(&self, run: &str) -> RunLife;
}

/// The locks of the runs tell which are alive: a run is alive exactly while its lock is held, whatever its journal
/// says, and the system lets the lock go when the process ends in any way. What the program hands the session, made of
/// the program's home.
impl RunsSeen for qymcad_diag::RunJournals {
    fn seen(&self, run: &str) -> RunLife {
        self.life(run)
    }
}

/// Every other run taken as ended: for a check that runs one session at a time.
#[derive(Clone, Copy, Debug, Default)]
pub struct NoRunsSeen;

impl RunsSeen for NoRunsSeen {
    fn seen(&self, _run: &str) -> RunLife {
        RunLife::Over
    }
}

/// Work left in an autosave folder, offered back to the person.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RecoveryOffer {
    /// The folder.
    pub folder: PathBuf,
    /// What its manifest says.
    pub manifest: AutosaveManifest,
}

impl RecoveryOffer {
    /// The autosaved bundle: where its manifest says it was written.
    #[must_use]
    pub fn file(&self) -> PathBuf {
        self.manifest.autosave.clone()
    }
}

/// Every autosave folder left by another run that ended and whose manifest reads, the newest first. A folder without a
/// manifest, or with one that does not read, is not offered: there is no saying what file it belongs to.
pub(crate) fn scan(home: &Home, this_run: &RunId, runs: &Arc<dyn RunsSeen>) -> Vec<RecoveryOffer> {
    let Ok(entries) = fs::read_dir(home.folder(Folder::Autosave)) else { return Vec::new() };
    let mut offers: Vec<RecoveryOffer> = entries
        .filter_map(Result::ok)
        .map(|entry| entry.path())
        .filter(|folder| folder.is_dir() && folder.file_name().and_then(|n| n.to_str()) != Some(this_run.as_str()))
        .filter(|folder| folder.file_name().and_then(|n| n.to_str()).is_none_or(|n| runs.seen(n) == RunLife::Over))
        .filter_map(|folder| {
            let text = fs::read_to_string(manifest_in(&folder)).ok()?;
            let manifest = AutosaveManifest::of_text(&text)?;
            manifest.autosave.is_file().then_some(RecoveryOffer { folder, manifest })
        })
        .collect();
    offers.sort_by_key(|offer| std::cmp::Reverse(offer.manifest.written));
    offers
}

/// The newest autosave of another run that belongs to `path` and was written after the file was last changed.
pub(crate) fn newer_than(
    home: &Home,
    this_run: &RunId,
    runs: &Arc<dyn RunsSeen>,
    path: &Path,
) -> Option<RecoveryOffer> {
    let changed = fs::metadata(path).and_then(|m| m.modified()).ok()?;
    let changed = UnixSecs(changed.duration_since(UNIX_EPOCH).map_or(0, |since| since.as_secs()));
    scan(home, this_run, runs)
        .into_iter()
        .find(|offer| offer.manifest.document.as_deref() == Some(path) && offer.manifest.written > changed)
}

/// When the autosave of the open document is written next.
#[derive(Clone, Debug)]
pub(crate) struct Autosaver {
    /// How often, from the settings.
    every: AutosaveEvery,
    /// The key last autosaved: an unchanged head is not written again.
    last_key: Option<DocKey>,
    /// When the clock last started: at the host's start, and after every autosave.
    last_at: Instant,
    /// Whether one was asked for whatever the clock says.
    asked: AskedNow,
}

/// Whether an autosave is asked for at once ([`crate::Session::autosave_now`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum AskedNow {
    /// It is.
    Asked,
    /// The clock alone tells.
    ByTheClock,
}

/// What the autosaver is asked about.
#[derive(Clone, Copy, Debug)]
pub(crate) struct AutosaveAsk {
    /// Now.
    pub(crate) now: Instant,
    /// The key of the committed head.
    pub(crate) head: DocKey,
    /// Whether the head is the revision last saved.
    pub(crate) dirty: Dirty,
    /// Whether the person's hand is on the document.
    pub(crate) hand: Hand,
}

/// Whether a gesture is open on the document: a drag, a value tried while typed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Hand {
    /// None is.
    Still,
    /// One is, and its frames share the cores and the disk with an autosave.
    Moving,
}

/// How many periods an autosave waits for a gesture to end: past them it is written beside the gesture, so a tool left
/// open over the work does not leave the work unwritten.
const PERIODS_FOR_A_GESTURE: u32 = 2;

/// Whether the document differs from the revision last written, loaded or created.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Dirty {
    /// It differs: the person's work is not in the file.
    Changed,
    /// It is the revision of the file, or of the new document.
    Clean,
}

impl Autosaver {
    /// An autosaver with its clock started at `now`.
    pub(crate) fn new(every: AutosaveEvery, now: Instant) -> Autosaver {
        Autosaver { every, last_key: None, last_at: now, asked: AskedNow::ByTheClock }
    }

    /// Takes a new period from the settings; the clock starts again.
    pub(crate) fn set_every(&mut self, every: AutosaveEvery, now: Instant) {
        self.every = every;
        self.last_at = now;
    }

    /// Whether an autosave is due: autosave is on, its period has passed, the head is not the saved revision, and it
    /// is not the revision last autosaved; under an open gesture [`PERIODS_FOR_A_GESTURE`] have. One asked for is due
    /// without its period, and with the autosave off.
    pub(crate) fn due(&self, ask: AutosaveAsk) -> Due {
        let passed = match (self.asked, self.every) {
            (AskedNow::Asked, _) => true,
            (AskedNow::ByTheClock, AutosaveEvery::Seconds(seconds)) => {
                let periods = match ask.hand {
                    Hand::Still => 1,
                    Hand::Moving => PERIODS_FOR_A_GESTURE,
                };
                ask.now.saturating_duration_since(self.last_at) >= Duration::from_secs(u64::from(seconds)) * periods
            }
            (AskedNow::ByTheClock, AutosaveEvery::Never) => false,
        };
        if passed && ask.dirty == Dirty::Changed && self.last_key != Some(ask.head) { Due::Yes } else { Due::No }
    }

    /// The work not written is to be autosaved as soon as it can be.
    pub(crate) fn ask(&mut self) {
        self.asked = AskedNow::Asked;
    }

    /// Nothing was there to write: what was asked for is answered, and the work done later waits for the clock.
    pub(crate) fn answered(&mut self) {
        self.asked = AskedNow::ByTheClock;
    }

    /// Whether an autosave is asked for at once.
    pub(crate) fn asked(&self) -> AskedNow {
        self.asked
    }

    /// An autosave of `key` was started at `now`.
    pub(crate) fn started(&mut self, key: DocKey, now: Instant) {
        self.last_key = Some(key);
        self.last_at = now;
        self.asked = AskedNow::ByTheClock;
    }

    /// The document was saved, or its autosave removed: the next change is autosaved again after a full period.
    pub(crate) fn forget(&mut self, now: Instant) {
        self.last_key = None;
        self.last_at = now;
        self.asked = AskedNow::ByTheClock;
    }
}

/// Whether an autosave is due.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Due {
    /// Write one now.
    Yes,
    /// Not now.
    No,
}
