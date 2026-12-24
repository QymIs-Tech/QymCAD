//! THE IMPORT DOOR: one door for every file brought into the document, the extension deciding what it becomes - the
//! table of formats ([`qymcad_io::FORMATS`]) says whether it lands as solids, as mesh pieces or as the curves of a
//! sketch. A file of a kind the program does not read is refused naming the file, never with a reader's error about a
//! format the file was never in.
//!
//! The file is read once, in a job: an exact file by the document's kernel ([`qymcad_kernel_port::KernelSession::read`]),
//! a mesh or a drawing by the formats ([`read_mesh`], [`read_drawing`]); an IGES file holding no solid is a drawing.
//! What is read waits as a pending landing ([`PendingLanding`]) when the person has to answer first: a model whose
//! file names no unit, whose size is past what any part is (measured on sample files: a cube came in at 1 mm and a
//! cow at 10 mm, and an IGES bearing and a hammer that both say "millimetres" at 0.1 mm and 38.9 m), or every model
//! when the settings ask so; a drawing always, for the plane its sketch lies on. The answer ([`Session::answer`]) lands
//! it through the edit door as one step ([`LandOp`]), the file embedded by that step and by nothing before, so a
//! landing dropped leaves no file behind. A file of an embedded original is brought in again the same way
//! ([`ImportFrom::Embedded`]). A file left while it is read ([`Session::drop_read`]) stops being read: between the
//! pieces of the file on the disk, and inside the kernel for an exact one.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use qymcad_doc::{
    AnyId, ComponentKind, ComponentRec, Id, Refusal, RefusalPlace, SourceItem, SourceRec, TriangleColours, ValueInput,
};
use qymcad_home::Refusal as HomeRefusal;
use qymcad_io::{
    EmbeddedSide, FileRefusal, FileUnit, FileUnitSeen, FolderSide, FormatId, KeptSide, Lands, LeftOutCount,
    NumberedPiece, ReadLimits, Shown, SideFiles, TreeIndex, format_of, format_of_extension, read_drawing, read_mesh,
};
use qymcad_jobs::{Job, JobEnd, JobKind, JobSpec, JobWatch, Presence, Stoppable};
use qymcad_kernel_port::{ExactFormat, ExactTree, ExchangeError, ExchangeSource, Stop};
use qymcad_math::{Box3, Point3, Rgb, Vec3};
use qymcad_notice::{Notice, Source};
use qymcad_ops::{
    ContextPath, DrawingCurves, ImportScale, Imported, LandDrawing, LandImport, LandOp, MeshPieceRead, MeshTree,
    OpRequest, SketchSeat, SourceFile,
};
use qymcad_phrase::{Arg, Phrase, Said, Tone, key};
use qymcad_rebuild::KernelHost;
use qymcad_settings::ImportAsk;
use qymcad_threads::ThreadBudget;

use crate::export::ShownNames;
use crate::files::FileOutcome;
use crate::host::GestureOf;
use crate::output::{FileFailed, FileWhat, JobOut};
use crate::session::Session;
use crate::trouble::FileTrouble;
use crate::{GestureStep, OpOutcome};

mod off_disk;
mod units;

use off_disk::{OffDisk, off_disk};
pub use units::{Factors, ImportUnits, ModelSize, unit_by_factor};

/// A file to bring in, and the names the window shows for the components already here: what the components that come
/// in are told apart from ([`qymcad_ops::LandImport::shown`]).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ImportRequest {
    /// Where the file comes from.
    pub from: ImportFrom,
    /// The names of the components as the tree shows them.
    pub names: ShownNames,
}

/// Where an imported file comes from.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ImportFrom {
    /// A file chosen by the person.
    File(PathBuf),
    /// An original the document embeds, brought in again.
    Embedded(Id<SourceRec>),
}

/// Why a model is asked about before it lands.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AskWhy {
    /// Its file names no unit.
    NoUnit,
    /// Its size is past what a part is.
    OddSize,
    /// The settings ask on every import.
    Always,
}

/// The question about the units and the factor of a model.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ScaleQuestion {
    /// Why it is asked.
    pub why: AskWhy,
    /// Whether the file names its unit.
    pub unit: FileUnitSeen,
    /// The size of the model's box as read, in mm; `None` for a model of no point.
    pub size: Option<Vec3>,
    /// The unit the last file of this format that named none was taken in: the question starts there, and the model
    /// is shown in it while the question waits.
    pub start: Option<FileUnit>,
}

