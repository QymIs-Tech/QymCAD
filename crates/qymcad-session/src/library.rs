//! THE LIBRARY DOORS: a component saved into the person's library as a part, and a part of the library put into an
//! assembly.
//!
//! A part is saved as a document of its own ([`subproject_of`]): its root assembly holds a copy of the component's
//! subtree, references leading outside it point at nothing there, the topological names the copy stands on carried
//! from the derived table of the open document. It is written as a `.qpart` bundle with its manifest, its picture and
//! those names in the part's own form ([`qymcad_io::Bundle::names`]), and shelved by the library under the title made
//! safe ([`Library::save_part`]). A part is put in by reading its bundle with those names and copying the subtree under
//! its root ([`clone_subtree`]) into the assembly asked, as one step of the edit door ([`LandOp::Graft`]).

use std::sync::Arc;

use qymcad_doc::{
    ComponentRec, Graft, History, Id, NameTable, Producer, Refusal, Subproject, UndoCap, clone_subtree, evaluate,
    subproject_of, to_file,
};
use qymcad_home::Home;
use qymcad_io::{
    Bundle, BundleKind, CacheRead, PartManifest, PngBytes, ReadLimits, Writing, open_bundle_with, read_bundle,
    write_bundle,
};
use qymcad_jobs::{Job, JobEnd, JobKind, JobSpec, JobWatch, Presence, Stoppable};
use qymcad_library::{Library, PartPlace};
use qymcad_notice::{Notice, Source};
use qymcad_ops::{GraftPart, LandOp, OpRequest, OpsSettle};
use qymcad_phrase::{Arg, Phrase, Tone, key};
use qymcad_rebuild::Derived;

use crate::OpOutcome;
use crate::files::FileOutcome;
use crate::output::{FileFailed, FileWhat, JobOut};
use crate::session::Session;
use crate::trouble::FileTrouble;

/// A component saved into the library.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SavePartAsk {
    /// The component.
    pub component: Id<ComponentRec>,
    /// The category and the title.
    pub place: PartPlace,
    /// What the library shows of it without opening it.
    pub manifest: PartManifest,
    /// Its picture.
    pub thumbnail: Option<PngBytes>,
}

/// A part of the library put into an assembly.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct InsertPartAsk {
    /// The part's bundle, as the library holds it ([`qymcad_library::LibraryPart::bytes`]).
    pub bundle: Arc<[u8]>,
    /// The assembly it goes into.
    pub into: Id<ComponentRec>,
}

/// A part saved into the library.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct SavedPart {
    /// The title it was saved under.
    pub(crate) title: String,
}

/// A part of the library read, waiting to be put in.
#[derive(Clone, Debug)]
pub(crate) struct PartRead {
    /// The subtree under the part's root.
    graft: Graft,
    /// The assembly it goes into.
    into: Id<ComponentRec>,
}

/// The spec of a library job: a part saved into the library, or one read from it.
fn library_spec(kind: JobKind, label: Phrase) -> JobSpec {
    JobSpec { kind, presence: Presence::Quiet, label, stoppable: Stoppable::No }
}

/// The job saving a part's bundle into the library.
fn save_part_job(bundle: Bundle, home: Home, place: PartPlace) -> Box<dyn Job<JobOut>> {
    Box::new(move |_watch: &JobWatch<'_>| {
        let saved = write_bundle(&bundle, Writing::default())
            .map_err(FileTrouble::bundle)
            .and_then(|bytes| Library::load(&home).save_part(&home, &place, bytes).map_err(FileTrouble::Library));
        JobEnd::Finished(match saved {
            Ok(_id) => JobOut::PartSaved(SavedPart { title: place.title }),
            Err(refusal) => JobOut::Failed(FileFailed { what: FileWhat::Library, refusal }),
        })
    })
}

