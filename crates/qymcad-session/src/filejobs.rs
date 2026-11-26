//! The jobs of the files service: every touch of the disk the session makes runs here, off the window's thread.
//!
//! - load: the bytes of a bundle read, the document checked and built and the derived data of its cache read back by
//!   the rebuild's own reader ([`open_bundle_with`], [`Derived::from_cache`]) - for a file of an earlier schema, which
//!   holds no cache of this build, the meshes and faces it kept of its bodies laid out on the threads of the budget
//!   ([`kept_shown`]) to be shown until the rebuild lands - and, for a file opened by the person, the autosave of
//!   another run that is newer than the file looked for;
//! - save: the committed head written as a bundle through the one atomic save ([`save_bundle`]) with the cache section
//!   of the derived data of exactly that revision and the shapes of its bodies, then the autosave of the document
//!   removed, since the file now holds its work;
//! - autosave: the committed head and its manifest written to the run's autosave folder;
//! - forget: autosave folders removed (a save, a discard, a clean end);
//! - scan: the autosave folders other runs left, for the offers at start.
//!
//! A job holds what it writes as shared revisions (`Arc`s), never the history: a save writes exactly the revision it
//! was given, and the session marks exactly that revision saved.

use std::fs;
use std::io::ErrorKind;
use std::path::PathBuf;
use std::sync::Arc;

use qymcad_doc::{ComponentRec, DocKey, DocState, Document, Id, IdAlloc, Loaded, Producer, to_file};
use qymcad_home::{Home, Refusal as HomeRefusal, RunId, write_atomically};
use qymcad_io::{
    Bundle, BundleCache, BundleKind, CacheBytes, CacheRead, FileRefusal, KeptBytes, KeptGeometry, OverwriteGuard,
    ReadLimits, open_bundle_with, read_bundle, save_bundle,
};
use qymcad_jobs::{Job, JobEnd, JobWatch};
use qymcad_kernel_port::{BodyBlob, BodyBlobs, BodyKey as KernelKey, ReleasedBodies, ShapeBytes};
use qymcad_mesh::FaceTriangles;
use qymcad_ops::OpsSettle;
use qymcad_rebuild::{
    BodyKey, CacheRefusal, Derived, KeptNote, KeptShape, KeptVerdicts, KernelHost, ShapeHeld, Sheetness, ShownBody,
    shown_body,
};
use qymcad_threads::ThreadBudget;

use crate::autosave::{AutosaveManifest, RecoveryOffer, RunsSeen, manifest_in, newer_than, scan};
use crate::output::{FileFailed, FileWhat, JobOut};
use crate::trouble::FileTrouble;

/// Why a document is read.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum LoadPurpose {
    /// The person opened a file: it becomes the document's file.
    Open,
    /// A new document starts from a template: no file, clean.
    Template,
    /// An autosave is taken back: unsaved, its file the one the autosave belonged to.
    Recover(RecoveryOffer),
}

/// What a load reads.
pub(crate) struct LoadWork {
    /// The bundle.
    pub(crate) path: PathBuf,
    /// Why.
    pub(crate) purpose: LoadPurpose,
    /// The spec source the document's values are judged by.
    pub(crate) settle: OpsSettle,
    /// The program's home, where autosaves are looked for.
    pub(crate) home: Home,
    /// The threads the bodies a file of an earlier schema kept are laid out on.
    pub(crate) threads: ThreadBudget,
    /// This run, whose own autosave is not offered back to it.
    pub(crate) run: RunId,
    /// Which other runs are alive.
    pub(crate) runs: Arc<dyn RunsSeen>,
}

