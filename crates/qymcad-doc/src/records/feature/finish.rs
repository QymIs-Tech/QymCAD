//! The operations that change a body in place: fillet, chamfer, shell, draft, hole, thread, auger, push and remove a
//! face, thicken. Each reads one body ([`BodyRef`]) and picks its faces and edges by topological name ([`TopoRef`]),
//! a query that either finds them by recipe or is refused with a named reason, never matched to the nearest look-alike.

use super::{BodyRef, Deserialize, Hand, Id, Serialize, SketchRec, ThreadSide, ThreadStandard, TopoRef, Value};

/// Rounded edges, at one radius, at a radius per edge, or at a radius varying from vertex to vertex and point to point.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct FilletFeature {
    /// The body.
    pub source: BodyRef,
    /// The edges: a hand-picked set as well as "every edge of this face", which keeps up when the body gains edges.
    pub edges: TopoRef,
    /// The radius (key [`crate::FeatureField::Radius`]).
    pub radius: Value,
    /// Radii set at vertices; empty for one radius everywhere. Kept per vertex, not as "at the start and at the end",
    /// because a set of edges has no direction.
    pub at_vertices: Vec<VertexRadius>,
    /// Edges given a radius of their own, the rest at [`FilletFeature::radius`]; a file that holds none reads every
    /// edge at the one radius.
    #[serde(default)]
    pub edge_radii: Vec<EdgeOwnRadius>,
    /// Radii set at points along the edges, the radius carried between them by [`FilletFeature::transition`]; a file
    /// that holds none reads the radii at the vertices only.
    #[serde(default)]
    pub along: Vec<PointRadius>,
    /// How a radius that varies goes from one given to the next; a file that holds none reads it smooth.
    #[serde(default)]
    pub transition: FilletTransition,
    /// How far along tangent edges it reaches; a file that holds no reach reads the tangent chain.
    #[serde(default)]
    pub reach: EdgeReach,
    /// How its roundings meet at a corner of three or more; a file that holds none reads the ball.
    #[serde(default)]
    pub corner: FilletCorner,
    /// What its size is: the radius, or the chord across the edge (its width in [`FilletFeature::radius`]); a file that
    /// holds none reads the radius.
    #[serde(default)]
    pub by: FilletBy,
    /// The curve of its section across the edge, between the lines it touches its faces along; a file that holds none
    /// reads the arc.
    #[serde(default)]
    pub section: FilletSection,
    /// The weight of the tangency of a curve continuous in curvature: how far along its faces it runs before it turns,
    /// 1 the curve the kernel lays of itself (key [`crate::FeatureField::TangencyWeight`]); read only under that curve,
    /// and 1 for a file written before it was kept.
    #[serde(default = "unit_weight")]
    pub tangency: Value,
    /// What it does where its contact runs off its face past an edge; a file that holds none reads it rolling along
    /// the edge.
    #[serde(default)]
    pub overflow: BlendOverflow,
    /// How much of each edge it rounds: the whole edge, or a span of it; a file that holds none reads the whole edge.
    #[serde(default)]
    pub partial: FilletPartial,
    /// Edges given a span of their own, the rest at the span of [`FilletFeature::partial`]; read only under a span,
    /// and none for a file that holds none.
    #[serde(default)]
    pub edge_spans: Vec<EdgeOwnSpan>,
    /// The end each edge with a point along it or a span counts its shares from: the vertex named; an edge not listed
    /// counts from its first vertex as its body walks it. None for a file that holds none.
    #[serde(default)]
    pub counted_from: Vec<CountedFrom>,
    /// Whether its rounding touches both faces of an edge equally far from it, or lays two legs of their own; a file
    /// that holds none reads them equal.
    #[serde(default)]
    pub legs: FilletLegs,
}

