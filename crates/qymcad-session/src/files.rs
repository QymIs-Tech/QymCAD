//! The files service of the session: new, open, save, save as, templates, recovery, and the end of the program.
//!
//! Every touch of the disk runs as a job ([`crate::filejobs`]). A save writes the committed head, never a pending
//! revision of a gesture, and when it lands the document is marked saved with the key of exactly the revision it
//! wrote, so an edit made while the save ran leaves the document dirty. Reported behaviour: a save during a value
//! trial stored the key of the tried document while the file got the one before, and Enter after it left "clean" a
//! document whose file lacked the value.
//!
//! Leaving the document (New, Open, taking back an autosave, quitting) asks first when it is dirty: the question is a
//! dialog ([`Dialog::Unsaved`]) the person answers through [`Session::unsaved`]; saving first resumes the leaving
//! once the save lands. An autosave newer than the file being opened is offered as a dialog too
//! ([`Dialog::Recovery`]), never as a line of the status bar a later line overwrites.
//!
//! The same door brings files in and writes them out: an import ([`crate::import`]), an export of bodies or of a
//! sketch ([`crate::export`]), a part saved into the library or put in from it ([`crate::library`]). A New from a
//! template is a document of its own: it is dated by its request
//! ([`qymcad_ops::DocOp::Born`]) before the history starts, so the new document is dated by its own start, not by its
//! template's.

use std::path::PathBuf;
use std::time::Duration;

use qymcad_doc::{ComponentRec, History, Id, Refusal};
use qymcad_io::{BundleKind, FormatId};
use qymcad_jobs::{Ending, JobId, JobKind, JobSpec, Presence, RunningView, Stoppable};
use qymcad_notice::{Notice, Source};
use qymcad_ops::{ContextPath, DocOp, OpRequest};
use qymcad_phrase::{Arg, Phrase, Tone, key};

use crate::autosave::{Dirty, RecoveryOffer, autosave_file, beside, run_folder};
use crate::export::{ExportAsk, SketchExportAsk};
use crate::export_files::FilesExportAsk;
use crate::filejobs::{
    CacheGot, LoadPurpose, LoadWork, LoadedFile, SaveWork, SavedFile, forget_job, load_job, remove_folders, save_job,
    scan_job,
};
use crate::host::{CacheStands, DocFile, Made, OpenedCache, QueuedSave, SavedMark};
use crate::import::ImportRequest;
use crate::library::{InsertPartAsk, SavePartAsk};
use crate::output::{FileFailed, FileWhat};
use crate::session::{NewKind, Session, new_document, start_with, undo_cap};
use crate::trouble::named_file;

/// A request of the File menu, the start screen, the recent list or the system.
#[derive(Clone, Debug, PartialEq)]
pub enum FileRequest {
    /// A new document; asks first when the open one is dirty.
    New(NewKind),
    /// A project file opened; asks first when the open one is dirty.
    Open(PathBuf),
    /// The document saved to its file; a document never saved needs a path first ([`FileOutcome::NeedsPath`]).
    Save,
    /// The document saved to this file, which becomes its file.
    SaveAs(PathBuf),
    /// The document written as a template to this file; the document keeps its own file and stays as dirty as it was.
    SaveTemplate(PathBuf),
    /// The autosaves other runs left are looked for, each offered as a dialog: at the start of the program.
    LookForRecovery,
    /// An autosave taken back as an unsaved document carrying the file it belonged to; asks first when the open
    /// document is dirty.
    Recover(RecoveryOffer),
    /// An autosave thrown away.
    DiscardRecovery(RecoveryOffer),
    /// A file brought into the document: read in a job, then landed or waiting for the person's answer
    /// ([`crate::PendingLanding`]).
    Import(ImportRequest),
    /// Bodies written into an exact or a mesh file.
    Export(ExportAsk),
    /// The curves of a sketch written into a drawing.
    ExportSketch(SketchExportAsk),
    /// Several files a workbench made written into one folder.
    ExportFiles(FilesExportAsk),
    /// A component saved into the library.
    SavePart(SavePartAsk),
    /// A part of the library put into an assembly.
    InsertPart(InsertPartAsk),
    /// A file to open or a template to start from, to be chosen: asks first when the open document is dirty, and the
    /// chooser is wanted once the question is answered ([`Session::take_chooser`]), as the released program asked
    /// before its chooser.
    Choose(Choice),
    /// What the chooser of a [`FileRequest::Choose`] answered: the file opened without a second question, or nothing
    /// chosen and the person stays.
    Chosen(ChosenFile),
}