/// The unit an answer takes a model in: the unit named, or the unit whose length is the factor typed.
fn unit_of(answer: &PendingAnswer) -> Option<FileUnit> {
    match answer {
        PendingAnswer::Unit(unit) => Some(*unit),
        PendingAnswer::Scale(ImportScale::AsFile) => Some(FileUnit::Millimetre),
        PendingAnswer::Scale(ImportScale::Factor(ValueInput::Literal(factor))) => unit_by_factor(*factor),
        PendingAnswer::Scale(ImportScale::Factor(ValueInput::Formula(_)))
        | PendingAnswer::Seat(_)
        | PendingAnswer::Drop => None,
    }
}

/// What a pending landing asks.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum PendingQuestion {
    /// The units and the factor of a model: answered by [`PendingAnswer::Scale`] or [`PendingAnswer::Unit`].
    Scale(ScaleQuestion),
    /// The plane the sketch of a drawing lies on and its part: answered by [`PendingAnswer::Seat`].
    Seat,
}

/// The plane and the part a drawing lands on.
#[derive(Clone, Debug, PartialEq)]
pub struct SeatAnswer {
    /// The plane.
    pub seat: SketchSeat,
    /// The part the sketch belongs to.
    pub part: Id<ComponentRec>,
}

/// The person's answer to a pending landing.
#[derive(Clone, Debug, PartialEq)]
pub enum PendingAnswer {
    /// The model taken at this factor.
    Scale(ImportScale),
    /// The model taken as drawn in this unit.
    Unit(FileUnit),
    /// The drawing laid on this plane.
    Seat(SeatAnswer),
    /// Nothing lands; the file is not embedded.
    Drop,
}

/// What a file read for an import holds.
#[derive(Clone, Debug)]
enum ImportContent {
    /// Solids or mesh pieces.
    Model {
        /// The tree read.
        imported: Imported,
        /// Whether the file names its unit.
        unit: FileUnitSeen,
        /// The size of the model's box, in mm.
        size: Option<Vec3>,
    },
    /// The curves of a sketch.
    Drawing {
        /// The curves.
        curves: DrawingCurves,
        /// What of the file did not come in as the file has it, by kind and why.
        left_out: Vec<LeftOutCount>,
        /// Whether the curves are what the file places, or the definitions of a library that places nothing.
        shown: Shown,
    },
}

/// A file read for an import, waiting to land.
#[derive(Clone, Debug)]
pub(crate) struct ImportRead {
    /// The format it was read as.
    format: FormatId,
    /// The file, to be embedded by the landing.
    source: SourceFile,
    /// What it holds.
    content: ImportContent,
    /// The names of the components as the tree showed them when the file was asked for.
    names: ShownNames,
}

/// A file read and waiting for the person's answer before it lands.
#[derive(Clone, Debug)]
pub struct PendingLanding {
    read: ImportRead,
    question: PendingQuestion,
    /// The answer tried last ([`Session::try_answer`]): what the preview shows, and what the file lands at when the
    /// next file comes in before it is answered.
    tried: Option<PendingAnswer>,
}

impl PendingLanding {
    /// The name of the file waiting.
    #[must_use]
    pub fn file(&self) -> &str {
        &self.read.source.file_name
    }

    /// What is asked.
    #[must_use]
    pub fn question(&self) -> PendingQuestion {
        self.question
    }
}

/// An answer that does not answer the question asked.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum AnswerRefused {
    /// No landing waits.
    NothingWaits,
    /// The answer is of another question: a plane for a model, a unit for a drawing.
    OtherQuestion,
}

impl Said for AnswerRefused {
    fn phrase(&self) -> Phrase {
        match self {
            AnswerRefused::NothingWaits => Phrase::new(key!("session-pending-nothing")),
            AnswerRefused::OtherQuestion => Phrase::new(key!("session-pending-other-answer")),
        }
    }

    fn tone(&self) -> Tone {
        match self {
            AnswerRefused::NothingWaits | AnswerRefused::OtherQuestion => Tone::Refusal,
        }
    }
}