/// What the cache section of a bundle read gave.
#[derive(Debug)]
pub(crate) enum CacheGot {
    /// The derived data of the document and the shapes of its bodies.
    Read {
        /// The derived data.
        derived: Box<Derived>,
        /// The shapes.
        blobs: BodyBlobs,
    },
    /// The bundle, of an earlier schema, kept the meshes and faces of its bodies: shown until the rebuild lands.
    Kept {
        /// The kept bodies as derived data.
        derived: Box<Derived>,
        /// The shapes the released kernel kept of them, to be held at once and taken as landed by the first rebuild.
        released: Option<ReleasedShapes>,
        /// How many kept bodies did not read: left to the rebuild, and said to the person.
        unread: usize,
    },
    /// The bundle held no cache of this document.
    None,
    /// The rebuild refused its cache, and why: the document is rebuilt.
    Refused(CacheRefusal),
}

/// The shapes a file of the released program kept of its bodies, each under the body it became, and the names they
/// are read by: held by the document's kernel session as the file opens, and taken as landed by the first rebuild
/// rather than built again by their nodes.
#[derive(Debug)]
pub(crate) struct ReleasedShapes {
    /// The blobs and the names.
    pub(crate) bodies: ReleasedBodies,
    /// The bodies they are.
    pub(crate) taken: std::collections::BTreeSet<BodyKey>,
    /// The verdicts the file kept of its nodes, said as the released program said them on opening.
    pub(crate) kept: KeptVerdicts,
}

/// The shapes `kept` holds of the released kernel; `None` when it holds none, or when it holds the shapes of some
/// bodies of its nodes and not of others: a node whose body the file did not keep would be built by this build's
/// operations on a body the released kernel made, and stand otherwise than either program builds it. Reported
/// behaviour: a rounding the released program refused, its body not kept, built on the released shape of the node
/// before it on opening, and was refused at the first rebuild.
fn released_shapes(kept: &KeptGeometry) -> Option<ReleasedShapes> {
    let shaped: std::collections::BTreeSet<u64> =
        kept.bodies.iter().filter(|body| body.released.is_some()).map(|body| body.id).collect();
    if kept.names.ids().any(|id| !shaped.contains(&id)) {
        return None;
    }
    let mut blobs = Vec::new();
    let mut taken = std::collections::BTreeSet::new();
    for body in &kept.bodies {
        let (Some(bytes), Some(at)) = (body.released.as_ref(), kept.names.body(body.id)) else { continue };
        let key = BodyKey { node: at.node, slot: at.slot };
        let Ok(kernel) = key.kernel() else { continue };
        blobs.push(BodyBlob { body: kernel, shape: ShapeBytes::new(bytes.clone()) });
        taken.insert(key);
    }
    if blobs.is_empty() {
        return None;
    }
    let notes = kept.names.warnings().iter().map(|(node, warning)| (*node, kept_note(*warning))).collect();
    let verdicts = KeptVerdicts { notes, refused: kept.names.refused().clone() };
    Some(ReleasedShapes {
        bodies: ReleasedBodies { blobs, names: kept.names.released().to_vec() },
        taken,
        kept: verdicts,
    })
}

/// The note of the rebuild a warning the released program kept is said by.
fn kept_note(warning: qymcad_compat::KeptWarning) -> KeptNote {
    match warning {
        qymcad_compat::KeptWarning::EdgesDropped { asked, dropped } => KeptNote::EdgesDropped { asked, dropped },
        qymcad_compat::KeptWarning::FoundByPlace => KeptNote::FoundByPlace,
        qymcad_compat::KeptWarning::KeptAsItCame => KeptNote::KeptAsItCame,
        qymcad_compat::KeptWarning::SteppedBack => KeptNote::SteppedBack,
    }
}

/// A bundle read.
#[derive(Debug)]
pub(crate) struct LoadedFile {
    /// The bundle it was read from.
    pub(crate) path: PathBuf,
    /// Why.
    pub(crate) purpose: LoadPurpose,
    /// The document, checked and built.
    pub(crate) loaded: Loaded,
    /// What its cache gave.
    pub(crate) cache: CacheGot,
    /// An autosave of another run, newer than the file it belongs to.
    pub(crate) offer: Option<RecoveryOffer>,
    /// What bringing the document from an earlier schema did, when the file was of one: said once on opening.
    pub(crate) upgraded: Option<qymcad_compat::UpgradeNote>,
}

