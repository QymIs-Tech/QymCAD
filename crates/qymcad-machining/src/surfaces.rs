//! A cut over a surface of the Machining's section as a request names it: the parts picked whole, or the curves of a
//! drawing and the part they are drawn on, with the values of its box. The one job owned here: a request read into the
//! operation it asks ([`surface_asked`]) - the one reading of the section and of the preview - and the meshes of its
//! parts its path is computed over and the fineness its parts are held against ([`meshes_of`], [`FinestCuts`]).

use std::any::Any;
use std::collections::BTreeMap;
use std::sync::Arc;

use qymcad_cam::{
    CamRefusal, CamSection, OpHeights, OperationKind, OperationParts, PartCopyId, PartMesh, PartsSurface, SetupId,
    SurfaceRecord, SurfaceWay,
};
use qymcad_doc::Refusal;
use qymcad_kernel_port::{Fineness, Stop};
use qymcad_math::{Fnv128, Length, Placement};
use qymcad_ops::{Derive, DeriveAsk, DerivedFacts, Keeps, LastOf};
use qymcad_phrase::{Phrase, Said, key};
use qymcad_threads::ThreadBudget;
use qymcad_tool::SectionRequest;
use qymcad_toolpath::Surface;

use crate::chain::ChainRead;
use crate::clear_fields::CLEARING;
use crate::cuts::{DEPTH, DIAMETER, OperationAsked, given_by, length_typed};
use crate::derived::{KnownAsk, Seen, seen, seen_before};
use crate::op_cuts::CUTS;
use crate::section::told;
use crate::setup_bodies::{BodiesOf, PartDrawn, PartsRead, drawn_of, parts_of};
use crate::surface_fields::{FLATS, LOW_BETWEEN, ORDER, ROWS};
use crate::surface_sorts::{SurfaceOn, SurfaceSort};
use crate::taken::{CURVES, CurvesAsk, curves_asked, one_taken};

/// THE CUT OVER A SURFACE `request` ASKS of `sort`: over the parts whose copies it picks, or a drawing over the part it
/// is drawn on; in the setup chosen; the cutter of the diameter typed; down to the depth typed under the top of the
/// stock, to the foot of the parts untyped - kept against the parts, so it stays in them whatever the stock becomes.
/// The rest is the fresh record of its sort.
///
/// # Errors
///
/// A pick of no copy, curves refused, parts of no one setup, a value that is a formula over names.
pub(crate) fn surface_asked(
    request: &SectionRequest,
    read: ChainRead<'_>,
    sort: SurfaceSort,
) -> Result<OperationAsked, Refusal> {
    let on = on_asked(request, read, sort)?;
    let setup = crate::op_setup::of_parts(request, read.section, &on.parts)?;
    let tool = match crate::tools::chosen(request, read)? {
        Some(tool) => tool,
        None => sort.fresh_tool().typed(length_typed(request, DIAMETER)?),
    };
    let mut record = crate::surface_fields::asked(request, sort.fresh(on, &tool), &tool)?;
    match &mut record.way {
        SurfaceWay::Rough(way) => {
            way.cuts = CUTS.asked(request);
            way.clearing = CLEARING.asked(request);
            way.direction = crate::wall_fields::direction_asked(request);
            way.entry = crate::entry_fields::entry_asked(request, &tool)?;
            way.flats = FLATS.asked(request);
            way.order = ORDER.asked(request);
            way.between = LOW_BETWEEN.asked(request);
        }
        SurfaceWay::Waterline(way) => {
            way.direction = crate::wall_fields::direction_asked(request);
            way.between = LOW_BETWEEN.asked(request);
        }
        SurfaceWay::Parallel(way) => way.rows = ROWS.asked(request),
        SurfaceWay::Project(_) | SurfaceWay::Pencil(_) => {}
    }
    let depth = if sort == SurfaceSort::Project { None } else { length_typed(request, DEPTH)? };
    let bottom = bottom_at(BottomAsk { section: read.section, setup, record: &record, depth })?;
    record.heights = OpHeights { bottom, bottom_by: given_by(depth), ..record.heights };
    Ok(OperationAsked {
        setup,
        tool,
        kind: OperationKind::Surface(record),
        coolant: crate::op_coolant::COOLANT.asked(request),
        turn: crate::op_spindle::SPINDLE_TURN.asked(request),
        zero: qymcad_cam::OpZero::AsSetup,
        part_at: None,
        beside: Vec::new(),
        neighbours: Vec::new(),
        bottom: None,
        said: Vec::new(),
    })
}