/// The refusal of an answer.
fn answer_refused(why: AnswerRefused) -> Refusal {
    Refusal::told(&why, RefusalPlace::Whole)
}

/// The bytes an import job reads.
enum ImportBytes {
    /// A file on the disk, with the folder its side files (an OBJ's materials, a glTF's buffers) are read from.
    File(PathBuf),
    /// An embedded original, with the side files it keeps.
    Embedded(SourceFile),
}

/// What an import job reads with.
struct ImportWork {
    from: ImportBytes,
    kernel: KernelHost,
    names: ShownNames,
    /// The threads the curves of a drawing are cut on.
    threads: ThreadBudget,
}

/// The import job. Asked to stop, it ends as stopped whatever its reading came to: a file cut short may read as a
/// broken one.
fn import_job(work: ImportWork) -> Box<dyn Job<JobOut>> {
    Box::new(move |watch: &JobWatch<'_>| {
        let read = read_import(work, watch.stop);
        if watch.stop.asked() {
            return JobEnd::Stopped;
        }
        JobEnd::Finished(match read {
            Ok(read) => JobOut::Imported(Box::new(read)),
            Err(refusal) => JobOut::Failed(FileFailed { what: FileWhat::Import, refusal }),
        })
    })
}

/// The name of a file, or the path when it has none.
fn file_name_of(path: &Path) -> String {
    path.file_name().map_or_else(|| path.display().to_string(), |n| n.to_string_lossy().into_owned())
}

/// The bytes of an import with where its side files are read from.
struct Opened {
    source: SourceFile,
    beside: Beside,
}

/// Where the side files of an import are read from.
enum Beside {
    /// The folder of the file on the disk.
    Folder(FolderSide),
    /// The side files the source keeps: an embedded original's, none for a file with no folder.
    Kept,
}

/// Reads the file of an import the way its extension says, `stop` heard while the disk and the kernel read it.
fn read_import(work: ImportWork, stop: &dyn Stop) -> Result<ImportRead, FileTrouble> {
    let ImportWork { from, kernel, names, threads } = work;
    let Opened { mut source, beside } = match from {
        ImportBytes::File(path) => {
            let extension = path.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default();
            let read = off_disk(&path, stop).map_err(|error| {
                let refusal = FileRefusal::Disk { refusal: HomeRefusal::read_failed(&path, &error) };
                match format_of(&path) {
                    Some(format) => FileTrouble::reading(format.id)(refusal),
                    None => FileTrouble::bundle(refusal),
                }
            })?;
            let OffDisk::Whole(bytes) = read else { return Err(FileTrouble::Exchange(ExchangeError::Stopped)) };
            let beside = path.parent().map_or(Beside::Kept, |folder| Beside::Folder(FolderSide::new(folder.into())));
            let file_name = file_name_of(&path);
            Opened { source: SourceFile { file_name, extension, bytes: bytes.into(), side: Vec::new() }, beside }
        }
        ImportBytes::Embedded(source) => Opened { source, beside: Beside::Kept },
    };
    let format = format_of_extension(&source.extension)
        .ok_or_else(|| FileTrouble::Unknown { file: source.file_name.clone() })?;
    let limits = ReadLimits::STANDARD;
    let content = match format.reads {
        Some(Lands::Solid) => exact(ExactRead {
            kernel: &kernel,
            drawing: DrawingRead { source: &source, format: format.id, threads: &threads },
            stop,
        })?,
        Some(Lands::Mesh) => {
            // THE SIDE FILES THE READER READ ARE KEPT WITH THE FILE, so the rebuild reads it again from the document
            // alone ([`crate::pieces`]), as the released bundle kept the meshes themselves
            let embedded = EmbeddedSide { files: &source.side };
            let from: &dyn SideFiles = match &beside {
                Beside::Folder(folder) => folder,
                Beside::Kept => &embedded,
            };
            let kept = KeptSide::new(from);
            let tree =
                read_mesh(source.bytes.bytes(), format.id, &limits, &kept).map_err(FileTrouble::reading(format.id))?;
            source.side = kept.into_read();
            mesh_content(&tree)
        }
        Some(Lands::Drawing) => drawing(DrawingRead { source: &source, format: format.id, threads: &threads })?,
        Some(Lands::Project | Lands::Part) | None => return Err(FileTrouble::NotLanded { format: format.name }),
    };
    Ok(ImportRead { format: format.id, source, content, names })
}

