//! The request enum: every operation of every workbench, as typed data with named fields.
//!
//! A request holds what the person asked for and nothing derived: ids of records, typed values as
//! [`ValueInput`] (literal or formula), choices as enums, references to body geometry by topological name. The same
//! value is built by a tool, by a panel, by a script and by a test, and the same check judges it wherever it comes
//! from. Creating and changing a timeline node carry the same spec ([`FeatureKind`]), so reopening a node reads back
//! exactly what was applied.

use qymcad_doc::{
    BarAt, BodyRef, ContourRec, Id, Name, NameId, Node, NodePlace, NodeState, ParamRec, TopoRef, Units, ValueInput,
    ValueKey,
};
use qymcad_phrase::Phrase;
use qymcad_value::{Code, Ident, Rename};

mod assembly;
mod batch;
mod clip;
mod feature;
mod free;
mod land;
mod named;
mod sketch;

pub use assembly::*;
pub use batch::*;
pub use clip::*;
pub use feature::*;
pub use free::*;
pub use land::*;
pub use named::*;
pub use qymcad_doc::FaceRef;
pub use sketch::*;

/// One change of the document, as the edit door runs it.
#[derive(Clone, Debug, PartialEq)]
pub enum OpRequest {
    /// The document's own properties.
    Doc(DocOp),
    /// Parameters, typed values and their names.
    Value(ValueOp),
    /// The sketches and everything drawn in them.
    Sketch(SketchOp),
    /// The nodes of the timeline that build bodies, and the bodies themselves.
    Feature(FeatureOp),
    /// The timeline as a list: the bar, the order, the switches, names, deletes.
    Timeline(TimelineOp),
    /// The components of the assembly and what holds them together.
    Assembly(AssemblyOp),
    /// Files brought in, and the libraries' parts.
    Land(LandOp),
    /// What the clipboard holds, put into the document.
    Paste(PasteOp),
    /// A request with names given to the values it writes, as typed in the box of a tool: the names are given inside
    /// the same edit, so one Apply is one undo step, names included.
    Named(NamedRequest),
    /// Several requests as one change: one undo step, one step name, one check.
    Batch(Batch),
}

impl OpRequest {
    /// The request without the names given with its values: itself, or the request a [`OpRequest::Named`] carries.
    /// What reads the kind of a request (the node it makes, whether the kernel tries it) reads this.
    #[must_use]
    pub fn unnamed(&self) -> &OpRequest {
        match self {
            OpRequest::Named(named) => named.request.unnamed(),
            OpRequest::Doc(_)
            | OpRequest::Value(_)
            | OpRequest::Sketch(_)
            | OpRequest::Feature(_)
            | OpRequest::Timeline(_)
            | OpRequest::Assembly(_)
            | OpRequest::Land(_)
            | OpRequest::Paste(_)
            | OpRequest::Batch(_) => self,
        }
    }

    /// Whether a frame of a gesture of this request applies it to the frame before rather than to where the gesture
    /// began ([`crate::DragHold`]): a drag of the points of a sketch says where they end up, so
    /// either gives the same document, and the solve of the frame then starts a frame's move away instead of the whole
    /// gesture's. Reported behaviour: the frame of a drag of a sketch of 18 curves took 10.7 ms, 94 % of it the solve
    /// of the part dragged starting from where the gesture began (27-29 steps).
    ///
    /// A placement dragged follows as well: it writes the whole place of its component, written on the frame before
    /// as on the revision the gesture began on, and writes no value.
    ///
    /// Only where `last`, the revision of the frame before, still holds every point dragged: the settle of a frame may
    /// lay the point dragged anew under another id (the point the speed bench drags on the private sample
    /// `spline_geometry_extrude`: every frame after the first was refused, the point gone), and such a frame is applied
    /// to where the gesture began, which holds it.
    #[must_use]
    pub fn follows_last_frame(&self, last: qymcad_doc::DocView<'_>) -> bool {
        match self {
            OpRequest::Sketch(SketchOp::DragPoints(drag)) => {
                last.sketch(drag.sketch).is_some_and(|sketch| drag.grip.iter().all(|p| sketch.points.contains(*p)))
            }
            OpRequest::Assembly(AssemblyOp::Place(place)) => last.component(place.component).is_some(),
            OpRequest::Doc(_)
            | OpRequest::Value(_)
            | OpRequest::Sketch(_)
            | OpRequest::Feature(_)
            | OpRequest::Timeline(_)
            | OpRequest::Assembly(_)
            | OpRequest::Land(_)
            | OpRequest::Paste(_)
            | OpRequest::Named(_)
            | OpRequest::Batch(_) => false,
        }
    }
}

