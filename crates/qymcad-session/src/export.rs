//! THE EXPORT DOORS: the bodies of the document written into an exact or a mesh file, and the curves of a sketch into
//! a drawing.
//!
//! What a file holds is the rebuild's export set ([`export_set`]): the shown bodies, none consumed by a later node,
//! each where the solved assembly puts it, with the colours its faces carry. An exact format gets the bodies with an
//! exact shape, written by the document's kernel ([`qymcad_kernel_port::KernelSession::write`]); a body only in the
//! bundle is wanted into the session first ([`qymcad_rebuild::Rebuilder::want`]) and the export waits for the run
//! that loads it. A mesh format gets every body as its derived mesh ([`write_mesh`]). A format that holds a tree
//! (STEP, glTF, 3MF) gets the assemblies and parts as the document nests them, under the names the tree shows; the
//! others get the bodies where they stand in the world. What does not reach the file (a mesh body in an exact file, a
//! body whose shape was lost) is said beside the count of what did. Reported behaviour: a STEP came out short of the
//! bodies of a mesh import without a word, and was found short only by whoever received it.
//!
//! The export waits while the derived data is of an older revision than the head: a file is written from the bodies
//! of the document as it is, never from the ones a rebuild is about to replace. The file is written atomically
//! ([`write_atomically`]); the shapes never leave the kernel.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use qymcad_curve2::Curve;
use qymcad_curve2::arrange::Pieces;
use qymcad_doc::{AnyId, ComponentRec, ContourRec, DocView, FeatureKind, Id, LaidCurves, SketchRec, display_name};
use qymcad_home::write_atomically;
use qymcad_io::{
    FORMATS, FileUnit, FileUnitSeen, Format, FormatId, Holds, MeshNode, MeshPiece, MeshTree, NodeContent, TreeIndex,
    Writes, write_drawing, write_mesh,
};
use qymcad_jobs::{Job, JobEnd, JobKind, JobSpec, JobWatch, Presence, Stoppable};
use qymcad_kernel_port::{
    Answer, ExactFormat, ExportNode, ExportTree, LengthUnit, NameId, NodeIndex, Question, WriteFaceColour,
};
use qymcad_math::{Length, Placement, Rgb};
use qymcad_mesh::Built;
use qymcad_notice::{Notice, Source};
use qymcad_phrase::{Arg, DisplayName, Phrase, Tone, key};
use qymcad_rebuild::{Derived, ExportItem, ExportShape, ExportTarget, KernelHost, Wanted, export_set};

use crate::export_files::{Ledger, Noting, noted_in_ledgers};
use crate::files::FileOutcome;
use crate::output::{FileFailed, FileWhat, JobOut};
use crate::session::Session;
use crate::trouble::{FileTrouble, NothingIn, named_file};

/// The names of the components as the tree shows them, in the person's words: each is the document's one name door
/// ([`display_name`]) said by the window, which holds the catalogue, so a file names its assemblies and parts as the
/// tree does and the session holds no words. Built by [`ShownNames::of`] over the document the export is asked of.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ShownNames {
    by_component: BTreeMap<Id<ComponentRec>, String>,
}

impl ShownNames {
    /// The shown name of every component of `view`, each [`display_name`] put into words by `say`.
    #[must_use]
    pub fn of(view: &DocView<'_>, say: &dyn Fn(&DisplayName) -> String) -> ShownNames {
        let mut by_component = BTreeMap::new();
        for component in view.components().store().ids() {
            by_component.insert(component, say(&display_name(view, AnyId::Component(component))));
        }
        ShownNames { by_component }
    }

    /// Every name shown, once each.
    pub(crate) fn texts(&self) -> std::collections::BTreeSet<String> {
        self.by_component.values().cloned().collect()
    }

    /// The shown name of `component`; empty for a component made after the names were said (an export waiting for its
    /// bodies while a step lands).
    fn get(&self, component: Id<ComponentRec>) -> String {
        self.by_component.get(&component).cloned().unwrap_or_default()
    }
}