/// What an exact file is read with.
#[derive(Clone, Copy)]
struct ExactRead<'a> {
    kernel: &'a KernelHost,
    /// The file, read as a drawing where the kernel takes no solid from it.
    drawing: DrawingRead<'a>,
    stop: &'a dyn Stop,
}

/// What a drawing is read with.
#[derive(Clone, Copy)]
struct DrawingRead<'a> {
    source: &'a SourceFile,
    format: FormatId,
    /// The threads its curves are cut on.
    threads: &'a ThreadBudget,
}

/// An exact file read by the kernel; an IGES file the kernel takes no solid from read as a drawing.
fn exact(read: ExactRead<'_>) -> Result<ImportContent, FileTrouble> {
    let ExactRead { kernel, drawing: as_drawing, stop } = read;
    let DrawingRead { source, format, .. } = as_drawing;
    let exact = ExactFormat::try_from(format).map_err(FileTrouble::reading(format))?;
    let file = ExchangeSource::Bytes { bytes: Arc::clone(source.bytes.bytes()) };
    match kernel.with(|session| session.read(&file, exact, stop)) {
        Ok(tree) => {
            let size = exact_size(&tree);
            Ok(ImportContent::Model {
                imported: Imported::Exact(tree),
                unit: FileUnitSeen::Stated(FileUnit::Millimetre),
                size,
            })
        }
        // AN IGES THE KERNEL TAKES NO SOLID FROM IS A DRAWING, when it could not read it or found nothing inside: a library of chip cells
        // (curves and subfigures, not one face) is no model, and the drawing reader says why when it is no drawing
        // either. Reported behaviour: such a library did not open at all.
        Err(ExchangeError::NotReadable { .. } | ExchangeError::NothingInside { .. }) if exact == ExactFormat::Iges => {
            drawing(as_drawing)
        }
        Err(error) => Err(FileTrouble::Exchange(error)),
    }
}

/// The curves of a drawing, with the regions they enclose found.
fn drawing(read: DrawingRead<'_>) -> Result<ImportContent, FileTrouble> {
    let DrawingRead { source, format, threads } = read;
    let read =
        read_drawing(source.bytes.bytes(), format, &ReadLimits::STANDARD).map_err(FileTrouble::reading(format))?;
    Ok(ImportContent::Drawing {
        curves: DrawingCurves::arranged(read.curves, threads),
        left_out: read.left_out,
        shown: read.shown,
    })
}

/// The size of a box, `None` for a box of no point.
fn size_of(points: impl IntoIterator<Item = Point3>) -> Option<Vec3> {
    match Box3::of_points(points) {
        Box3::Empty => None,
        spanned @ Box3::Spanned(_) => Some(spanned.size()),
    }
}

/// The size of an exact tree: the boxes of its solids where the tree places them.
fn exact_size(tree: &ExactTree) -> Option<Vec3> {
    let mut world = Vec::with_capacity(tree.nodes.len());
    let mut points = Vec::new();
    for node in &tree.nodes {
        let above = node
            .parent
            .and_then(|p| usize::try_from(p.index).ok())
            .and_then(|p| world.get(p).copied())
            .unwrap_or(qymcad_math::Placement::IDENTITY);
        let at = node.place.then(above);
        world.push(at);
        let solid = node.solid.and_then(|s| usize::try_from(s.index).ok()).and_then(|s| tree.solids.get(s));
        if let Some(Box3::Spanned(span)) = solid.map(|solid| solid.bounds) {
            points.extend(span.corners().into_iter().map(|corner| at.point(corner)));
        }
    }
    size_of(points)
}