/// THE LEGS OF A FILLET: how far from the edge its rounding touches each of the two faces.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub enum FilletLegs {
    /// Both at [`FilletFeature::radius`]: the arc of a circle.
    #[default]
    Equal,
    /// The first at [`FilletFeature::radius`] on the reference face of each edge, the second on the other face: the
    /// section an ellipse touching both.
    Two {
        /// The leg on the other face (key [`crate::FeatureField::FilletSecond`]).
        second: Value,
        /// Which face of each edge the first leg lies on: the same reference a chamfer of two distances measures from.
        reference: ChamferReference,
    },
    /// By a chord ([`FilletBy::Chord`]) turned about its middle: the chord keeps its width, its end on the reference
    /// face of each edge moves away from the edge and the other end toward it, so the legs differ - the angle at each
    /// line of contact, (180 deg - the angle between the faces) / 2 evenly, grows by the tilt on the other face and
    /// shrinks by it on the reference face.
    Tilted {
        /// The angle the chord is turned by (key [`crate::FeatureField::ChordTilt`]); 0 lays the legs evenly.
        tilt: Value,
        /// Which face of each edge the leg the tilt lengthens lies on.
        reference: ChamferReference,
    },
}

/// THE END AN EDGE OF A FILLET COUNTS ITS SHARES FROM - the points along it and its span: the edge and the vertex at
/// the end the shares start at, so the points stand where they were put whichever way the body walks the edge after a
/// change upstream, and the person picks which end a span is measured from on each edge.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct CountedFrom {
    /// The edge.
    pub edge: TopoRef,
    /// The vertex at the end its shares start at.
    pub vertex: TopoRef,
}

/// AN EDGE OF A PARTIAL FILLET GIVEN A SPAN OF ITS OWN: the edge (or the edges of a face picked) and where its span
/// starts and ends, shares of its length from its first vertex.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct EdgeOwnSpan {
    /// The edge.
    pub edge: TopoRef,
    /// Where its span starts (key [`crate::FeatureField::OwnPartStart`]).
    pub start: Value,
    /// Where its span ends, after `start` (key [`crate::FeatureField::OwnPartEnd`]).
    pub end: Value,
}

/// HOW MUCH OF EACH EDGE A FILLET ROUNDS: the whole edge, or the span from `start` to `end` along it, shares of its
/// length from its first vertex - the rest of the edge left sharp, the rounding closed at each end of the span by a
/// flat cap square to the edge.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub enum FilletPartial {
    /// The whole edge.
    #[default]
    Whole,
    /// A span of each edge.
    Span {
        /// Where the span starts, a share of the edge's length (key [`crate::FeatureField::PartStart`]).
        start: Value,
        /// Where it ends, a share of the edge's length from its first vertex, after `start` (key
        /// [`crate::FeatureField::PartEnd`]).
        end: Value,
    },
}

/// THE CURVE ACROSS A FILLET, between the lines where it touches its two faces - the lines the ball of its radius
/// touches them along: the arc of that ball; a conic of shoulder `rho` tangent to the faces there (0.5 a parabola,
/// under it flatter, over it fuller - the arc at 90 deg is 0.4142); or a curve that bends at each face as the face
/// bends across it, so the faces flow into it with no step of curvature (the patch where three or more roundings meet
/// at a corner meets them smoothly, not with their curvature).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub enum FilletSection {
    /// The arc of the radius.
    #[default]
    Circular,
    /// A conic of shoulder `rho`.
    Conic {
        /// Where the conic crosses the line from the middle of its chord to the meeting of the tangents, as a share of
        /// that line (key [`crate::FeatureField::Rho`]).
        rho: Value,
    },
    /// A curve continuous in curvature with its faces, of the weight [`FilletFeature::tangency`].
    CurvatureContinuous,
}

/// The weight of the tangency a fillet written before it was kept holds: the curve the kernel lays of itself.
fn unit_weight() -> Value {
    Value::literal(1.0)
}

/// WHAT THE SIZE OF A FILLET IS: the radius of the ball rolled along its edges, or the chord - the width of the
/// rounding across its edge, between the lines where it touches its two faces, kept whatever the angle between them.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum FilletBy {
    /// The radius.
    #[default]
    Radius,
    /// The chord across the edge.
    Chord,
    /// A full round: the edges are those of the face it replaces - the flat top of a rib between two flat sides
    /// running the same way - and the radius is the one that touches all three, found by the kernel; the radius field
    /// is not read.
    FullRound,
}

/// HOW THE ROUNDINGS OF A FILLET MEET AT A CORNER of three or more: as they meet there (a ball where the radii are
/// equal), or each stopped `distance` from the vertex and the corner filled between their ends.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub enum FilletCorner {
    /// As the roundings meet there.
    #[default]
    Ball,
    /// Each rounding stopped `distance` from the vertex.
    Setback {
        /// How far from the vertex, along each rounding (key [`crate::FeatureField::Distance`]).
        distance: Value,
    },
}