/// What a file is chosen for after the question about unsaved work, and what a load in flight opens: a failure is
/// said in the words the released window said for each.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Choice {
    /// A project file to open, or an autosave taken back.
    Open,
    /// A template a new document starts from.
    Template,
}

/// The answer of the chooser a [`FileRequest::Choose`] wanted.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ChosenFile {
    /// What it was chosen for.
    pub choice: Choice,
    /// The file; `None` when the chooser was closed with nothing chosen.
    pub path: Option<PathBuf>,
}

/// What a file request did.
#[derive(Clone, Debug, PartialEq)]
pub enum FileOutcome {
    /// A job was started; its end lands at a later tick.
    Started(JobId),
    /// A save of this document is running: this one starts when it lands.
    Queued,
    /// The open document is dirty: the person is asked first.
    Asking(UnsavedQuestion),
    /// The document has no file yet: a path is chosen first, then [`FileRequest::SaveAs`].
    NeedsPath,
    /// It was refused, and why.
    Refused(Refusal),
    /// It was done at once.
    Done,
}

/// Where the person is going when the open document is left.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Leaving {
    /// To a new document.
    New(NewKind),
    /// To a file.
    Open(PathBuf),
    /// To an autosave taken back.
    Recover(RecoveryOffer),
    /// To a file or a template still to be chosen.
    Choose(Choice),
    /// Out of the program.
    Quit,
}

/// The question about unsaved work.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UnsavedQuestion {
    /// Where the person is going.
    pub leaving: Leaving,
    /// The document's file, for the words of the question; `None` for a document never saved.
    pub path: Option<PathBuf>,
}

/// The person's answer to the question about unsaved work.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UnsavedAnswer {
    /// Save first, then go on.
    Save,
    /// Go on without saving; the autosave of the work is removed.
    Discard,
    /// Stay.
    Cancel,
}

/// A question waiting for the person.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Dialog {
    /// The open document is dirty and is being left.
    Unsaved(UnsavedQuestion),
    /// An autosave holds work a run did not end cleanly with.
    Recovery(RecoveryOffer),
    /// A step the person made took away the support of sketches ([`crate::SeatLostQuestion`]).
    SeatLost(crate::SeatLostQuestion),
}

/// How the program is ending.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CloseIntent {
    /// The person closes it: asks about unsaved work, and a clean end removes the run's autosave.
    Quit,
    /// The system asked the process to end: no question, and the autosave stays to be offered at the next start.
    Signal,
}

/// What closing did.
#[derive(Clone, Debug, PartialEq)]
pub enum CloseOutcome {
    /// Every job ended: the program may end.
    Closed,
    /// The person is asked about unsaved work first.
    Asking(UnsavedQuestion),
    /// These jobs were still running when the time ran out.
    Waiting(Vec<RunningView>),
}

/// Whether a file the person asked for is still to be written: the end of the program waits for it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Unwritten {
    /// Every file asked for is written.
    Nothing,
    /// A file is being written, or waits for the work that makes what it holds.
    Files,
}

/// How far a leaving has come.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Stage {
    /// The person is asked.
    Asked,
    /// The person asked to save first; the leaving goes on when the save lands.
    SavingFirst,
    /// The person agreed to quit, or to leave for a file still to be chosen: the next close goes on without asking,
    /// the chooser is wanted.
    Cleared,
    /// The chooser of a cleared leaving is up: the file it answers opens without asking again.
    Choosing,
}