/// The pieces of a mesh file, numbered as the rebuild reads them back from the embedded file: by their place among
/// the nodes that carry a piece, a repeat counted again at every node that repeats it.
fn mesh_content(tree: &qymcad_io::MeshTree) -> ImportContent {
    let world = tree.world_places();
    let mut pieces = Vec::new();
    let mut points = Vec::new();
    for NumberedPiece { number, at: TreeIndex { place }, piece } in tree.numbered_pieces() {
        let Some(node) = tree.nodes().get(place) else { continue };
        let at = world.get(place).copied().unwrap_or(qymcad_math::Placement::IDENTITY);
        points.extend(piece.mesh.vertices().iter().map(|p| at.point(*p)));
        pieces.push(MeshPieceRead {
            name: node.name.clone(),
            place: at,
            item: SourceItem { index: qymcad_value::count32(number) },
            colour: piece.colour,
            triangles: piece
                .triangle_colours
                .iter()
                .map(|c| c.or(piece.colour))
                .collect::<Option<Vec<Rgb>>>()
                .as_deref()
                .and_then(TriangleColours::of_triangles),
        });
    }
    ImportContent::Model { imported: Imported::Mesh(MeshTree { pieces }), unit: tree.unit(), size: size_of(points) }
}

/// Why a model is asked about before it lands, or `None` when it lands as read.
fn ask_why(asking: ImportAsk, unit: FileUnitSeen, size: Option<Vec3>) -> Option<AskWhy> {
    if asking == ImportAsk::Always {
        return Some(AskWhy::Always);
    }
    if unit == FileUnitSeen::NotStated {
        return Some(AskWhy::NoUnit);
    }
    let largest = size.map_or(0.0, |s| s.x.max(s.y).max(s.z));
    (ModelSize::of(largest) != ModelSize::Usual).then_some(AskWhy::OddSize)
}

/// WHETHER A JOB OF `kind` MAY BE LET GO from its card ([`Session::drop_read`]): the reading of a file brought in or
/// of a project opening, as the released cards offered; nothing else.
#[must_use]
pub fn lets_go(kind: JobKind) -> bool {
    match kind {
        JobKind::Import | JobKind::Load => true,
        JobKind::Rebuild
        | JobKind::Save
        | JobKind::Autosave
        | JobKind::Upkeep
        | JobKind::Export
        | JobKind::Trial
        | JobKind::Recognise
        | JobKind::RaiseImports
        | JobKind::Interference
        | JobKind::Question => false,
    }
}

/// What the card of a file brought in says, as the released card said it: "Importing STEP..." by the format its
/// extension names, a solid's words for an exact file and a mesh's for a mesh; "Reading the file..." for a file of no
/// format known yet.
fn import_label(bytes: &ImportBytes) -> Phrase {
    let format = match bytes {
        ImportBytes::File(path) => format_of(path),
        ImportBytes::Embedded(source) => format_of_extension(&source.extension),
    };
    let Some(format) = format else {
        return Phrase::new(key!("session-import-running"));
    };
    let key = if format.reads == Some(Lands::Mesh) { key!("g-import-mesh") } else { key!("io-exact-importing") };
    Phrase::new(key).with("format", Arg::Text(format.name.to_owned()))
}

/// The factor of a unit: the file's own numbers for millimetres.
fn scale_of(unit: FileUnit) -> ImportScale {
    if unit == FileUnit::Millimetre {
        ImportScale::AsFile
    } else {
        ImportScale::Factor(ValueInput::Literal(unit.length().mm))
    }
}

impl Session {
    /// Starts reading a file to import. See the module documentation.
    pub(crate) fn import(&mut self, ask: ImportRequest) -> FileOutcome {
        let ImportRequest { from, names } = ask;
        let bytes = match from {
            ImportFrom::File(path) => ImportBytes::File(path),
            ImportFrom::Embedded(id) => {
                let state = self.host.history.head().clone();
                let Some(source) = state.view().source(id) else {
                    return FileOutcome::Refused(Refusal::gone(AnyId::Source(id)));
                };
                ImportBytes::Embedded(SourceFile {
                    file_name: source.file_name.clone(),
                    extension: source.extension.clone(),
                    bytes: source.bytes.clone(),
                    side: source.side.clone(),
                })
            }
        };
        // the panels round the view are held while a file is brought in, as the released import muted them: an edit
        // made there would land beside a document about to change; the view and the card that leaves it stay live
        let spec = JobSpec {
            kind: JobKind::Import,
            presence: Presence::Barrier,
            label: import_label(&bytes),
            stoppable: Stoppable::Yes,
        };
        let work = ImportWork { from: bytes, kernel: self.host.kernel.clone(), names, threads: self.threads.clone() };
        let id = self.jobs.spawn(spec, import_job(work));
        self.host.jobs.imports.insert(id);
        FileOutcome::Started(id)
    }