/// The load job.
pub(crate) fn load_job(work: LoadWork) -> Box<dyn Job<JobOut>> {
    Box::new(move |_watch: &JobWatch<'_>| {
        JobEnd::Finished(match load(work) {
            Ok(loaded) => JobOut::Loaded(Box::new(loaded)),
            Err(refusal) => JobOut::Failed(FileFailed { what: FileWhat::Open, refusal: FileTrouble::bundle(refusal) }),
        })
    })
}

fn load(work: LoadWork) -> Result<LoadedFile, FileRefusal> {
    let LoadWork { path, purpose, settle, home, threads, run, runs } = work;
    let bytes =
        fs::read(&path).map_err(|error| FileRefusal::Disk { refusal: HomeRefusal::read_failed(&path, &error) })?;
    let bundle = read_bundle(&bytes, &ReadLimits::STANDARD)?;
    let opened = open_bundle_with(bundle, &settle, Derived::from_cache)?;
    let upgraded = opened.opened.upgraded;
    let blobs = opened.opened.cache.map(|c| c.blobs);
    let cache = match (opened.derived, blobs) {
        (CacheRead::Read { derived }, Some(blobs)) => CacheGot::Read { derived: Box::new(derived), blobs },
        (CacheRead::Read { derived }, None) => {
            CacheGot::Read { derived: Box::new(derived), blobs: BodyBlobs::default() }
        }
        (CacheRead::NoCache, _) => match &opened.opened.kept {
            Some(kept) => {
                let shown = kept_shown(kept, &opened.opened.loaded.document, &threads);
                CacheGot::Kept {
                    derived: Box::new(shown.derived),
                    released: released_shapes(kept),
                    unread: shown.unread,
                }
            }
            None => CacheGot::None,
        },
        (CacheRead::Refused { why }, _) => CacheGot::Refused(why),
    };
    let offer = match purpose {
        LoadPurpose::Open => newer_than(&home, &run, &runs, &path),
        LoadPurpose::Template | LoadPurpose::Recover(_) => None,
    };
    Ok(LoadedFile { path, purpose, loaded: opened.opened.loaded, cache, offer, upgraded })
}

/// THE BODIES A FILE OF AN EARLIER SCHEMA KEPT, laid out as the derived data the file shows until its rebuild lands:
/// each body read and its edges found on a thread of the budget of its own. Measured on the shipped QymBoxPc-Case (45
/// bodies, 55 466 triangles): reading the kept meshes and faces is most of opening it. A body whose files do not read
/// is left to the rebuild, which makes it as it makes every body, and counted for the person to be told.
fn kept_shown(kept: &KeptGeometry, document: &Document, threads: &ThreadBudget) -> KeptShown {
    let names = &kept.names;
    let items: Vec<&KeptBytes> = kept.bodies.iter().collect();
    let laid = threads.map(items, |bytes: &KeptBytes| -> Option<ShownBody> {
        let body = qymcad_compat::kept_body(names, bytes.files()).ok()??;
        let faces = body.faces.into_iter().map(|f| FaceTriangles { name: f.name, triangles: f.triangles }).collect();
        shown_body(KeptShape { body: body.body.into(), mesh: body.mesh, faces }).ok()
    });
    let read: Vec<Option<ShownBody>> = laid.into_iter().map(|answer| answer.ok().flatten()).collect();
    let unread = read.iter().filter(|body| body.is_none()).count();
    let shown = read.into_iter().flatten().collect();
    let derived = Derived::shown_until_rebuilt(document.view(), document.authored_key(), shown, &names.held());
    KeptShown { derived, unread }
}

/// The bodies a file of an earlier schema kept, as derived data, and how many of them did not read.
struct KeptShown {
    derived: Derived,
    unread: usize,
}