/// WHAT A ROUNDING OR A BEVEL DOES WHERE ITS CONTACT RUNS OFF ITS FACE past an edge into a face that is no tangent
/// continuation of it - a lip narrower than the blend, a step it runs over: rolls along that edge, the blend held on
/// it ("Keep edge"); keeps touching the surface of its face past the edge and is cut where it meets the face it runs
/// into, which it cuts in turn ("Keep surface"); or, left to itself, the whole blend rolled if that builds and else
/// kept to the surface ("Auto").
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum BlendOverflow {
    /// Rolls along the edge.
    #[default]
    KeepEdge,
    /// Keeps to the surface of its face and is cut by the face it runs into.
    KeepSurface,
    /// The whole blend rolled along its edges if that builds, else kept to the surface: what the tool asks with "Keep
    /// surface" unticked, so a lip narrower than the blend is rounded, not refused. A blend of [`Self::KeepEdge`]
    /// reopened in the tool and applied is written back as this, which builds the same wherever the roll builds.
    Auto,
}

/// HOW FAR ALONG TANGENT NEIGHBOURS A PICK REACHES: the chain of what runs on tangentially from what was picked, or the
/// picks only. A rounding or a bevel reaches along the edges tangent to an edge picked ("Along tangent edges" ticked,
/// as a fresh blend opens), stopping where its neighbour is tangent and not picked; a shell opens the faces running on
/// tangentially from a face picked ("Tangent chain").
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum EdgeReach {
    /// Every edge tangent to an edge picked.
    #[default]
    TangentChain,
    /// The edges picked only.
    PickedOnly,
}

/// A radius set at a vertex of a variable fillet.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct VertexRadius {
    /// The vertex.
    pub vertex: TopoRef,
    /// The radius there (key [`crate::FeatureField::VertexRadius`] with this entry's place in the list).
    pub radius: Value,
}

/// A RADIUS SET AT A POINT ALONG AN EDGE of a variable fillet: the edge, how far along it from its start - as a share
/// of its length, strictly between its ends - and the radius there.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PointRadius {
    /// The edge, among the edges of the fillet.
    pub edge: TopoRef,
    /// The share of its length from its start (key [`crate::FeatureField::PointShare`] with this entry's place in the
    /// list).
    pub share: Value,
    /// The radius there (key [`crate::FeatureField::PointRadius`] with this entry's place in the list).
    pub radius: Value,
}

/// HOW A RADIUS THAT VARIES GOES from one given to the next along an edge: smoothly, flat at every radius given and
/// never past the larger of two neighbours, or straight, in proportion to the length between them.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum FilletTransition {
    /// Smoothly.
    #[default]
    Smooth,
    /// In proportion to the length.
    Straight,
}

/// An edge of a fillet given a radius of its own.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct EdgeOwnRadius {
    /// The edge, among the edges of the fillet.
    pub edge: TopoRef,
    /// Its radius (key [`crate::FeatureField::OwnRadius`] with this entry's place in the list).
    pub radius: Value,
}

/// Bevelled edges.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ChamferFeature {
    /// The body.
    pub source: BodyRef,
    /// The edges.
    pub edges: TopoRef,
    /// The sizes.
    pub size: ChamferSize,
    /// Which face of each edge's pair the first size is measured on.
    pub reference: ChamferReference,
    /// How far along tangent edges it reaches; a file that holds no reach reads the tangent chain.
    #[serde(default)]
    pub reach: EdgeReach,
    /// How its bevels meet at a corner of three or more; a file that holds none reads the flat patch.
    #[serde(default)]
    pub corner: ChamferCorner,
    /// The sets of edges given a size of their own, measured from the chamfer's reference; the other edges take
    /// `size`. A file that holds none reads every edge at `size`.
    #[serde(default)]
    pub edge_sizes: Vec<EdgeOwnChamfer>,
    /// What it does where its contact runs off its face past an edge; a file that holds none reads it rolling along
    /// the edge.
    #[serde(default)]
    pub overflow: BlendOverflow,
    /// How much of each edge it bevels: the whole edge, or a span of it as a fillet rounds one (the same record and
    /// keys, [`crate::FeatureField::PartStart`] and [`crate::FeatureField::PartEnd`]); a file that holds none bevels
    /// the whole edge.
    #[serde(default)]
    pub partial: FilletPartial,
    /// The edges given a span of their own; the other edges take the span of `partial`. Read only for a span.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub edge_spans: Vec<EdgeOwnSpan>,
    /// The end each edge of a span counts its shares from: the vertex named; an edge not listed counts from its first
    /// vertex as its body walks it, as of a fillet ([`FilletFeature::counted_from`]).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub counted_from: Vec<CountedFrom>,
}

