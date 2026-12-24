//! The path of an operation as the Machining shows and writes it: computed by the one door of the CAM's data
//! ([`qymcad_cam::laid_path`], at every copy of the operation) against the section's setup and part, and drawn in the
//! world in the four looks of a path. The one job owned here: the path of any operation for the preview of its tool,
//! the view at rest and the program written.

use std::any::Any;
use std::collections::BTreeMap;
use std::sync::Arc;

use qymcad_cam::{
    Before, CamOperation, CamRefusal, CamSection, CutsWhat, OpCopies, OperationDraft, OperationEntry, OperationId,
    OperationInput, OperationKind, OperationParts, PartCopyId, PathOf, SetupFound, SetupId, SetupLaid, StockForm,
    StockFound, StockLeft,
};
use qymcad_curve2::Curve;
use qymcad_doc::Refusal;
use qymcad_kernel_port::Stop;
use qymcad_math::work::{WorkKind, did};
use qymcad_math::{Fnv128, Frame3, Placement, Point3, Unit3};
use qymcad_ops::{Derive, DeriveAsk, DerivedFacts, Keeps, LastOf};
use qymcad_phrase::{Phrase, Said, key};
use qymcad_raster::{
    Dash, KeptList, OverDepth, Overlay, OverlayList, OverlayRole, Rise, RisenCurve, SmoothLine, SmoothPiece, Space,
    Stroke,
};
use qymcad_toolpath::{Course, RunKind};

use crate::derived::{KnownAsk, Seen, seen, seen_before};
use crate::picked::PathLook;
use crate::section::told;
use crate::setup_bodies::BodiesOf;
use crate::setup_work::{FoundAsked, found_seen};
use crate::surfaces::{MeshesAsk, MeshesRead, meshes_of};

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
    let found = StockFound::AsSetup;
    ask(OperationInput { kind: &op.kind, tool: &op.tool, setup: laid, parts: &parts, turn: op.turn, found })
        .map_err(refused)
}

/// How many flat areas the cutter of `op` does not get over ([`qymcad_cam::flats_unreached`]).
///
/// # Errors
///
/// The setup or the part is gone, the setup does not measure, the areas are refused.
pub(crate) fn unreached(op: &OperationDraft, held: &CamSection) -> Result<usize, Refusal> {
    asked_of(op, held, qymcad_cam::flats_unreached)
}

/// How thick the thin walls are the contour `op` leaves of its stock ([`qymcad_cam::thin_walls_left`]); `None` where it
/// leaves none.
///
/// # Errors
///
/// The setup or the part is gone, the setup does not measure, the curves are refused.
pub(crate) fn thin_walls(op: &OperationDraft, held: &CamSection) -> Result<Option<qymcad_math::Length>, Refusal> {
    asked_of(op, held, qymcad_cam::thin_walls_left)
}

/// THE RUNS OF `path` LAID IN THE WORLD, each by [`ways_laid`]: the preview of a tool and the path at rest drawn alike.
fn laid(path: &PathOf) -> Vec<Overlay> {
    path.runs().into_iter().map(|run| ways_laid(path.frame, run.courses, run_look(run.kind))).collect()
}

/// THE WAYS `ways` FOLLOWING ON AS ONE LINE OF THE WORLD, carried there by `frame`, the setup's zero: straight ways in
/// a row one polyline, each turn an exact arc the view lays for its scale. A line with no turn is a plain polyline.
pub(crate) fn ways_laid(frame: Placement, ways: impl IntoIterator<Item = Course>, look: RunLook) -> Overlay {
    let RunLook { role, stroke } = look;
    let turn = frame.rotation;
    let sheet =
        Frame3 { origin: frame.point(Point3::ORIGIN), x: turn.apply_unit(Unit3::X), y: turn.apply_unit(Unit3::Y) };
    let mut pieces: Vec<SmoothPiece> = Vec::new();
    let mut straight: Vec<Point3> = Vec::new();
    for way in ways {
        match way {
            Course::Straight { from, to } => {
                if straight.is_empty() {
                    straight.push(frame.point(from));
                }
                straight.push(frame.point(to));
            }
            Course::Round(helix) => {
                if !straight.is_empty() {
                    pieces.push(SmoothPiece::Through(std::mem::take(&mut straight).into()));
                }
                let rise = Rise::Between { from: frame.point(helix.from()), to: frame.point(helix.to()) };
                pieces.push(SmoothPiece::Along(RisenCurve { sheet, curve: Curve::Round(helix.round()), rise }));
            }
        }
    }
    if pieces.is_empty() {
        return Overlay::Lines { space: Space::World, points: straight.into(), role, stroke };
    }
    if !straight.is_empty() {
        pieces.push(SmoothPiece::Through(straight.into()));
    }
    Overlay::Curves { space: Space::World, line: Arc::new(SmoothLine::new(pieces)), role, stroke }
}