/// A leaving waiting for the person or for a save.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Pending {
    pub(crate) leaving: Leaving,
    pub(crate) stage: Stage,
}

/// A step of the files the status line tells, in the released window's words.
fn said(tone: Tone, phrase: Phrase) -> Notice {
    Notice { tone, phrase }
}

impl Session {
    /// THE FILES DOOR. See the module documentation.
    pub fn file(&mut self, request: FileRequest) -> FileOutcome {
        match request {
            FileRequest::New(kind) => self.leave(Leaving::New(kind)),
            FileRequest::Open(path) => self.leave(Leaving::Open(path)),
            FileRequest::Recover(offer) => self.leave(Leaving::Recover(offer)),
            FileRequest::Save => match self.host.file.path.clone().or_else(|| self.host.saving_to()) {
                Some(path) => self.save_to(path, BundleKind::Project),
                None => FileOutcome::NeedsPath,
            },
            FileRequest::SaveAs(path) => match named_file(&path, FormatId::Qcad) {
                Ok(named) => self.save_to(named, BundleKind::Project),
                Err(trouble) => self.refuse_file(&trouble),
            },
            FileRequest::SaveTemplate(path) => match named_file(&path, FormatId::Qcad) {
                Ok(named) => self.save_to(named, BundleKind::Template),
                Err(trouble) => self.refuse_file(&trouble),
            },
            FileRequest::LookForRecovery => {
                let spec = quiet_spec(JobKind::Upkeep, Phrase::new(key!("session-recovery-looking")));
                let job = scan_job(self.home.clone(), self.run.clone(), std::sync::Arc::clone(&self.runs));
                FileOutcome::Started(self.jobs.spawn(spec, job))
            }
            FileRequest::DiscardRecovery(offer) => {
                self.dialogs.retain(|d| *d != Dialog::Recovery(offer.clone()));
                let spec = quiet_spec(JobKind::Upkeep, Phrase::new(key!("session-recovery-discarding")));
                FileOutcome::Started(self.jobs.spawn(spec, forget_job(vec![offer.folder])))
            }
            FileRequest::Import(ask) => self.import(ask),
            FileRequest::Export(ask) => self.export(ask),
            FileRequest::ExportSketch(ask) => self.export_sketch(&ask),
            FileRequest::ExportFiles(ask) => self.export_files(ask),
            FileRequest::SavePart(ask) => self.save_part(ask),
            FileRequest::InsertPart(ask) => self.insert_part(ask),
            FileRequest::Choose(choice) => self.leave(Leaving::Choose(choice)),
            FileRequest::Chosen(chosen) => self.chosen(chosen),
        }
    }

    /// THE CHOOSER A CLEARED LEAVING WANTS, handed once: the window opens it and answers with
    /// [`FileRequest::Chosen`].
    pub fn take_chooser(&mut self) -> Option<Choice> {
        let pending = self.pending.as_mut()?;
        let Leaving::Choose(choice) = pending.leaving else { return None };
        if pending.stage != Stage::Cleared {
            return None;
        }
        pending.stage = Stage::Choosing;
        Some(choice)
    }

    /// The chooser of a cleared leaving answered: the file goes on without a second question (the person already
    /// answered it, and "do not save" leaves the document dirty); nothing chosen ends the leaving. A chooser no leaving
    /// waited for asks as any request does.
    fn chosen(&mut self, chosen: ChosenFile) -> FileOutcome {
        let ChosenFile { choice, path } = chosen;
        let waited =
            self.pending.as_ref().is_some_and(|p| p.stage == Stage::Choosing && p.leaving == Leaving::Choose(choice));
        if waited {
            self.pending = None;
        }
        let Some(path) = path else { return FileOutcome::Done };
        let leaving = match choice {
            Choice::Open => Leaving::Open(path),
            Choice::Template => Leaving::New(NewKind::FromTemplate(path)),
        };
        if waited { self.go(leaving) } else { self.leave(leaving) }
    }

