//! The ask records of fillets and chamfers. The size of a blend is the one length the door steps back by when the
//! kernel refuses it exactly at a limiting case, so every length of a blend is named here and none hides in a code.

use qymcad_math::{Angle, Length, Point3, Relative};

use crate::NameId;

/// Which edges a blend rounds or bevels.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum EdgeChoice {
    /// Every sharp edge of the body. Smooth edges (the tangent junctions of earlier blends) are passed over and
    /// counted.
    Every,
    /// The edges named, in the order of the pick. An edge the body does not have is left out and said; when none of
    /// them is on the body the blend is refused.
    Named {
        /// The edges.
        edges: Vec<NameId>,
    },
}

/// A radius given at a vertex of a variable fillet: where the vertex stands and the radius there. An edge takes the
/// radii of its two ends; a shared vertex has one radius for both neighbours, so a chain meets without a step.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RadiusAt {
    /// The vertex, matched to the body's vertex within 1e-6 mm (the point comes from a rebuild of the same body).
    pub at: Point3,
    /// The radius there, zero or above: zero brings the rounding to a point at that vertex.
    pub radius: Length,
}

/// A RADIUS GIVEN AT A POINT ALONG AN EDGE of a variable fillet: the edge, the share of its length from its start
/// (the end its listing names first) and the radius there.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RadiusAlong {
    /// The edge.
    pub edge: NameId,
    /// The end of the edge the share is counted from.
    pub from: Point3,
    /// The share of the edge's length from `from`, strictly between its ends.
    pub share: Relative,
    /// The radius there, above zero.
    pub radius: Length,
}

/// HOW A VARIABLE RADIUS GOES between two radii given along an edge: smoothly - flat at each radius given, never past
/// the larger of two neighbours - or straight, in proportion to the length between them.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum RadiusTransition {
    /// Smoothly, flat at every radius given.
    #[default]
    Smooth,
    /// In proportion to the length.
    Straight,
}

/// The radius of a fillet.
#[derive(Clone, Debug, PartialEq)]
pub enum FilletRadius {
    /// One radius on every edge.
    Constant {
        /// The radius, above zero.
        radius: Length,
    },
    /// A radius that keeps the rounding `width` wide across its edge: the distance between the lines where it
    /// touches its two faces, whatever the angle between them.
    Chord {
        /// The width across the edge, above zero.
        width: Length,
    },
    /// A RADIUS THAT VARIES along each edge: given at some vertices - an end without one takes `default` - and at
    /// points along the edges, carried between them by `transition`.
    Varied {
        /// The radius at ends not listed.
        default: Length,
        /// The radii at vertices.
        at: Vec<RadiusAt>,
        /// The radii at points along the edges.
        along: Vec<RadiusAlong>,
        /// How the radius goes from one given to the next.
        transition: RadiusTransition,
    },
    /// A radius for each set of the edges asked; an edge in no set takes `default`. The roundings of different radii
    /// meet at a corner in one patch; two radii on one chain of tangent edges are refused, the kernel's rounding of them
    /// following the order the edges are added in.
    PerEdge {
        /// The radius of an edge in no set.
        default: Length,
        /// The sets of edges and their radii: an edge named in two sets is a fault of the request; an edge of a set
        /// that is not among the edges asked is not rounded.
        sets: Vec<EdgeRadius>,
    },
}

/// A set of the edges of a fillet and its radius.
#[derive(Clone, Debug, PartialEq)]
pub struct EdgeRadius {
    /// The edges of the set.
    pub edges: Vec<NameId>,
    /// Their radius, above zero.
    pub radius: Length,
}

/// A fillet.
#[derive(Clone, Debug, PartialEq)]
pub struct FilletAsk {
    /// The edges.
    pub edges: EdgeChoice,
    /// The radius.
    pub radius: FilletRadius,
    /// How far along tangent edges it reaches.
    pub chain: ChainReach,
    /// How its roundings meet at a corner of three or more.
    pub corner: FilletCorner,
    /// The curve of its section across its edges.
    pub section: FilletSection,
}

/// THE CURVE ACROSS A ROUNDING, between the lines the ball of its radius touches its two faces along: the arc of that
/// ball; a conic of shoulder `rho` tangent to the faces there; or a curve that bends at each face as the face bends
/// across their line of touch, continuous in curvature with them. Laid on every stripe of the rounding, a stripe
/// running onto an edge of the body included; the patch filling a corner of three or more roundings meets them
/// smoothly, not with their curvature.
#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub enum FilletSection {
    /// The arc of the radius.
    #[default]
    Circular,
    /// A conic of shoulder `rho`: where it crosses the line from the middle of its chord to the meeting of the
    /// tangents, as a share of that line, strictly between nothing and the whole.
    Conic {
        /// The shoulder.
        rho: Relative,
    },
    /// A curve continuous in curvature with its faces.
    CurvatureContinuous,
}