/// The subtree a library part's bundle holds under its root.
fn read_part(bytes: &[u8], settle: &OpsSettle, into: Id<ComponentRec>) -> Result<PartRead, FileTrouble> {
    let bundle = read_bundle(bytes, &ReadLimits::STANDARD).map_err(FileTrouble::bundle)?;
    let carried = bundle.names.clone();
    let opened = open_bundle_with(bundle, settle, Derived::from_cache).map_err(FileTrouble::bundle)?;
    // THE NAMES THE PART'S RECORDS READ come with the part, so the copy put in reads its faces by name; a bundle of a
    // part written with a cache has them there, and a part of an earlier schema in the table its document kept
    let names = match (carried, opened.derived, &opened.opened.kept) {
        (Some(names), _, _) => names,
        (None, CacheRead::Read { derived }, _) => derived.names().clone(),
        (None, CacheRead::NoCache | CacheRead::Refused { .. }, Some(kept)) => kept.names.table(),
        (None, CacheRead::NoCache | CacheRead::Refused { .. }, None) => NameTable::EMPTY,
    };
    let doc = opened.opened.loaded.document;
    let view = doc.view();
    let root = view.root();
    let gone = FileTrouble::Document(Refusal::gone_whole());
    let top = view.components().children(root).next().map(|c| c.id).ok_or(gone)?;
    let graft = clone_subtree(&view, top, &names, &evaluate(&doc, settle)).map_err(FileTrouble::Document)?;
    Ok(PartRead { graft, into })
}

/// The job reading a part of the library.
fn read_part_job(bytes: Arc<[u8]>, settle: OpsSettle, into: Id<ComponentRec>) -> Box<dyn Job<JobOut>> {
    Box::new(move |_watch: &JobWatch<'_>| {
        JobEnd::Finished(match read_part(&bytes, &settle, into) {
            Ok(read) => JobOut::PartRead(Box::new(read)),
            Err(refusal) => JobOut::Failed(FileFailed { what: FileWhat::Library, refusal }),
        })
    })
}

/// The bundle of a component as a library part.
fn part_bundle(session: &Session, ask: SavePartAsk, producer: &Producer) -> Result<Bundle, FileTrouble> {
    let host = &session.host;
    let state = host.history.head();
    let Subproject { doc, names } =
        subproject_of(state, ask.component, host.derived.names(), &session.settle).map_err(FileTrouble::Document)?;
    let history = History::new(doc, UndoCap::FACTORY, &session.settle);
    let document = to_file(&history.head().doc, producer, history.ids());
    Ok(Bundle {
        kind: BundleKind::Part,
        document,
        cache: None,
        part: Some(ask.manifest),
        thumbnail: ask.thumbnail,
        upgraded: None,
        kept: None,
        names: Some(names),
    })
}

impl Session {
    /// Starts saving a component into the library. See the module documentation.
    pub(crate) fn save_part(&mut self, ask: SavePartAsk) -> FileOutcome {
        let place = ask.place.clone();
        let producer = self.producer.clone();
        let bundle = match part_bundle(self, ask, &producer) {
            Ok(bundle) => bundle,
            Err(trouble) => return self.refuse_file(&trouble),
        };
        let job = save_part_job(bundle, self.home.clone(), place);
        let id = self.jobs.spawn(library_spec(JobKind::Save, Phrase::new(key!("session-part-saving"))), job);
        self.host.jobs.library.insert(id);
        FileOutcome::Started(id)
    }

    /// Starts reading a part of the library to put into an assembly.
    pub(crate) fn insert_part(&mut self, ask: InsertPartAsk) -> FileOutcome {
        let job = read_part_job(ask.bundle, self.settle.clone(), ask.into);
        let id = self.jobs.spawn(library_spec(JobKind::Load, Phrase::new(key!("session-part-reading"))), job);
        self.host.jobs.library.insert(id);
        FileOutcome::Started(id)
    }

    /// A part saved into the library: said.
    pub(crate) fn landed_part_saved(&mut self, saved: &SavedPart) {
        let phrase = Phrase::new(key!("session-part-saved")).with("title", Arg::Text(saved.title.clone()));
        self.board.say(Notice { tone: Tone::Done, phrase }, Source::File);
    }

    /// A part of the library read: put in as one step.
    pub(crate) fn landed_part_read(&mut self, read: PartRead) -> OpOutcome {
        let PartRead { graft, into } = read;
        self.run(&OpRequest::Land(LandOp::Graft(Box::new(GraftPart { piece: graft, into }))))
    }
}