    /// The person's answer to the question about unsaved work.
    pub fn unsaved(&mut self, answer: UnsavedAnswer) -> FileOutcome {
        self.dialogs.retain(|d| !matches!(d, Dialog::Unsaved(_)));
        let Some(pending) = self.pending.take() else { return FileOutcome::Done };
        match answer {
            UnsavedAnswer::Cancel => FileOutcome::Done,
            UnsavedAnswer::Discard => {
                self.forget_autosave();
                self.go(pending.leaving)
            }
            UnsavedAnswer::Save => {
                self.pending = Some(Pending { leaving: pending.leaving, stage: Stage::SavingFirst });
                match self.host.file.path.clone() {
                    Some(path) => self.save_to(path, BundleKind::Project),
                    None => FileOutcome::NeedsPath,
                }
            }
        }
    }

    /// Ends the session: asks about unsaved work on a quit, then waits at most `within` for every job, the stoppable
    /// ones asked to stop, so no thread is left inside the kernel. A clean quit removes the run's autosave; an end
    /// asked by the system keeps it, so the work is offered back at the next start. A quit while a save of the work
    /// runs waits for the write first, and asks only about what the write left unsaved.
    pub fn close(&mut self, intent: CloseIntent, within: Duration) -> CloseOutcome {
        if intent == CloseIntent::Quit {
            loop {
                let cleared =
                    self.pending.as_ref().is_some_and(|p| p.leaving == Leaving::Quit && p.stage == Stage::Cleared);
                if cleared || self.host.dirty() == Dirty::Clean {
                    break;
                }
                match self.leave(Leaving::Quit) {
                    FileOutcome::Asking(question) => return CloseOutcome::Asking(question),
                    // a save of the work is running: its landing goes on with the quit, or asks about what it left;
                    // nothing is stopped yet, since the person may still stay
                    FileOutcome::Queued => {
                        let waited = self.jobs.wait_all(within, Ending::LetAllFinish);
                        for landed in waited.landed {
                            self.route(landed);
                        }
                        if !waited.left.is_empty() {
                            return CloseOutcome::Waiting(waited.left);
                        }
                    }
                    FileOutcome::Started(_) | FileOutcome::NeedsPath | FileOutcome::Refused(_) | FileOutcome::Done => {
                        break;
                    }
                }
            }
        }
        // an export that waits for the shapes it writes is a file asked for: the work that makes them runs on
        let ending = if self.host.waiting_export.is_some() { Ending::LetAllFinish } else { Ending::StopWhatMayStop };
        let waited = self.jobs.wait_all(within, ending);
        for landed in waited.landed {
            self.route(landed);
        }
        // what landed may have started the save that waited for it: that write is waited for too
        let mut left = waited.left;
        let known: Vec<JobId> = left.iter().map(|job| job.id).collect();
        let begun = self.jobs.running().into_iter().filter(|job| job.kind.writes_a_file() && !known.contains(&job.id));
        left.extend(begun);
        // removed here and not by a job: work the end does not wait for may hold every thread, and a removal still
        // queued when the program ends leaves the autosave to be offered back at the next start
        if intent == CloseIntent::Quit && self.unwritten() == Unwritten::Nothing {
            remove_folders(&self.autosaves_forgotten());
        }
        if left.is_empty() && self.host.waiting_export.is_none() {
            CloseOutcome::Closed
        } else {
            CloseOutcome::Waiting(left)
        }
    }

    /// Whether a file asked for is still to be written: a job writing one runs, or an export waits for the rebuild that
    /// makes its shapes.
    pub(crate) fn unwritten(&self) -> Unwritten {
        let running = self.jobs.running();
        let waits = self.host.waiting_export.is_some() && running.iter().any(|job| job.kind == JobKind::Rebuild);
        if waits || running.iter().any(|job| job.kind.writes_a_file()) { Unwritten::Files } else { Unwritten::Nothing }
    }