/// An export of bodies.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ExportAsk {
    /// What is written.
    pub target: ExportTarget,
    /// The format, an exact or a mesh one.
    pub format: FormatId,
    /// The file.
    pub to: PathBuf,
    /// The components' names as the tree shows them.
    pub names: ShownNames,
    /// How finely a mesh file holds the bodies with an exact shape; an exact file is not touched by it.
    pub detail: MeshDetail,
}

/// How finely a mesh file is tessellated: the mesh the view shows, or a deflection the person chose of
/// [`MESH_PRESETS`]. A body of a mesh is written as it is either way: it has no exact
/// surface to tessellate again.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MeshDetail {
    /// The derived display mesh, as the view shows it.
    AsShown,
    /// Every body with an exact shape tessellated again at this deflection.
    Deflection(MeshDeflection),
}

/// The largest distance between a face and its triangles a mesh file is written at: a positive, finite length.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MeshDeflection {
    deflection: Length,
}

impl Eq for MeshDeflection {}

impl MeshDeflection {
    /// A deflection of `length`; `None` for a length that is not positive and finite, which no tessellation meets.
    #[must_use]
    pub fn new(length: Length) -> Option<MeshDeflection> {
        (length.mm.is_finite() && length.mm > 0.0).then_some(MeshDeflection { deflection: length })
    }

    /// The length.
    #[must_use]
    pub fn length(self) -> Length {
        self.deflection
    }
}

/// One detail a mesh file is offered at: the catalogue key of its words, and its deflection.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MeshPreset {
    /// The words of the detail.
    pub words: qymcad_phrase::Key,
    /// The deflection it writes at.
    pub deflection: MeshDeflection,
}

/// THE DETAILS A MESH FILE IS OFFERED AT before it is written, coarsest first, as the released window offered them:
/// a draft at 0.2 mm, the standard 0.05, high for 3D printing 0.02, the most 0.005. Each deflection is positive and
/// finite, as [`MeshDeflection::new`] asks.
pub const MESH_PRESETS: [MeshPreset; 4] = [
    MeshPreset { words: key!("stl-draft"), deflection: MeshDeflection { deflection: Length::mm(0.2) } },
    MeshPreset { words: key!("stl-standard"), deflection: MeshDeflection { deflection: Length::mm(0.05) } },
    MeshPreset { words: key!("stl-high"), deflection: MeshDeflection { deflection: Length::mm(0.02) } },
    MeshPreset { words: key!("stl-max"), deflection: MeshDeflection { deflection: Length::mm(0.005) } },
];

/// An export of the curves of a sketch: its geometry curves (construction aids left out), each read through the
/// document's one door ([`qymcad_doc::SketchRec::geometry_curves`]), a curve of a projection that follows its body as
/// the rebuild laid it, in the units of the sketch.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SketchExportAsk {
    /// The sketch.
    pub sketch: Id<SketchRec>,
    /// The format, a drawing one.
    pub format: FormatId,
    /// The file.
    pub to: PathBuf,
}

/// A file an export or a library save wrote.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Written {
    /// Where.
    pub(crate) path: PathBuf,
    /// How many bodies or curves it holds.
    pub(crate) count: usize,
    /// How many bodies of the export set it does not hold.
    pub(crate) left_out: usize,
    /// What it holds: what is said once it is written.
    pub(crate) what: WrittenWhat,
    /// Whether the ledger of the folder took the files written.
    pub(crate) ledger: Ledger,
}

/// What an export wrote, for the words said after it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum WrittenWhat {
    /// Bodies: their count is said, and what was left out beside it.
    Bodies,
    /// The curves of a sketch as a drawing: the format and the file are said, as the released window said them
    /// ("SVG -> path").
    Drawing {
        /// The name of the format.
        format: &'static str,
    },
    /// Several files a workbench made, in one folder: their count is said with the folder.
    Files,
}

