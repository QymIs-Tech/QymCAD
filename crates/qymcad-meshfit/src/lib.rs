//! Mesh recognition: a triangle mesh in, the exact surfaces it was made from out.
//!
//! Three doors of the split, built from one setup ([`RecogniseSettings::tolerance`]), so they cannot disagree on what
//! a tolerance is, and the preparation alone:
//!
//! - [`recognise`]: the whole chain. The mesh is prepared (corners welded, slivers mended or dropped, every triangle
//!   wound outward, holes found), split into regions each lying on one surface, the corners and edges where the
//!   regions meet are found and placed on the surfaces, and every edge is given the curve it runs along. Then the
//!   faces are tried by the kernel ([`FaceTrial`]) in rounds, and a region whose face fails is cut into smooth walls,
//!   then left as mesh. The result, a [`Recognition`], is plain data: the kernel turns it into faces and sews them.
//! - [`classify`]: the same split without the edges, triangle by triangle, for a person to see what a mesh is before
//!   a body is built from it, before the kernel's trial.
//! - [`surfaces_of`]: the same split as pieces of the mesh as given, each with its kind and its axis: the faces of a
//!   mesh no body is built of. A free form is refused as by [`recognise`].
//! - [`prepare_report`]: the preparation alone, for the open borders the renderer draws.
//!
//! The three ask a [`Stop`] at every region of every phase and within every long loop over the triangles, so a
//! recognition nobody waits for any more ends in a moment, however large the mesh and however few its regions.

mod assemble;
mod borders;
mod boundary;
mod bspline;
mod corners;
mod curve;
mod fair;
mod fits;
mod geometry;
mod grower;
mod hearing;
mod joins;
mod least_cut;
mod partition;
mod prep;
mod records;
mod refine;
mod rounds;
mod sample;
mod split;
mod surface;
mod surfaces;
mod tiles;
mod turning;
mod walls;

pub use bspline::{Param, ParamSpan, SplineFrame, SurfaceSpline};
pub use records::{
    AngleSpan, BorderLoop, Classification, Closure, CoilFace, Cone, EdgeCurve, EdgeEllipse, EdgeEnds, EdgeSide,
    EdgeUse, FaceBuild, FaceLoop, FaceTrialReport, FaceTried, Facing, FreeForm, HelixFace, Hold, LengthSpan, MeshPatch,
    PreparedReport, RecognisedEdge, RecognisedFace, RecognisedSurface, Recognition, RoundHelixFace, Screw, Sphere,
    SurfaceFace, SurfaceKind, Torus, TriangleKind, Way, regions_of,
};
pub use surfaces::MeshSurface;

use core::f64::consts::{FRAC_PI_6, PI};

use grower::Grower;
use hearing::{Told, heard, heard_at};
use partition::Partition;
use qymcad_math::{Angle, Length, Relative};
use qymcad_mesh::Mesh;
use qymcad_phrase::{Arg, Phrase, Said, Tone, key};
use qymcad_threads::ThreadBudget;

/// Asked by every phase of a recognition whether the work is still wanted: the kernel port's one stop, so the kernel
/// hands its own straight through.
pub use qymcad_kernel_port::Stop;

/// The kernel's trial of the faces of a recognition: each face built (not sewn into a body) to say how much of its
/// surface it took, and the faces sewn to say which sides no second face met. Implemented by the kernel; the
/// recognition asks it once per round.
pub trait FaceTrial {
    /// What building the faces of `recognition` came to, one record per face in order. A face left out counts as not
    /// built. `stop` is the recognition's own, for a trial that takes long.
    fn try_faces(&self, recognition: &Recognition, stop: &dyn Stop) -> FaceTrialReport;
}

/// A recognition or a classification ended because its [`Stop`] said so.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Stopped;

impl Said for Stopped {
    fn phrase(&self) -> Phrase {
        Phrase::new(key!("meshfit-stopped"))
    }

    fn tone(&self) -> Tone {
        Tone::Info
    }
}