    /// Leaves the open document for `leaving`, asking first when it is dirty. While a save of the document runs the
    /// leaving waits for it instead ([`FileOutcome::Queued`]): the person already asked for the work to be written,
    /// and the landing of the save goes on with the leaving, or asks about what the write left unsaved; asking at once
    /// would ask whether to save the very work the running save is writing.
    fn leave(&mut self, leaving: Leaving) -> FileOutcome {
        if self.host.dirty() == Dirty::Clean {
            return self.go(leaving);
        }
        if !self.host.jobs.saves.is_empty() {
            self.dialogs.retain(|d| !matches!(d, Dialog::Unsaved(_)));
            self.pending = Some(Pending { leaving, stage: Stage::SavingFirst });
            return FileOutcome::Queued;
        }
        let question = UnsavedQuestion { leaving: leaving.clone(), path: self.host.file.path.clone() };
        self.dialogs.retain(|d| !matches!(d, Dialog::Unsaved(_)));
        self.dialogs.push(Dialog::Unsaved(question.clone()));
        self.pending = Some(Pending { leaving, stage: Stage::Asked });
        FileOutcome::Asking(question)
    }

    /// Goes where the person is going, the open document's work being saved or given up.
    fn go(&mut self, leaving: Leaving) -> FileOutcome {
        match leaving {
            Leaving::New(NewKind::FromTemplate(path)) => self.start_load(path, LoadPurpose::Template),
            Leaving::New(kind) => match new_document(&kind, undo_cap(&self.general), &self.settle, &self.threads) {
                Ok(made) => {
                    self.forget_autosave();
                    self.replace(made);
                    let words = match kind {
                        NewKind::Assembly => Some(key!("g-new-assembly")),
                        NewKind::Part => Some(key!("g-new-project")),
                        NewKind::FromTemplate(_) | NewKind::Sample { .. } => None,
                    };
                    if let Some(words) = words {
                        self.board.say(said(Tone::Info, Phrase::new(words)), Source::File);
                    }
                    FileOutcome::Done
                }
                Err(refusal) => {
                    self.board.say(Notice::of(&refusal), Source::File);
                    FileOutcome::Refused(refusal)
                }
            },
            Leaving::Open(path) => self.start_load(path, LoadPurpose::Open),
            Leaving::Recover(offer) => {
                self.dialogs.retain(|d| *d != Dialog::Recovery(offer.clone()));
                let file = offer.file();
                self.start_load(file, LoadPurpose::Recover(offer))
            }
            Leaving::Choose(choice) => {
                self.pending = Some(Pending { leaving: Leaving::Choose(choice), stage: Stage::Cleared });
                FileOutcome::Done
            }
            Leaving::Quit => {
                self.pending = Some(Pending { leaving: Leaving::Quit, stage: Stage::Cleared });
                FileOutcome::Done
            }
        }
    }

    /// Starts reading a bundle.
    fn start_load(&mut self, path: PathBuf, purpose: LoadPurpose) -> FileOutcome {
        let work = LoadWork {
            path,
            purpose,
            settle: self.settle.clone(),
            home: self.home.clone(),
            threads: self.threads.clone(),
            run: self.run.clone(),
            runs: std::sync::Arc::clone(&self.runs),
        };
        let spec = JobSpec {
            kind: JobKind::Load,
            presence: Presence::Barrier,
            label: Phrase::new(key!("io-loading")),
            stoppable: Stoppable::No,
        };
        let opening = match &work.purpose {
            LoadPurpose::Template => Choice::Template,
            LoadPurpose::Open | LoadPurpose::Recover(_) => Choice::Open,
        };
        let id = self.jobs.spawn(spec, load_job(work));
        // the file asked last is the one open: a load asked before it (the project the program started with, a file
        // opened a moment before) is no longer awaited, and lands as nothing whenever it ends. Reported behaviour: a
        // copy of a project opened under another name saved into the file it was copied from.
        self.loads.clear();
        self.loads.insert(id, opening);
        FileOutcome::Started(id)
    }

