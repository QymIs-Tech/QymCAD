//! The operations that make a solid from a profile or from nothing: prism, revolve, sweep, loft and the primitives.
//! A profile is a list of contour ids of one sketch, never a place in a list of contours, so a contour keeps being
//! the one picked while the curves around it are edited. Each picked contour is its own region: the area inside it
//! minus its direct children; picking an inner contour as well fills it.

use super::{
    Axis2, AxisOnBody, AxisRec, BodyRef, Combine, ContourRec, Deserialize, EntityRec, FaceRef, FeaturePlane, Id,
    Placement, Serialize, TopoRef, Value,
};

/// Regions of sketches pushed along the normal of their plane (an extrusion, a boss or a cut by extrusion: one kind,
/// the boolean being [`Combine`]).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PrismFeature {
    /// The contours, of one sketch or of several lying in one plane of one part, laid on the frame of the first's
    /// sketch. They form one operation and one body.
    pub profiles: Vec<Id<ContourRec>>,
    /// The flat faces of bodies taken as regions beside the contours, each by its outline, read again at every rebuild
    /// so the extrusion follows the face; on the plane of the contours where there are any.
    #[serde(default)]
    pub faces: Vec<FaceRef>,
    /// How far the tool reaches.
    pub extent: Extent,
    /// How the tool meets the body of the part.
    pub combine: Combine,
}

/// How far a prism reaches from its sketch plane. A distance carries its side by its sign, along the normal of the
/// sketch plane when positive: a cut from a face into the body is a negative length, and a formula such as `-d1`
/// keeps the side it says.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum Extent {
    /// One side, this far along the normal, against it when negative (key [`crate::FeatureField::Distance`]).
    Length {
        /// The distance.
        value: Value,
    },
    /// Half of this on each side of the plane, whatever its sign (key [`crate::FeatureField::Distance`]).
    Symmetric {
        /// The whole length.
        value: Value,
    },
    /// Each side its own distance: the first along the normal, against it when negative; the second on the other
    /// side of the plane from the first, towards the first when negative.
    TwoSides {
        /// The first side (key [`crate::FeatureField::Distance`]).
        first: Value,
        /// The second side (key [`crate::FeatureField::SecondDistance`]).
        second: Value,
    },
    /// Through whatever stands in the way, on the side named: no number carries it.
    ThroughAll {
        /// The side of the plane it goes to.
        side: Sides,
    },
    /// Through whatever stands in the way, on both sides of the plane.
    ThroughAllBothSides,
    /// Up to a face, on whichever side of the plane it lies: a face of the body worked on, of another body of the part
    /// or of a sheet.
    ToFace {
        /// The body the face is of.
        body: BodyRef,
        /// The face, held by its topological name.
        face: TopoRef,
        /// The side of the sketch plane it goes to; `None` toward the face, on whichever side it lies.
        side: Option<Sides>,
        /// Which crossing of the face it stops at.
        crossing: Crossing,
    },
    /// Along a face, this deep under it (key [`crate::FeatureField::Distance`]): the profile pushed through the face
    /// keeps the layer the face bounds - a rectangle cut 2 deep into a ball follows the ball's round. The depth goes
    /// into the material the face bounds; a negative depth builds the layer outside it. The walls of the layer stand
    /// as [`LayerWalls`] says.
    AlongFace {
        /// The body the face is of.
        body: BodyRef,
        /// The face, held by its topological name.
        face: TopoRef,
        /// How deep under the face.
        depth: Value,
        /// Which way the walls of the layer stand; a file that holds none reads them straight.
        #[serde(default)]
        walls: LayerWalls,
    },
    /// Up to a base plane or a datum plane. A face picked is a [`Extent::ToFace`], never a plane of this.
    ToPlane {
        /// The plane.
        plane: FeaturePlane,
        /// The side of the sketch plane it goes to; `None` toward the plane, on whichever side it lies.
        side: Option<Sides>,
    },
}

/// WHICH WAY THE WALLS OF A LAYER ALONG A FACE STAND ([`Extent::AlongFace`]): on a round, straight walls keep the
/// width of the contour all the way down, walls normal to the face run toward the centre of the round.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum LayerWalls {
    /// Straight, along the normal of the sketch.
    #[default]
    Straight,
    /// Along the normal of the face at each point of the contour laid on it.
    NormalToFace,
}

/// WHICH CROSSING OF A FACE AN EXTRUSION UP TO IT STOPS AT ([`Extent::ToFace`]): a curved face the extrusion runs into
/// and out of (a cylinder lying across it) is crossed twice.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Crossing {
    /// Where it first meets the face.
    First,
    /// Where it leaves the face for the last time.
    Last,
}

