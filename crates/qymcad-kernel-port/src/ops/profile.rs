//! The ask records of the operations that sweep a plane profile into a body: prism, revolve, sweep, loft. A profile
//! reaches the kernel only as [`ProfileWire`]s on the frame of their sketch, never as encoded floats, so the record
//! layout is written once (in `qymcad-curve2`) and read once.

use qymcad_curve2::wire::ProfileWire;
use qymcad_math::{Angle, AxisLine, Frame3, Length, Placement, Plane};

use crate::{BodyKey, Combine, NameId};

/// A wire on the plane of its sketch: the frame lifts the wire's 2D coordinates into the world.
#[derive(Clone, Debug, PartialEq)]
pub struct PlacedWire {
    /// The sketch plane, its X and Y the wire's axes.
    pub plane: Frame3,
    /// The wire.
    pub wire: ProfileWire,
}

/// The regions a profile operation sweeps, all on one sketch plane. Regions that touch are fused in the plane before
/// the sweep, so touching contours give one body without a seam edge along the line of contact.
#[derive(Clone, Debug, PartialEq)]
pub struct Profiles {
    /// The sketch plane.
    pub plane: Frame3,
    /// One wire per region picked, in the order of the regions of [`crate::RoleSources::Profile`].
    pub regions: Vec<ProfileWire>,
}

/// WHICH CROSSING OF A FACE A TOOL STOPS AT: a curved face the tool runs into and out of (a cylinder lying across it)
/// is crossed twice; a plane, or a face crossed once, is the same either way.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Crossing {
    /// Where the tool first meets the face.
    First,
    /// Where it leaves the face for the last time.
    Last,
}

/// WHICH WAY THE WALLS OF A LAYER ALONG A FACE STAND ([`PrismReach::AlongFace`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LayerWalls {
    /// Straight, along the normal of the profile's plane.
    Straight,
    /// Along the normal of the face at each point of the contour laid on it.
    NormalToFace,
}

/// WHICH WAY A TOOL UP TO A FACE OR A PLANE RUNS: toward the target, on whichever side of the start it lies, or the way
/// the person turned it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UpToWay {
    /// Toward the target: forward where it lies ahead, else backward.
    Toward,
    /// Along the normal of the plane.
    Forward,
    /// Against the normal.
    Backward,
}

/// Which way a tool grows from its sketch plane. Three words for what two flags said, the fourth combination of the
/// flags meaning nothing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Way {
    /// Along the normal of the plane.
    Forward,
    /// Against the normal.
    Backward,
    /// Half each way.
    BothWays,
}

/// What becomes of the ends of a prism tool where they meet the body it cuts.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ToolEnds {
    /// As drawn.
    Kept,
    /// A one-sided cut: an end on a face of the body it crosses is carried past it, an end on the sketch plane is set
    /// back by a micrometre, because the kernel leaves a cap over an end that coincides with a face.
    OneSidedCut,
}

/// How far a prism tool reaches along the normal of its plane: from `start` for `length` (both signed millimetres
/// along the normal), and what becomes of its ends.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ToolSpan {
    /// Where the tool starts, along the normal from the plane.
    pub start: Length,
    /// How long it is; above zero.
    pub length: Length,
    /// What becomes of its ends.
    pub ends: ToolEnds,
}

/// A face of a body the session holds.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct FaceOn {
    /// The body.
    pub body: BodyKey,
    /// The face, by its name.
    pub face: NameId,
}

/// Faces of a body, held by the kernel.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FacesOn {
    /// The body.
    pub body: BodyKey,
    /// The faces, by their names, one at least.
    pub faces: Vec<NameId>,
}

