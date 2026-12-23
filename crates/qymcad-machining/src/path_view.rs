//! The path of an operation as the Machining shows and writes it: computed by the one door of the CAM's data
//! ([`qymcad_cam::laid_path`], at every copy of the operation) against the section's setup and part, and drawn in the
//! world in the four looks of a
//! path. The one job owned here: the path of any operation for the preview of its tool, the view at rest and the
//! program written.

use std::any::Any;
use std::collections::BTreeMap;
use std::sync::Arc;

use qymcad_cam::{
    Before, CamOperation, CamRefusal, CamSection, OpCopies, OperationDraft, OperationEntry, OperationId,
    OperationInput, OperationKind, OperationParts, PartCopyId, PathOf, SetupId, SetupLaid,
};
use qymcad_doc::Refusal;
use qymcad_kernel_port::Stop;
use qymcad_math::work::{WorkKind, did};
use qymcad_math::{Fnv128, tol};
use qymcad_ops::{Derive, DeriveAsk, DerivedFacts, Keeps, LastOf};
use qymcad_phrase::{Phrase, Said, key};
use qymcad_raster::{Dash, OverDepth, Overlay, OverlayRole, Space, Stroke};
use qymcad_toolpath::RunKind;

use crate::derived::{Seen, seen};
use crate::section::told;
use crate::setup_bodies::BodiesOf;
use crate::surfaces::{MeshesRead, meshes_of};

/// The width of the lines of the path drawn, points: a line of a sketch at rest, so the path reads beside the edges.
const PATH_LINE: f64 = 1.5;
/// The dash of a rapid, points: the rapids of a path read apart from its cuts as a broken line.
const RAPID_DASH: f64 = 4.0;

/// The operation `op` of `held` as a draft with its tool whole ([`CamSection::draft`]).
///
/// # Errors
///
/// The table does not hold its tool.
pub(crate) fn held_draft(op: &CamOperation, held: &CamSection) -> Result<OperationDraft, Refusal> {
    held.draft(op).ok_or_else(|| told(&CamRefusal::NoSuchTool { tool: op.tool }))
}

/// The setup `id` of `held` as it stands in the world.
///
/// # Errors
///
/// The setup is gone, or does not measure.
pub(crate) fn setup_measured(id: SetupId, held: &CamSection) -> Result<SetupLaid, CamRefusal> {
    held.measured(held.setup(id).ok_or(CamRefusal::NoSuchSetup { setup: id })?)
}

/// What `ask` answers of the operation `op` as the section holds its setup and its part.
fn asked_of<R>(
    op: &OperationDraft,
    held: &CamSection,
    ask: impl FnOnce(OperationInput<'_>) -> Result<R, CamRefusal>,
) -> Result<R, Refusal> {
    let refused = |refusal: CamRefusal| told(&refusal);
    let laid = setup_measured(op.setup, held).map_err(refused)?;
    let parts = OperationParts::of(held, &op.kind);
    ask(OperationInput { kind: &op.kind, tool: &op.tool, setup: laid, parts: &parts, turn: op.turn }).map_err(refused)
}

/// How many flat areas the cutter of `op` does not get over ([`qymcad_cam::flats_unreached`]).
///
/// # Errors
///
/// The setup or the part is gone, the setup does not measure, the areas are refused.
pub(crate) fn unreached(op: &OperationDraft, held: &CamSection) -> Result<usize, Refusal> {
    asked_of(op, held, qymcad_cam::flats_unreached)
}

/// THE RUNS OF `path` LAID IN THE WORLD: every run drawn by the toolpath's one drawing, its points carried from the
/// frame of the setup to the world by the setup's zero - the preview of a tool and the path at rest drawn alike.
pub(crate) fn laid(path: &PathOf) -> Vec<Overlay> {
    path.drawn(tol::SAG_MAX)
        .into_iter()
        .map(|run| {
            let look = run_look(run.kind);
            let points = run.points.into_iter().map(|p| path.frame.point(p)).collect();
            Overlay::Lines { space: Space::World, points, role: look.role, stroke: look.stroke }
        })
        .collect()
}

/// `run` of a path as it stands aside: while another path is the one looked at.
pub(crate) fn aside(mut run: Overlay) -> Overlay {
    if let Overlay::Lines { role, .. } = &mut run {
        *role = OverlayRole::PathAside;
    }
    run
}

/// The path of an operation, computed.
#[derive(Debug)]
pub(crate) struct PathFound {
    /// The path, in the frame of its setup: what a program is made of.
    pub(crate) path: PathOf,
    /// Its runs laid in the world: what the view draws.
    pub(crate) runs: Vec<Overlay>,
}

/// What the path of one operation is held under, and the setup it is computed in, or why it has no zero to be cut from.
#[derive(Clone, Copy, Debug)]
struct PathKeyed {
    setup: Result<SetupLaid, CamRefusal>,
    key: u128,
}

/// THE KEYS OF THE PATHS OF EVERY OPERATION OF A SECTION, worked out in one walk of it: every number of an operation,
/// of its tool and of its parts goes into its key, and the plan, the marks, the programs and the run of a setup ask
/// for it in every frame. Kept with the reading of the section ([`crate::kept::OwnSection::paths_of`]), so they are
/// worked out once for a revision.
#[derive(Debug)]
pub(crate) struct PathKeys {
    of: BTreeMap<OperationId, Result<PathKeyed, CamRefusal>>,
}

impl PathKeys {
    /// The keys of the operations of `held`, each with its setup as the facings above it in the plan leave it.
    pub(crate) fn of(held: &CamSection) -> PathKeys {
        let setups = held.setups_found();
        let keyed = |entry: OperationEntry<'_>| {
            let op = entry.op;
            let tool = held.tool(op.tool).ok_or(CamRefusal::NoSuchTool { tool: op.tool })?;
            let gone = CamRefusal::NoSuchOperation { operation: entry.id };
            let found = setups.get(&entry.id).copied().ok_or(gone)??;
            did(WorkKind::PathKeyed, 1);
            let mut hash = Fnv128::new();
            hash.bytes(PATH_TAG.as_bytes());
            operation_in(&mut hash, PathAsked { op, tool }, held);
            // with no zero to be cut from there is no path, but what the operation takes off is known all the same
            setup_in(&mut hash, found.to_cut.unwrap_or(found.found));
            Ok(PathKeyed { setup: found.to_cut, key: hash.value() })
        };
        let mut of = BTreeMap::new();
        for entry in held.operations() {
            of.insert(entry.id, keyed(entry));
        }
        PathKeys { of }
    }
}