    /// Starts writing the committed head to `path`, or queues it behind the save running.
    fn save_to(&mut self, path: PathBuf, kind: BundleKind) -> FileOutcome {
        let host = &mut self.host;
        if !host.jobs.saves.is_empty() || !host.jobs.templates.is_empty() {
            host.queued = Some(QueuedSave { path, kind });
            return FileOutcome::Queued;
        }
        let target = path.clone();
        let forget = match kind {
            BundleKind::Project => {
                // the autosave beside the file saved goes too, whichever run wrote it, as the released Save removed it
                let mut folders = vec![run_folder(&self.home, &self.run), beside(&path)];
                folders.extend(host.recovered_from.iter().cloned());
                folders
            }
            BundleKind::Part | BundleKind::Template => Vec::new(),
        };
        let cache = match kind {
            BundleKind::Project => Some(host.cache_work()),
            BundleKind::Part | BundleKind::Template => None,
        };
        let work = SaveWork {
            threads: self.threads.clone(),
            path,
            state: host.history.head().clone(),
            ids: host.history.ids().clone(),
            producer: self.producer.clone(),
            kind,
            forget,
            cache,
            opened_in: host.context.active(),
        };
        let spec = JobSpec {
            kind: JobKind::Save,
            presence: Presence::Quiet,
            label: Phrase::new(key!("io-saving")),
            stoppable: Stoppable::No,
        };
        if kind == BundleKind::Project {
            let phrase = Phrase::new(key!("io-saving-path")).with("path", Arg::path(&target));
            self.board.say(said(Tone::Info, phrase), Source::File);
        }
        let id = self.jobs.spawn(spec, save_job(work));
        match kind {
            BundleKind::Project => host.jobs.saves.insert(id, target).is_none(),
            BundleKind::Part | BundleKind::Template => host.jobs.templates.insert(id),
        };
        FileOutcome::Started(id)
    }

    /// Removes the run's autosave and the autosaves the document was taken back from: the work is saved, or given up.
    pub(crate) fn forget_autosave(&mut self) {
        let folders = self.autosaves_forgotten();
        let spec = quiet_spec(JobKind::Upkeep, Phrase::new(key!("session-autosave-removing")));
        let _id = self.jobs.spawn(spec, forget_job(folders));
    }

    /// The folders of the run's autosave and of those the document was taken back from, forgotten by the session.
    fn autosaves_forgotten(&mut self) -> Vec<PathBuf> {
        let mut folders = vec![run_folder(&self.home, &self.run)];
        folders.append(&mut self.host.recovered_from);
        self.host.autosave.forget(self.clock);
        folders
    }

