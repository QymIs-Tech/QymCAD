//! THE PATH OF A CUT OVER A SURFACE: the parts of the record as triangles in the axes of the setup, the heights
//! resolved against their box, the values made, and the strategy of the way of the record run over them. The one job
//! owned here: a record and the meshes of its parts made into the one asking the strategies of the toolpath read
//! ([`SurfaceCut`]).

use std::sync::Arc;

use qymcad_curve2::Contour;
use qymcad_doc::NameId;
use qymcad_math::{Length, Placement};
use qymcad_mesh::{Built, Triangle3};
use qymcad_phrase::{Arg, Phrase, Said, Tone, key};
use qymcad_toolpath::{
    CutterSwept, EndMill, Heights, ParallelRefusal, PencilRefusal, ProjectRefusal, SpindleTurn, SurfaceRefusal,
    WaterlineRefusal,
};

use crate::face_path::levels_of;
use crate::height_refs::{HeightRefs, heights_of};
use crate::path::{PathOf, plane_laid, runs_laid};
use crate::surface_ways::CutLaid;
use crate::{
    CamRefusal, CamSection, CamTool, OperationParts, PartCopyId, SetupId, SetupLaid, SurfaceRecord, SurfaceWay,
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
            SurfaceFault::NoPart | SurfaceFault::NotMeshed | SurfaceFault::Coarse { .. } => Tone::Refusal,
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
}

/// THE ONE ASKING OF EVERY STRATEGY OVER A SURFACE, all of it in the axes of the setup.
#[derive(Clone, Debug)]
pub struct SurfaceCut<'a> {
    /// The parts.
    pub triangles: Vec<Triangle3>,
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
/// [`CamRefusal::Surface`] for a part whose mesh is not given or is too coarse; [`CamRefusal::NoSuchPart`],
/// [`CamRefusal::PartUnmeasured`]; [`CamRefusal::Value`] for a value or the order of the heights;
/// [`CamRefusal::Stopped`] once `stopped` says so.
pub fn surface_path(input: SurfaceInput<'_>, stopped: &dyn Fn() -> bool) -> Result<PathOf, CamRefusal> {
    let SurfaceInput { record, tool, setup, parts, turn } = input;
    let value = |value| CamRefusal::Value { value };
    let values = record.job_values(tool).map_err(value)?;
    let mut top = f64::NEG_INFINITY;
    let mut triangles = Vec::new();
    let mut strays: f64 = 0.0;
    for part in &record.parts {
        let held = parts.part(*part).ok_or(CamRefusal::NoSuchPart { part: *part })?;
        top = top.max(levels_of(held, *part, setup)?.top);
        let mesh = parts.mesh(*part).ok_or(CamRefusal::Surface { fault: SurfaceFault::NotMeshed })?;
        strays = strays.max(mesh.strays.mm);
        let stands: Placement = held.placed.then(setup.frame.inverse());
        triangles.extend(mesh.built.mesh().placed_triangles().map(|one| one.moved(stands)));
    }
    let left = record.tolerance.mm - strays;
    if left <= 0.0 {
        return Err(CamRefusal::Surface {
            fault: SurfaceFault::Coarse { strays: Length::mm(strays), tolerance: record.tolerance },
        });
    }
    let cut = SurfaceCut {
        triangles,
        way: &record.way,
        curves: curves_above(record, setup, parts)?,
        form: tool.record.shape.swept(),
        cutter: values.tool,
        heights: heights_of(record.heights, HeightRefs::of(setup, top)).map_err(value)?,
        setup,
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
