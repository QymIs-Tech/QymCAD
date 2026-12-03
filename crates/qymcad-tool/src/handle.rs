//! A handle at the geometry and what it drives. The one job owned here: say which fields a drag of a handle moves and
//! by which law, so the host moves them and no tool keeps a drag of its own.
//!
//! An arrow or a ring moves one field by the amount dragged ([`Drives::Field`]). A ring turning a direction given by
//! three numbers (the direction of an axis typed by hand) moves the three together: the direction they hold is turned
//! about the ring's axis by the angle dragged ([`Drives::Direction`]), as the old program's direction rings did. An
//! arrow of a length that goes to either side of its base (an extrusion) turns its side switch as the drag passes the
//! base ([`Drives::Sided`]), as the old program's arrow of an extrusion did.
//!
//! A handle of a gizmo that moves a body or a component snaps to whole steps of the grid and of a turn while the snap
//! of its workbench is on ([`HandleSnap::Stepped`]); a handle of a command (the offset and the tilts of a datum)
//! follows the pointer as it is ([`HandleSnap::Free`]), as the old program snapped only its gizmos.
//!
//! A handle carries its look ([`HandleLook`]), as the old program drew three kinds apart: the handles of a command in
//! the colour of a handle on a face, the arrows and rings of the move gizmo of a body or a component each in the colour
//! of its axis, and the freedoms of a joint its rings in the colour of what is active and its arrows in the colour of
//! a preview.

use qymcad_doc::Axis3;
pub use qymcad_pick::HandleKind;

use crate::{FieldKey, HandleKey, SwitchKey};

/// A handle at the geometry: drawn and hit from one value, it drives its fields by the amount it is dragged.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HandleSpec {
    /// Which handle.
    pub key: HandleKey,
    /// Its look.
    pub kind: HandleKind,
    /// What it drives.
    pub drives: Drives,
    /// Whether a drag of it snaps.
    pub snap: HandleSnap,
    /// How it is drawn.
    pub look: HandleLook,
    /// Where the handles stand while it is dragged.
    pub held: HandleHeld,
}

/// Where the handles of a tool stand while one of them is dragged.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum HandleHeld {
    /// They follow what the drag changes: the arrow of a length rides on the end it pulls.
    Follows,
    /// They stand where the press found them until the release, as the released gizmo held its origin and its axes
    /// still for the time of a drag: the axis an arrow is dragged along does not float with what it moves.
    StaysAtPress,
}

impl HandleSpec {
    /// A handle of a command: drawn in the colour of a handle on a face, following the pointer as it is, as the old
    /// program drew and dragged the arrows and rings of its commands (`draw_face_arrow`).
    #[must_use]
    pub fn of_command(key: &HandleKey, kind: HandleKind, drives: Drives) -> HandleSpec {
        HandleSpec {
            key: key.clone(),
            kind,
            drives,
            snap: HandleSnap::Free,
            look: HandleLook::Command,
            held: HandleHeld::Follows,
        }
    }
}

/// How a handle is drawn, as the old program drew its three kinds of handles apart.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum HandleLook {
    /// A handle of a command, in the colour of a handle on a face (`handle_face`).
    Command,
    /// An arrow or a ring of the move gizmo, in the colour of the axis it goes along or turns about (`axis(0..2)`).
    Axis(Axis3),
    /// A handle of a freedom of a joint: a ring in the colour of what is active, an arrow in the colour of a preview.
    Freedom,
}

/// Whether a drag of a handle snaps.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum HandleSnap {
    /// The field follows the pointer as it is, whatever the snap of the workbench: a handle of a command.
    Free,
    /// The amount dragged snaps to whole steps of the grid (an arrow) or of a turn (a ring) while the snap of the
    /// tool's workbench is on ([`crate::ToolRead::drag_snap`]): a handle of a gizmo that moves a body or a component.
    /// A ring turning a direction ([`Drives::Direction`]) is never snapped: a turn of a direction has no amount kept.
    Stepped,
}