/// A set of the edges of a chamfer given a size of its own.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct EdgeOwnChamfer {
    /// The edges, among the edges of the chamfer.
    pub edge: TopoRef,
    /// Their size (keys [`crate::FeatureField::OwnChamferDistance`] and [`crate::FeatureField::OwnChamferSecond`] with
    /// this entry's place in the list).
    pub size: ChamferSize,
}

/// HOW THE BEVELS OF A CHAMFER MEET AT A CORNER of three or more: across a flat patch, along mitre lines - each bevel
/// running on until the plane of another cuts it - or blended, the bevels stopping short of the vertex and a smooth
/// patch between them.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub enum ChamferCorner {
    /// A flat patch across the corner.
    #[default]
    Flat,
    /// The bevels meeting along mitre lines.
    Mitre,
    /// Each bevel stopping `setback` from the vertex, a patch meeting them smoothly filling the corner.
    Blend {
        /// How far from the vertex along each bevel (key [`crate::FeatureField::Distance`]).
        setback: Value,
    },
}

/// The sizes of a chamfer.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum ChamferSize {
    /// One setback on both faces.
    Symmetric {
        /// The setback (key [`crate::FeatureField::ChamferDistance`]).
        distance: Value,
    },
    /// A setback on each face.
    TwoDistances {
        /// On the reference face (key [`crate::FeatureField::ChamferDistance`]).
        first: Value,
        /// On the other face (key [`crate::FeatureField::ChamferSecond`]).
        second: Value,
    },
    /// A setback on the reference face and an angle from it.
    DistanceAngle {
        /// On the reference face (key [`crate::FeatureField::ChamferDistance`]).
        distance: Value,
        /// The angle (key [`crate::FeatureField::ChamferSecond`]).
        angle: Value,
    },
}

/// Which face of an edge's pair a non-symmetric chamfer measures its first size on.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ChamferReference {
    /// A face chosen by hand: every picked edge on it measures from it. `None` when none was chosen.
    pub face: Option<TopoRef>,
    /// For the edges not on the chosen face: which face of the pair.
    pub otherwise: FaceOfPair,
    /// How the two faces of an edge are told first and second.
    #[serde(default)]
    pub order: LegOrder,
    /// The edges turned one by one: each lays its first leg on the other face of its pair than the face chosen or
    /// `otherwise` gives it, as a person flips the bevel of one edge. Empty: none turned.
    #[serde(default)]
    pub turned: Vec<TopoRef>,
}

/// How the faces of an edge are told first and second for a non-symmetric chamfer.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum LegOrder {
    /// By the axes: the face whose normal stands nearest the Z axis first, then the Y axis, then the X axis.
    #[default]
    Axes,
    /// By the walk of the body, as the released program laid the legs: a chamfer of a file of schema 2 with no face
    /// chosen, so it builds as it was drawn.
    Walk,
}

/// One of the two faces an edge runs between, first or second as its chamfer's [`LegOrder`] tells them.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum FaceOfPair {
    /// The first.
    First,
    /// The second.
    Second,
}

/// A body hollowed to walls, some faces opened.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ShellFeature {
    /// The body.
    pub source: BodyRef,
    /// The faces opened.
    pub open: TopoRef,
    /// The wall thickness (key [`crate::FeatureField::Thickness`]).
    pub thickness: Value,
    /// Where the wall goes from the faces.
    pub side: ShellSide,
    /// Whether the faces opened take along the faces running on tangentially from them; a file that holds none reads
    /// the faces picked only.
    #[serde(default = "picked_only")]
    pub reach: EdgeReach,
}