/// Why [`recognise`] gave no recognition, or [`surfaces_of`] no surfaces.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RecogniseRefusal {
    /// The [`Stop`] said so.
    Stopped,
    /// Every triangle of the mesh was dropped while preparing it (no area, corners welded into one, a repeat of
    /// another): there is no surface to find.
    NothingLeft {
        /// How many triangles were dropped.
        dropped: u32,
    },
    /// The mesh is a free form - a relief, a scan, a carving - and no part made of surfaces: it splits into more
    /// regions than a body holds faces.
    FreeForm {
        /// About how many regions it splits into.
        regions: u32,
    },
}

impl From<Stopped> for RecogniseRefusal {
    fn from(_: Stopped) -> RecogniseRefusal {
        RecogniseRefusal::Stopped
    }
}

impl Said for RecogniseRefusal {
    fn phrase(&self) -> Phrase {
        match *self {
            RecogniseRefusal::Stopped => Phrase::new(key!("meshfit-stopped")),
            RecogniseRefusal::NothingLeft { dropped } => {
                Phrase::new(key!("meshfit-nothing-left")).with("dropped", Arg::count(dropped))
            }
            RecogniseRefusal::FreeForm { regions } => {
                Phrase::new(key!("meshfit-free-form")).with("regions", Arg::count(regions))
            }
        }
    }

    fn tone(&self) -> Tone {
        match self {
            RecogniseRefusal::Stopped => Tone::Info,
            RecogniseRefusal::NothingLeft { .. } | RecogniseRefusal::FreeForm { .. } => Tone::Refusal,
        }
    }
}

/// The most regions a mesh is recognised with. A body of more faces is slow in everything done with it afterwards, and
/// a mesh that splits so is a free form cut into patches of a few triangles, no part. Measured: a relief of 176 807
/// triangles splits into 11 393 regions, 15 triangles each, and took 70 s to give a body of no use; a smooth handle of
/// 19 914 triangles into 146.
pub const MOST_REGIONS: u32 = 5_000;

/// The most regions foreseen from a few seeds, before their joining, that the splitting is begun with. The seeds cut a
/// smooth wall into strips the later phases join: a smooth handle of 21 234 triangles is foreseen 1 500 to 2 900
/// regions and comes to 88, a relief of 176 391 is foreseen 37 626.
const MOST_SEEDED: u32 = 10_000;

/// Past [`MOST_REGIONS`] foreseen, how few triangles a region may hold in the mean and the splitting still be begun:
/// the strips of the smooth handle hold seven to fourteen and are joined, the patches of a rough relief one or two and
/// are not.
const LEAST_SEEDED: u32 = 4;

/// A hundred-thousandth of the diagonal: 0.00046 mm on a 46 mm bar. A mesh from CAD puts its corners on the surface
/// to 1e-10, and a text STL rounds them to six digits - 2e-4 mm on that bar - so this is room enough for both. It is
/// not wider because tangent neighbours come close: measured on a bar with every edge rounded, the corners of a corner
/// sphere's triangles next to a rounding lie 0.0025 mm off its cylinder, and a ten-thousandth of the diagonal let
/// them in.
const DISTANCE_SHARE: Relative = Relative::of(1e-5);

/// The least distance tolerance, for a mesh of no size: a hundred times the finest point the program keeps apart.
const DISTANCE_FLOOR: Length = Length::mm(1e-7);

/// How far a triangle's normal may turn from the surface's: a guard against a folded triangle, not what tells faces
/// apart (the distance does that). At 2 deg the big skewed triangles along a cone's base, lying on the cone to the
/// last digit, stood apart as 32 regions of one or two; 10 deg holds them.
const NORMAL_TURN: Angle = Angle::radians(PI / 18.0);

/// The sharp edge a recognition never crosses unless told otherwise: 30 deg. The faces of a part meet at 90 deg or
/// tangent; a smooth region tessellated at the coarsest deflection a mesh file is written with turns by under 15 deg
/// from one triangle to the next.
pub(crate) const SHARP_DEFAULT: Angle = Angle::radians(FRAC_PI_6);

