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
    /// A point of the edge on from `from` as the share runs - a quarter of its length on: on a closed edge, whose
    /// ends are one point, it says which way the share is counted; on an open edge it stands at `from` or anywhere.
    pub toward: Point3,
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
    /// A FULL ROUND: the edges asked are the edges of the face a rounding replaces - the flat top of a rib between its
    /// two flat sides running the same way - and the radius is the one that touches all three, the circle inscribed in
    /// their section: the kernel finds the two edges of the face with its sides and rounds them at that radius, the two
    /// roundings meeting across the face they eat whole (refused `FullRoundNotFound` where no such face is).
    FullRound,
    /// A radius that keeps the rounding `width` wide across its edge: the distance between the lines where it
    /// touches its two faces, whatever the angle between them.
    Chord {
        /// The width across the edge, above zero.
        width: Length,
    },
    /// A chord `width` wide turned by `tilt` about its middle: the legs of each edge found from the angle between its
    /// faces, so the chord keeps its width - the angle at each line of contact, (180 deg - the angle between the
    /// faces) / 2 evenly, grows by the tilt on the other face and shrinks by it on the face `from` names, whose leg the
    /// tilt lengthens. Laid as [`FilletRadius::TwoLegs`] with those legs; the edges whose leg the tilt lengthens on the
    /// other face are [`FilletAsk::turned`].
    TiltedChord {
        /// The width across the edge, above zero.
        width: Length,
        /// The turn of the chord from even, under the half of what the faces of each edge leave on either side.
        tilt: Angle,
        /// The face of each edge the leg the tilt lengthens lies on.
        from: ReferenceFace,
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
    /// TWO LEGS: the rounding touches the face `from` names `first` from the edge and the other face `second` from it,
    /// measured along the faces, its section the arc stretched to them (on faces at 90 deg a quarter of an ellipse);
    /// an edge of [`FilletAsk::turned`] lays its first leg on the other face of its pair.
    TwoLegs {
        /// The leg on the reference face, above zero.
        first: Length,
        /// The leg on the other face, above zero.
        second: Length,
        /// The face of each edge the first leg lies on.
        from: ReferenceFace,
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
    /// What it does where its contact runs off its face past an edge.
    pub overflow: BlendOverflow,
    /// How much of each edge it rounds.
    pub partial: FilletPartial,
    /// The edges of a partial rounding given a span of their own; empty otherwise, every edge at the span of
    /// `partial`.
    pub spans: Vec<EdgeSpan>,
    /// The edges of a rounding of [`FilletRadius::TwoLegs`] whose first leg lies on the other face of their pair;
    /// empty otherwise.
    pub turned: Vec<NameId>,
}

impl FilletAsk {
    /// THE QUESTION OF THE FIRST LEGS OF A ROUNDING OF TWO LEGS OR OF A CHORD TURNED, asked as of a chamfer of two
    /// legs: the kernel lays the first leg of a rounding on the face it lays the first leg of a bevel on, by one rule,
    /// so the arrows a person flips an edge by stand alike. `None` for a rounding of equal legs, which has no first
    /// leg.
    #[must_use]
    pub fn first_legs_ask(&self) -> Option<ChamferAsk> {
        let size = match self.radius {
            FilletRadius::TwoLegs { first, second, from } => ChamferSize::TwoLegs { first, second, from },
            // the first face is what the arrows show, not how long the legs are: the chord's width on both
            FilletRadius::TiltedChord { width, tilt: _, from } => {
                ChamferSize::TwoLegs { first: width, second: width, from }
            }
            FilletRadius::Constant { .. }
            | FilletRadius::Chord { .. }
            | FilletRadius::Varied { .. }
            | FilletRadius::PerEdge { .. }
            | FilletRadius::FullRound => return None,
        };
        Some(ChamferAsk {
            edges: self.edges.clone(),
            size,
            sets: Vec::new(),
            turned: self.turned.clone(),
            chain: self.chain,
            corner: ChamferCorner::Flat,
            overflow: self.overflow,
            partial: FilletPartial::Whole,
            spans: Vec::new(),
        })
    }
}

/// Edges of a partial rounding given a span of their own: where it starts and ends, shares of each edge's length from
/// its first vertex, `start` before `end`.
#[derive(Clone, Debug, PartialEq)]
pub struct EdgeSpan {
    /// The edges.
    pub edges: Vec<NameId>,
    /// Where their span starts.
    pub start: Relative,
    /// Where it ends.
    pub end: Relative,
}

/// HOW MUCH OF EACH EDGE A ROUNDING TAKES: the whole edge, or the span of it from `start` to `end`, shares of its
/// length from its first vertex, `start` before `end`; the rest left sharp, each end of the span cut square by a flat
/// cap.
#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub enum FilletPartial {
    /// The whole edge.
    #[default]
    Whole,
    /// A span of each edge.
    Span {
        /// Where the span starts.
        start: Relative,
        /// Where it ends.
        end: Relative,
    },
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
    CurvatureContinuous {
        /// How far along its faces it runs before it turns, 1 the curve the kernel lays of itself.
        weight: Relative,
    },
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

/// WHAT A ROUNDING OR A BEVEL DOES WHERE ITS CONTACT RUNS OFF ITS FACE past an edge into a face that is no tangent
/// continuation of it: rolls along that edge, held on it; or keeps touching the surface of its face past the edge and
/// is cut where it meets the face it runs into, which it cuts in turn.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum BlendOverflow {
    /// Rolls along the edge.
    #[default]
    KeepEdge,
    /// Keeps to the surface of its face and is cut by the face it runs into.
    KeepSurface,
    /// The whole blend rolled along its edges if that builds; else the contours whose roll was refused kept to the
    /// surface, the rest rolled; else the whole blend kept to the surface.
    Auto,
}

/// HOW FAR ALONG TANGENT NEIGHBOURS WHAT IS ASKED REACHES: the chain of what runs on tangentially from it, or what is
/// asked only - the edges of a blend, which stops where its neighbour is tangent and not asked; the roundings of the rim
/// a shell opens with a face.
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
    /// What it does where its contact runs off its face past an edge.
    pub overflow: BlendOverflow,
    /// How much of each edge it bevels, as a fillet rounds a span ([`FilletPartial`]).
    pub partial: FilletPartial,
    /// The edges of a partial bevel given a span of their own; empty otherwise, every edge at the span of `partial`.
    pub spans: Vec<EdgeSpan>,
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