/// Which side of the sketch plane an extrusion through everything or up to a face or a plane goes to
/// ([`Extent::ThroughAll`], [`Extent::ToFace`], [`Extent::ToPlane`]): the extents with no number to carry their side by
/// a sign.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Sides {
    /// Along the normal of the sketch plane.
    AlongNormal,
    /// Against it.
    AgainstNormal,
}

/// Regions of a sketch turned about an axis.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct RevolveFeature {
    /// The contours, of one sketch or of several lying in one plane of one part, laid on the frame of the first's
    /// sketch. They form one operation and one body.
    pub profiles: Vec<Id<ContourRec>>,
    /// The flat faces of bodies taken as regions beside the contours, each by its outline, read again at every rebuild
    /// so the revolve follows the face; on the plane of the contours where there are any. A file that holds none turns
    /// its contours alone.
    #[serde(default)]
    pub faces: Vec<FaceRef>,
    /// The axis; it lies in the sketch plane.
    pub axis: RevolveAxis,
    /// How far and which way it turns.
    pub turn: Turn,
    /// How the tool meets the body of the part.
    pub combine: Combine,
}

/// What a revolve turns about.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum RevolveAxis {
    /// An axis of the sketch itself.
    Sketch(Axis2),
    /// A line of the sketch (usually a centreline): its ends give the axis directly in the sketch plane, so a diameter
    /// through the centre of a contour gives a body of revolution.
    Line(Id<EntityRec>),
    /// A datum axis.
    Datum(Id<AxisRec>),
    /// An edge, a round face or two vertices of a body of the part, followed through every rebuild: the body the
    /// revolve's tool meets, or another body of the same part.
    Body(AxisOnBody),
}

/// How far a revolve turns and which way from the sketch plane.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Turn {
    /// The angle (key [`crate::FeatureField::Angle`]): its sign is the way of a turn to one side, the positive way
    /// about the axis when positive.
    pub angle: Value,
    /// To one side or about the plane.
    pub way: Way,
}

/// Whether a turn goes to one side of the sketch plane or half each way.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Way {
    /// To one side: the way the sign of the angle says.
    OneWay,
    /// Half of the angle each way, whatever its sign.
    BothWays,
}

/// Regions of a sketch carried along a path. The profile usually lies on a plane at the start of the path, roughly
/// across it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SweepFeature {
    /// The contours of the profile, of one sketch or of several lying in one plane of one part.
    pub profiles: Vec<Id<ContourRec>>,
    /// The flat faces of bodies taken as regions of the profile beside the contours ([`PrismFeature::faces`]).
    #[serde(default)]
    pub faces: Vec<FaceRef>,
    /// The path: one slot, so "a sketch path and an edge path at once" cannot be stored.
    pub path: SweepPath,
    /// How the tool meets the body of the part.
    pub combine: Combine,
}

/// The path of a sweep.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum SweepPath {
    /// A contour of a path sketch, other than the profile's: open or closed, its curves end to end.
    Contour(Id<ContourRec>),
    /// A chain of edges of a body.
    Edges(EdgePath),
}

/// A path along edges of a body, held by their topological names so it follows the edges when the body is rebuilt.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct EdgePath {
    /// The body the edges are on.
    pub body: BodyRef,
    /// The edges, end to end.
    pub edges: TopoRef,
}

/// A body or a surface through ordered sections, each on its own plane.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct LoftFeature {
    /// The sections that are contours, in order, one contour each, each of its own sketch. A surface may run through
    /// open contours.
    pub sections: Vec<Id<ContourRec>>,
    /// The sections that are flat faces of bodies, each at its place among all the sections
    /// ([`LoftFeature::in_order`]).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub face_sections: Vec<FaceSection>,
    /// How the sections are joined.
    pub walls: LoftWalls,
    /// What the loft makes.
    pub result: LoftResult,
    /// The path the sections run along, each where it stands on it; `None` through the sections alone.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub path: Option<SweepPath>,
}

/// A flat face of a body that is a section of a loft, and its place among all the sections, from 0.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct FaceSection {
    /// Its place among the sections.
    pub place: u32,
    /// The face.
    pub face: FaceRef,
}

/// One section of a loft, as the sections stand in order.
#[derive(Clone, Debug, PartialEq)]
pub enum LoftSection {
    /// A contour of a sketch: its region, its holes too for a solid.
    Contour(Id<ContourRec>),
    /// A flat face of a body: its outline and its holes, as a contour's region.
    Face(FaceRef),
}