    /// THE FILE BEING READ AS `id` LEFT - a file brought in or a project opening, as the released card's "Cancel
    /// import" offered for both: the reading of a file brought in stops at its next step and gives its memory and the
    /// kernel back; a project opening reads on, and what it reads is let go when it lands. The window is the person's
    /// again now and the document shown stays. `false` when no such read runs as `id`.
    pub fn drop_read(&mut self, id: qymcad_jobs::JobId) -> bool {
        let dropped = self.host.jobs.imports.remove(&id) || self.loads.remove(&id).is_some();
        if dropped {
            // a project opening is not stoppable, and a job already ended has nothing to stop
            let _heard = self.jobs.stop(id);
            let phrase = Phrase::new(key!("in-import-cancelled"));
            self.board.say(Notice { tone: Tone::Info, phrase }, Source::File);
        }
        dropped
    }

    /// The jobs running that someone waits for: an import the person left runs to its next step, a project opening to
    /// its end, but no card, sign or barrier stands for them any more.
    pub(crate) fn running_wanted(&self) -> Vec<qymcad_jobs::RunningView> {
        let waited = |id: &qymcad_jobs::JobId| self.host.jobs.imports.contains(id) || self.loads.contains_key(id);
        let left = |job: &qymcad_jobs::RunningView| lets_go(job.kind) && !waited(&job.id);
        self.jobs.running().into_iter().filter(|job| !left(job)).collect()
    }

    /// A file read for an import: it lands at once, or waits for the person's answer.
    pub(crate) fn landed_import(&mut self, read: ImportRead) {
        self.keep_pending();
        let question = match &read.content {
            ImportContent::Model { imported, unit, size } => {
                if let Imported::Exact(tree) = imported
                    && let Some(notice) = crate::left_out::skipped_notice(tree)
                {
                    self.board.say(notice, Source::File);
                }
                let Some(why) = ask_why(self.general.import_ask, *unit, *size) else {
                    let _landed = self.land(read, PendingAnswer::Scale(ImportScale::AsFile));
                    return;
                };
                let start = match unit {
                    FileUnitSeen::NotStated => self.import_units.of(read.format),
                    FileUnitSeen::Stated(_) => None,
                };
                PendingQuestion::Scale(ScaleQuestion { why, unit: *unit, size: *size, start })
            }
            ImportContent::Drawing { curves, left_out, shown } => {
                if *shown == Shown::DefinitionsOnly {
                    // an IGES defines subfigures, a DXF blocks: each said in its own words
                    let phrase = Phrase::new(match read.format {
                        FormatId::Iges => key!("io-iges-definitions-only"),
                        FormatId::Qcad
                        | FormatId::Qpart
                        | FormatId::Step
                        | FormatId::Stl
                        | FormatId::Obj
                        | FormatId::Ply
                        | FormatId::Glb
                        | FormatId::ThreeMf
                        | FormatId::Amf
                        | FormatId::Dxf
                        | FormatId::Svg => key!("session-drawing-definitions-only"),
                    });
                    self.board.say(Notice { tone: Tone::Warning, phrase }, Source::File);
                }
                for notice in crate::left_out::left_out_notices(read.format, left_out) {
                    self.board.say(notice, Source::File);
                }
                // A DRAWING OF NO CURVE IS REFUSED once what it held is named, and one of curves asks where it lands,
                // said last so the question stands on the line after what did not come in
                if curves.curves().is_empty() {
                    let phrase = Phrase::new(key!("g-import-empty"));
                    self.board.say(Notice { tone: Tone::Refusal, phrase }, Source::File);
                    return;
                }
                let count = Arg::count(curves.curves().len());
                let phrase = Phrase::new(key!("g-import-place")).with("n", count);
                self.board.say(Notice { tone: Tone::Info, phrase }, Source::File);
                PendingQuestion::Seat
            }
        };
        self.host.pending = Some(PendingLanding { read, question, tried: None });
        // A MODEL ASKED ABOUT IS SHOWN WHILE IT IS ASKED, in the unit remembered for its format or as the file has it
        //
        if let PendingQuestion::Scale(ScaleQuestion { start, .. }) = question {
            let first = start.map_or(PendingAnswer::Scale(ImportScale::AsFile), PendingAnswer::Unit);
            let _shown = self.try_answer(&first);
        }
    }

