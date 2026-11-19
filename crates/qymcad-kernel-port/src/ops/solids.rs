//! The ask records of the operations that make or carve a solid from numbers: primitives, holes and helical grooves
//! or ribs.

use qymcad_curve2::wire::ProfileWire;
use qymcad_math::{AxisLine, Frame3, Length, Placement};

use crate::{Combine, EntityKey};

/// The size of a block along its own axes.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BlockSize {
    /// Along X.
    pub x: Length,
    /// Along Y.
    pub y: Length,
    /// Along Z.
    pub z: Length,
}

/// The shape of a primitive in its own frame: base on z = 0, axis along +Z, centred on the axis.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum PrimitiveShape {
    /// A block, one corner at the origin.
    Block {
        /// Its size.
        size: BlockSize,
    },
    /// A cylinder.
    Cylinder {
        /// The radius.
        radius: Length,
        /// The height.
        height: Length,
    },
    /// A sphere centred at the origin.
    Sphere {
        /// The radius.
        radius: Length,
    },
    /// A cone or a frustum: `bottom` at z = 0 to `top` at z = `height`; one of the radii may be zero.
    Cone {
        /// The radius at the base.
        bottom: Length,
        /// The radius at the top.
        top: Length,
        /// The height.
        height: Length,
    },
    /// A torus in the XY plane. A tube radius not under the ring radius makes the torus pass through itself and is
    /// refused.
    Torus {
        /// The radius of the ring.
        ring: Length,
        /// The radius of the tube.
        tube: Length,
    },
}

/// A primitive placed in the world by a click or by coordinates, combined with the source body.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PrimitiveAsk {
    /// The shape.
    pub shape: PrimitiveShape,
    /// Where its own frame stands.
    pub placement: Placement,
    /// How it meets the source body.
    pub combine: Combine,
}

/// How deep a hole goes.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum HoleDepth {
    /// To a depth, measured from the site along the drill.
    Blind {
        /// The depth, above zero.
        depth: Length,
    },
    /// Through the whole body.
    ThroughAll,
}

/// The wider step at the top of a hole. A recess not wider than the hole has no step to cut and is refused; it is
/// never drilled as a plain hole under the name of a counterbore.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Recess {
    /// No step.
    Plain,
    /// A cylinder wider than the hole.
    Counterbore {
        /// Its diameter, above the hole's.
        diameter: Length,
        /// Its depth.
        depth: Length,
    },
    /// A cone from a wider diameter at the top down to the hole's.
    Countersink {
        /// The diameter at the top, above the hole's.
        diameter: Length,
        /// How deep the cone runs.
        depth: Length,
    },
}

/// What drills a hole.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct HoleTool {
    /// The diameter of the bore.
    pub diameter: Length,
    /// How deep.
    pub depth: HoleDepth,
    /// The step at the top.
    pub recess: Recess,
}

/// What the wall of a hole is named after.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SiteName {
    /// A hole placed on a face: named after the node alone.
    OnFace,
    /// A hole at a sketch point: named after the point, so adding a point does not rename the other holes.
    AtPoint {
        /// The point.
        point: EntityKey,
    },
}

/// One place a hole is drilled at: the frame's origin on the face, the drill running against the frame's normal into
/// the material.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct HoleSite {
    /// Where and which way.
    pub frame: Frame3,
    /// What its wall is named after.
    pub name: SiteName,
}

/// Holes: one tool at every site, all fused and cut by one boolean.
#[derive(Clone, Debug, PartialEq)]
pub struct HoleAsk {
    /// The tool.
    pub tool: HoleTool,
    /// The sites, one or more.
    pub sites: Vec<HoleSite>,
}

/// Which way a helix turns.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Hand {
    /// Right-handed.
    Right,
    /// Left-handed.
    Left,
}

/// What a helical profile does to the body: one operation for a thread and an auger.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HelixKind {
    /// Subtracted: a thread groove.
    Groove,
    /// United: an auger flight.
    Rib,
}

/// How the helix rises.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct HelixPitch {
    /// The rise of one turn, above zero.
    pub lead: Length,
    /// How many starts, one or more.
    pub starts: u32,
    /// Which way it turns.
    pub hand: Hand,
}

/// How far the helix runs along its axis and how it eases in and out.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct HelixRun {
    /// The length along the axis, above zero.
    pub length: Length,
    /// The run-out at the start.
    pub lead_in: Length,
    /// The run-out at the end.
    pub lead_out: Length,
}

/// A helical groove or rib: the axial section (from the thread standard or an auger flight, exact segments and arcs)
/// swept along a helix on a cylinder about the axis, then cut from or united with the body.
#[derive(Clone, Debug, PartialEq)]
pub struct HelicalAsk {
    /// The axis in the world.
    pub axis: AxisLine,
    /// The radius of the surface the profile is swept on.
    pub radius: Length,
    /// The axial section in the plane of the axis: X along the axis, Y outward.
    pub profile: ProfileWire,
    /// How it rises.
    pub pitch: HelixPitch,
    /// How far it runs.
    pub run: HelixRun,
    /// Groove or rib.
    pub kind: HelixKind,
    /// How far the whole profile is moved in radially, to take up the clearance the groove could not.
    pub crest_relief: Length,
}