/// What `request` picks for `sort`: the copies picked, or the curves of a drawing and the part they are drawn on.
fn on_asked(request: &SectionRequest, read: ChainRead<'_>, sort: SurfaceSort) -> Result<SurfaceOn, Refusal> {
    if sort == SurfaceSort::Project {
        let curves = one_taken(curves_asked(request, read, CurvesAsk::LINE)?)?.curves;
        return Ok(SurfaceOn { parts: vec![curves.part], curves: Some(curves) });
    }
    Ok(SurfaceOn { parts: crate::setups::picked_parts(request, CURVES, read.own)?, curves: None })
}

/// A bottom asked for.
#[derive(Clone, Copy)]
struct BottomAsk<'a> {
    section: &'a CamSection,
    setup: SetupId,
    record: &'a SurfaceRecord,
    /// The depth typed under the top of the stock; `None` for the foot of the parts.
    depth: Option<Length>,
}

/// The bottom `ask` asks, kept against the highest corner of the parts.
fn bottom_at(ask: BottomAsk<'_>) -> Result<qymcad_cam::HeightAt, Refusal> {
    let BottomAsk { section, setup, record, depth } = ask;
    let refs = section.surface_refs(setup, &record.parts).map_err(|refusal| told(&refusal))?;
    if let Some(depth) = depth {
        return Ok(refs.at_depth(depth));
    }
    let mut foot = f64::INFINITY;
    let mut top = f64::NEG_INFINITY;
    for part in &record.parts {
        let levels = section.part_levels(setup, *part).map_err(|refusal| told(&refusal))?;
        foot = foot.min(levels.bottom);
        top = top.max(levels.top);
    }
    Ok(SurfaceRecord::bottom_under(Length::mm(top - foot)))
}

/// THE FOOT OF ITS PARTS OFFERED ANEW to the cut over a surface `kind` cut in `setup`, where the program offered the
/// bottom it has ([`OperationKind::offer_bottom`]); one typed stays, and so does every other operation and a cut whose
/// parts do not measure there.
pub(crate) fn foot_again(kind: &mut OperationKind, section: &CamSection, setup: SetupId) {
    let OperationKind::Surface(record) = &*kind else { return };
    if let Ok(bottom) = bottom_at(BottomAsk { section, setup, record, depth: None }) {
        kind.offer_bottom(bottom);
    }
}

/// THE DEPTH OF `record` under the top of the stock of `setup`, as its field shows it; `None` for a drawing, whose
/// depth is under the surface, and for a setup that does not measure.
pub(crate) fn depth_of(record: &SurfaceRecord, setup: SetupId, section: &CamSection) -> Option<Length> {
    if record.way.curves().is_some() {
        return None;
    }
    let refs = section.surface_refs(setup, &record.parts).ok()?;
    Some(refs.depth(record.heights.bottom))
}

/// The meshes of the parts of an operation, as a frame finds them.
pub(crate) enum MeshesRead {
    /// Every one its path asks: none for an operation cut over no surface.
    Read(Meshes),
    /// One is being meshed, or the surface they make is being laid.
    Waiting,
    /// One has no shape to be meshed.
    Unread,
}

/// The meshes of the parts of an operation and the surface they make in its setup.
#[derive(Clone, Default)]
pub(crate) struct Meshes {
    meshes: Vec<PartMesh>,
    surface: Option<PartsSurface>,
}

impl Meshes {
    /// Given to `parts`, the parts of the operation.
    pub(crate) fn onto(self, parts: OperationParts) -> OperationParts {
        parts.meshed(self.meshes).surfaced(self.surface)
    }
}

/// The meshes asked for.
#[derive(Clone, Copy)]
pub(crate) struct MeshesAsk<'a> {
    /// The operation.
    pub(crate) kind: &'a OperationKind,
    /// The section and the copies of its parts.
    pub(crate) of: BodiesOf<'a>,
    /// The axes of its setup in the world.
    pub(crate) frame: Placement,
    /// Who asks: the surface is kept until this one asks another.
    pub(crate) subject: u128,
}

/// What tells the surface of the parts of a cut apart from another value the Machining derives, and the name it is kept
/// under, one of each that asks.
const SURFACE_TAG: &str = "machining-surface";

/// THE MESHES OF THE PARTS THE PATH OF AN OPERATION IS COMPUTED OVER, each drawn within what its tolerance leaves to
/// the facets ([`SurfaceRecord::facets`]), and the surface they make, laid once by a job. The one door of them: the
/// path at rest, the preview and the run of the setup read the same triangles, so the path played is the path shown.
pub(crate) fn meshes_of(ask: MeshesAsk<'_>, facts: &dyn DerivedFacts) -> MeshesRead {
    let OperationKind::Surface(record) = ask.kind else { return MeshesRead::Read(Meshes::default()) };
    let parts = match drawn_of(ask.of, facts, &record.parts, &|_| Fineness::Within(record.facets())) {
        PartsRead::Drawn(parts) => parts,
        PartsRead::Waiting => return MeshesRead::Waiting,
        PartsRead::Unread => return MeshesRead::Unread,
    };
    let surface = match surface_seen(&record.parts, &parts, ask, facts) {
        Seen::Ready(surface) => Some(surface),
        Seen::Waiting => return MeshesRead::Waiting,
        // the path lays it itself and is refused in the words of its fault
        Seen::Refused(_) => None,
    };
    MeshesRead::Read(Meshes { meshes: parts.iter().map(PartDrawn::mesh).collect(), surface })
}

