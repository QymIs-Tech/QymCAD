//! THE PATH OF A CUT OVER A SURFACE: the parts of the record as triangles in the axes of the setup, the heights
//! resolved against their box, the values made, and the strategy of the way of the record run over them. The one job
//! owned here: a record and the meshes of its parts made into the one asking the strategies of the toolpath read
//! ([`SurfaceCut`]).

use std::sync::Arc;

use qymcad_curve2::{Contour, Map2};
use qymcad_doc::NameId;
use qymcad_math::{Box2, Box3, Length, Placement, Point3, Span2};
use qymcad_mesh::{Built, Triangle3};
use qymcad_phrase::{Arg, Phrase, Said, Tone, key};
use qymcad_toolpath::{
    CutterSwept, EndMill, Heights, ParallelRefusal, PencilRefusal, ProjectRefusal, SpindleTurn, Surface,
    SurfaceRefusal, WaterlineRefusal,
};

use crate::face_path::levels_of;
use crate::height_refs::{HeightRefs, heights_of};
use crate::path::{PathOf, plane_laid, runs_laid};
use crate::surface_ways::CutLaid;
use crate::{
    CamRefusal, CamSection, CamTool, OperationParts, PartCopyId, SetupId, SetupLaid, StockFound, SurfaceRecord,
    SurfaceWay,
};

/// THE MESH OF THE COPY OF A PART, meshed as finely as a cut over it asks ([`SurfaceRecord::facets`]). Shared: the
/// frame that asks for the path copies no triangle.
#[derive(Clone, Debug, PartialEq)]
pub struct PartMesh {
    /// The part.
    pub part: PartCopyId,
    /// Its mesh, in the frame of the copy.
    pub built: Arc<Built<NameId>>,
    /// How far the mesh may stray from the shape.
    pub strays: Length,
}

/// THE SURFACE OF THE PARTS OF A CUT LAID ALREADY in the axes of a setup, their meshes in one hierarchy of boxes: laid
/// once for the parts where they stand and read by every path over them there. Shared, as the meshes are.
#[derive(Clone, Debug)]
pub struct PartsSurface {
    /// The parts, in the order of their record.
    pub parts: Vec<PartCopyId>,
    /// The axes of the setup in the world.
    pub frame: Placement,
    /// The surface.
    pub surface: Arc<Surface>,
}

impl PartialEq for PartsSurface {
    fn eq(&self, other: &PartsSurface) -> bool {
        self.parts == other.parts && self.frame == other.frame && Arc::ptr_eq(&self.surface, &other.surface)
    }
}

/// Why a cut over a surface has no path, beyond what its values and its curves are refused for.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum SurfaceFault {
    /// No part, or one named twice.
    NoPart,
    /// The path is asked without the mesh of one of its parts: its copy is not meshed.
    NotMeshed,
    /// The part was meshed coarser than the tolerance asks.
    Coarse {
        /// How far its facets may stray from it.
        strays: Length,
        /// The tolerance asked.
        tolerance: Length,
    },
    /// The parts at all the copies cut at once have more triangles than are laid at once.
    TooMany {
        /// How many there are at least.
        triangles: usize,
        /// The most laid.
        most: usize,
    },
    /// The triangles of the parts, or the cutter over them, make no surface.
    Unread {
        /// Why.
        refusal: SurfaceRefusal,
    },
    /// The roughing by layers did not lay the path.
    Rough {
        /// Why, in the toolpath's words.
        refusal: qymcad_toolpath::RoughRefusal,
    },
    /// The waterline laid no path.
    Waterline {
        /// Why.
        refusal: WaterlineRefusal,
    },
    /// The pencil laid no path.
    Pencil {
        /// Why.
        refusal: PencilRefusal,
    },
    /// The rows over the surface laid no path.
    Parallel {
        /// Why.
        refusal: ParallelRefusal,
    },
    /// The drawing on the surface laid no path.
    Project {
        /// Why.
        refusal: ProjectRefusal,
    },
}