    /// A bundle read: the host is replaced, and an autosave newer than the file is offered as a dialog.
    pub(crate) fn landed_load(&mut self, id: JobId, loaded: LoadedFile) {
        if self.loads.remove(&id).is_none() {
            return;
        }
        let LoadedFile { path, purpose, loaded, cache, offer, upgraded } = loaded;
        let cap = undo_cap(&self.general);
        let mut history = History::from_loaded(loaded.document, loaded.next_id, cap, &self.settle);
        let mut cache = match cache {
            CacheGot::Read { derived, blobs } => {
                Some(OpenedCache { derived: *derived, blobs, stands: CacheStands::Whole })
            }
            CacheGot::Kept { derived, unread } => {
                if unread > 0 {
                    let unread = Phrase::new(key!("io-kept-body-unread")).with("count", Arg::count(unread));
                    self.board.say(said(Tone::Warning, unread), Source::File);
                }
                Some(OpenedCache {
                    derived: *derived,
                    blobs: qymcad_kernel_port::BodyBlobs::default(),
                    stands: CacheStands::UntilRebuilt,
                })
            }
            CacheGot::None => None,
            CacheGot::Refused(why) => {
                self.board.say(Notice::of(&why), Source::File);
                None
            }
        };
        if matches!(purpose, LoadPurpose::Template) {
            let born = OpRequest::Doc(DocOp::Born(crate::session::born_now()));
            match start_with(&mut history, &born, cap, &self.settle, &self.threads) {
                Ok(_cleared) => cache = None,
                Err(why) => self.board.say(Notice::of(&why), Source::File),
            }
        }
        let key = history.head().key;
        // a template is named by its file's name without the extension, as the released window named it
        let opened = match &purpose {
            LoadPurpose::Template => {
                let name = path.file_stem().map(|stem| stem.to_string_lossy().into_owned()).unwrap_or_default();
                Phrase::new(key!("tpl-new-from")).with("name", Arg::Text(name))
            }
            LoadPurpose::Open | LoadPurpose::Recover(_) => Phrase::new(key!("io-project-loaded")),
        };
        let (file, recovered) = match purpose {
            LoadPurpose::Open => {
                let file = DocFile {
                    path: Some(path.clone()),
                    saved: SavedMark::of(key),
                    export_folder: None,
                    saved_by: Some(loaded.saved_by.clone()),
                };
                (file, None)
            }
            // a template makes a new document: no file wrote it yet
            LoadPurpose::Template => {
                (DocFile { path: None, saved: SavedMark::of(key), export_folder: None, saved_by: None }, None)
            }
            LoadPurpose::Recover(offer) => {
                let file = DocFile {
                    path: offer.manifest.document.clone(),
                    saved: SavedMark::never(),
                    export_folder: None,
                    saved_by: Some(loaded.saved_by.clone()),
                };
                (file, Some(offer.folder))
            }
        };
        let context = opened_context(history.head().view(), loaded.opened_in);
        self.forget_autosave();
        self.replace(Made { history, context, file, cache });
        self.host.recovered_from.extend(recovered);
        self.pending = None;
        self.board.say(said(Tone::Info, opened), Source::File);
        if let Some(note) = upgraded {
            let said = Notice::of(&note);
            if !note.left_out.is_empty() {
                self.host.opened.push(said.clone());
            }
            self.board.say(said, Source::File);
        }
        if let Some(offer) = offer {
            let dialog = Dialog::Recovery(offer);
            if !self.dialogs.contains(&dialog) {
                self.dialogs.push(dialog);
            }
        }
    }

    /// A save landed: the document is marked saved with the key of the revision written, and what waited for it goes
    /// on.
    pub(crate) fn landed_save(&mut self, id: JobId, saved: SavedFile) {
        let host = &mut self.host;
        if host.jobs.saves.remove(&id).is_some() {
            host.file.saved = SavedMark::of(saved.key);
            host.autosave.forget(self.clock);
            host.recovered_from.clear();
            let autosave = Some(autosave_file(&self.home, &self.run, Some(&saved.path)));
            self.journal.note(&qymcad_diag::JournalEvent::Document { path: Some(saved.path.clone()), autosave });
            let phrase = Phrase::new(key!("io-project-saved")).with("path", Arg::path(&saved.path));
            self.board.say(said(Tone::Info, phrase), Source::File);
            host.file.path = Some(saved.path);
            host.file.saved_by = Some(self.producer.clone());
        } else if host.jobs.templates.remove(&id) {
            let phrase = Phrase::new(key!("tpl-saved")).with("path", Arg::path(&saved.path));
            self.board.say(said(Tone::Info, phrase), Source::File);
        } else {
            return;
        }
        if let Some(queued) = self.host.queued.take() {
            let _next = self.save_to(queued.path, queued.kind);
        }
        if self.pending.as_ref().is_some_and(|p| p.stage == Stage::SavingFirst)
            && let Some(pending) = self.pending.take()
        {
            let _went =
                if self.host.dirty() == Dirty::Clean { self.go(pending.leaving) } else { self.leave(pending.leaving) };
        }
    }