/// Whether the rows of the document (the tree, the cards of the properties) read anything the frames of a gesture of
/// a request change.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum RowsDuring {
    /// They read nothing it changes: a placement dragged writes where one component stands, which no row reads (the
    /// card of a component reads its place live), and the rows read when it began are kept while it is open.
    Kept,
    /// They may read what it changes - a length, a place - and are read again for each frame; the faults of the
    /// document are those it began with and are read again at its end: points of a sketch dragged add and name
    /// nothing, and a contour a frame opened may close again at the next.
    FaultsKept,
    /// They may read what it changes, and are read again for each frame.
    ReadAgain,
}

/// What shows a gesture of a request on each of its frames: the solve of the assembly alone, or a run of the rebuild.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum SolveOf {
    /// Only the solve of the assembly reads what the request changes - a joint, a connector, a mate or a relation made
    /// or changed, a part grounded, a drive or a value of them set, parts pulled or placed - so each frame shows the
    /// assembly solved over
    /// the bodies as they stand, as the released window solved a mechanism inside the frame (`joint_console_settle`).
    Frame,
    /// Anything else: the frame shows what the rebuild of its revision derives.
    Run,
}

impl OpRequest {
    /// Whether the rows of the document read what the frames of a gesture of this request change ([`RowsDuring`]).
    #[must_use]
    pub fn rows_during(&self) -> RowsDuring {
        match self {
            OpRequest::Assembly(AssemblyOp::Place(_) | AssemblyOp::Pull(_)) => RowsDuring::Kept,
            OpRequest::Sketch(SketchOp::DragPoints(_)) => RowsDuring::FaultsKept,
            OpRequest::Doc(_)
            | OpRequest::Value(_)
            | OpRequest::Sketch(_)
            | OpRequest::Feature(_)
            | OpRequest::Timeline(_)
            | OpRequest::Assembly(_)
            | OpRequest::Land(_)
            | OpRequest::Paste(_)
            | OpRequest::Named(_)
            | OpRequest::Batch(_) => RowsDuring::ReadAgain,
        }
    }

    /// What shows a gesture of this request on each frame ([`SolveOf`]): a batch only when every step is solved in
    /// the frame.
    #[must_use]
    pub fn solve_of(&self) -> SolveOf {
        let solved = |key: &ValueKey| match key {
            ValueKey::Joint(_) | ValueKey::Connector(_) | ValueKey::Relation(_) => SolveOf::Frame,
            ValueKey::Param(_)
            | ValueKey::Dimension(_)
            | ValueKey::Feature(_)
            | ValueKey::Datum(_)
            | ValueKey::SketchItem(_)
            | ValueKey::CompPattern(_) => SolveOf::Run,
        };
        match self {
            OpRequest::Assembly(
                AssemblyOp::AddJoint(_)
                | AssemblyOp::ChangeJoint(_)
                | AssemblyOp::AddConnector(_)
                | AssemblyOp::ChangeConnector(_)
                | AssemblyOp::AddMate(_)
                | AssemblyOp::ChangeMate(_)
                | AssemblyOp::AddRelation(_)
                | AssemblyOp::ChangeRelation(_)
                | AssemblyOp::Ground(_)
                | AssemblyOp::Place(_)
                | AssemblyOp::Pull(_),
            ) => SolveOf::Frame,
            OpRequest::Value(ValueOp::SetValue(SetValue { key, .. }) | ValueOp::ClearValue(key)) => solved(key),
            OpRequest::Named(named) => named.request.solve_of(),
            OpRequest::Batch(batch) => {
                let frame = |step: &BatchStep| match &step.does {
                    StepDoes::Request(request) => request.solve_of() == SolveOf::Frame,
                    StepDoes::MadeValue(_) | StepDoes::OnMade(_) | StepDoes::OnMadeBody(_) => false,
                };
                if !batch.steps.is_empty() && batch.steps.iter().all(frame) { SolveOf::Frame } else { SolveOf::Run }
            }
            OpRequest::Doc(_)
            | OpRequest::Value(_)
            | OpRequest::Sketch(_)
            | OpRequest::Feature(_)
            | OpRequest::Timeline(_)
            | OpRequest::Assembly(_)
            | OpRequest::Land(_)
            | OpRequest::Paste(_) => SolveOf::Run,
        }
    }
}

