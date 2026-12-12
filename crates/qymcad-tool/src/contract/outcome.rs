//! What a tool leaves behind, as the harness measures it: one body, separate pieces, several bodies, a sheet, the
//! parts of an assembly, the geometry of a sketch, or nothing changed.

use qymcad_doc::FeatureCode;
use qymcad_math::{AxisLine, Box3, Plane, Point3};

/// What a tool leaves behind, as the harness measures it.
#[derive(Clone, Debug, PartialEq)]
pub enum Outcome {
    /// One body of the part.
    Body(BodyOutcome),
    /// One body of separate pieces.
    Pieces(PiecesOutcome),
    /// Several bodies of the part.
    Bodies(BodiesOutcome),
    /// A sheet of surface.
    Sheet(SheetOutcome),
    /// The parts of the assembly.
    Parts(PartsOutcome),
    /// The geometry of the open sketch, counted.
    Sketch(SketchOutcome),
    /// A datum made, and the level of the component holding it.
    Datum(DatumOutcome),
    /// The section an add-on keeps, by what it holds.
    Section(SectionOutcome),
    /// The document key is the one before: a tool that changes the view or nothing.
    Unchanged,
    /// An outcome whose volumes are measured within a tolerance (a thread, a body of a mesh): the volume of a body or
    /// of pieces may differ from the outcome's by up to `within`.
    Within(Box<Within>),
}

/// The section an add-on keeps, as the harness measures it: its code and the side files it holds (the copies of the
/// bodies an add-on keeps).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SectionOutcome {
    /// The code of the section.
    pub code: String,
    /// The side files it holds.
    pub sides: u32,
    /// The records it holds, as the add-on that keeps it counts them ([`crate::Workbench::section_records`]).
    pub records: u32,
}

/// A datum a tool made: where it stands and whether a part or an assembly holds it.
#[derive(Clone, Debug, PartialEq)]
pub struct DatumOutcome {
    /// The kind of the component holding it.
    pub level: qymcad_doc::ComponentKind,
    /// Where it stands, in the world.
    pub stands: DatumStands,
}

/// Where a datum stands: the kind of datum is the variant.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum DatumStands {
    /// A plane.
    Plane(Plane),
    /// An axis.
    Axis(AxisLine),
    /// A point.
    Point(Point3),
}

/// An outcome measured within a tolerance of volume.
#[derive(Clone, Debug, PartialEq)]
pub struct Within {
    /// The outcome.
    pub outcome: Outcome,
    /// How far a volume may be from the outcome's, mm^3.
    pub within: f64,
}

/// One body.
#[derive(Clone, Debug, PartialEq)]
pub struct BodyOutcome {
    /// Its volume, mm^3.
    pub volume: f64,
    /// Its faces, when counted: a thread has as many as the pieces of its profile and the turns cut, which the
    /// kernel lays and no contract counts.
    pub faces: Option<u32>,
    /// Its edges, when counted.
    pub edges: Option<u32>,
    /// Its bounds.
    pub bounds: Box3,
}

/// One body of separate pieces.
#[derive(Clone, Debug, PartialEq)]
pub struct PiecesOutcome {
    /// The pieces.
    pub pieces: u32,
    /// Their volume, mm^3.
    pub volume: f64,
}

/// Several bodies.
#[derive(Clone, Debug, PartialEq)]
pub struct BodiesOutcome {
    /// How many.
    pub count: u32,
    /// Their volume, mm^3.
    pub volume: f64,
    /// The volume of the largest, mm^3.
    pub largest: f64,
}

/// A sheet of surface.
#[derive(Clone, Debug, PartialEq)]
pub struct SheetOutcome {
    /// Its area, mm^2.
    pub area: f64,
    /// Its bounds.
    pub bounds: Box3,
}

/// The parts of the assembly.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PartsOutcome {
    /// The parts.
    pub parts: u32,
    /// The parts grounded.
    pub grounded: u32,
    /// The joints.
    pub joints: u32,
    /// The assemblies.
    pub assemblies: u32,
    /// The mates, when counted.
    pub mates: Option<u32>,
    /// The mate connectors, when counted.
    pub connectors: Option<u32>,
    /// The relations between joints, when counted.
    pub relations: Option<u32>,
    /// The node the Apply made and what it reads, when checked (a copy inserted reads the part it copies).
    pub source: Option<SourceIs>,
}

/// The node an Apply made and the record it reads.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SourceIs {
    /// The kind of the node made.
    pub node: FeatureCode,
    /// The name of the record it reads, as the tree shows it.
    pub reads: String,
}

/// The geometry of the open sketch, counted.
#[derive(Clone, Debug, PartialEq)]
pub struct SketchOutcome {
    /// Points.
    pub points: u32,
    /// Lines.
    pub lines: u32,
    /// Arcs.
    pub arcs: u32,
    /// Circles.
    pub circles: u32,
    /// Ellipses.
    pub ellipses: u32,
    /// Splines.
    pub splines: u32,
    /// Notes.
    pub notes: u32,
    /// Constraints, when counted.
    pub constraints: Option<u32>,
    /// The lengths of the lines summed, mm, when measured: an edit that moves an end and adds nothing (extend) changes
    /// no count but this.
    pub line_length: Option<f64>,
}
