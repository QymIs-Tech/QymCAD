//! The requests that bring something from outside into the document: files read by the file formats, parts of a
//! library, and what the clipboard holds.

use std::sync::Arc;

use qymcad_curve2::Curve;
use qymcad_doc::{
    ComponentRec, ConstraintRec, EntityRec, FeatureKind, FigureRec, Graft, Id, Origin, SketchPointRec, SketchRec,
    SourceItem, SourceRec, TriangleColours, ValueInput,
};
use qymcad_kernel_port::ExactTree;
use qymcad_math::{Placement, Point2, Rgb};
use qymcad_threads::ThreadBudget;

use super::{FaceRef, SketchSeat};

/// A landing of something read from outside.
#[derive(Clone, Debug, PartialEq)]
pub enum LandOp {
    /// A model file landed as parts.
    Import(LandImport),
    /// A drawing landed as a sketch.
    Drawing(LandDrawing),
    /// The bodies of an import scaled again from the file's own numbers.
    Rescale(RescaleImport),
    /// An embedded file removed; what reads it turns red.
    RemoveSource(Id<SourceRec>),
    /// A part of a library put into an assembly.
    Graft(Box<GraftPart>),
}

/// A file as read: what the document embeds, so a reopened document does not depend on a path that may be gone.
#[derive(Clone, Debug, PartialEq)]
pub struct SourceFile {
    /// The original file name.
    pub file_name: String,
    /// The extension the bytes are stored under.
    pub extension: String,
    /// The bytes, with the digest the reading took.
    pub bytes: qymcad_doc::FileBytes,
    /// The files it read beside itself when it was read, kept with it ([`qymcad_doc::SourceRec::side`]).
    pub side: Vec<qymcad_doc::SideRec>,
}

/// A model file read with its structure.
#[derive(Clone, Debug, PartialEq)]
pub enum Imported {
    /// An exact file: solids and their tree.
    Exact(ExactTree),
    /// A mesh file: its pieces.
    Mesh(MeshTree),
}

/// The pieces of a mesh file, in the order the reader gave them.
#[derive(Clone, Debug, PartialEq)]
pub struct MeshTree {
    /// The pieces.
    pub pieces: Vec<MeshPieceRead>,
}

/// One piece of a mesh file. The mesh itself stays in the embedded file and is read again by the rebuild.
#[derive(Clone, Debug, PartialEq)]
pub struct MeshPieceRead {
    /// The name the file gives it.
    pub name: Option<String>,
    /// Where it stands.
    pub place: Placement,
    /// Which piece of the file.
    pub item: SourceItem,
    /// Its colour, where the file gives one.
    pub colour: Option<Rgb>,
    /// The colours of its triangles, where the file colours them one by one.
    pub triangles: Option<TriangleColours>,
}

/// The factor a file is taken at.
#[derive(Clone, Debug, PartialEq)]
pub enum ImportScale {
    /// The file's own numbers.
    AsFile,
    /// The file's numbers times a factor.
    Factor(ValueInput),
}

/// A model file landed.
#[derive(Clone, Debug, PartialEq)]
pub struct LandImport {
    /// The file, embedded.
    pub source: SourceFile,
    /// What it was read into.
    pub imported: Imported,
    /// The factor it is taken at.
    pub scale: ImportScale,
    /// The assembly the parts stand in.
    pub into: Id<ComponentRec>,
    /// The names the window shows for the components already here, in the person's words: a component that comes in
    /// is told apart from them as from the names typed, so a part read as "Part 1" beside an automatic "Part 1" is
    /// numbered (reported behaviour: bringing a part in from a file gave a second "Part 1").
    pub shown: std::collections::BTreeSet<String>,
}

/// The curves of a drawing as read, in the units of the sketch, and what a job found of the sketch they make.
#[derive(Clone, Debug, PartialEq)]
pub struct DrawingCurves {
    /// The curves.
    curves: Vec<Curve>,
    /// The sketch they make, with its regions remembered ([`DrawingCurves::arranged`]).
    ahead: Option<Arc<SketchRec>>,
}

impl DrawingCurves {
    /// The curves alone: the landing finds what they enclose.
    #[must_use]
    pub fn of(curves: Vec<Curve>) -> DrawingCurves {
        DrawingCurves { curves, ahead: None }
    }

    /// THE CURVES WITH THE REGIONS THEY ENCLOSE FOUND on `threads`: for the job that reads the file, so the landing
    /// cuts no curve in the thread of the window. Curves that make no sketch are given alone, and the landing refuses them.
    #[must_use]
    pub fn arranged(curves: Vec<Curve>, threads: &ThreadBudget) -> DrawingCurves {
        let ahead = crate::land::drawn_ahead(&curves).ok();
        if let Some(sketch) = &ahead {
            sketch.arrange_ahead(threads);
        }
        DrawingCurves { curves, ahead: ahead.map(Arc::new) }
    }