/// THE CURVES A DRAWING OF `sketch` WRITES: the outline of each of its contours in turn, as the released export wrote
/// the edges of the sketch's contours. A curve cut by its neighbours is written as its pieces, a piece two contours
/// share once for each, and a curve in no contour is not written; construction aids are in no contour. Measured on the
/// examples against the released export: the propeller's "Sketch 6" writes 112 edges of its 11 curves, the case's
/// "Sketch 13" 64 of 51, the propeller's hub circle in "Sketch 4" two halves where its two blade lines meet it. A
/// contour whose curves no longer make it, and the contour of a letter, write nothing.
#[must_use]
pub(crate) fn drawing_curves(view: DocView<'_>, derived: &Derived, sketch: Id<SketchRec>) -> Vec<Curve> {
    let Some(record) = view.sketch(sketch) else { return Vec::new() };
    let laid = LaidCurves::from(derived.sketch(sketch).map(|d| &d.projected));
    let contours: Vec<&ContourRec> = record.contours.iter().collect();
    record
        .contour_outlines(&contours, laid, Pieces::AtMeetings)
        .into_iter()
        .flatten()
        .flat_map(|outline| outline.edges().iter().map(|edge| edge.curve.clone()).collect::<Vec<_>>())
        .collect()
}

/// One node of the tree a file is written as.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Laid {
    name: String,
    parent: Option<usize>,
    place: Placement,
    /// The item of the export set it carries; `None` for an assembly.
    item: Option<usize>,
    colour: Option<Rgb>,
    /// The earlier node whose piece it carries again: the body of a part repeated one to one from another part
    /// ([`FeatureKind::Instance`]), held once by a file that can.
    repeats: Option<usize>,
}

/// Whether the tree of the document is written, or every body where it stands in the world.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Nesting {
    Tree,
    Flat,
}

/// What a tree is laid from.
struct Laying<'a> {
    view: DocView<'a>,
    derived: &'a Derived,
    names: &'a ShownNames,
    top: Id<ComponentRec>,
}

impl Laying<'_> {
    fn world(&self, component: Id<ComponentRec>) -> Placement {
        qymcad_doc::component_world(&self.view, component, self.derived.assembly()).unwrap_or(Placement::IDENTITY)
    }

    /// The name of a component as the tree shows it.
    fn name(&self, component: Id<ComponentRec>) -> String {
        self.names.get(component)
    }

    fn colour(&self, component: Id<ComponentRec>) -> Option<Rgb> {
        self.view.colours().parts.get(&component).copied()
    }
}

/// The nodes `items` are written as: the components from the top down to each body's part, a part of one body carrying
/// it, a part of several holding one node per body; or, flat, one node per body where it stands in the world.
fn lay(laying: &Laying<'_>, items: &[ExportItem], nesting: Nesting) -> Vec<Laid> {
    let mut by_owner: BTreeMap<Id<ComponentRec>, Vec<usize>> = BTreeMap::new();
    for (at, item) in items.iter().enumerate() {
        by_owner.entry(item.owner).or_default().push(at);
    }
    let mut nodes: Vec<Laid> = Vec::new();
    let mut made: BTreeMap<Id<ComponentRec>, usize> = BTreeMap::new();
    for (owner, held) in by_owner {
        let named = |k: usize| {
            if held.len() == 1 { laying.name(owner) } else { format!("{} {}", laying.name(owner), k + 1) }
        };
        if nesting == Nesting::Flat {
            for (k, at) in held.iter().enumerate() {
                let world = items.get(*at).map_or(Placement::IDENTITY, |i| i.world);
                let colour = laying.colour(owner);
                nodes.push(Laid { name: named(k), parent: None, place: world, item: Some(*at), colour, repeats: None });
            }
            continue;
        }
        let mut chain = laying.view.components().ancestry(owner);
        chain.reverse();
        let Some(from) = chain.iter().position(|c| *c == laying.top) else { continue };
        let mut parent: Option<usize> = None;
        let mut above = Placement::IDENTITY;
        let last = chain.len().saturating_sub(1);
        for (depth, component) in chain.iter().enumerate().skip(from) {
            let world = laying.world(*component);
            if depth == last && held.len() == 1 {
                let at = held.first().copied();
                let body_world = at.and_then(|a| items.get(a)).map_or(world, |i| i.world);
                let colour = laying.colour(owner);
                let name = laying.name(owner);
                nodes.push(Laid {
                    name,
                    parent,
                    place: body_world.then(above.inverse()),
                    item: at,
                    colour,
                    repeats: None,
                });
                break;
            }
            let index = *made.entry(*component).or_insert_with(|| {
                let name = laying.name(*component);
                nodes.push(Laid {
                    name,
                    parent,
                    place: world.then(above.inverse()),
                    item: None,
                    colour: None,
                    repeats: None,
                });
                nodes.len() - 1
            });
            parent = Some(index);
            above = world;
            if depth == last {
                for (k, at) in held.iter().enumerate() {
                    let body_world = items.get(*at).map_or(world, |i| i.world);
                    let colour = laying.colour(owner);
                    let place = body_world.then(world.inverse());
                    nodes.push(Laid { name: named(k), parent, place, item: Some(*at), colour, repeats: None });
                }
            }
        }
    }
    repeated(laying, items, &mut nodes);
    nodes
}

