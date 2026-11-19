//! The assembly as schema 2 wrote it: components with their placements, connectors on geometry, joints between
//! connectors, the mates that are no pair of connectors, the relations between joint slots and the references into
//! another component's geometry.

use serde::Deserialize;

use super::names::FaceKey;
use super::shape::{SlotThree, Xyz, positional};
use super::sketch::BasePlane;

/// A part or an assembly.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, Deserialize)]
pub(crate) enum ComponentKind {
    #[default]
    Part,
    Assembly,
}

/// The placement of a component that sits at its parent's zero.
fn place_identity() -> [f64; 12] {
    [1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0]
}

/// What a file written before a switch was kept reads for it.
fn yes() -> bool {
    true
}

/// A component: its placement in its parent (row-major 3x4), whether it is drawn, whether it is grounded.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "the shape schema 2 wrote, read as it is: two switches of a component"
)]
pub(crate) struct Component {
    pub(crate) id: u64,
    pub(crate) name: String,
    #[serde(default)]
    pub(crate) kind: ComponentKind,
    #[serde(default)]
    pub(crate) parent: Option<u64>,
    #[serde(default = "place_identity")]
    pub(crate) transform: [f64; 12],
    #[serde(default = "yes")]
    pub(crate) visible: bool,
    #[serde(default)]
    pub(crate) grounded: bool,
}

/// What a connector frame stands on.
#[derive(Clone, Debug, PartialEq, Deserialize)]
pub(crate) enum AnchorRef {
    Origin,
    BasePlane(BasePlane),
    FaceCenter(u64, FaceKey),
    EdgeMid(u64, u32),
    Vertex(u64, u32, bool),
}

/// Where on the anchor a connector stands.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, Deserialize)]
pub(crate) enum AttachPoint {
    #[default]
    Middle,
    Start,
    End,
}

/// A mate connector.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "the shape schema 2 wrote, read as it is: two switches of a connector"
)]
pub(crate) struct MateConnector {
    pub(crate) id: u64,
    #[serde(default)]
    pub(crate) name: String,
    #[serde(default)]
    pub(crate) standalone: bool,
    pub(crate) owner: u64,
    pub(crate) anchor: AnchorRef,
    #[serde(default)]
    pub(crate) flip: bool,
    #[serde(default)]
    pub(crate) offset_xyz: Xyz,
    #[serde(default)]
    pub(crate) point: AttachPoint,
    #[serde(default)]
    pub(crate) rot_deg: f64,
    #[serde(default)]
    pub(crate) axis_ref: Option<AnchorRef>,
}

/// What a mate that is no pair of connectors holds.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
pub(crate) enum MateKind {
    Group,
    Width,
    Tangent,
}

positional!(
    /// One surface of a tangency: the component and the geometry.
    TangentFace { owner: u64, anchor: AnchorRef }
);

/// A group, a width or a tangency.
#[derive(Clone, Debug, PartialEq, Deserialize)]
pub(crate) struct MateConstraint {
    pub(crate) id: u64,
    #[serde(default)]
    pub(crate) name: String,
    pub(crate) kind: MateKind,
    #[serde(default)]
    pub(crate) members: Vec<u64>,
    #[serde(default)]
    pub(crate) anchors: Vec<u64>,
    #[serde(default)]
    pub(crate) faces: Vec<TangentFace>,
}

/// The kinds of relation between joint slots.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
pub(crate) enum RelationKind {
    Gear,
    RackPinion,
    Screw,
    Linear,
}

/// A relation between two joint slots.
#[derive(Clone, Debug, PartialEq, Deserialize)]
pub(crate) struct MateRelation {
    pub(crate) id: u64,
    #[serde(default)]
    pub(crate) name: String,
    pub(crate) kind: RelationKind,
    pub(crate) a: u64,
    #[serde(default)]
    pub(crate) slot_a: usize,
    pub(crate) b: u64,
    #[serde(default)]
    pub(crate) slot_b: usize,
    pub(crate) value: f64,
    #[serde(default)]
    pub(crate) reversed: bool,
    #[serde(default)]
    pub(crate) phase: f64,
}

/// The kinds of joint. The earlier names of two of them are read as the kinds they became.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
pub(crate) enum JointKind {
    Rigid,
    Revolute,
    Slider,
    #[serde(alias = "Concentric")]
    Cylindrical,
    #[serde(alias = "Coincident", alias = "Angle")]
    Planar,
    Ball,
    PinSlot,
    Parallel,
}

/// A joint between two connectors. The readings of its slots are the solve's and are not read; the drives, the limits,
/// the side and the arrangement held are.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[expect(clippy::struct_excessive_bools, reason = "the shape schema 2 wrote, read as it is: four switches of a joint")]
pub(crate) struct Joint {
    pub(crate) id: u64,
    pub(crate) name: String,
    pub(crate) a: u64,
    pub(crate) b: u64,
    pub(crate) kind: JointKind,
    #[serde(default)]
    pub(crate) drive: SlotThree,
    #[serde(default)]
    pub(crate) flip: bool,
    #[serde(default)]
    pub(crate) roll_flip: bool,
    #[serde(default)]
    pub(crate) flip_decided: bool,
    #[serde(default)]
    pub(crate) global: bool,
    #[serde(default)]
    pub(crate) as_built: Option<[f64; 12]>,
    #[serde(default)]
    pub(crate) limit_min: SlotThree,
    #[serde(default)]
    pub(crate) limit_max: SlotThree,
}

/// The geometry an external reference reads.
#[derive(Clone, Debug, PartialEq, Deserialize)]
pub(crate) enum ExternalGeom {
    Face(u64, FaceKey),
}

/// A reference from one component into another's geometry.
#[derive(Clone, Debug, PartialEq, Deserialize)]
pub(crate) struct ExternalRef {
    pub(crate) id: u64,
    pub(crate) from_component: u64,
    pub(crate) to_geometry: ExternalGeom,
}