/// `run` of a path as it stands aside: while another path is the one looked at.
fn aside(mut run: Overlay) -> Overlay {
    if let Overlay::Lines { role, .. } | Overlay::Curves { role, .. } = &mut run {
        *role = OverlayRole::PathAside;
    }
    run
}

/// The path of an operation, computed.
#[derive(Debug)]
pub(crate) struct PathFound {
    /// The path, in the frame of its setup: what a program is made of.
    pub(crate) path: Arc<PathOf>,
    /// Its runs laid in the world: what the view draws.
    pub(crate) runs: PathRuns,
}

/// The runs of a path laid in the world, each look a list the view keeps from frame to frame.
#[derive(Debug)]
pub(crate) struct PathRuns {
    bright: Arc<OverlayList>,
    aside: Arc<OverlayList>,
}

impl PathRuns {
    /// The runs of `path` laid.
    fn of(path: &PathOf) -> PathRuns {
        let bright = laid(path);
        let aside = bright.iter().cloned().map(aside).collect();
        PathRuns { bright: Arc::new(OverlayList { items: bright }), aside: Arc::new(OverlayList { items: aside }) }
    }

    /// The runs in the look `look`, as a list kept.
    pub(crate) fn looking(&self, look: PathLook) -> KeptList {
        KeptList::standing(match look {
            PathLook::Bright => &self.bright,
            PathLook::Aside => &self.aside,
        })
    }
}

/// What the path of one operation is held under, and the setup it is computed in, or why it has no zero to be cut from.
#[derive(Clone, Copy, Debug)]
struct PathKeyed {
    setup: Result<SetupLaid, CamRefusal>,
    key: u128,
    /// What the stock it finds is held under.
    found: Result<u128, CamRefusal>,
}

/// What the stock of a setup is held under.
#[derive(Clone, Copy, Debug)]
struct StockKeyed {
    /// As its work starts.
    start: u128,
    /// As its work leaves it; the refusal of the first operation that has no key.
    end: Result<u128, CamRefusal>,
}

/// THE KEYS OF THE PATHS OF EVERY OPERATION OF A SECTION, worked out in one walk of it: every number of an operation,
/// of its tool and of its parts goes into its key, and the plan, the marks, the programs and the run of a setup ask
/// for it in every frame. Kept with the reading of the section ([`crate::kept::OwnSection::paths_of`]), so they are
/// worked out once for a revision.
#[derive(Debug, Default)]
pub(crate) struct PathKeys {
    of: BTreeMap<OperationId, Result<PathKeyed, CamRefusal>>,
    stocks: BTreeMap<SetupId, Result<StockKeyed, CamRefusal>>,
}

impl PathKeys {
    /// The keys of the operations of `held`, each with its setup as the facings above it in the plan leave it. The key
    /// of one that cuts the rest holds the stock it finds: the start of its setup and every operation worked before it,
    /// in their order - one of them changed, put elsewhere or left out changes it.
    pub(crate) fn of(held: &CamSection) -> PathKeys {
        let mut work = KeysWork { held, setups: held.setups_found(), keys: PathKeys::default() };
        for entry in held.setups() {
            let _stock = work.stock_of(entry.id);
        }
        // one left out finds what its setup leaves at its end, as one added there
        let left_out: Vec<_> = held.operations().filter(|entry| !work.keys.of.contains_key(&entry.id)).collect();
        for entry in left_out {
            let found = work.stock_of(entry.op.setup).and_then(|stock| stock.end);
            let keyed = work.keyed(entry, found);
            work.keys.of.insert(entry.id, keyed);
        }
        work.keys
    }
}

/// The keys of a section being worked out.
struct KeysWork<'a> {
    held: &'a CamSection,
    setups: BTreeMap<OperationId, Result<SetupFound, CamRefusal>>,
    keys: PathKeys,
}