/// Marks every node whose body repeats the body of another part laid before it ([`Laid::repeats`]): the first node
/// carrying a body of that part. A part repeated one to one is the same triangles in its own frame, so a file holding
/// a mesh once writes it once and places it twice, as the released export wrote a clone (`same_as`).
fn repeated(laying: &Laying<'_>, items: &[ExportItem], nodes: &mut [Laid]) {
    let source_of = |at: usize| {
        let item = items.get(at)?;
        let FeatureKind::Instance(instance) = &laying.view.node(item.body.node)?.kind else { return None };
        Some(instance.source)
    };
    for here in 0..nodes.len() {
        let Some(source) = nodes[here].item.and_then(source_of) else { continue };
        let first = nodes[..here].iter().position(|node| {
            node.repeats.is_none() && node.item.and_then(|at| items.get(at)).is_some_and(|item| item.owner == source)
        });
        nodes[here].repeats = first;
    }
}

/// The colour of every triangle of a body whose faces carry colours of their own: the face's colour on its triangles,
/// the part's on the rest - none where the part has none, as the released program wrote it; empty when no face
/// carries one.
fn triangle_colours(built: &Built<NameId>, item: &ExportItem, colour: Option<Rgb>) -> Vec<Option<Rgb>> {
    if item.face_colours.is_empty() {
        return Vec::new();
    }
    let mut out = vec![colour; built.mesh().triangles().len()];
    for face in built.faces() {
        let Some(own) = item.face_colours.get(&face.name) else { continue };
        for triangle in face.face.triangles() {
            if let Some(slot) = usize::try_from(triangle.get()).ok().and_then(|t| out.get_mut(t)) {
                *slot = Some(*own);
            }
        }
    }
    out
}

/// What an export job writes.
pub(crate) enum ExportWork {
    /// An exact file, written by the kernel.
    Exact { tree: ExportTree, format: ExactFormat, kernel: KernelHost },
    /// A mesh file, from the derived meshes, or from the exact shapes tessellated again at a deflection.
    Mesh { laid: Vec<Laid>, items: Vec<ExportItem>, derived: Arc<Derived>, format: FormatId, again: Option<Again> },
    /// A drawing.
    Drawing { curves: Vec<Curve>, format: FormatId },
    /// Files whose bytes are made already.
    Files { files: Vec<FileOut> },
}

/// One file an export writes.
pub(crate) struct FileOut {
    /// Where.
    pub(crate) to: PathBuf,
    /// Its bytes.
    pub(crate) bytes: Vec<u8>,
}

/// The exact shapes tessellated again for a mesh file: the kernel holding them and the deflection.
pub(crate) struct Again {
    kernel: KernelHost,
    deflection: MeshDeflection,
}