/// The reach of a record written before it was kept: the picks only.
fn picked_only() -> EdgeReach {
    EdgeReach::PickedOnly
}

/// Where the wall of a shell goes from the face it is measured on. Three words where two flags used to stand, one of
/// them silently overriding the other.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum ShellSide {
    /// Into the body; the outer surface stays.
    Inward,
    /// Outside the body; the inner surface stays.
    Outward,
    /// Half on each side of the face.
    Centred,
}

/// Faces tilted about their line with a neutral face, for a mould to come out.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct DraftFeature {
    /// The body.
    pub source: BodyRef,
    /// The faces tilted.
    pub faces: TopoRef,
    /// The neutral face: its line with each tilted face stays where it is, and its normal is the pull direction.
    pub neutral: TopoRef,
    /// The angle (key [`crate::FeatureField::Angle`]).
    pub angle: Value,
    /// Which way the mould is drawn.
    pub pull: Pull,
}

/// A direction along a normal: the normal itself or its reverse.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Pull {
    /// Along the normal.
    AlongNormal,
    /// Against it.
    AgainstNormal,
}

/// Holes drilled in a body.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct HoleFeature {
    /// The body.
    pub source: BodyRef,
    /// Where the holes stand.
    pub place: HolePlace,
    /// The diameter (key [`crate::FeatureField::Diameter`]).
    pub diameter: Value,
    /// The depth (key [`crate::FeatureField::HoleDepth`]).
    pub depth: Value,
    /// A plain hole or a recess at its mouth.
    pub shape: HoleShape,
}

/// Where the holes of a hole node stand.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum HolePlace {
    /// One hole on a face, shifted from the centre of the face along the axes of its frame, so it travels with the
    /// face.
    Face {
        /// The face drilled.
        face: TopoRef,
        /// The shift from the face's centre.
        shift: HoleShift,
    },
    /// One hole at each lone point of a sketch, many at once.
    SketchPoints {
        /// The sketch.
        sketch: Id<SketchRec>,
        /// Along the sketch normal or against it.
        pull: Pull,
    },
}

/// The shift of a hole from the centre of its face, along the axes of the face's frame.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct HoleShift {
    /// Along the first axis (key [`crate::FeatureField::ShiftU`]).
    pub u: Value,
    /// Along the second axis (key [`crate::FeatureField::ShiftV`]).
    pub v: Value,
}

/// The shape of a hole at its mouth.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum HoleShape {
    /// A plain cylinder.
    Simple,
    /// A wider cylindrical recess.
    Counterbore {
        /// The recess diameter (key [`crate::FeatureField::SecondDiameter`]).
        diameter: Value,
        /// The recess depth (key [`crate::FeatureField::SecondDepth`]).
        depth: Value,
    },
    /// A conical recess.
    Countersink {
        /// The diameter at the mouth (key [`crate::FeatureField::SecondDiameter`]).
        diameter: Value,
        /// The depth of the cone (key [`crate::FeatureField::SecondDepth`]).
        depth: Value,
    },
}

/// A thread cut on a cylinder or in a hole, given by a standard and a size; the diameters, the depth and the profile
/// come from the standard's formulas, never from typed coefficients.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ThreadFeature {
    /// The body.
    pub source: BodyRef,
    /// The circular rim of the cylinder or the hole: it gives the axis, a point on it and the radius.
    pub rim: TopoRef,
    /// The standard, size, fit and rounding.
    pub size: ThreadSize,
    /// The helix along the axis.
    pub run: HelixRun,
}

/// A thread as the person sets it, every number a [`Value`] so it can follow a formula. The rebuild makes
/// `qymcad_curve2::thread::ThreadSpec` from the evaluated numbers; the standard's tables live there.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ThreadSize {
    /// The profile family.
    pub standard: ThreadStandard,
    /// The nominal (major) diameter (key [`crate::FeatureField::Nominal`]).
    pub nominal: Value,
    /// The pitch.
    pub pitch: ThreadPitch,
    /// The fit clearance per side: an external thread thins and an internal one thickens by it, so a pair screws
    /// together; 0.1 to 0.4 mm suits 3D printing (key [`crate::FeatureField::Fit`]).
    pub fit: Value,
    /// The crest rounding.
    pub crest_radius: ByStandard,
    /// The root rounding.
    pub root_radius: ByStandard,
    /// The included angle of the flanks of a custom profile (key [`crate::FeatureField::ProfileAngle`]); read only
    /// for [`ThreadStandard::Custom`].
    pub profile_angle: Value,
    /// The radial depth of a custom profile; read only for [`ThreadStandard::Custom`].
    pub depth: ByStandard,
    /// The number of starts; the lead is the pitch times the starts (key [`crate::FeatureField::Starts`]).
    pub starts: Value,
    /// The hand of the helix.
    pub hand: Hand,
    /// Shaft or hole.
    pub side: ThreadSide,
}