    /// A file job refused: said on the board in the released window's words, the refusal's own words inside them; a
    /// leaving that waited for a save stays where it is.
    pub(crate) fn file_failed(&mut self, id: JobId, failed: &FileFailed) {
        let framed = self.failed_framed(id, failed.what);
        let ours = framed != Framed::NotOurs;
        self.say_failed(framed, failed);
        if failed.what == FileWhat::Save
            && ours
            && let Some(queued) = self.host.queued.take()
        {
            let _next = self.save_to(queued.path, queued.kind);
        }
    }

    /// How the refusal of the file job `id` is said; the job let go where this session waits for it.
    fn failed_framed(&mut self, id: JobId, what: FileWhat) -> Framed {
        match what {
            FileWhat::Open => self.open_failed(id),
            FileWhat::Save => self.save_failed(id),
            FileWhat::Autosave if self.host.jobs.autosaves.remove(&id) => Framed::In(key!("io-autosave-failed")),
            FileWhat::Import if self.host.jobs.imports.remove(&id) => Framed::Alone,
            FileWhat::Export if self.host.jobs.exports.remove(&id) => Framed::Alone,
            FileWhat::Library if self.host.jobs.library.remove(&id) => Framed::Alone,
            FileWhat::Autosave | FileWhat::Import | FileWhat::Export | FileWhat::Library => Framed::NotOurs,
        }
    }

    /// An opening refused: of a document or of a template, where this session waits for it.
    fn open_failed(&mut self, id: JobId) -> Framed {
        match self.loads.remove(&id) {
            Some(Choice::Open) => Framed::In(key!("io-open-error")),
            Some(Choice::Template) => Framed::In(key!("tpl-open-failed")),
            None => Framed::NotOurs,
        }
    }

    /// A save refused: of a document or of a template; a leaving that waited for its first save goes on no more.
    fn save_failed(&mut self, id: JobId) -> Framed {
        let framed = if self.host.jobs.saves.remove(&id).is_some() {
            Framed::In(key!("io-save-error"))
        } else if self.host.jobs.templates.remove(&id) {
            Framed::In(key!("tpl-save-failed"))
        } else {
            Framed::NotOurs
        };
        if framed != Framed::NotOurs && self.pending.as_ref().is_some_and(|p| p.stage == Stage::SavingFirst) {
            self.pending = None;
        }
        framed
    }

    /// The refusal said on the board as `framed` says it.
    fn say_failed(&mut self, framed: Framed, failed: &FileFailed) {
        match framed {
            Framed::In(words) => {
                let error = Arg::Phrase(Box::new(Notice::of(&failed.refusal).phrase));
                self.board.say(said(Tone::Error, Phrase::new(words).with("error", error)), Source::File);
            }
            Framed::Alone => self.board.say(Notice::of(&failed.refusal), Source::File),
            Framed::NotOurs => {}
        }
    }
}

/// The path from the root down to `opened_in`, the component a file was saved in: the released program opened a file
/// in the part it was saved in. A component that no longer hangs from the root gives the root.
fn opened_context(view: qymcad_doc::DocView<'_>, opened_in: Option<Id<ComponentRec>>) -> ContextPath {
    let Some(component) = opened_in.filter(|c| *c != view.root()) else { return ContextPath::root() };
    let wanted = ContextPath::to_component(view, component);
    let kept = crate::session::context_kept(view, &wanted);
    if kept == wanted { kept } else { ContextPath::root() }
}

/// How a refusal of a file job is said.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Framed {
    /// Inside the words of this key, as its `error`.
    In(qymcad_phrase::Key),
    /// In its own words.
    Alone,
    /// The job is not one this session waits for.
    NotOurs,
}

/// A quiet job that may not be stopped: a write or a removal on the disk.
fn quiet_spec(kind: JobKind, label: Phrase) -> JobSpec {
    JobSpec { kind, presence: Presence::Quiet, label, stoppable: Stoppable::No }
}