    /// A FILE STILL WAITING WHEN THE NEXT ONE COMES IN IS KEPT AS IT STANDS: a model lands at the answer tried last that
    /// the landing took, which the view shows; a drawing waiting for its plane, or a model that does not land, is
    /// dropped and said so, as the next file takes the place of the one in hand. Nothing waiting is lost without a
    /// word.
    fn keep_pending(&mut self) {
        let Some(pending) = self.host.pending.as_ref() else { return };
        let landed = match pending.question {
            PendingQuestion::Scale(_) => {
                let as_shown = pending.tried.clone().unwrap_or(PendingAnswer::Scale(ImportScale::AsFile));
                matches!(self.answer(as_shown), OpOutcome::Done { .. })
            }
            PendingQuestion::Seat => false,
        };
        // a drawing waits for a plane no next file gives, and a model the landing refused or could not run now
        // stays out: the file is dropped and said so
        if !landed {
            self.host.pending = None;
            let phrase = Phrase::new(key!("in-import-cancelled"));
            self.board.say(Notice { tone: Tone::Info, phrase }, Source::File);
        }
    }

    /// TRIES AN ANSWER TO A PENDING MODEL BEFORE IT IS GIVEN: the model is shown landed at the factor of `answer` - a
    /// unit or a factor - as a gesture of the landing, so the view follows the factor being chosen while nothing is a
    /// step; another try replaces it, [`Session::answer`] lands it as one step, and anything else that moves the
    /// history drops it and leaves the file waiting. Refused for a drawing, whose plane is not tried, and for an answer
    /// of another question.
    pub fn try_answer(&mut self, answer: &PendingAnswer) -> OpOutcome {
        let Some(pending) = self.host.pending.as_ref() else {
            return OpOutcome::Refused(answer_refused(AnswerRefused::NothingWaits));
        };
        let tried = matches!(
            (&pending.question, answer),
            (PendingQuestion::Scale(_), PendingAnswer::Scale(_) | PendingAnswer::Unit(_))
        );
        if !tried {
            return OpOutcome::Refused(answer_refused(AnswerRefused::OtherQuestion));
        }
        let Some(request) = self.landing_request(pending.read.clone(), answer.clone()) else {
            return OpOutcome::Refused(answer_refused(AnswerRefused::OtherQuestion));
        };
        let outcome = if self.host.gesture.as_ref().is_some_and(|g| g.of == GestureOf::Landing) {
            self.gesture(GestureStep::Update(request))
        } else {
            let begun = self.gesture(GestureStep::Begin(request));
            if let Some(open) = self.host.gesture.as_mut() {
                open.of = GestureOf::Landing;
            }
            begun
        };
        // only a try the landing takes is the answer shown, which a file kept as it stands lands at
        if !matches!(outcome, OpOutcome::Refused(_))
            && let Some(waiting) = self.host.pending.as_mut()
        {
            waiting.tried = Some(answer.clone());
        }
        outcome
    }

    /// Drops the preview of a landing, when one is shown: the head is as it was, and the file still waits.
    pub(crate) fn drop_landing_preview(&mut self) {
        if self.host.gesture.as_ref().is_some_and(|g| g.of == GestureOf::Landing) {
            let _dropped = self.gesture(GestureStep::Cancel);
        }
    }

    /// THE ANSWER TO A PENDING LANDING: the file lands as one step of the edit door, or is dropped. An answer the
    /// landing refuses (a factor of zero, a plane gone) leaves it waiting for another answer.
    pub fn answer(&mut self, answer: PendingAnswer) -> OpOutcome {
        let Some(pending) = self.host.pending.take() else {
            return OpOutcome::Refused(answer_refused(AnswerRefused::NothingWaits));
        };
        self.drop_landing_preview();
        if answer == PendingAnswer::Drop {
            return OpOutcome::Unchanged;
        }
        let fits = matches!(
            (&pending.question, &answer),
            (PendingQuestion::Scale(_), PendingAnswer::Scale(_) | PendingAnswer::Unit(_))
                | (PendingQuestion::Seat, PendingAnswer::Seat(_))
        );
        if !fits {
            self.host.pending = Some(pending);
            return OpOutcome::Refused(answer_refused(AnswerRefused::OtherQuestion));
        }
        let kept = pending.clone();
        let unitless =
            matches!(pending.question, PendingQuestion::Scale(ScaleQuestion { unit: FileUnitSeen::NotStated, .. }));
        let format = pending.read.format;
        let unit = unit_of(&answer);
        let outcome = self.land(pending.read, answer);
        match &outcome {
            OpOutcome::Refused(_) | OpOutcome::Busy => self.host.pending = Some(kept),
            OpOutcome::Done { .. } => {
                if let (true, Some(unit)) = (unitless, unit) {
                    self.import_units.by_format.insert(format, unit);
                }
            }
            OpOutcome::Unchanged | OpOutcome::Pending => {}
        }
        outcome
    }