/// What a save writes.
pub(crate) struct SaveWork {
    /// Where.
    pub(crate) path: PathBuf,
    /// The revision written.
    pub(crate) state: DocState,
    /// The allocator, for the `next_id` the file stores.
    pub(crate) ids: IdAlloc,
    /// The build writing it.
    pub(crate) producer: Producer,
    /// A project or a template.
    pub(crate) kind: BundleKind,
    /// Autosave folders the file now holds the work of, removed once it is written.
    pub(crate) forget: Vec<PathBuf>,
    /// What the cache section is written from; none for a part or a template, which keep no cache.
    pub(crate) cache: Option<CacheWork>,
    /// The component worked in, which opening the file goes back to.
    pub(crate) opened_in: Option<Id<ComponentRec>>,
}

/// What the cache section of a bundle is written from ([`cache_of`]).
pub(crate) struct CacheWork {
    /// The derived data, written when it is of the revision written.
    pub(crate) derived: Arc<Derived>,
    /// The document's kernel, to save the shapes of the bodies it holds.
    pub(crate) kernel: KernelHost,
    /// The shapes the bundle the document was opened from saved, for bodies not loaded since.
    pub(crate) blobs: Arc<BodyBlobs>,
}

/// A save that wrote its file.
#[derive(Clone, Debug)]
pub(crate) struct SavedFile {
    /// Where.
    pub(crate) path: PathBuf,
    /// The key of the revision written.
    pub(crate) key: DocKey,
}

/// The bundle of a revision, without a cache section, naming the component worked in.
fn bundle_of(
    state: &DocState,
    ids: &IdAlloc,
    producer: &Producer,
    kind: BundleKind,
    opened_in: Option<Id<ComponentRec>>,
) -> Bundle {
    let mut document = to_file(&state.doc, producer, ids);
    document.components.opened_in = opened_in;
    Bundle { kind, document, cache: None, part: None, thumbnail: None, upgraded: None, kept: None, names: None }
}

/// The cache section of derived data of the revision `state`: the derived data as the rebuild writes it, and the
/// shapes of its exact bodies - saved by the kernel for the bodies it holds, taken over from the bundle opened for the
/// bodies not loaded since. `None` when the derived data is of another revision, or does not write: the file is
/// then saved without a cache and rebuilt when opened.
fn cache_of(state: &DocState, work: &CacheWork) -> Option<BundleCache> {
    let CacheWork { derived, kernel, blobs: opened } = work;
    if derived.for_key() != Some(state.key) {
        return None;
    }
    let bytes = derived.to_cache().ok()?;
    let exact = |sheet: Sheetness| sheet != Sheetness::Mesh;
    let held: Vec<KernelKey> = derived
        .bodies()
        .iter()
        .filter(|(_, b)| exact(b.sheet) && b.shape == ShapeHeld::InKernel)
        .filter_map(|(key, _)| key.kernel().ok())
        .collect();
    let waiting: Vec<KernelKey> = derived
        .bodies()
        .iter()
        .filter(|(_, b)| exact(b.sheet) && b.shape == ShapeHeld::BlobOnly)
        .filter_map(|(key, _)| key.kernel().ok())
        .collect();
    // A kernel that cannot save the shapes leaves them out of the cache: the cache says the bodies are in the bundle,
    // the open finds no blob for them, and their nodes are built again, which is slower and never wrong.
    let mut blobs = kernel.with(|session| session.save_bodies(&held)).unwrap_or_default();
    blobs.blobs.extend(opened.blobs.iter().filter(|b| waiting.contains(&b.body)).cloned());
    Some(BundleCache { derived: CacheBytes { bytes }, blobs })
}

/// The save job. Not stoppable: a file write stopped halfway is a broken file.
pub(crate) fn save_job(work: SaveWork) -> Box<dyn Job<JobOut>> {
    Box::new(move |_watch: &JobWatch<'_>| {
        let SaveWork { path, state, ids, producer, kind, forget, cache, opened_in } = work;
        let mut bundle = bundle_of(&state, &ids, &producer, kind, opened_in);
        bundle.cache = cache.and_then(|cache| cache_of(&state, &cache));
        JobEnd::Finished(match save_bundle(&path, &bundle, OverwriteGuard::RefuseEmptyOverFull) {
            Ok(_) => {
                remove_folders(&forget);
                JobOut::Saved(SavedFile { path, key: state.key })
            }
            Err(refusal) => JobOut::Failed(FileFailed { what: FileWhat::Save, refusal: FileTrouble::bundle(refusal) }),
        })
    })
}