/// HOW THE ROUNDINGS MEET AT A CORNER of three or more: in the patch the kernel rolls there (a ball where the radii are
/// equal), or each stopped `distance` from the vertex along it and the corner filled between the ends.
#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub enum FilletCorner {
    /// As the roundings meet there.
    #[default]
    Ball,
    /// Each rounding stopped `distance` from the vertex.
    Setback {
        /// How far from the vertex, along each rounding.
        distance: Length,
    },
}

/// HOW FAR ALONG TANGENT EDGES A ROUNDING OR A BEVEL REACHES: the chain of edges tangent to the one asked, or the
/// edges asked only, the blend stopping where its neighbour is tangent and not asked.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum ChainReach {
    /// Every edge tangent to an edge asked.
    #[default]
    Tangent,
    /// The edges asked only.
    Asked,
}

/// The face of an edge the setback of an asymmetric chamfer is measured on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ReferenceFace {
    /// The first face of the edge's pair: the one whose normal stands nearest the Z axis, then the Y axis, then the X
    /// axis, so the edges of one body lay their first leg alike whatever order the body holds its faces in.
    FirstSide,
    /// The other face of the pair.
    SecondSide,
    /// The first face of the pair in the walk of the body, as the released program laid the legs: read only from a
    /// chamfer of a file of schema 2 with no face chosen, so it builds as it was drawn.
    FirstByWalk,
    /// The other face of the pair in the walk of the body.
    SecondByWalk,
    /// A face picked by hand.
    Face {
        /// The face.
        face: NameId,
    },
}

/// The size of a chamfer.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum ChamferSize {
    /// One leg on both faces.
    Equal {
        /// The leg, above zero.
        leg: Length,
    },
    /// A leg on each face.
    TwoLegs {
        /// The leg on the reference face.
        first: Length,
        /// The leg on the other face.
        second: Length,
        /// The reference face.
        from: ReferenceFace,
    },
    /// A leg on the reference face and the angle of the bevel from it. The angle does not step back with the size;
    /// the leg does.
    LegAndAngle {
        /// The leg on the reference face.
        leg: Length,
        /// The angle from the reference face: above zero and under the angle between the normals of the faces of
        /// each edge (refused `ChamferAngleOpen` past it).
        angle: Angle,
        /// The reference face.
        from: ReferenceFace,
    },
}

/// A set of the edges of a chamfer and its size.
#[derive(Clone, Debug, PartialEq)]
pub struct EdgeChamfer {
    /// The edges of the set.
    pub edges: Vec<NameId>,
    /// Their size.
    pub size: ChamferSize,
}

/// A chamfer.
#[derive(Clone, Debug, PartialEq)]
pub struct ChamferAsk {
    /// The edges.
    pub edges: EdgeChoice,
    /// The size of an edge in no set.
    pub size: ChamferSize,
    /// The sets of edges and their sizes: an edge named in two sets is a fault of the request; an edge of a set that is
    /// not among the edges asked is not bevelled; two sizes on one chain of tangent edges are refused
    /// ([`crate::RefusalReason::ChamferSizesAlongOneChain`]). Empty: every edge at `size`.
    pub sets: Vec<EdgeChamfer>,
    /// The edges whose first leg lies on the other face of their pair than the side of their size names - a bevel of
    /// two legs or of a leg and an angle flipped edge by edge; an edge of a bevel of one leg turned is the same bevel.
    pub turned: Vec<NameId>,
    /// How far along tangent edges it reaches.
    pub chain: ChainReach,
    /// How its bevels meet at a corner of three or more.
    pub corner: ChamferCorner,
}

/// HOW THE BEVELS MEET AT A CORNER of three or more: across a flat patch the kernel lays there, along mitre lines - each
/// bevel carried on until another's plane cuts it and no patch between them - or blended, each bevel stopped
/// `setback` from the vertex and a patch meeting them smoothly between the ends.
#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub enum ChamferCorner {
    /// A flat patch across the corner.
    #[default]
    Flat,
    /// The bevels meeting along mitre lines.
    Mitre,
    /// Each bevel stopped `setback` from the vertex, a smooth patch between them.
    Blend {
        /// How far from the vertex, along each bevel.
        setback: Length,
    },
}