/// The triangles `item` is written with: its exact shape tessellated again when asked and it has one, else the mesh
/// the rebuild derived.
fn triangles_of(
    item: &ExportItem,
    derived: &Derived,
    again: Option<&Again>,
) -> Result<Arc<Built<NameId>>, FileTrouble> {
    if let (Some(again), ExportShape::Exact, Ok(body)) = (again, item.shape, item.body.kernel()) {
        let question = Question::ExportMesh { body, deflection: again.deflection.length() };
        return match again.kernel.with(|session| session.ask(&question)) {
            Ok(Answer::ExportMesh(built)) => Ok(Arc::new(built)),
            Ok(_) => Err(FileTrouble::NothingToWrite),
            Err(refusal) => Err(FileTrouble::Kernel(refusal)),
        };
    }
    derived.body(item.body).map(|body| Arc::clone(&body.built)).ok_or(FileTrouble::NothingToWrite)
}

/// The mesh tree of laid nodes, for a file of `format`.
fn mesh_tree(
    laid: &[Laid],
    items: &[ExportItem],
    derived: &Derived,
    again: Option<&Again>,
    format: FormatId,
) -> Result<MeshTree, FileTrouble> {
    let mut nodes = Vec::with_capacity(laid.len());
    for node in laid {
        let content = match node.item.and_then(|at| items.get(at)) {
            Some(_) if let Some(of) = node.repeats => NodeContent::Repeat { of: TreeIndex { place: of } },
            Some(item) => {
                let built = triangles_of(item, derived, again)?;
                NodeContent::Piece(MeshPiece {
                    mesh: built.mesh().clone(),
                    colour: node.colour,
                    triangle_colours: triangle_colours(&built, item, node.colour),
                })
            }
            None => NodeContent::Group,
        };
        nodes.push(MeshNode {
            name: Some(node.name.clone()),
            parent: node.parent.map(|place| TreeIndex { place }),
            place: node.place,
            content,
        });
    }
    MeshTree::new(nodes, FileUnitSeen::Stated(FileUnit::Millimetre)).map_err(FileTrouble::writing(format))
}

/// The files of an export of `to`: the one file made for it, or the files made already.
fn files_out(work: ExportWork, to: &Path) -> Result<Vec<FileOut>, FileTrouble> {
    let bytes = match work {
        ExportWork::Exact { tree, format, kernel } => kernel
            .with(|session| session.write(&tree, format, LengthUnit::Millimetre))
            .map_err(FileTrouble::Exchange)?,
        ExportWork::Mesh { laid, items, derived, format, again } => {
            let tree = mesh_tree(&laid, &items, &derived, again.as_ref(), format)?;
            write_mesh(&tree, format).map_err(FileTrouble::writing(format))?
        }
        ExportWork::Drawing { curves, format } => {
            write_drawing(&curves, format).map_err(FileTrouble::writing(format))?
        }
        ExportWork::Files { files } => return Ok(files),
    };
    Ok(vec![FileOut { to: to.to_path_buf(), bytes }])
}

/// `files` written atomically, each in turn.
///
/// # Errors
///
/// The first that does not write; of several files, with how many were written before it.
fn write_out(files: &[FileOut]) -> Result<(), FileTrouble> {
    let count = files.len();
    for (written, file) in files.iter().enumerate() {
        write_atomically(&file.to, &file.bytes).map_err(|why| {
            if count > 1 { FileTrouble::OfSeveral { written, count, why } } else { FileTrouble::Library(why) }
        })?;
    }
    Ok(())
}

/// The export job: the bytes made, then every file written atomically; the files a workbench made noted in the ledger
/// of their folder after, so a later write tells them from a file changed outside the program.
fn export_job(work: ExportWork, written: Written) -> Box<dyn Job<JobOut>> {
    Box::new(move |_watch: &JobWatch<'_>| {
        let noting = match work {
            ExportWork::Files { .. } => Noting::Noted,
            ExportWork::Exact { .. } | ExportWork::Mesh { .. } | ExportWork::Drawing { .. } => Noting::NotAsked,
        };
        let done = files_out(work, &written.path).and_then(|files| {
            write_out(&files)?;
            let ledger = match noting {
                Noting::Noted => noted_in_ledgers(&files),
                Noting::NotAsked => Ledger::Kept,
            };
            Ok(Written { ledger, ..written })
        });
        JobEnd::Finished(match done {
            Ok(written) => JobOut::Exported(written),
            Err(refusal) => JobOut::Failed(FileFailed { what: FileWhat::Export, refusal }),
        })
    })
}