/// A change of the document's own properties.
#[derive(Clone, Debug, PartialEq)]
pub enum DocOp {
    /// The title, author, version mark and comment.
    SetMeta(MetaChange),
    /// The units the document is written in.
    SetUnits(Units),
    /// The section an add-on keeps, written as the add-on's own operation made it.
    SetSection(SectionWrite),
    /// The document dated by its birth: a new document, and one started from a template, carry the moment they were
    /// started, never the template's. The session gives it before a history starts (`start_with`); run later it would
    /// date the document again as a step, and no interface sends it.
    Born(qymcad_doc::CreatedAt),
    /// A free contour, standing outside every sketch, copied, combined, moved or deleted.
    Contour(FreeContourOp),
}

/// What an add-on's operation made of its section, and the name of the step. The add-on's operation (`qymcad-tool`)
/// reads and checks the section; the document keeps what it is handed byte for byte, so the change is one undo step
/// like any other and an add-on switched off keeps what it wrote.
#[derive(Clone, Debug, PartialEq)]
pub struct SectionWrite {
    /// The code of the section: the add-on's.
    pub code: Code,
    /// The main bytes after the add-on's operation, and the side files it put and dropped.
    pub change: qymcad_doc::SectionChange,
    /// The name of the undo step, as the add-on's operation names it.
    pub step: Phrase,
}

/// The properties of a document a person writes. When the document was started is a fact of its making and is not
/// among them.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct MetaChange {
    /// The title.
    pub title: String,
    /// The author.
    pub author: String,
    /// The person's own version mark.
    pub version: String,
    /// A comment.
    pub comment: String,
}

/// A change of the parameters, the typed values or their names. Each wraps one door of the document's values.
#[derive(Clone, Debug, PartialEq)]
pub enum ValueOp {
    /// A new global parameter.
    AddParam(NewParam),
    /// A parameter removed; the formulas reading it turn faulty, they are not refused.
    RemoveParam(Id<ParamRec>),
    /// A name moved, and every formula reading it rewritten.
    RenameName(Rename),
    /// A typed value set, as a number or a formula.
    SetValue(SetValue),
    /// A name given to a typed value (renamed when it has one).
    NameValue(GiveName),
    /// A name taken off a value; the formulas reading it turn faulty.
    UnnameValue(Ident),
    /// A value whose place may stand empty cleared: a drive of a joint slot left free, a limit taken off, a size of a
    /// sketch item left to the geometry. A name given to it goes with it.
    ClearValue(ValueKey),
}

/// A new global parameter.
#[derive(Clone, Debug, PartialEq)]
pub struct NewParam {
    /// Its name.
    pub name: Ident,
    /// Its value.
    pub value: ValueInput,
}

/// A PARAMETER BEING ADDED in the table of parameters: Add opens an empty row, its name and its first value are typed
/// into it in either order, and the parameter is asked once both are in, so adding, naming and valuing are one step of
/// undo. Reported behaviour: one Ctrl+Z after adding "w = 40" left "w" with no value - adding, naming and valuing were
/// three steps.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ParamDraft {
    /// The name typed, once it was taken.
    pub name: Option<Ident>,
    /// The first value typed.
    pub value: Option<ValueInput>,
}

impl ParamDraft {
    /// The name typed into the row; the parameter to ask when the value is in already.
    pub fn named(&mut self, name: Ident) -> Option<NewParam> {
        self.name = Some(name);
        self.ready()
    }