/// What an autosave writes.
pub(crate) struct AutosaveWork {
    /// The run's autosave folder, where the manifest goes.
    pub(crate) folder: PathBuf,
    /// Where the bundle goes: beside the document's file, or in the run's folder.
    pub(crate) file: PathBuf,
    /// The revision written: the committed head.
    pub(crate) state: DocState,
    /// The allocator.
    pub(crate) ids: IdAlloc,
    /// The build writing it.
    pub(crate) producer: Producer,
    /// The manifest written beside it.
    pub(crate) manifest: AutosaveManifest,
    /// What the cache section is written from.
    pub(crate) cache: CacheWork,
    /// The component worked in, which taking the autosave back goes back to.
    pub(crate) opened_in: Option<Id<ComponentRec>>,
}

/// The autosave job: the bundle first, then the manifest, so a manifest never names a bundle not written. The bundle
/// carries the cache section as a save's does,
/// so taking it back opens from the cache instead of building the whole timeline again.
pub(crate) fn autosave_job(work: AutosaveWork) -> Box<dyn Job<JobOut>> {
    Box::new(move |_watch: &JobWatch<'_>| {
        let AutosaveWork { folder, file, state, ids, producer, manifest, cache, opened_in } = work;
        let mut bundle = bundle_of(&state, &ids, &producer, BundleKind::Project, opened_in);
        bundle.cache = cache_of(&state, &cache);
        let folder_made = fs::create_dir_all(&folder)
            .map_err(|error| FileRefusal::Disk { refusal: HomeRefusal::write_failed(&folder, &error) });
        let written = folder_made
            .and_then(|()| save_bundle(&file, &bundle, OverwriteGuard::RefuseEmptyOverFull))
            .and_then(|_| {
                let at = manifest_in(&folder);
                let text = manifest.to_text().map_err(|_| FileRefusal::Disk {
                    refusal: HomeRefusal::write_failed(&at, &std::io::Error::from(ErrorKind::InvalidData)),
                })?;
                write_atomically(&at, text.as_bytes()).map_err(|refusal| FileRefusal::Disk { refusal })
            });
        JobEnd::Finished(match written {
            Ok(()) => JobOut::Autosaved,
            Err(refusal) => {
                JobOut::Failed(FileFailed { what: FileWhat::Autosave, refusal: FileTrouble::bundle(refusal) })
            }
        })
    })
}

/// Removes autosaves: a run's folder with the autosave its manifest names beside a file, or an autosave file itself;
/// what is already gone is removed.
fn remove_folders(folders: &[PathBuf]) {
    for folder in folders {
        // What cannot be removed stays on the disk and is offered back at a later start; the person then discards it.
        // Nothing else depends on its removal.
        if folder.is_file() {
            let _kept = fs::remove_file(folder);
            continue;
        }
        let named = fs::read_to_string(manifest_in(folder)).ok().and_then(|text| AutosaveManifest::of_text(&text));
        if let Some(manifest) = named.filter(|manifest| !manifest.autosave.starts_with(folder)) {
            let _kept = fs::remove_file(&manifest.autosave);
        }
        let _kept = fs::remove_dir_all(folder);
    }
}

/// The job removing autosave folders.
pub(crate) fn forget_job(folders: Vec<PathBuf>) -> Box<dyn Job<JobOut>> {
    Box::new(move |_watch: &JobWatch<'_>| {
        remove_folders(&folders);
        JobEnd::Finished(JobOut::Forgot)
    })
}

/// The job looking for the autosave folders other runs left.
pub(crate) fn scan_job(home: Home, run: RunId, runs: Arc<dyn RunsSeen>) -> Box<dyn Job<JobOut>> {
    Box::new(move |_watch: &JobWatch<'_>| JobEnd::Finished(JobOut::Found(scan(&home, &run, &runs))))
}