/// The bodies an export writes, or a wait while a shape it needs is still coming.
enum Gathered {
    /// The bodies, ready.
    Ready(Vec<ExportItem>),
    /// A shape is still coming.
    Coming,
}

/// The bodies an export writes, laid as the file nests them, and the derived data they are read from.
struct LaidBodies {
    laid: Vec<Laid>,
    items: Vec<ExportItem>,
    derived: Arc<Derived>,
}

/// What the format writes when it writes bodies: an exact shape or a mesh; `None` for a format of no bodies.
fn written_by(format: &Format) -> Option<Writes> {
    match format.writes {
        Some(writes @ (Writes::Exact | Writes::Mesh)) => Some(writes),
        Some(Writes::Project | Writes::Part | Writes::Drawing) | None => None,
    }
}

/// The exact shapes held among `items`; a wait while one of them is coming. Every body is asked for, the wait
/// counted only after.
fn exact_items(rebuilder: &mut qymcad_rebuild::Rebuilder, items: Vec<ExportItem>) -> Gathered {
    let mut exact = Vec::new();
    let mut coming = false;
    for item in items.into_iter().filter(|i| i.shape == ExportShape::Exact) {
        match rebuilder.want(item.body) {
            Wanted::Held => exact.push(item),
            Wanted::Coming => coming = true,
            Wanted::NoShape => {}
        }
    }
    if coming { Gathered::Coming } else { Gathered::Ready(exact) }
}

/// Every body of `items` for a mesh; at a deflection of its own, a wait while an exact shape it is laid from is
/// coming.
fn mesh_items(rebuilder: &mut qymcad_rebuild::Rebuilder, detail: MeshDetail, items: Vec<ExportItem>) -> Gathered {
    if let MeshDetail::Deflection(_) = detail {
        let exact = items.iter().filter(|i| i.shape == ExportShape::Exact).map(|i| i.body);
        if rebuilder.want_all(exact) == Wanted::Coming {
            return Gathered::Coming;
        }
    }
    Gathered::Ready(items)
}

/// What an export finds nothing of: no exact shape among bodies shown, or no body at all.
fn nothing_in(writes: Writes, all: usize, format: &'static str) -> NothingIn {
    match writes {
        Writes::Exact if all > 0 => NothingIn::NoExact { format },
        Writes::Exact | Writes::Mesh | Writes::Project | Writes::Part | Writes::Drawing => NothingIn::Bodies { format },
    }
}

/// The component an export starts from.
fn top_of(view: DocView<'_>, target: ExportTarget) -> Id<ComponentRec> {
    match target {
        ExportTarget::Everything => view.root(),
        ExportTarget::Component(component) => component,
    }
}

/// How the file nests the bodies: as the tree where the format keeps it, else flat.
fn nesting_of(format: &Format) -> Nesting {
    if format.keeps.tree == Holds::Kept { Nesting::Tree } else { Nesting::Flat }
}

/// The row of a format.
fn format_row(id: FormatId) -> Option<&'static Format> {
    FORMATS.iter().find(|f| f.id == id)
}

/// The spec of an export job into `format`, said as the released card said it: "Exporting STEP...".
fn export_spec(format: &Format) -> JobSpec {
    let key = if format.writes == Some(Writes::Exact) { key!("io-export-exact") } else { key!("io-export-mesh") };
    JobSpec {
        kind: JobKind::Export,
        // held as the released export held the panels while the file was written
        presence: Presence::Barrier,
        label: Phrase::new(key).with("format", Arg::Text(format.name.to_owned())),
        stoppable: Stoppable::No,
    }
}