/// How far a prism reaches. Through-all is resolved by the kernel against the body it works on, up-to-face against the
/// body the face is of, up-to-plane against the plane, so a preview and the built body measure the same extent.
#[derive(Clone, Debug, PartialEq)]
pub enum PrismReach {
    /// A fixed span along the normal.
    Span(ToolSpan),
    /// Through the whole body, the way given.
    ThroughAll {
        /// Which way from the plane.
        way: Way,
    },
    /// From `start` the way asked up to a face, at the crossing asked; a face only on the other side of the way turned,
    /// or on the start, is refused.
    UpToFace {
        /// Where the tool starts, along the normal from the plane.
        start: Length,
        /// The faces it ends on, of one body: each region on the one its run meets, the first where it meets none.
        faces: FacesOn,
        /// Where the face's body stands in the frame of the prism: the identity for a body of the part built, the
        /// placement of another part in it for a face of that part, whose body stays where its own part has it.
        carry: Placement,
        /// Which way from the plane.
        way: UpToWay,
        /// Which crossing of the face.
        crossing: Crossing,
    },
    /// Along a face, `depth` under it: the regions pushed both ways through the face keep the plate the face makes
    /// `depth` into the material it bounds - a layer that follows the face. With walls normal to the face what of
    /// it stands within the regions is raised instead. A negative depth lays the plate outside.
    AlongFace {
        /// The face the layer follows.
        face: FaceOn,
        /// Where the face's body stands in the frame of the prism, as for [`PrismReach::UpToFace`].
        carry: Placement,
        /// How deep under the face, not zero.
        depth: Length,
        /// Which way the walls of the layer stand.
        walls: LayerWalls,
    },
    /// From `start` the way asked up to a plane; a plane only on the other side, through the start or along the tool,
    /// is refused.
    UpToPlane {
        /// Where the tool starts, along the normal from the plane.
        start: Length,
        /// The plane it ends on.
        plane: Plane,
        /// Which way from the plane.
        way: UpToWay,
    },
}

/// A prism: the regions of a profile pushed along the normal of their plane, combined with the source body.
#[derive(Clone, Debug, PartialEq)]
pub struct PrismAsk {
    /// The regions.
    pub profiles: Profiles,
    /// How far.
    pub reach: PrismReach,
    /// How the tool meets the source body.
    pub combine: Combine,
}

/// How far a revolve turns, and which way from the sketch plane.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RevolveTurn {
    /// The angle, above zero and at most a whole turn.
    pub angle: Angle,
    /// Which way it turns from the plane.
    pub way: Way,
}

/// A revolve: the regions of a profile turned about an axis, combined with the source body. An axis across the sketch
/// plane, or one the profile crosses, is refused before the kernel builds anything.
#[derive(Clone, Debug, PartialEq)]
pub struct RevolveAsk {
    /// The regions.
    pub profiles: Profiles,
    /// The axis in the world; it lies in the sketch plane.
    pub axis: AxisLine,
    /// How far it turns.
    pub turn: RevolveTurn,
    /// How the tool meets the source body.
    pub combine: Combine,
}

/// The path a sweep runs along.
#[derive(Clone, Debug, PartialEq)]
pub enum SweepPath {
    /// A chain of curves of a path sketch, open or closed, as the outer loop of a wire.
    Sketch {
        /// The path on its plane.
        path: PlacedWire,
    },
    /// A chain of edges of a held body, by their names, so the path follows the edges when the body is rebuilt.
    Edges {
        /// The body.
        body: BodyKey,
        /// The edges, end to end.
        edges: Vec<NameId>,
    },
}

/// A sweep: the regions of a profile carried along a path, combined with the source body. The profile stays where it
/// is drawn when the path starts on its plane; otherwise it is carried to the start of the path by the smallest
/// rotation.
#[derive(Clone, Debug, PartialEq)]
pub struct SweepAsk {
    /// The regions.
    pub profiles: Profiles,
    /// The path.
    pub path: SweepPath,
    /// How the tool meets the source body.
    pub combine: Combine,
}

/// How the sections of a loft are joined.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LoftWalls {
    /// A smooth surface through the sections.
    Smooth,
    /// Straight strips between neighbouring sections.
    Ruled,
}

/// What a loft makes. A surface has no boolean, so "a surface cut into a body" cannot be asked.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LoftResult {
    /// A solid, its ends capped, combined with the source body.
    Solid {
        /// How it meets the source body.
        combine: Combine,
    },
    /// An open sheet, a body of its own.
    Surface,
}

/// A loft through sections, each on its own plane; its walls are named after the edges of the first section.
#[derive(Clone, Debug, PartialEq)]
pub struct LoftAsk {
    /// The sections in order, two or more.
    pub sections: Vec<PlacedWire>,
    /// How they are joined.
    pub walls: LoftWalls,
    /// What it makes.
    pub result: LoftResult,
    /// The path the sections run along, each where it stands on it; `None` through the sections alone.
    pub path: Option<SweepPath>,
}