impl KeysWork<'_> {
    /// The keys of the stock of `setup` and of the operations worked in it, worked out once: the setup whose rest it
    /// takes first.
    fn stock_of(&mut self, setup: SetupId) -> Result<StockKeyed, CamRefusal> {
        if let Some(held) = self.keys.stocks.get(&setup) {
            return *held;
        }
        let stock = self.start_of(setup).map(|start| StockKeyed { start, end: self.cut_from(setup, start) });
        self.keys.stocks.insert(setup, stock);
        stock
    }

    /// What the stock `setup` starts from is held under: its numbers and its kind - a box and the bar in it stand in
    /// one box -, the copy of the body it is, what the setup before it leaves.
    fn start_of(&mut self, setup: SetupId) -> Result<u128, CamRefusal> {
        let held = self.held;
        // a chain of rests that comes back to itself does not measure, so the walk back ends
        let laid = setup_measured(setup, held)?;
        let kept = held.setup(setup).ok_or(CamRefusal::NoSuchSetup { setup })?;
        let mut hash = Fnv128::new();
        hash.bytes(STOCK_TAG.as_bytes());
        setup_in(&mut hash, laid);
        hash.bytes(&qymcad_doc::record_digest(&kept.stock).to_le_bytes());
        match laid.form {
            StockForm::Block | StockForm::Bar(_) => {}
            StockForm::Body(copy) => {
                let body = held.part(copy).ok_or(CamRefusal::NoSuchPart { part: copy })?;
                hash.bytes(&qymcad_doc::record_digest(body).to_le_bytes());
                let by = held.body_stands_by(kept)?;
                for along in [by.x, by.y, by.z] {
                    hash.bytes(&along.to_le_bytes());
                }
            }
            StockForm::Rest(after) => hash.bytes(&self.stock_of(after)?.end?.to_le_bytes()),
        }
        Ok(hash.value())
    }

    /// The operations worked in `setup` keyed one after another from the stock `start`; what the stock they leave is
    /// held under.
    fn cut_from(&mut self, setup: SetupId, start: u128) -> Result<u128, CamRefusal> {
        let mut left = Ok(start);
        let held = self.held;
        for entry in held.worked_in(setup) {
            let keyed = self.keyed(entry, left);
            left = left.and_then(|left| {
                let mut hash = Fnv128::new();
                hash.bytes(&left.to_le_bytes());
                hash.bytes(&keyed?.key.to_le_bytes());
                Ok(hash.value())
            });
            self.keys.of.insert(entry.id, keyed);
        }
        left
    }

    /// What the path of `entry`, which finds the stock held under `found`, is held under.
    fn keyed(&self, entry: OperationEntry<'_>, found: Result<u128, CamRefusal>) -> Result<PathKeyed, CamRefusal> {
        let held = self.held;
        let op = entry.op;
        let tool = held.tool(op.tool).ok_or(CamRefusal::NoSuchTool { tool: op.tool })?;
        let gone = CamRefusal::NoSuchOperation { operation: entry.id };
        let laid = self.setups.get(&entry.id).copied().ok_or(gone)??;
        did(WorkKind::PathKeyed, 1);
        let mut hash = Fnv128::new();
        hash.bytes(PATH_TAG.as_bytes());
        operation_in(&mut hash, PathAsked { op, tool }, held);
        // with no zero to be cut from there is no path, but what the operation takes off is known all the same
        setup_in(&mut hash, laid.to_cut.unwrap_or(laid.found));
        if op.kind.cuts() == CutsWhat::Rest {
            hash.bytes(&found?.to_le_bytes());
        }
        Ok(PathKeyed { setup: laid.to_cut, key: hash.value(), found })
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

    /// The section and the copies of its parts the paths are of.
    pub(crate) fn of(&self) -> BodiesOf<'a> {
        self.of
    }

    /// THE PATH AT REST OF `operation` IF IT WAS ASKED BEFORE, landed or on its way; `None` for one never asked: what a
    /// run of the setup takes in place of computing it again.
    pub(crate) fn ready(&self, operation: OperationId, facts: &dyn DerivedFacts) -> Option<Seen<Arc<PathFound>>> {
        let key = self.key_of(operation).ok()?;
        seen_before(facts, KnownAsk { key, keeps: Keeps::Document, unfinished: key!("cam-path-unfinished") })
    }

    /// The keys, to ask with another reading of the same section.
    pub(crate) fn keys(self) -> Arc<PathKeys> {
        self.keys
    }

    /// The operation `entry`, its setup as the facings above it in the plan leave it.
    ///
    /// # Errors
    ///
    /// The table does not hold its tool; its setup is gone or does not measure.
    pub(crate) fn at(&self, entry: OperationEntry<'a>) -> Result<PathAt<'a>, CamRefusal> {
        let PathKeyed { setup, key, found } = self.keyed(entry.id)?;
        let op = entry.op;
        let tool = self.of.held.tool(op.tool).ok_or(CamRefusal::NoSuchTool { tool: op.tool })?;
        Ok(PathAt { id: entry.id, asked: PathAsked { op, tool }, paths: self.clone(), setup: setup?, key, found })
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

    /// What the stock `setup` starts its work from is held under.
    ///
    /// # Errors
    ///
    /// The setup, or one whose rest it takes, is gone or does not measure.
    pub(crate) fn stock_start(&self, setup: SetupId) -> Result<u128, CamRefusal> {
        Ok(self.stock_keyed(setup)?.start)
    }

    /// WHAT THE STOCK AN OPERATION OF `setup` FINDS standing `before` is held under: equal keys, equal stock.
    ///
    /// # Errors
    ///
    /// Those of [`Paths::stock_start`]; an operation before it has no tool.
    pub(crate) fn stock_before(&self, setup: SetupId, before: Before) -> Result<u128, CamRefusal> {
        match before {
            // one a tool in hand moves to another setup stands at the end of that one
            Before::Op(id) if self.of.held.operation(id).is_some_and(|op| op.setup == setup) => self.keyed(id)?.found,
            Before::Op(_) | Before::End => self.stock_keyed(setup)?.end,
        }
    }

    /// What was worked out of the stock of `setup`.
    fn stock_keyed(&self, setup: SetupId) -> Result<StockKeyed, CamRefusal> {
        self.keys.stocks.get(&setup).copied().unwrap_or(Err(CamRefusal::NoSuchSetup { setup }))
    }

    /// What was worked out of `operation`.
    fn keyed(&self, operation: OperationId) -> Result<PathKeyed, CamRefusal> {
        self.keys.of.get(&operation).copied().unwrap_or(Err(CamRefusal::NoSuchOperation { operation }))
    }
}

/// THE OPERATION `op` OF A SECTION READY TO BE ASKED FOR ITS PATH ([`Paths::at`]): its tool found, its setup measured,
/// and the key its path and what is worked out of it are held under.
pub(crate) struct PathAt<'a> {
    id: OperationId,
    asked: PathAsked<'a>,
    /// The paths it is one of: the stock it finds is made by those before it.
    paths: Paths<'a>,
    setup: SetupLaid,
    key: u128,
    /// What the stock it finds is held under.
    found: Result<u128, CamRefusal>,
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
    /// A path held already waits for nothing it was computed from.
    pub(crate) fn seen(&self, facts: &dyn DerivedFacts) -> Seen<Arc<PathFound>> {
        let (keeps, unfinished) = (Keeps::Document, key!("cam-path-unfinished"));
        if let Some(held) = seen_before(facts, KnownAsk { key: self.key, keeps, unfinished }) {
            return held;
        }
        // the meshes are shared, not copied, and drawn once for a fineness; the parts are copied only for a job made
        let of = self.paths.of;
        let subject = u128::from(self.id.raw());
        let ask = MeshesAsk { kind: &self.asked.op.kind, of, frame: self.setup.frame, subject };
        let meshes = match meshes_of(ask, facts) {
            MeshesRead::Read(meshes) => meshes,
            MeshesRead::Waiting => return Seen::Waiting,
            MeshesRead::Unread => return Seen::Refused(NOT_MESHED.phrase()),
        };
        let PathAsked { op, tool } = self.asked;
        let asked =
            StockAsked { paths: &self.paths, setup: op.setup, before: Before::Op(self.id), key: self.found, subject };
        let stock = match stock_found(&op.kind, asked, facts) {
            Seen::Ready(stock) => stock,
            Seen::Waiting => return Seen::Waiting,
            Seen::Refused(why) => return Seen::Refused(why),
        };
        let make = || -> Arc<dyn Derive> {
            let parts = meshes.clone().onto(OperationParts::of(of.held, &op.kind));
            let op = op.asked_with(tool.clone());
            Arc::new(PathLaid { op, setup: self.setup, parts, stock: stock.clone() })
        };
        seen(facts, &DeriveAsk { key: self.key, make: &make, keeps }, unfinished)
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

/// `inputs` put into the key `hash`: the digest of the kind with its values, of the copies, of the cutter, of the turn
/// of the spindle and of every part of `held` it cuts ([`qymcad_doc::record_digest`]) - equal keys, equal paths; a
/// cutter changed in the table changes the key, a name given to the operation does not. Nor does the number of the
/// tool: a new cutter gets its number once the operation is made, and the path of its draft is the one shown then. A
/// draft of a tool in hand asks it every frame, so nothing is cloned for it.
fn inputs_in(hash: &mut Fnv128, inputs: PathInputs<'_>, held: &CamSection) {
    hash.bytes(&qymcad_doc::record_digest(inputs.kind).to_le_bytes());
    hash.bytes(&qymcad_doc::record_digest(inputs.copies).to_le_bytes());
    hash.bytes(&qymcad_doc::record_digest(&inputs.tool.record).to_le_bytes());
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
    paths: &Paths<'_>,
    facts: &dyn DerivedFacts,
    place: u32,
    before: Before,
) -> Seen<Arc<PathFound>> {
    let of = paths.of;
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
    let found = paths.stock_before(op.setup, before);
    if let (CutsWhat::Rest, Ok(found)) = (op.kind.cuts(), found) {
        hash.bytes(&found.to_le_bytes());
    }
    let key = hash.value();
    let keeps = Keeps::LastOf(LastOf { name: DRAFT_TAG, of: u128::from(place) });
    let unfinished = key!("cam-path-unfinished");
    if let Some(held) = seen_before(facts, KnownAsk { key, keeps, unfinished }) {
        return held;
    }
    let subject = DRAFT_SUBJECTS + u128::from(place);
    let meshes = match meshes_of(MeshesAsk { kind: &op.kind, of, frame: setup.frame, subject }, facts) {
        MeshesRead::Read(meshes) => meshes,
        MeshesRead::Waiting => return Seen::Waiting,
        MeshesRead::Unread => return Seen::Refused(NOT_MESHED.phrase()),
    };
    let stock = match stock_found(&op.kind, StockAsked { paths, setup: op.setup, before, key: found, subject }, facts) {
        Seen::Ready(stock) => stock,
        Seen::Waiting => return Seen::Waiting,
        Seen::Refused(why) => return Seen::Refused(why),
    };
    let make = || -> Arc<dyn Derive> {
        let parts = meshes.clone().onto(OperationParts::of(held, &op.kind));
        Arc::new(PathLaid { op: op.clone(), setup, parts, stock: stock.clone() })
    };
    seen(facts, &DeriveAsk { key, make: &make, keeps }, unfinished)
}

/// The stock an operation is to find, as its keys were worked out.
#[derive(Clone, Copy)]
struct StockAsked<'a> {
    paths: &'a Paths<'a>,
    setup: SetupId,
    before: Before,
    key: Result<u128, CamRefusal>,
    subject: u128,
}

/// THE STOCK THE OPERATION OF `kind` IS CUT FROM: what the operations before it left for one that cuts the rest
/// ([`found_seen`]), nothing asked for any other.
fn stock_found(kind: &OperationKind, asked: StockAsked<'_>, facts: &dyn DerivedFacts) -> Seen<Option<Arc<StockLeft>>> {
    match kind.cuts() {
        CutsWhat::Whole => return Seen::Ready(None),
        CutsWhat::Rest => {}
    }
    let StockAsked { paths, setup, before, key, subject } = asked;
    let key = match key {
        Ok(key) => key,
        Err(refusal) => return Seen::Refused(refusal.phrase()),
    };
    match found_seen(FoundAsked { paths, setup, before, key, subject }, facts) {
        Seen::Ready(stock) => Seen::Ready(Some(stock)),
        Seen::Waiting => Seen::Waiting,
        Seen::Refused(why) => Seen::Refused(why),
    }
}

/// Where the subjects of the drafts of a tool begin among those the stock found is kept one of: past every id of an
/// operation.
const DRAFT_SUBJECTS: u128 = 1 << 64;

/// What tells the stock of a setup apart from another value the Machining derives under its digest.
const STOCK_TAG: &str = "machining-stock-start";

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
    /// What the operations before it left, for one that cuts the rest.
    stock: Option<Arc<StockLeft>>,
}

impl Derive for PathLaid {
    fn derive(&self, stop: &dyn Stop) -> Result<Arc<dyn Any + Send + Sync>, Phrase> {
        let op = &self.op;
        let found = self.stock.as_ref().map_or(StockFound::AsSetup, |stock| stock.found());
        let OperationDraft { kind, tool, turn, copies, .. } = op;
        let input = OperationInput { kind, tool, setup: self.setup, parts: &self.parts, turn: *turn, found };
        let path = qymcad_cam::laid_path(input, copies, &|| stop.asked()).map_err(|refusal| refusal.phrase())?;
        let runs = PathRuns::of(&path);
        Ok(Arc::new(Arc::new(PathFound { path: Arc::new(path), runs })))
    }
}

/// How a run of a path is drawn.
#[derive(Clone, Copy, Debug)]
pub(crate) struct RunLook {
    /// Its colour by role.
    pub(crate) role: OverlayRole,
    /// Its line.
    pub(crate) stroke: Stroke,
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