/// The exact tree of laid nodes.
fn exact_tree(laid: &[Laid], items: &[ExportItem]) -> ExportTree {
    let index = |at: usize| NodeIndex { index: qymcad_value::count32(at) };
    let nodes = laid
        .iter()
        .map(|node| {
            let item = node.item.and_then(|at| items.get(at));
            ExportNode {
                name: node.name.clone(),
                parent: node.parent.map(index),
                place: node.place,
                body: item.and_then(|i| i.body.kernel().ok()),
                same_as: node.repeats.map(index),
                colour: node.colour,
                face_colours: item
                    .map(|i| {
                        i.face_colours.iter().map(|(face, colour)| WriteFaceColour { face: *face, colour: *colour })
                    })
                    .into_iter()
                    .flatten()
                    .collect(),
            }
        })
        .collect();
    ExportTree { nodes }
}

impl Session {
    /// Says a refusal of a file door on the board and hands it back.
    pub(crate) fn refuse_file(&mut self, trouble: &FileTrouble) -> FileOutcome {
        self.board.say(Notice::of(trouble), Source::File);
        FileOutcome::Refused(qymcad_doc::Refusal::told(trouble, qymcad_doc::RefusalPlace::Whole))
    }

    /// Starts an export of bodies. See the module documentation.
    pub(crate) fn export(&mut self, ask: ExportAsk) -> FileOutcome {
        let Some(format) = format_row(ask.format) else { return self.refuse_file(&FileTrouble::NothingToWrite) };
        let head = self.host.history.head().clone();
        // a revision built with nodes held for a sketch open is not the model whole: the export waits for it, the hold
        // let go while it waits (`tick`)
        let whole = self.host.derived.whole();
        if self.host.derived.for_doc() != Some(head.rev) || !whole {
            self.host.waiting_export = Some(ask);
            return FileOutcome::Queued;
        }
        let derived = Arc::clone(&self.host.derived);
        let view = head.view();
        let set = export_set(&view, &derived, ask.target);
        let all = set.items.len();
        let Some(writes) = written_by(format) else {
            return self.refuse_file(&FileTrouble::NotWritten { format: format.name });
        };
        let items = match self.gathered(writes, ask.detail, set.items) {
            Gathered::Ready(items) => items,
            Gathered::Coming => {
                self.host.waiting_export = Some(ask);
                return FileOutcome::Queued;
            }
        };
        if items.is_empty() {
            // bodies shown with no exact shape among them told apart from no body at all, as released
            return self.refuse_file(&FileTrouble::Nothing(nothing_in(writes, all, format.name)));
        }
        let top = top_of(view, ask.target);
        let path = match named_file(&ask.to, format.id) {
            Ok(path) => path,
            Err(trouble) => return self.refuse_file(&trouble),
        };
        let laid = lay(&Laying { view, derived: &derived, names: &ask.names, top }, &items, nesting_of(format));
        let written = Written {
            path,
            count: items.len(),
            left_out: all.saturating_sub(items.len()),
            what: WrittenWhat::Bodies,
            ledger: Ledger::Kept,
        };
        let work = match self.export_work(writes, format.id, LaidBodies { laid, items, derived }, ask.detail) {
            Ok(work) => work,
            Err(trouble) => return self.refuse_file(&trouble),
        };
        self.export_started(export_spec(format), work, written)
    }

    /// The bodies an export writes: the exact shapes held, or every body for a mesh; a wait while a shape it needs is
    /// still coming.
    fn gathered(&mut self, writes: Writes, detail: MeshDetail, items: Vec<ExportItem>) -> Gathered {
        match writes {
            Writes::Exact => exact_items(&mut self.host.rebuilder, items),
            Writes::Mesh | Writes::Project | Writes::Part | Writes::Drawing => {
                mesh_items(&mut self.host.rebuilder, detail, items)
            }
        }
    }