/// THE PATHS OF THE OPERATIONS OF A SECTION, ready to be asked for: the section and the keys worked out of it once.
#[derive(Clone, Debug)]
pub(crate) struct Paths<'a> {
    of: BodiesOf<'a>,
    keys: Arc<PathKeys>,
}

impl<'a> Paths<'a> {
    /// The paths of the section of `of`, their keys `keys` worked out of it.
    pub(crate) fn new(of: BodiesOf<'a>, keys: Arc<PathKeys>) -> Paths<'a> {
        Paths { of, keys }
    }

    /// The operation `entry`, its setup as the facings above it in the plan leave it.
    ///
    /// # Errors
    ///
    /// The table does not hold its tool; its setup is gone or does not measure.
    pub(crate) fn at(&self, entry: OperationEntry<'a>) -> Result<PathAt<'a>, CamRefusal> {
        let PathKeyed { setup, key } = self.keyed(entry.id)?;
        let op = entry.op;
        let tool = self.of.held.tool(op.tool).ok_or(CamRefusal::NoSuchTool { tool: op.tool })?;
        Ok(PathAt { asked: PathAsked { op, tool }, of: self.of, setup: setup?, key })
    }

    /// The path at rest of the operation `entry` ([`PathAt::seen`]), or why there is none to ask for.
    pub(crate) fn seen(&self, entry: OperationEntry<'a>, facts: &dyn DerivedFacts) -> Seen<Arc<PathFound>> {
        match self.at(entry) {
            Ok(at) => at.seen(facts),
            Err(refusal) => Seen::Refused(refusal.phrase()),
        }
    }

    /// What the path of `operation` is held under: equal keys, equal paths.
    ///
    /// # Errors
    ///
    /// Those of [`Paths::at`]; no operation of this id.
    pub(crate) fn key_of(&self, operation: OperationId) -> Result<u128, CamRefusal> {
        Ok(self.keyed(operation)?.key)
    }

    /// What was worked out of `operation`.
    fn keyed(&self, operation: OperationId) -> Result<PathKeyed, CamRefusal> {
        self.keys.of.get(&operation).copied().unwrap_or(Err(CamRefusal::NoSuchOperation { operation }))
    }
}

/// THE OPERATION `op` OF A SECTION READY TO BE ASKED FOR ITS PATH ([`Paths::at`]): its tool found, its setup measured,
/// and the key its path and what is worked out of it are held under.
pub(crate) struct PathAt<'a> {
    asked: PathAsked<'a>,
    of: BodiesOf<'a>,
    setup: SetupLaid,
    key: u128,
}

impl<'a> PathAt<'a> {
    /// What the path is held under: equal keys, equal paths.
    pub(crate) fn key(&self) -> u128 {
        self.key
    }