    /// The value typed into the row; the parameter to ask when the name is in already.
    pub fn valued(&mut self, value: ValueInput) -> Option<NewParam> {
        self.value = Some(value);
        self.ready()
    }

    /// The parameter, once both its name and its value are in.
    fn ready(&self) -> Option<NewParam> {
        Some(NewParam { name: self.name.clone()?, value: self.value.clone()? })
    }
}

/// A typed value to set.
#[derive(Clone, Debug, PartialEq)]
pub struct SetValue {
    /// Where.
    pub key: ValueKey,
    /// What was typed.
    pub input: ValueInput,
}

/// A name to give a typed value.
#[derive(Clone, Debug, PartialEq)]
pub struct GiveName {
    /// The value.
    pub key: ValueKey,
    /// The name.
    pub name: Ident,
}

/// A change of the timeline as a list.
#[derive(Clone, Debug, PartialEq)]
pub enum TimelineOp {
    /// Moves the rollback bar of a part, or of every part.
    SetBar(BarAt),
    /// Switches a node on or off.
    SetState(NodeStateChange),
    /// Moves a node to another place in the order.
    Reorder(Reorder),
    /// Renames a node.
    Rename(RenameRec<Node>),
    /// Renames a body a node makes: the name the tree shows for it, kept by the document.
    RenameBody(RenameBody),
    /// Deletes a node: alone (what reads it stays, red with the reason) or with everything that depends on it.
    Delete(DeleteNode),
    /// Changes the regions a profile node takes.
    SetFill(SetFill),
}

/// A body renamed.
#[derive(Clone, Debug, PartialEq)]
pub struct RenameBody {
    /// The body.
    pub body: BodyRef,
    /// The new name.
    pub name: Name,
}

/// A node switched on or off.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NodeStateChange {
    /// The node.
    pub node: Id<Node>,
    /// On or off.
    pub state: NodeState,
}

/// A node moved in the order.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Reorder {
    /// The node.
    pub node: Id<Node>,
    /// Where it goes.
    pub to: NodePlace,
}

/// A record renamed.
#[derive(Clone, Debug, PartialEq)]
pub struct RenameRec<T> {
    /// The record.
    pub id: Id<T>,
    /// Its new name.
    pub name: Name,
    /// The names the window shows for the records beside it in its scope ([`qymcad_doc::apart::beside`]: the other
    /// components of its assembly, the other sketches of its part), in the person's words: a name typed that reads as
    /// one of them is refused. Empty for a record whose scope holds no name it may not share.
    pub beside: Vec<String>,
}

/// A node deleted.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DeleteNode {
    /// The node.
    pub node: Id<Node>,
    /// Whether what depends on it goes too.
    pub dependents: Cascade,
}

/// What a delete does to the records that read the record deleted. One policy for every record: by default they stay
/// and their rebuild is red with the named cause, so nothing the person made vanishes behind their back; the cascade
/// takes them along on request. A record that is part of the one deleted (the curves of a sketch, the connector made
/// for a joint) is not a dependent: it goes with it either way.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Cascade {
    /// Only the record goes; what reads it stays and turns red.
    Alone,
    /// The record and everything that depends on it, directly or through others, go.
    WithDependents,
}

/// The regions a profile node (prism, revolve, sweep) takes.
#[derive(Clone, Debug, PartialEq)]
pub struct SetFill {
    /// The node.
    pub node: Id<Node>,
    /// The contours, all of one sketch.
    pub profiles: Vec<Id<ContourRec>>,
}

/// Edges of a body: the body that holds them and the edges by topological name.
#[derive(Clone, Debug, PartialEq)]
pub struct EdgeRef {
    /// The body.
    pub body: BodyRef,
    /// The edges.
    pub edges: TopoRef,
}

/// A reference found by place at the rebuild, accepted by the person: the name it held and the name it holds now.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rebind {
    /// The name the reference held.
    pub was: NameId,
    /// The name found where the old one was.
    pub now: NameId,
}

#[cfg(test)]
mod tests;