    /// The work of an export: the exact tree for the kernel, or the meshes laid, laid again at a deflection asked.
    fn export_work(
        &self,
        writes: Writes,
        format: FormatId,
        bodies: LaidBodies,
        detail: MeshDetail,
    ) -> Result<ExportWork, FileTrouble> {
        match writes {
            Writes::Exact => {
                let exact = ExactFormat::try_from(format).map_err(FileTrouble::writing(format))?;
                Ok(ExportWork::Exact {
                    tree: exact_tree(&bodies.laid, &bodies.items),
                    format: exact,
                    kernel: self.host.kernel.clone(),
                })
            }
            Writes::Mesh | Writes::Project | Writes::Part | Writes::Drawing => {
                let again = match detail {
                    MeshDetail::AsShown => None,
                    MeshDetail::Deflection(deflection) => Some(Again { kernel: self.host.kernel.clone(), deflection }),
                };
                let LaidBodies { laid, items, derived } = bodies;
                Ok(ExportWork::Mesh { laid, items, derived, format, again })
            }
        }
    }

    /// Starts an export of the curves of a sketch.
    pub(crate) fn export_sketch(&mut self, ask: &SketchExportAsk) -> FileOutcome {
        let Some(format) = format_row(ask.format) else { return self.refuse_file(&FileTrouble::NothingToWrite) };
        if format.writes != Some(Writes::Drawing) {
            return self.refuse_file(&FileTrouble::NotWritten { format: format.name });
        }
        let curves = drawing_curves(self.host.history.head().view(), &self.host.derived, ask.sketch);
        if curves.is_empty() {
            return self.refuse_file(&FileTrouble::Nothing(NothingIn::Sketch));
        }
        let path = match named_file(&ask.to, format.id) {
            Ok(path) => path,
            Err(trouble) => return self.refuse_file(&trouble),
        };
        let written = Written {
            path,
            count: curves.len(),
            left_out: 0,
            what: WrittenWhat::Drawing { format: format.name },
            ledger: Ledger::Kept,
        };
        let work = ExportWork::Drawing { curves, format: format.id };
        self.export_started(export_spec(format), work, written)
    }

    /// AN EXPORT STARTED: its job spawned, counted among the exports, the folder it writes into kept for the next export.
    pub(crate) fn export_started(&mut self, spec: JobSpec, work: ExportWork, written: Written) -> FileOutcome {
        self.host.file.export_folder = match written.what {
            WrittenWhat::Files => Some(written.path.clone()),
            WrittenWhat::Bodies | WrittenWhat::Drawing { .. } => written.path.parent().map(Path::to_path_buf),
        };
        let id = self.jobs.spawn(spec, export_job(work, written));
        self.host.jobs.exports.insert(id);
        FileOutcome::Started(id)
    }

    /// An export written: the count said, and what did not reach the file said beside it.
    pub(crate) fn landed_export(&mut self, written: &Written) {
        let file = Arg::path(&written.path);
        let phrase = match written.what {
            WrittenWhat::Files => Phrase::new(key!("session-files-written"))
                .with("count", Arg::count(written.count))
                .with("folder", file.clone()),
            WrittenWhat::Drawing { format } => Phrase::new(key!("session-drawing-written"))
                .with("format", Arg::Text(format.to_owned()))
                .with("file", file.clone()),
            WrittenWhat::Bodies => Phrase::new(key!("session-exported"))
                .with("file", file.clone())
                .with("count", Arg::count(written.count)),
        };
        self.board.say(Notice { tone: Tone::Done, phrase }, Source::File);
        if written.left_out > 0 {
            let phrase = Phrase::new(key!("session-export-left-out"))
                .with("file", file)
                .with("count", Arg::count(written.left_out));
            self.board.say(Notice { tone: Tone::Warning, phrase }, Source::File);
        }
        if written.ledger == Ledger::Unwritten {
            let phrase = Phrase::new(key!("session-ledger-unwritten")).with("folder", Arg::path(&written.path));
            self.board.say(Notice { tone: Tone::Warning, phrase }, Source::File);
        }
    }

    /// An export that waited for the derived data of the head, or for shapes to come into the session, starts again.
    pub(crate) fn export_again(&mut self) {
        if let Some(ask) = self.host.waiting_export.take() {
            let _again = self.export(ask);
        }
    }
}