    /// The operation and its tool.
    pub(crate) fn asked(&self) -> PathAsked<'a> {
        self.asked
    }

    /// Its setup, measured.
    pub(crate) fn laid(&self) -> SetupLaid {
        self.setup
    }

    /// THE PATH AT REST, in its setup and laid in the world: asked of the seat of derived values under its key
    /// ([`qymcad_ops::DerivedFacts::derived`]), so it is computed once by a job and every frame reads it - the view
    /// that draws it, the row of the plan that says why it is not there, the sample of a program.
    pub(crate) fn seen(&self, facts: &dyn DerivedFacts) -> Seen<Arc<PathFound>> {
        // the meshes are shared, not copied, and drawn once for a fineness; the parts are copied only for a job made
        let meshes = match meshes_of(&self.asked.op.kind, self.of, facts) {
            MeshesRead::Read(meshes) => meshes,
            MeshesRead::Waiting => return Seen::Waiting,
            MeshesRead::Unread => return Seen::Refused(NOT_MESHED.phrase()),
        };
        let make = || -> Arc<dyn Derive> {
            let PathAsked { op, tool } = self.asked;
            let parts = OperationParts::of(self.of.held, &op.kind).meshed(meshes.clone());
            let op = op.asked_with(tool.clone());
            Arc::new(PathLaid { op, setup: self.setup, parts })
        };
        seen(facts, &DeriveAsk { key: self.key, make: &make, keeps: Keeps::Document }, key!("cam-path-unfinished"))
    }
}

/// An operation held and the tool of the table it names: what its path is keyed by.
#[derive(Clone, Copy)]
pub(crate) struct PathAsked<'a> {
    /// The operation.
    pub(crate) op: &'a CamOperation,
    /// Its tool.
    pub(crate) tool: &'a qymcad_cam::CamTool,
}

/// What the path of an operation is computed from put into the key `hash` ([`inputs_in`]), of an operation held.
fn operation_in(hash: &mut Fnv128, asked: PathAsked<'_>, held: &CamSection) {
    let parts = asked.op.kind.parts();
    let op = asked.op;
    let inputs = PathInputs { kind: &op.kind, copies: &op.copies, tool: asked.tool, parts: &parts, turn: op.turn };
    inputs_in(hash, inputs, held);
}

/// What the path of an operation is computed from, held or drafted by a tool alike.
#[derive(Clone, Copy)]
struct PathInputs<'a> {
    kind: &'a OperationKind,
    copies: &'a OpCopies,
    tool: &'a qymcad_cam::CamTool,
    parts: &'a [PartCopyId],
    turn: qymcad_toolpath::SpindleTurn,
}

/// `inputs` put into the key `hash`: the digest of the kind with its values, of the copies, of the tool, of the turn of
/// the spindle and of every part of `held` it cuts ([`qymcad_doc::record_digest`]) - equal keys, equal paths; a tool
/// changed in the table changes the key, a name given to the operation does not. A draft of a tool in hand asks it
/// every frame, so nothing is cloned for it.
fn inputs_in(hash: &mut Fnv128, inputs: PathInputs<'_>, held: &CamSection) {
    hash.bytes(&qymcad_doc::record_digest(inputs.kind).to_le_bytes());
    hash.bytes(&qymcad_doc::record_digest(inputs.copies).to_le_bytes());
    hash.bytes(&qymcad_doc::record_digest(inputs.tool).to_le_bytes());
    hash.bytes(&qymcad_doc::record_digest(&inputs.turn).to_le_bytes());
    for part in inputs.parts.iter().filter_map(|part| held.part(*part)) {
        hash.bytes(&qymcad_doc::record_digest(part).to_le_bytes());
    }
}