/// How strictly a mesh is recognised, as the person sets it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RecogniseSettings {
    /// The distance tolerance the mesh itself gives (a hundred-thousandth of its diagonal) is multiplied by this: 2.0
    /// lets corners lie twice as far off their surfaces. A share that is not a finite number above zero counts as
    /// 1.0.
    pub tolerance_factor: Relative,
    /// An edge sharper than this is never crossed by a region. An angle that is not finite or not between zero and a
    /// half turn counts as 30 deg.
    pub sharp: Angle,
    /// The distance a corner may lie off its surface at least, whatever the factor: a mesh made lighter by 0.01 mm
    /// stands off the surface it was made from by up to that, and held to a hundred-thousandth of its size no plane or
    /// cylinder lay on it - on a smooth handle simplified by 0.01 mm, 8 544 regions came out of 21 234 triangles and
    /// 1 164 of them stayed mesh; within the simplification, 159 regions and none. Zero for a mesh not made lighter.
    pub within: Length,
}

impl Default for RecogniseSettings {
    fn default() -> RecogniseSettings {
        RecogniseSettings { tolerance_factor: Relative::of(1.0), sharp: SHARP_DEFAULT, within: Length::mm(0.0) }
    }
}

impl RecogniseSettings {
    /// The tolerance a recognition of `mesh` runs with: THE one setup of it, read by [`recognise`], [`classify`] and
    /// [`surfaces_of`] alike, so a preview shows what the build will find.
    #[must_use]
    pub fn tolerance(&self, mesh: &Mesh) -> Tolerance {
        let asked = self.tolerance_factor.share;
        let factor = if asked.is_finite() && asked > 0.0 { asked } else { 1.0 };
        let turn = self.sharp.to_radians();
        let sharp = if turn.is_finite() && turn > 0.0 && turn < PI { self.sharp } else { SHARP_DEFAULT };
        let distance = (DISTANCE_SHARE.of_length(Length::mm(mesh.bounds().diagonal())).mm).max(DISTANCE_FLOOR.mm);
        Tolerance { distance: (distance * factor).max(self.within.mm), angle: NORMAL_TURN, sharp }
    }
}

/// How strictly a region is grown. Made only by [`RecogniseSettings::tolerance`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tolerance {
    distance: f64,
    angle: Angle,
    sharp: Angle,
}

impl Tolerance {
    /// How far a corner may lie from the surface of its region.
    #[must_use]
    pub fn distance(&self) -> Length {
        Length::mm(self.distance)
    }

    /// How far a triangle's normal may turn from the surface's.
    #[must_use]
    pub fn angle(&self) -> Angle {
        self.angle
    }

    /// An edge sharper than this is never crossed.
    #[must_use]
    pub fn sharp(&self) -> Angle {
        self.sharp
    }
}

/// What `mesh` is found to be, triangle by triangle: the kind of surface the region of each triangle lies on, and how
/// many regions of each kind there are. The preview of [`recognise`]: the same preparation and the same regions, with
/// the edges left out.
///
/// # Errors
///
/// [`Stopped`] when `stop` said so.
pub fn classify(mesh: &Mesh, settings: &RecogniseSettings, stop: &dyn Stop) -> Result<Classification, Stopped> {
    let stop = &Told::of(stop);
    let tolerance = settings.tolerance(mesh);
    let prepared = prep::prepare(mesh, stop)?;
    let partition = split::regions(&Grower::new(&prepared, &tolerance, None, stop)?)?;
    heard(stop)?;
    Ok(records::classification(mesh.triangles().len(), &prepared, &partition))
}