impl LoftFeature {
    /// WHAT THE LOFT ASKS OF A CONTOUR SECTION: a solid runs through regions, so its section must close; a surface
    /// runs through runs of curves, open or closed - what the reopen and the check ask; the rebuild reads a solid's
    /// sections as regions and a surface's as runs by its two ways of building them.
    #[must_use]
    pub fn section_asked(&self) -> crate::ContourAsked {
        match self.result {
            LoftResult::Solid(_) => crate::ContourAsked::Region,
            LoftResult::Surface => crate::ContourAsked::Run,
        }
    }

    /// THE LOFT THROUGH `ordered`, its sections in order: the contours kept in their order, each face held at its
    /// place among them all; along `path` where one is given.
    #[must_use]
    pub fn of_sections(
        ordered: Vec<LoftSection>,
        walls: LoftWalls,
        result: LoftResult,
        path: Option<SweepPath>,
    ) -> LoftFeature {
        let mut sections = Vec::new();
        let mut face_sections = Vec::new();
        for (place, section) in ordered.into_iter().enumerate() {
            match section {
                LoftSection::Contour(contour) => sections.push(contour),
                LoftSection::Face(face) => {
                    face_sections.push(FaceSection { place: qymcad_value::count32(place), face });
                }
            }
        }
        LoftFeature { sections, face_sections, walls, result, path }
    }

    /// THE SECTIONS IN ORDER: the faces at their places, the contours filling the places between in their order; a
    /// face whose place repeats another's or lies past the end comes after the rest, so every section held is given
    /// once.
    #[must_use]
    pub fn in_order(&self) -> Vec<LoftSection> {
        let mut faces: Vec<&FaceSection> = self.face_sections.iter().collect();
        faces.sort_by_key(|face| face.place);
        let mut faces = faces.into_iter().peekable();
        let mut contours = self.sections.iter().copied();
        let mut ordered = Vec::with_capacity(self.sections.len() + self.face_sections.len());
        loop {
            let place = qymcad_value::count32(ordered.len());
            if let Some(face) = faces.next_if(|face| face.place <= place) {
                ordered.push(LoftSection::Face(face.face.clone()));
            } else if let Some(contour) = contours.next() {
                ordered.push(LoftSection::Contour(contour));
            } else if let Some(face) = faces.next() {
                ordered.push(LoftSection::Face(face.face.clone()));
            } else {
                return ordered;
            }
        }
    }
}

/// How the sections of a loft are joined.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum LoftWalls {
    /// A smooth surface through the sections.
    Smooth,
    /// Straight strips between neighbouring sections.
    Ruled,
}

/// What a loft makes. A surface has no boolean, so "a surface cut out of a body" cannot be stored.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum LoftResult {
    /// A solid, its ends capped, meeting the body of the part this way.
    Solid(Combine),
    /// An open sheet.
    Surface,
}

/// A primitive solid, placed by a click or by coordinates.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PrimitiveFeature {
    /// The shape and its sizes.
    pub shape: PrimitiveShape,
    /// Where its own frame stands in the part.
    pub placement: Placement,
    /// How it meets the body of the part.
    pub combine: Combine,
}

/// The shape of a primitive, in its own frame: the axis of a round shape is the frame's Z, a box is centred in X and
/// Y, and every shape but the sphere and the torus stands on Z = 0.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum PrimitiveShape {
    /// A box.
    Box {
        /// Along X (key [`crate::FeatureField::Width`]).
        width: Value,
        /// Along Y (key [`crate::FeatureField::Depth`]).
        depth: Value,
        /// Along Z (key [`crate::FeatureField::Height`]).
        height: Value,
    },
    /// A cylinder.
    Cylinder {
        /// The radius (key [`crate::FeatureField::Radius`]).
        radius: Value,
        /// The height (key [`crate::FeatureField::Height`]).
        height: Value,
    },
    /// A sphere centred on the origin of its frame.
    Sphere {
        /// The radius (key [`crate::FeatureField::Radius`]).
        radius: Value,
    },
    /// A cone or a truncated cone.
    Cone {
        /// The radius at the base (key [`crate::FeatureField::Radius`]).
        radius: Value,
        /// The radius at the top (key [`crate::FeatureField::SecondRadius`]); zero makes a point.
        top_radius: Value,
        /// The height (key [`crate::FeatureField::Height`]).
        height: Value,
    },
    /// A torus centred on the origin of its frame.
    Torus {
        /// The radius of the ring (key [`crate::FeatureField::Radius`]).
        radius: Value,
        /// The radius of the tube (key [`crate::FeatureField::SecondRadius`]).
        tube_radius: Value,
    },
    /// A regular prism.
    Prism {
        /// The circumscribed radius (key [`crate::FeatureField::Radius`]).
        radius: Value,
        /// The number of sides (key [`crate::FeatureField::Sides`]).
        sides: Value,
        /// The height (key [`crate::FeatureField::Height`]).
        height: Value,
    },
}