/// THE PATH OF THE DRAFT `op` OF A TOOL IN HAND, asked of the seat of derived values under the key the operation held
/// would have ([`PathAt`]): computed once by a job off the window's thread and read by the preview of the tool and its
/// check before Enter alike, however often the tool is refreshed; once applied, the path at rest is the one computed.
/// One draft is kept at each `place` among the drafts of the tool: a value typed again lets the path of the one before
/// go, two drafts of one tool keep their own, and a path at rest asked of the same key stays. Its setup is the one
/// the facings `before` it leave ([`CamSection::measured_before`]).
pub(crate) fn draft_seen(
    op: &OperationDraft,
    of: BodiesOf<'_>,
    facts: &dyn DerivedFacts,
    place: u32,
    before: Before,
) -> Seen<Arc<PathFound>> {
    let held = of.held;
    let setup = match held.measured_to_cut(op.zero_in(before)) {
        Ok(setup) => setup,
        Err(refusal) => return Seen::Refused(refusal.phrase()),
    };
    let parts = op.kind.parts();
    let mut hash = Fnv128::new();
    hash.bytes(PATH_TAG.as_bytes());
    inputs_in(
        &mut hash,
        PathInputs { kind: &op.kind, copies: &op.copies, tool: &op.tool, parts: &parts, turn: op.turn },
        held,
    );
    setup_in(&mut hash, setup);
    let meshes = match meshes_of(&op.kind, of, facts) {
        MeshesRead::Read(meshes) => meshes,
        MeshesRead::Waiting => return Seen::Waiting,
        MeshesRead::Unread => return Seen::Refused(NOT_MESHED.phrase()),
    };
    let make = || -> Arc<dyn Derive> {
        let parts = OperationParts::of(held, &op.kind).meshed(meshes.clone());
        Arc::new(PathLaid { op: op.clone(), setup, parts })
    };
    let keeps = Keeps::LastOf(LastOf { name: DRAFT_TAG, of: u128::from(place) });
    seen(facts, &DeriveAsk { key: hash.value(), make: &make, keeps }, key!("cam-path-unfinished"))
}

/// What is said of an operation over a part with no shape to mesh.
const NOT_MESHED: CamRefusal = CamRefusal::Surface { fault: qymcad_cam::SurfaceFault::NotMeshed };

/// What tells the drafts of a tool in hand apart among the values kept one of a subject.
const DRAFT_TAG: &str = "machining-draft-path";

/// Why a tool in hand does not apply for its path.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum PathSaid {
    /// Its path is still being computed: Enter waits for it.
    Computing,
    /// Its path is refused, in words.
    Refused {
        /// Why.
        why: Phrase,
    },
}

impl Said for PathSaid {
    fn phrase(&self) -> Phrase {
        match self {
            PathSaid::Computing => Phrase::new(key!("cam-path-computing")),
            PathSaid::Refused { why } => why.clone(),
        }
    }

    fn tone(&self) -> qymcad_phrase::Tone {
        match self {
            PathSaid::Computing => qymcad_phrase::Tone::Info,
            PathSaid::Refused { .. } => qymcad_phrase::Tone::Refusal,
        }
    }
}

/// The numbers of a setup as measured put into the key `hash`.
pub(crate) fn setup_in(hash: &mut Fnv128, setup: SetupLaid) {
    // the axes of the setup with its stock: a flat stock turned over keeps its zero, not its axes
    let axes = setup.frame.rotation.matrix();
    let turned = [axes.x, axes.y, axes.z].into_iter().flat_map(|v| [v.x, v.y, v.z]);
    let points = [setup.block.min, setup.block.max, setup.zero].into_iter().flat_map(|p| [p.x, p.y, p.z]);
    for number in points.chain(turned).chain([setup.left_top]) {
        hash.bytes(&number.to_le_bytes());
    }
}

/// What tells the path of an operation apart from another value the Machining derives under its digest.
const PATH_TAG: &str = "machining-path";

/// The path of an operation laid in the world, computed off the window's thread; let go once another is asked in its
/// place.
struct PathLaid {
    op: OperationDraft,
    setup: SetupLaid,
    parts: OperationParts,
}

impl Derive for PathLaid {
    fn derive(&self, stop: &dyn Stop) -> Result<Arc<dyn Any + Send + Sync>, Phrase> {
        let op = &self.op;
        let input =
            OperationInput { kind: &op.kind, tool: &op.tool, setup: self.setup, parts: &self.parts, turn: op.turn };
        let path =
            qymcad_cam::laid_path(input, &self.op.copies, &|| stop.asked()).map_err(|refusal| refusal.phrase())?;
        let runs = laid(&path);
        Ok(Arc::new(Arc::new(PathFound { path, runs })))
    }
}

/// How a run of a path is drawn.
#[derive(Clone, Copy, Debug)]
struct RunLook {
    /// Its colour by role.
    role: OverlayRole,
    /// Its line.
    stroke: Stroke,
}

/// The look of a run of a path: its role by its kind, the rapids dashed, hidden where the part stands in front.
fn run_look(kind: RunKind) -> RunLook {
    let solid = Stroke { width: PATH_LINE, dash: Dash::Solid, depth: OverDepth::Hidden };
    match kind {
        RunKind::Cut => RunLook { role: OverlayRole::PathCut, stroke: solid },
        RunKind::Rapid => RunLook {
            role: OverlayRole::PathRapid,
            stroke: Stroke { dash: Dash::Dashed { length: RAPID_DASH }, ..solid },
        },
        RunKind::Lead => RunLook { role: OverlayRole::PathLead, stroke: solid },
        RunKind::Plunge => RunLook { role: OverlayRole::PathPlunge, stroke: solid },
    }
}