    /// Takes the units remembered for the formats whose files name none, as the program kept them.
    pub fn import_units_known(&mut self, units: ImportUnits) {
        self.import_units = units;
    }

    /// Lands what was read with the answer given, through the edit door.
    fn land(&mut self, read: ImportRead, answer: PendingAnswer) -> OpOutcome {
        let format = ExactFormat::try_from(read.format);
        let Some(request) = self.landing_request(read, answer) else { return OpOutcome::Unchanged };
        let model = matches!(request, OpRequest::Land(LandOp::Import(_)));
        let into = self.landing_assembly();
        let outcome = self.run(&request);
        if let (OpOutcome::Done { .. }, OpRequest::Land(LandOp::Import(land)), Ok(format)) =
            (&outcome, &request, format)
            && let Imported::Exact(tree) = &land.imported
        {
            self.host.rebuilder.read_already(land.source.bytes.bytes(), format, tree);
        }
        if model && let OpOutcome::Done { made, .. } = &outcome {
            self.see_landing(into, made);
        }
        outcome
    }

    /// The request that lands what was read with the answer given; `None` for an answer of another question.
    fn landing_request(&self, read: ImportRead, answer: PendingAnswer) -> Option<OpRequest> {
        let ImportRead { format: _, source, content, names } = read;
        let shown = names.texts();
        let op = match (content, answer) {
            (ImportContent::Model { imported, .. }, PendingAnswer::Scale(scale)) => {
                LandOp::Import(LandImport { source, imported, scale, into: self.landing_assembly(), shown })
            }
            (ImportContent::Model { imported, .. }, PendingAnswer::Unit(unit)) => {
                let scale = scale_of(unit);
                LandOp::Import(LandImport { source, imported, scale, into: self.landing_assembly(), shown })
            }
            (ImportContent::Drawing { curves, .. }, PendingAnswer::Seat(SeatAnswer { seat, part })) => {
                LandOp::Drawing(LandDrawing { curves, source, seat, part })
            }
            (ImportContent::Model { .. } | ImportContent::Drawing { .. }, _) => return None,
        };
        Some(OpRequest::Land(op))
    }

    /// The assembly a model lands in: the innermost assembly of the active context, else the root.
    fn landing_assembly(&self) -> Id<ComponentRec> {
        let view = self.host.history.head().view();
        self.host
            .context
            .components()
            .iter()
            .rev()
            .copied()
            .find(|c| view.component(*c).is_some_and(|rec| rec.kind == ComponentKind::Assembly))
            .unwrap_or(view.root())
    }

    /// Reported behaviour: a model brought in while a part was worked in stood beside the part, where a part's own
    /// context does not draw it, and could be neither seen nor clicked. The context goes into the component the model
    /// came in as - the part of a mesh or a solid, the assembly of a file of several - as the released program went
    /// (`land_mesh`: the active path set to the path of the component made); worked in the assembly the model came
    /// into, which draws it, the context stays.
    fn see_landing(&mut self, into: Id<ComponentRec>, made: &[AnyId]) {
        let view = self.host.history.head().view();
        if qymcad_ops::component_worked_in(view, &self.host.context) == into {
            return;
        }
        let created = made
            .iter()
            .filter_map(|id| if let AnyId::Component(component) = id { Some(*component) } else { None })
            .find(|component| view.component(*component).is_some_and(|c| c.parent == Some(into)));
        let to = ContextPath::to_component(view, created.unwrap_or(into));
        crate::levels::levels_moved(
            &mut self.host.view,
            &crate::levels::LevelMove { from: &self.host.context, to: &to },
        );
        self.host.context = to;
    }
}