impl Said for SurfaceFault {
    fn phrase(&self) -> Phrase {
        match self {
            SurfaceFault::NoPart => Phrase::new(key!("cam-surface-no-part")),
            SurfaceFault::NotMeshed => Phrase::new(key!("cam-surface-not-meshed")),
            SurfaceFault::Coarse { strays, tolerance } => Phrase::new(key!("cam-surface-coarse"))
                .with("strays", Arg::length(strays.mm))
                .with("tolerance", Arg::length(tolerance.mm))
                // half of the tolerance is left to the facets ([`SurfaceRecord::facets`])
                .with("least", Arg::length(strays.mm / SurfaceRecord::FACETS_SHARE)),
            SurfaceFault::TooMany { most, .. } => {
                Phrase::new(key!("cam-surface-too-many")).with("most", Arg::count(*most))
            }
            SurfaceFault::Unread { refusal } => refusal.phrase(),
            SurfaceFault::Rough { refusal } => refusal.phrase(),
            SurfaceFault::Waterline { refusal } => refusal.phrase(),
            SurfaceFault::Pencil { refusal } => refusal.phrase(),
            SurfaceFault::Parallel { refusal } => refusal.phrase(),
            SurfaceFault::Project { refusal } => refusal.phrase(),
        }
    }

    fn tone(&self) -> Tone {
        match self {
            SurfaceFault::NoPart
            | SurfaceFault::NotMeshed
            | SurfaceFault::Coarse { .. }
            | SurfaceFault::TooMany { .. } => Tone::Refusal,
            SurfaceFault::Unread { refusal } => refusal.tone(),
            SurfaceFault::Rough { refusal } => refusal.tone(),
            SurfaceFault::Waterline { refusal } => refusal.tone(),
            SurfaceFault::Pencil { refusal } => refusal.tone(),
            SurfaceFault::Parallel { refusal } => refusal.tone(),
            SurfaceFault::Project { refusal } => refusal.tone(),
        }
    }
}

/// What the path of a cut over a surface is computed from.
#[derive(Clone, Copy)]
pub struct SurfaceInput<'a> {
    /// The record.
    pub record: &'a SurfaceRecord,
    /// The tool.
    pub tool: &'a CamTool,
    /// The setup as measured.
    pub setup: SetupLaid,
    /// The parts it is cut over, with their meshes ([`OperationParts::meshed`]).
    pub parts: &'a OperationParts,
    /// The way the spindle turns.
    pub turn: SpindleTurn,
    /// The stock it finds: read by a roughing by the rest alone.
    pub found: StockFound<'a>,
    /// The map of every copy it is laid at at once, the original first: more than one for a roughing by the rest alone.
    pub at: &'a [Map2],
}

/// THE ONE ASKING OF EVERY STRATEGY OVER A SURFACE, all of it in the axes of the setup.
#[derive(Clone, Debug)]
pub struct SurfaceCut<'a> {
    /// The parts, as one surface.
    pub surface: &'a Surface,
    /// The way they are gone over.
    pub way: &'a SurfaceWay,
    /// The curves projected, seen from above; none for another way.
    pub curves: Vec<Contour<u32>>,
    /// The form of the cutter: the one the simulation sweeps.
    pub form: CutterSwept,
    /// The cutter.
    pub cutter: EndMill,
    /// The heights.
    pub heights: Heights,
    /// The setup it stands in, with its stock.
    pub setup: SetupLaid,
    /// The stock it finds.
    pub found: StockFound<'a>,
    /// What is left on the surface.
    pub leave: Length,
    /// How far the path may stray from the triangles: what the facets of the parts leave of the tolerance.
    pub tolerance: Length,
    /// The feeds.
    pub feeds: qymcad_toolpath::FeedTable,
    /// The way the spindle turns.
    pub turn: SpindleTurn,
}

impl SurfaceRecord {
    /// The share of its tolerance the facets of its parts are given; the chords of the path take the rest.
    const FACETS_SHARE: f64 = 0.5;