    /// The curves.
    #[must_use]
    pub fn curves(&self) -> &[Curve] {
        &self.curves
    }

    /// The sketch the curves make, its regions remembered, where a job made it.
    pub(crate) fn ahead(&self) -> Option<&SketchRec> {
        self.ahead.as_deref()
    }
}

/// A drawing landed as a sketch.
#[derive(Clone, Debug, PartialEq)]
pub struct LandDrawing {
    /// The curves.
    pub curves: DrawingCurves,
    /// The file, embedded.
    pub source: SourceFile,
    /// The plane the sketch lies on.
    pub seat: SketchSeat,
    /// The part the sketch belongs to.
    pub part: Id<ComponentRec>,
}

/// An import scaled again.
#[derive(Clone, Debug, PartialEq)]
pub struct RescaleImport {
    /// The embedded file.
    pub source: Id<SourceRec>,
    /// The factor now.
    pub scale: ImportScale,
}

/// A part of a library put into an assembly.
#[derive(Clone, Debug, PartialEq)]
pub struct GraftPart {
    /// The part, read from its own document.
    pub piece: Graft,
    /// The assembly it goes into.
    pub into: Id<ComponentRec>,
}

/// What the clipboard holds, put into the document.
#[derive(Clone, Debug, PartialEq)]
pub enum PasteOp {
    /// Components copied or cut, all of them in one step.
    Components(Box<PasteComponents>),
    /// A sketch.
    SketchNode(Box<PasteSketch>),
    /// A node onto a face.
    Feature(Box<PasteFeature>),
    /// Sketch geometry at a click.
    Geometry(PasteGeometry),
}

/// Whether components on the clipboard were copied or cut.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ClipHow {
    /// Copied: the originals stay.
    Copy,
    /// Cut: the originals go when the paste lands.
    Move,
}

/// Components pasted: every component of the clipboard in one request, so a paste of several is one undo step and one
/// undo takes all of them back.
#[derive(Clone, Debug, PartialEq)]
pub struct PasteComponents {
    /// The components, each read out with what it holds, in the order they were picked.
    pub grafts: Vec<Graft>,
    /// The assembly they go into.
    pub into: Id<ComponentRec>,
    /// Copied or cut.
    pub how: ClipHow,
    /// The document they were read from: only in that one are the originals looked for, a record of the same id in
    /// another being nothing of theirs.
    pub from: Origin,
}

/// A sketch pasted onto a plane.
#[derive(Clone, Debug, PartialEq)]
pub struct PasteSketch {
    /// The sketch as copied.
    pub sketch: SketchRec,
    /// The plane it lies on now.
    pub seat: SketchSeat,
    /// The part it belongs to now.
    pub part: Id<ComponentRec>,
}

/// A node pasted onto a face.
#[derive(Clone, Debug, PartialEq)]
pub struct PasteFeature {
    /// The operation and its values as copied.
    pub spec: FeatureKind,
    /// The face it is put on.
    pub onto: FaceRef,
    /// The part it belongs to now.
    pub part: Id<ComponentRec>,
}

/// Sketch geometry as copied: the records of the items, the sketch they were copied from, and the base point they
/// are laid relative to. Built by [`GeomClip::of`] alone, the one door from picked curves to a copy of them.
#[derive(Clone, Debug, PartialEq)]
pub struct GeomClip {
    /// The sketch the items were copied from: a cut takes them out of it when the paste lands.
    pub from: Id<SketchRec>,
    /// The points.
    pub points: Vec<SketchPointRec>,
    /// The curves.
    pub entities: Vec<EntityRec>,
    /// The curves as they were drawn when they were copied: what follows the pointer of a paste, whatever became of
    /// their sketch.
    pub drawn: Vec<Curve>,
    /// The constraints among them.
    pub constraints: Vec<ConstraintRec>,
    /// The figures every curve of which was copied: a rectangle copied is pasted a rectangle, its centre with it.
    pub figures: Vec<FigureRec>,
    /// The base point the copy is laid relative to: where the person took it from.
    pub base: Point2,
}

/// Sketch geometry pasted at a click, copied or cut.
#[derive(Clone, Debug, PartialEq)]
pub struct PasteGeometry {
    /// The sketch.
    pub sketch: Id<SketchRec>,
    /// The geometry.
    pub clip: GeomClip,
    /// Where the base point lands.
    pub at: Point2,
    /// Copied (the originals stay) or cut (the originals still in the sketch they were copied from go in the same
    /// step, by the delete of sketch items).
    pub how: ClipHow,
}