/// What a drag of a handle moves.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Drives {
    /// One field, by the amount dragged (mm for an arrow, deg for a ring); a formula stays a formula, the amount added
    /// to it as a term.
    Field(FieldKey),
    /// The three numbers of a direction, turned together about the ring's axis by the angle dragged: only a ring
    /// drives a direction. The numbers the fields hold are read (a formula evaluated over the document's names) and
    /// written back as the numbers of the turned direction, its length kept; a turn of a direction has no term to
    /// add to a formula.
    Direction(DirectionFields),
    /// The three turns of a placement, about X, then Y, then Z, turned together about the ring's own axis by the angle
    /// dragged: the rotation the fields held when the ring was taken, turned about that axis of the frame the rings
    /// stand in, written back as its three turns. A turn added to one field alone would turn about the axis of the
    /// part turned by the turns after it, not the ring's.
    Turn(TurnFields),
    /// The value of one item of a field given per item of its slot ([`crate::FieldValue::PerItem`]), by the amount
    /// dragged: each point along an edge, dragged along the edge by its own arrow - the item the arrow stands for
    /// ([`crate::HandleItem`]); the first item, the field itself.
    EachItem(FieldKey),
    /// One field holding a length from the base of the arrow and the switch saying which side it goes to: dragged back
    /// past the base, the switch turns and the field holds the distance on the other side. The field is written as a
    /// number, as the old program's arrow of an extrusion wrote it (`drag_cmd_arrow`).
    Sided(SidedField),
    /// A click on the arrow flips the edge it stands at (a chamfer's edge whose first leg goes onto the other face,
    /// [`crate::Tool::handle_clicked`]): the arrow of the first leg of each edge the preview shows, laid where the kernel
    /// lays that leg ([`crate::HandleItem::Edge`]); a drag moves nothing.
    FlipsLeg,
    /// A click on the handle asks the tool what it does ([`crate::Tool::handle_clicked`]): the end an edge counts its
    /// shares from, turned to the other; a drag moves nothing. Laid where the tool lays it, whatever fields the box
    /// shows.
    Clicked,
}

/// The field of a length and the switch of its side ([`Drives::Sided`]).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SidedField {
    /// The length.
    pub field: FieldKey,
    /// The side the length goes to: turned when a drag passes the base.
    pub side: SwitchKey,
}

/// The fields that hold the three turns of a placement and the axis the ring dragged stands about ([`Drives::Turn`]).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TurnFields {
    /// The turn about X, applied first, degrees.
    pub x: FieldKey,
    /// The turn about Y, applied second.
    pub y: FieldKey,
    /// The turn about Z, applied last.
    pub z: FieldKey,
    /// The axis of the frame the ring stands about.
    pub about: Axis3,
}

impl TurnFields {
    /// The field of the turn about the ring's own axis: what a drag of it lays and is told to go on by.
    #[must_use]
    pub fn about_field(&self) -> FieldKey {
        match self.about {
            Axis3::X => self.x.clone(),
            Axis3::Y => self.y.clone(),
            Axis3::Z => self.z.clone(),
        }
    }
}

/// The fields that hold the three numbers of a direction.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DirectionFields {
    /// Along X.
    pub x: FieldKey,
    /// Along Y.
    pub y: FieldKey,
    /// Along Z.
    pub z: FieldKey,
}

impl Drives {
    /// Every field the drag moves, in order.
    #[must_use]
    pub fn fields(&self) -> Vec<&FieldKey> {
        match self {
            Drives::Field(field) | Drives::EachItem(field) => vec![field],
            Drives::Direction(direction) => vec![&direction.x, &direction.y, &direction.z],
            Drives::Turn(turn) => vec![&turn.x, &turn.y, &turn.z],
            Drives::Sided(sided) => vec![&sided.field],
            Drives::FlipsLeg | Drives::Clicked => Vec::new(),
        }
    }

    /// Whether the drag moves `field`.
    #[must_use]
    pub fn moves(&self, field: &FieldKey) -> bool {
        self.fields().contains(&field)
    }
}