    /// HOW FINELY ITS PARTS ARE MESHED for its path: half its tolerance, so a facet and a chord together stay in it.
    #[must_use]
    pub fn facets(&self) -> Length {
        Length::mm(self.tolerance.mm * SurfaceRecord::FACETS_SHARE)
    }
}

impl CamSection {
    /// WHAT THE HEIGHTS OF A CUT OVER THE SURFACE OF `parts` ARE MEASURED FROM in the setup `setup`: the top of its
    /// stock, the chain their highest corner.
    ///
    /// # Errors
    ///
    /// [`SurfaceFault::NoPart`] for none; the refusal of [`CamSection::top_refs`].
    pub fn surface_refs(&self, setup: SetupId, parts: &[PartCopyId]) -> Result<HeightRefs, CamRefusal> {
        let mut highest: Option<HeightRefs> = None;
        for part in parts {
            let refs = self.top_refs(setup, *part)?;
            highest = Some(highest.filter(|held| held.chain >= refs.chain).unwrap_or(refs));
        }
        highest.ok_or(CamRefusal::Surface { fault: SurfaceFault::NoPart })
    }
}

/// THE PATH OF A CUT OVER A SURFACE.
///
/// # Errors
///
/// [`CamRefusal::Surface`] for a part whose mesh is not given or is too coarse; [`CamRefusal::NoSuchPart`];
/// [`CamRefusal::Value`] for a value or the order of the heights;
/// [`CamRefusal::Stopped`] once `stopped` says so.
pub fn surface_path(input: SurfaceInput<'_>, stopped: &dyn Fn() -> bool) -> Result<PathOf, CamRefusal> {
    let SurfaceInput { record, tool, setup, parts, turn, found, .. } = input;
    let value = |value| CamRefusal::Value { value };
    let values = record.job_values(tool).map_err(value)?;
    let PartsRead { top, strays } = parts_read(&input)?;
    let left = record.tolerance.mm - strays;
    if left <= 0.0 {
        return Err(CamRefusal::Surface {
            fault: SurfaceFault::Coarse { strays: Length::mm(strays), tolerance: record.tolerance },
        });
    }
    let surface = surface_of(&input, stopped)?;
    let cut = SurfaceCut {
        surface: &surface,
        way: &record.way,
        curves: curves_above(record, setup, parts)?,
        form: tool.record.shape.swept(),
        cutter: values.tool,
        heights: heights_of(record.heights, HeightRefs::of(setup, top)).map_err(value)?,
        setup,
        found,
        leave: record.leave,
        tolerance: Length::mm(left),
        feeds: values.feeds,
        turn,
    };
    if stopped() {
        return Err(CamRefusal::Stopped);
    }
    let CutLaid { path, uncut } = cut.laid(stopped)?;
    Ok(PathOf { uncut, ..PathOf::moves(path, setup) })
}

/// How near the stock a copy of a part stands to be laid, in diameters of the cutter: its axis goes a diameter and an
/// eighth past the stock at most, and what the cutter meets there stands a radius on.
const NEAR_STOCK: f64 = 2.0;

/// The most triangles the parts of one cut are laid as at all its copies: 72 bytes each, 0.6 GB in all, and as much
/// again for the boxes they are found by.
const MOST_TRIANGLES: usize = 8_000_000;

/// What the parts a cut goes over are read as.
struct PartsRead {
    /// The highest corner of them.
    top: f64,
    /// How far their meshes stray from them, mm.
    strays: f64,
}

/// THE PARTS OF `input` READ, their meshes given.
fn parts_read(input: &SurfaceInput<'_>) -> Result<PartsRead, CamRefusal> {
    let mut read = PartsRead { top: f64::NEG_INFINITY, strays: 0.0 };
    for part in &input.record.parts {
        let StandsMeshed { held, mesh } = stands_meshed(input, *part)?;
        read.top = read.top.max(levels_of(held, input.setup).top);
        read.strays = read.strays.max(mesh.strays.mm);
    }
    Ok(read)
}

/// A part of a cut and its mesh.
struct StandsMeshed<'a> {
    held: &'a crate::ImportedPart,
    mesh: &'a PartMesh,
}

