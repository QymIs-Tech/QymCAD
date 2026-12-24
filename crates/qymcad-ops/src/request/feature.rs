//! The requests of the Part workbench: nodes that build bodies, made and changed with one spec, and the bodies they
//! make.

use qymcad_doc::{
    AxisDef, BodyRef, ComponentRec, FeatureCode, FeatureKind, Id, MoveBy, Node, NodePlace, PlaneDef, PointDef, Value,
    Visibility,
};
use qymcad_math::Rgb;

use super::Rebind;

/// A change of a node that builds a body, or of a body.
#[derive(Clone, Debug, PartialEq)]
pub enum FeatureOp {
    /// A node put into the timeline.
    Create(Box<NewFeature>),
    /// The operation of a node replaced, with the same kind of spec the create took.
    Change(Box<ChangeFeature>),
    /// A datum plane, axis or point made with the node that gives it its place in the order of building.
    NewDatum(Box<NewDatum>),
    /// How a datum is placed replaced, with the same shape the create took.
    ChangeDatum(Box<ChangeDatum>),
    /// A datum given by numbers where the last rebuild placed it ([`crate::datum_where_it_stands`]): the answer "a
    /// plane here" to a datum whose support is gone.
    DatumWhereItStands(Id<Node>),
    /// A body moved: added to the move node of that body, which is made when there is none.
    MoveBody(Box<MoveBody>),
    /// A piece of a split or a cut made a part of its own.
    PieceToPart(PieceToPart),
    /// A piece of a split deleted: the split writes it among the pieces it leaves out, the others staying; any other
    /// body is refused (a body of a part goes by its node, which `qymcad_tree::deletion` names).
    DeleteBody(BodyRef),
    /// The references of a node found by place at the rebuild, accepted.
    AcceptFoundByPlace(AcceptNodeFound),
    /// The name, colour or visibility of a body.
    SetBodyLook(BodyLook),
}

/// A node put into the timeline.
#[derive(Clone, Debug, PartialEq)]
pub struct NewFeature {
    /// The operation and its values.
    pub spec: FeatureKind,
    /// The part it belongs to.
    pub part: Id<ComponentRec>,
    /// Where it goes in the timeline.
    pub place: NodePlace,
}

/// The operation of a node replaced.
#[derive(Clone, Debug, PartialEq)]
pub struct ChangeFeature {
    /// The node.
    pub node: Id<Node>,
    /// The operation and its values now.
    pub spec: FeatureKind,
}

/// A body moved by a step of the gizmo or a number typed at it.
#[derive(Clone, Debug, PartialEq)]
pub struct MoveBody {
    /// The body.
    pub body: BodyRef,
    /// The part it belongs to.
    pub part: Id<ComponentRec>,
    /// The move added to what the move node of the body holds.
    pub step: MoveBy,
}

/// A piece of a split or a cut made a part of its own, in the same place.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PieceToPart {
    /// The piece.
    pub piece: BodyRef,
    /// The assembly the new part stands in.
    pub parent: Id<ComponentRec>,
    /// The name of the new part.
    pub name: GivenName,
}

/// The name a request gives a record it makes: one the program makes by the next free ordinal of its kind, or the
/// text the person typed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum GivenName {
    /// The program makes it.
    Made,
    /// The person typed it; a blank text is refused.
    Typed(String),
}

/// How a datum is placed, the same shape for its create and its change, so reopening a datum reads back exactly what
/// was applied.
#[derive(Clone, Debug, PartialEq)]
pub enum DatumShape {
    /// A plane: from a base plane, a face (flat or slanted) or another datum plane, offset, shifted and tilted; or
    /// given outright. Then turned about its normal.
    Plane(PlaneShape),
    /// An axis: along an edge, along a round face, through two datum points, or given by hand.
    Axis(AxisDef),
    /// A point: at coordinates, or at a vertex.
    Point(PointDef),
}

impl DatumShape {
    /// The kind of node that holds a datum of this shape.
    #[must_use]
    pub fn code(&self) -> FeatureCode {
        match self {
            DatumShape::Plane(_) => FeatureCode::Plane,
            DatumShape::Axis(_) => FeatureCode::Axis,
            DatumShape::Point(_) => FeatureCode::Point,
        }
    }

    /// The geometry of another part the datum reads through an external reference of its assembly
    /// ([`qymcad_doc::PlaneDef::read_on`]); `None` for one that reads none.
    #[must_use]
    pub fn read_on(&self) -> Option<qymcad_doc::ExternalSource> {
        match self {
            DatumShape::Plane(shape) => shape.def.read_on(),
            DatumShape::Axis(def) => def.read_on(),
            DatumShape::Point(def) => def.read_on(),
        }
    }
}

/// How a datum plane is placed, and its turn about its normal.
#[derive(Clone, Debug, PartialEq)]
pub struct PlaneShape {
    /// How it is placed.
    pub def: PlaneDef,
    /// The turn of its X axis about its normal (key [`qymcad_doc::DatumNumber::Turn`]).
    pub turn: Value,
}

/// A datum made: its record and the node that gives it its place in the order of building.
#[derive(Clone, Debug, PartialEq)]
pub struct NewDatum {
    /// How it is placed.
    pub shape: DatumShape,
    /// The part it belongs to.
    pub part: Id<ComponentRec>,
    /// Where its node goes in the timeline.
    pub place: NodePlace,
}

/// How the datum a node holds is placed, replaced.
#[derive(Clone, Debug, PartialEq)]
pub struct ChangeDatum {
    /// The node that holds the datum.
    pub node: Id<Node>,
    /// How it is placed now: of the same kind as the datum it replaces.
    pub shape: DatumShape,
}

/// The references of a node found by place, accepted.
#[derive(Clone, Debug, PartialEq)]
pub struct AcceptNodeFound {
    /// The node.
    pub node: Id<Node>,
    /// The names it held and the names found in their place.
    pub rebinds: Vec<Rebind>,
}

/// What a change of the look of a body does to its colour. Three answers, not an `Option`: a colour once set is
/// taken off again, and the body is drawn in the colour the palette gives it, as a person resets it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum LookColour {
    /// The colour stays as it is.
    Kept,
    /// The body is drawn in this colour.
    Set(Rgb),
    /// The colour set is taken off: the palette colours the body.
    Palette,
}

/// The look of a body: its colour and whether it is drawn, each `None` left as it is. Its name is given by the one
/// rename of a body ([`crate::rename_item_request`]), the rename of its row in the tree.
#[derive(Clone, Debug, PartialEq)]
pub struct BodyLook {
    /// The body.
    pub body: BodyRef,
    /// Its colour.
    pub colour: LookColour,
    /// Whether it is drawn.
    pub visibility: Option<Visibility>,
}