/// The pitch of a thread.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum ThreadPitch {
    /// The coarse (metric) or preferred (trapezoidal) pitch the standard gives the nominal diameter.
    Standard,
    /// A pitch the person chose (key [`crate::FeatureField::Pitch`]).
    Given(Value),
}

/// A size the standard gives unless the person sets it: a rounding radius, the depth of a custom profile.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum ByStandard {
    /// The standard's.
    Standard,
    /// Set by the person (key [`crate::FeatureField::CrestRadius`], [`crate::FeatureField::RootRadius`] or
    /// [`crate::FeatureField::ThreadDepth`], by the field that holds it).
    Given(Value),
}

/// A helical flight welded onto a shaft: a thread's inverse, adding a flight rather than cutting a groove.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct AugerFeature {
    /// The body of the shaft.
    pub source: BodyRef,
    /// The circular rim of the shaft: it gives the axis and the shaft diameter.
    pub rim: TopoRef,
    /// The flight, pitch and starts.
    pub size: AugerSize,
    /// The helix along the axis.
    pub run: HelixRun,
}

/// An auger as the person sets it, every number a [`Value`]. The rebuild makes `qymcad_curve2::thread::AugerSpec`
/// from the evaluated numbers, the shaft diameter taken from the rim.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct AugerSize {
    /// The advance per revolution of one start (key [`crate::FeatureField::Pitch`]).
    pub pitch: Value,
    /// The outer diameter of the flight (key [`crate::FeatureField::OuterDiameter`]).
    pub outer_diameter: Value,
    /// The thickness of the flight along the axis (key [`crate::FeatureField::FlightThickness`]).
    pub flight_thickness: Value,
    /// The rounding of the outer edges of the flight; zero leaves them sharp (key
    /// [`crate::FeatureField::EdgeRadius`]).
    pub edge_radius: Value,
    /// The number of starts (key [`crate::FeatureField::Starts`]).
    pub starts: Value,
    /// The hand of the helix.
    pub hand: Hand,
}

/// How far a thread or a flight runs along its axis and how it fades in and out.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct HelixRun {
    /// The length along the axis (key [`crate::FeatureField::Length`]).
    pub length: Value,
    /// The run-in at the start, where the groove or the flight sinks smoothly into the surface (key
    /// [`crate::FeatureField::LeadIn`]); without it the end is an abrupt transverse cut.
    pub lead_in: Value,
    /// The run-out at the end (key [`crate::FeatureField::LeadOut`]).
    pub lead_out: Value,
}

/// A planar face moved along its own normal.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PushFaceFeature {
    /// The body.
    pub source: BodyRef,
    /// The face.
    pub face: TopoRef,
    /// How far; negative goes in (key [`crate::FeatureField::Distance`]).
    pub distance: Value,
}

/// Faces removed from a body, their neighbours extended to close it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct RemoveFaceFeature {
    /// The body.
    pub source: BodyRef,
    /// The faces.
    pub faces: TopoRef,
}

/// A face made a plate of a thickness. The source body is read, not consumed.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ThickenFeature {
    /// The body.
    pub source: BodyRef,
    /// The face.
    pub face: TopoRef,
    /// The thickness, never zero (key [`crate::FeatureField::Thickness`]): its sign is the side the plate grows to,
    /// out of the face along its outward normal when positive, into it when negative.
    pub thickness: Value,
    /// What the plate becomes.
    pub join: ThickenJoin,
}

/// What a thickened plate becomes. Welding it on keeps a part one body: a plate left alone beside the body of its part
/// shows as a second, differently coloured body.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum ThickenJoin {
    /// A body of its own.
    Alone,
    /// Welded onto this body.
    Into(BodyRef),
}