/// The part `part` of `input` with its mesh.
fn stands_meshed<'a>(input: &SurfaceInput<'a>, part: PartCopyId) -> Result<StandsMeshed<'a>, CamRefusal> {
    let held = input.parts.part(part).ok_or(CamRefusal::NoSuchPart { part })?;
    let mesh = input.parts.mesh(part).ok_or(CamRefusal::Surface { fault: SurfaceFault::NotMeshed })?;
    Ok(StandsMeshed { held, mesh })
}

/// THE SURFACE `input` IS CUT OVER: the one laid already where it is of these parts in this setup at one copy, else
/// laid here - on the threads of the one laid, where the parts at many copies are wanted.
fn surface_of(input: &SurfaceInput<'_>, stopped: &dyn Fn() -> bool) -> Result<Arc<Surface>, CamRefusal> {
    let laid = input.parts.surface();
    let ours = |held: &&PartsSurface| held.parts == input.record.parts && held.frame == input.setup.frame;
    if let (Some(held), 1) = (laid.filter(ours), input.at.len()) {
        return Ok(Arc::clone(&held.surface));
    }
    let threads = laid.and_then(|held| held.surface.threads());
    let surface = Surface::of_on(&parts_laid(input, stopped)?, threads);
    surface.map(Arc::new).map_err(|refusal| CamRefusal::Surface { fault: SurfaceFault::Unread { refusal } })
}

/// THE PARTS OF `input` LAID AT EVERY COPY of the operation that comes near the stock: a copy past it is cut through
/// air, and two thousand copies of a mesh do not fit in the memory.
fn parts_laid(input: &SurfaceInput<'_>, stopped: &dyn Fn() -> bool) -> Result<Vec<Triangle3>, CamRefusal> {
    let SurfaceInput { record, tool, setup, at, .. } = *input;
    let mut laid: Vec<Triangle3> = Vec::new();
    let stock = Box2::Spanned(Span2 { min: setup.block.min.flat(), max: setup.block.max.flat() });
    let near = stock.grown(Length::mm(NEAR_STOCK * tool.record.shape.diameter().mm));
    for part in &record.parts {
        let StandsMeshed { held, mesh } = stands_meshed(input, *part)?;
        let stands: Placement = held.placed.then(setup.frame.inverse());
        let one: Vec<Triangle3> = mesh.built.mesh().placed_triangles().map(|one| one.moved(stands)).collect();
        // the box of a turned copy holds that of the part turned: a copy it leaves in is laid for nothing, none is lost
        let Box3::Spanned(whole) = Box3::of_points(one.iter().flat_map(|one| one.corners)) else { continue };
        let corners = whole.corners().map(Point3::flat);
        for map in at {
            if stopped() {
                return Err(CamRefusal::Stopped);
            }
            // a copy lies in the XY of its setup
            let copy = |one: &Triangle3| Triangle3 { corners: one.corners.map(|corner| map.point_over(corner)) };
            let over = Box2::of_points(corners.iter().map(|corner| map.point(*corner)));
            if at.len() == 1 || over.meets(near) {
                let triangles = laid.len() + one.len();
                if at.len() > 1 && triangles > MOST_TRIANGLES {
                    let fault = SurfaceFault::TooMany { triangles, most: MOST_TRIANGLES };
                    return Err(CamRefusal::Surface { fault });
                }
                laid.extend(one.iter().map(copy));
            }
        }
    }
    Ok(laid)
}

/// The curves projected, laid in the XY plane of the setup; none for another way.
fn curves_above(
    record: &SurfaceRecord,
    setup: SetupLaid,
    parts: &OperationParts,
) -> Result<Vec<Contour<u32>>, CamRefusal> {
    let Some(curves) = record.way.curves() else { return Ok(Vec::new()) };
    let part = parts.part(curves.part).ok_or(CamRefusal::NoSuchPart { part: curves.part })?;
    runs_laid(curves, plane_laid(curves, setup, part)?)
}