/// The exact surfaces `mesh` was made from: faces, the edges they meet along with their curves, and the corners -
/// built in rounds that ask `trial` what the faces came to (see [`FaceTrial`]). The regions of a large mesh are tried
/// for on `threads`, and are the same on any number of them.
///
/// # Errors
///
/// [`RecogniseRefusal::Stopped`] when `stop` said so; [`RecogniseRefusal::NothingLeft`] when no triangle survives
/// the preparation; [`RecogniseRefusal::FreeForm`] when the mesh splits into more than [`MOST_REGIONS`] regions, told
/// from a few hundred of them before the rest is looked for.
pub fn recognise(
    mesh: &Mesh,
    settings: &RecogniseSettings,
    trial: &dyn FaceTrial,
    threads: Option<&ThreadBudget>,
    stop: &dyn Stop,
) -> Result<Recognition, RecogniseRefusal> {
    let stop = &Told::of(stop);
    let tolerance = settings.tolerance(mesh);
    let prepared = prep::prepare(mesh, stop)?;
    let grower = Grower::new(&prepared, &tolerance, threads, stop)?;
    let partition = parted(&grower)?;
    let built = rounds::built(&grower, partition, trial)?;
    heard(stop)?;
    Ok(built)
}

/// THE SURFACES `mesh` IS MADE OF, each as the triangles of `mesh` lying on it, the largest first: the split of
/// [`recognise`] with no edges and no body, for a mesh given faces as it is. A triangle with no area hanging loose, or
/// a repeat of another, lies in none. The regions of a large mesh are tried for on `threads`, and are the same on any
/// number of them.
///
/// # Errors
///
/// [`RecogniseRefusal::Stopped`] when `stop` said so; [`RecogniseRefusal::NothingLeft`] when no triangle survives
/// the preparation; [`RecogniseRefusal::FreeForm`] when the mesh splits into more than [`MOST_REGIONS`] regions.
pub fn surfaces_of(
    mesh: &Mesh,
    settings: &RecogniseSettings,
    threads: Option<&ThreadBudget>,
    stop: &dyn Stop,
) -> Result<Vec<MeshSurface>, RecogniseRefusal> {
    let stop = &Told::of(stop);
    let tolerance = settings.tolerance(mesh);
    let prepared = prep::prepare(mesh, stop)?;
    let grower = Grower::new(&prepared, &tolerance, threads, stop)?;
    let partition = parted(&grower)?;
    let found = surfaces::of(&grower, &partition, mesh.triangles().len());
    heard(stop)?;
    Ok(found)
}

/// The prepared mesh split into its regions, a free form refused: from a few hundred seeds before the rest is looked
/// for, or by the regions it came to.
fn parted(grower: &Grower<'_>) -> Result<Partition, RecogniseRefusal> {
    if grower.count() == 0 {
        return Err(RecogniseRefusal::NothingLeft { dropped: grower.p.report.dropped });
    }
    let foreseen = sample::regions_foreseen(grower)?;
    // a stop heard in the last seed leaves it a region of one triangle: no measure of the mesh either
    grower.heard()?;
    let few = qymcad_value::count32(grower.count()) / LEAST_SEEDED < foreseen.at_least;
    if foreseen.at_least > MOST_SEEDED || (foreseen.at_least > MOST_REGIONS && few) {
        return Err(RecogniseRefusal::FreeForm { regions: foreseen.about });
    }
    let partition = split::regions(grower)?;
    // a split told to stop left its regions unjoined: they are no measure of the mesh
    grower.heard()?;
    let regions = qymcad_value::count32(partition.ids().count());
    if regions > MOST_REGIONS {
        return Err(RecogniseRefusal::FreeForm { regions });
    }
    Ok(partition)
}

/// What preparing `mesh` finds - its borders, the triangles dropped, the sides three triangles share, the windings
/// turned, the chord deflection it was made with - without splitting it: the renderer's door to the open borders of a
/// mesh. The preparation reads the mesh alone, no setting of a recognition, so none is taken.
///
/// # Errors
/// [`Stopped`] where `stop` was asked before the end.
pub fn prepare_report(mesh: &Mesh, stop: &dyn Stop) -> Result<PreparedReport, Stopped> {
    prep::prepare(mesh, stop).map(|prepared| prepared.report)
}