/// THE SURFACE OF THE PARTS `parts`, drawn as `drawn`, in the axes of their setup: one kept for each that asks, so two
/// cuts of one setup share it, a value of a cut typed again lays no triangle again, and a part moved or a tolerance
/// typed lets the one before go.
fn surface_seen(
    parts: &[PartCopyId],
    drawn: &[PartDrawn],
    ask: MeshesAsk<'_>,
    facts: &dyn DerivedFacts,
) -> Seen<PartsSurface> {
    let MeshesAsk { frame, subject, .. } = ask;
    let mut hash = Fnv128::new();
    hash.bytes(SURFACE_TAG.as_bytes());
    for part in parts {
        hash.bytes(&part.raw().to_le_bytes());
    }
    for one in drawn {
        one.key_in(&mut hash);
    }
    for value in frame.rows().values {
        hash.bytes(&value.to_le_bytes());
    }
    let key = hash.value();
    let (keeps, unfinished) = (Keeps::LastOf(LastOf { name: SURFACE_TAG, of: subject }), key!("cam-path-unfinished"));
    if let Some(held) = seen_before(facts, KnownAsk { key, keeps, unfinished }) {
        return held;
    }
    let make = || -> Arc<dyn Derive> {
        let threads = facts.threads().cloned();
        Arc::new(SurfaceMade { parts: parts.to_vec(), drawn: drawn.to_vec(), frame, threads })
    };
    seen(facts, &DeriveAsk { key, make: &make, keeps }, unfinished)
}

/// The surface of the parts of a cut, laid off the window's thread.
struct SurfaceMade {
    parts: Vec<PartCopyId>,
    drawn: Vec<PartDrawn>,
    frame: Placement,
    threads: Option<ThreadBudget>,
}

impl Derive for SurfaceMade {
    fn derive(&self, stop: &dyn Stop) -> Result<Arc<dyn Any + Send + Sync>, Phrase> {
        let triangles = parts_of(&self.drawn, self.frame).triangles;
        // given up between its two halves: the parts read, their hierarchy not grown yet
        if stop.asked() {
            return Err(CamRefusal::Stopped.phrase());
        }
        let surface = Surface::of_on(&triangles, self.threads.as_ref()).map_err(|refusal| refusal.phrase())?;
        Ok(Arc::new(PartsSurface { parts: self.parts.clone(), frame: self.frame, surface: Arc::new(surface) }))
    }
}

/// HOW FINELY THE PARTS OF EACH SETUP ARE READ WHERE ITS CUTS ARE HELD AGAINST THEM, read of the plan in one walk: as
/// finely as the finest cut over the surface of a part there reads it, so no path lies on facets finer than those it is
/// held against - a coarser chord over a hollow stands above the surface, and a cut good to its tolerance would be told
/// as one into the part.
#[derive(Clone, Debug, Default)]
pub(crate) struct FinestCuts {
    /// The finest facets, mm, of each part cut over its surface in a setup.
    facets: BTreeMap<SetupId, BTreeMap<PartCopyId, f64>>,
}

impl FinestCuts {
    /// Those of the operations of `held` that are worked.
    pub(crate) fn of(held: &CamSection) -> FinestCuts {
        let mut facets: BTreeMap<SetupId, BTreeMap<PartCopyId, f64>> = BTreeMap::new();
        for entry in held.worked() {
            let OperationKind::Surface(record) = &entry.op.kind else { continue };
            let finest = record.facets().mm;
            let of_setup = facets.entry(entry.op.setup).or_default();
            for part in &record.parts {
                of_setup.entry(*part).and_modify(|was| *was = was.min(finest)).or_insert(finest);
            }
        }
        FinestCuts { facets }
    }

    /// How finely `part` is read in `setup`: as the view draws it where nothing is cut over its surface.
    pub(crate) fn fineness(&self, setup: SetupId, part: PartCopyId) -> Fineness {
        let finest = self.facets.get(&setup).and_then(|parts| parts.get(&part));
        finest.map_or(Fineness::View, |finest| Fineness::Within(Length::mm(*finest)))
    }
}
