//! THE WORK OF A SETUP UP TO AN OPERATION OF IT, and the stock it leaves there. The one job owned here: the operations,
//! the meshes their paths are computed from and the stock they start from planned off the section - for the run of a
//! setup, for the rest a setup after it takes and for an operation that cuts what those before it left - and that last
//! stock asked of the seat of derived values.

use std::any::Any;
use std::collections::BTreeMap;
use std::sync::Arc;

use qymcad_cam::{
    Before, CamRefusal, CamSection, LeaveAsk, OpCut, OperationEntry, OperationId, OperationParts, PathOf, SetupId,
    SetupLaid, SimOperation, StockForm, StockLeft, StockStart, left_after,
};
use qymcad_kernel_port::Stop;
use qymcad_math::{Fnv128, Vec3};
use qymcad_mesh::Triangle3;
use qymcad_ops::{Derive, DeriveAsk, DerivedFacts, Keeps, LastOf};
use qymcad_phrase::{Phrase, Said, key};
use qymcad_threads::ThreadBudget;
use qymcad_toolpath::AxisFeeds;

use crate::derived::{KnownAsk, Seen, seen, seen_before};
use crate::kit::rapid_rates;
use crate::path_view::{Paths, setup_measured};
use crate::setup_bodies::{PartDrawn, PartsRead, drawn_of, parts_of, viewed};
use crate::surfaces::{Meshes, MeshesAsk, MeshesRead, meshes_of};

/// What tells the stock an operation finds apart from another value the Machining derives, and the name it is kept
/// under, one of each operation.
const FOUND_TAG: &str = "machining-stock-found";

/// The work asked for.
#[derive(Clone, Copy)]
pub(crate) struct WorkAsked<'a> {
    /// The paths of the section that holds the setup, with the copies of its parts.
    pub(crate) paths: &'a Paths<'a>,
    /// The setup.
    pub(crate) setup: SetupId,
    /// The operation the work stops before; its end for all of it.
    pub(crate) until: Before,
    /// How fast the machine goes through the air: what the stock left does not depend on.
    pub(crate) rates: AxisFeeds,
}

/// What the stock of a setup starts from beside its box, the setup whose rest it takes held as `W`.
#[derive(Clone)]
enum StartOf<W> {
    /// The box or the bar of the setup.
    OfSetup,
    /// The copy of a body, drawn.
    Body(Vec<PartDrawn>),
    /// The work of the setup whose rest it takes, done first.
    Rest(Box<W>),
}

/// THE WORK OF A SETUP PLANNED: all of it but its operations, which are drafted only when it is to be done
/// ([`WorkPlanned::made`]) - a frame asks for a plan whose stock is held already.
#[derive(Clone)]
pub(crate) struct WorkPlanned {
    setup: SetupId,
    laid: SetupLaid,
    until: Before,
    rates: AxisFeeds,
    /// The meshes the paths cut over a surface are computed from, by operation.
    meshes: BTreeMap<OperationId, Meshes>,
    /// The paths the view shows already, by operation: the work takes them as they are.
    shown: BTreeMap<OperationId, Arc<PathOf>>,
    start: StartOf<WorkPlanned>,
    threads: Option<ThreadBudget>,
}

/// THE WORK OF A SETUP READY TO BE DONE off the window's thread.
#[derive(Clone)]
pub(crate) struct WorkMade {
    setup: SetupLaid,
    rates: AxisFeeds,
    operations: Vec<SimOperation>,
    start: StartOf<WorkMade>,
    /// The threads its stock is cut on.
    threads: Option<ThreadBudget>,
}

/// THE WORK `asked` PLANNED; `None` while a part or a body of it is being drawn. Every one is asked before the wait is
/// told, so they are drawn beside one another.
///
/// # Errors
///
/// The setup, or one whose rest it takes, is gone or does not measure.
pub(crate) fn work_planned(asked: WorkAsked<'_>, facts: &dyn DerivedFacts) -> Result<Option<WorkPlanned>, CamRefusal> {
    let WorkAsked { paths, setup, until, rates } = asked;
    let laid = setup_measured(setup, paths.of().held)?;
    let cuts = cuts_read(asked, laid, facts);
    let Some(start) = start_planned(asked, laid.form, facts)? else { return Ok(None) };
    let threads = facts.threads().cloned();
    Ok(cuts.map(|CutsRead { meshes, shown }| WorkPlanned { setup, laid, until, rates, meshes, shown, start, threads }))
}

/// What the operations of a work are cut from.
#[derive(Default)]
struct CutsRead {
    /// The meshes of those with no path shown.
    meshes: BTreeMap<OperationId, Meshes>,
    /// The paths shown.
    shown: BTreeMap<OperationId, Arc<PathOf>>,
}

/// Where the subjects of the works begin among those the surface of parts is kept one of: past every id of an operation
/// and every draft of a tool. A work reads the parts in the axes of the setup, the path in those of its own zero.
const WORK_SUBJECTS: u128 = 2 << 64;

/// The paths the view shows of the operations of the work `asked`, and the meshes of those it does not: `None` while
/// one is on its way. An operation that cuts the rest is cut at all its copies in a row, as its path at rest is, so the
/// path shown is the one the work cuts.
fn cuts_read(asked: WorkAsked<'_>, laid: SetupLaid, facts: &dyn DerivedFacts) -> Option<CutsRead> {
    let of = asked.paths.of();
    let mut read = CutsRead::default();
    let mut waits: usize = 0;
    for entry in worked_before(of.held, asked.setup, asked.until) {
        match asked.paths.ready(entry.id, facts) {
            Some(Seen::Ready(found)) => {
                read.shown.insert(entry.id, Arc::clone(&found.path));
                continue;
            }
            // on its way: the work waits for it and computes it no second time
            Some(Seen::Waiting) => {
                waits += 1;
                continue;
            }
            // refused is refused again here, in the words of its fault
            Some(Seen::Refused(_)) | None => {}
        }
        let subject = WORK_SUBJECTS + u128::from(entry.id.raw());
        match meshes_of(MeshesAsk { kind: &entry.op.kind, of, frame: laid.frame, subject }, facts) {
            MeshesRead::Read(meshes) => {
                read.meshes.insert(entry.id, meshes);
            }
            MeshesRead::Waiting => waits += 1,
            // its path says so
            MeshesRead::Unread => {}
        }
    }
    (waits == 0).then_some(read)
}

/// What the work `asked` starts from, its stock of the form `form`: `None` while a body of it is on its way.
///
/// # Errors
///
/// The setup whose rest it takes is gone or does not measure.
fn start_planned(
    asked: WorkAsked<'_>,
    form: StockForm,
    facts: &dyn DerivedFacts,
) -> Result<Option<StartOf<WorkPlanned>>, CamRefusal> {
    let of = asked.paths.of();
    Ok(match form {
        StockForm::Block | StockForm::Bar(_) => Some(StartOf::OfSetup),
        // a body not drawn starts the work from its box: more stock than there is, never less
        StockForm::Body(copy) => match drawn_of(of, facts, &[copy], &viewed) {
            PartsRead::Drawn(body) => {
                // the body stands round the parts as in the CAD, not where its copy lies on the table
                let by = of.held.setup(asked.setup).map_or(Ok(Vec3::ZERO), |kept| of.held.body_stands_by(kept))?;
                Some(StartOf::Body(body.iter().map(|part| part.moved(by)).collect()))
            }
            PartsRead::Unread => Some(StartOf::OfSetup),
            PartsRead::Waiting => None,
        },
        StockForm::Rest(after) => {
            let before = WorkAsked { setup: after, until: Before::End, ..asked };
            work_planned(before, facts)?.map(|before| StartOf::Rest(Box::new(before)))
        }
    })
}

/// The operations worked in `setup` before `until`, in the order they are cut.
fn worked_before(held: &CamSection, setup: SetupId, until: Before) -> impl Iterator<Item = OperationEntry<'_>> {
    held.worked_in(setup).take_while(move |entry| until != Before::Op(entry.id))
}

/// The same operations as the cutter goes over them, copy by copy where whole parts are asked. The stock left before an
/// operation is the same in either order, and the one being changed may stand among those cut by parts: up to it each
/// is cut at all its copies.
fn cuts_before(held: &CamSection, setup: SetupId, until: Before) -> Vec<OpCut> {
    match until {
        Before::End => held.cuts_in(setup),
        Before::Op(_) => worked_before(held, setup, until).map(|entry| OpCut::every(entry.id)).collect(),
    }
}

impl WorkPlanned {
    /// The setup as it stands.
    pub(crate) fn laid(&self) -> SetupLaid {
        self.laid
    }

    /// The work, its operations drafted off `held`.
    pub(crate) fn made(self, held: &CamSection) -> WorkMade {
        let setups = held.setups_found();
        let operations = cuts_before(held, self.setup, self.until)
            .into_iter()
            .filter_map(|one| {
                let entry = held.operation_entry(one.operation)?;
                // an operation whose meshes could not be read has none here: its path says so
                let meshes = self.meshes.get(&entry.id).cloned().unwrap_or_default();
                let parts = meshes.onto(OperationParts::of(held, &entry.op.kind));
                let laid = self.shown.get(&entry.id).cloned();
                let left_top = setups.get(&entry.id)?.ok()?.found.left_top;
                let asked = held.draft(entry.op)?;
                Some(SimOperation { id: entry.id, asked, cut: one.cut, parts, left_top, laid })
            })
            .collect();
        let start = match self.start {
            StartOf::OfSetup => StartOf::OfSetup,
            StartOf::Body(body) => StartOf::Body(body),
            StartOf::Rest(before) => StartOf::Rest(Box::new(before.made(held))),
        };
        WorkMade { setup: self.laid, rates: self.rates, operations, start, threads: self.threads }
    }
}

impl WorkMade {
    /// The setup as it stands.
    pub(crate) fn setup(&self) -> SetupLaid {
        self.setup
    }

    /// The threads its stock is cut on.
    pub(crate) fn threads(&self) -> Option<&ThreadBudget> {
        self.threads.as_ref()
    }

    /// Its operations, in the order they are cut.
    pub(crate) fn operations(&self) -> &[SimOperation] {
        &self.operations
    }

    /// THE STOCK THE WORK LEAVES: what the setup after it starts from and is drawn as, and what an operation after it
    /// finds. With no clash and no time worked out, it takes a part of what the run does.
    ///
    /// # Errors
    ///
    /// The stock lays no grid; the work was stopped.
    pub(crate) fn left_at_end(&self, stop: &dyn Stop) -> Result<StockLeft, CamRefusal> {
        self.started(stop, |start| {
            left_after(LeaveAsk {
                setup: self.setup,
                operations: &self.operations,
                start,
                rates: self.rates,
                threads: self.threads(),
                stopped: &|| stop.asked(),
            })
        })
    }

    /// What `done` makes of the stock the work starts from: the box or the bar, the body laid from its triangles, or
    /// what the setup before leaves, cut first.
    ///
    /// # Errors
    ///
    /// Those of `done`; the stock of the setup before lays no grid, or its work was stopped.
    pub(crate) fn started<R>(
        &self,
        stop: &dyn Stop,
        done: impl FnOnce(StockStart<'_>) -> Result<R, CamRefusal>,
    ) -> Result<R, CamRefusal> {
        match &self.start {
            StartOf::OfSetup => done(StockStart::OfSetup),
            StartOf::Body(drawn) => {
                let body: Vec<Triangle3> = parts_of(drawn, self.setup.frame).triangles;
                done(StockStart::Body(&body))
            }
            StartOf::Rest(before) => {
                let left = before.left_at_end(stop)?;
                done(StockStart::Rest(left.rest()))
            }
        }
    }
}

/// The stock an operation finds, asked for.
#[derive(Clone, Copy)]
pub(crate) struct FoundAsked<'a> {
    /// The paths of its section.
    pub(crate) paths: &'a Paths<'a>,
    /// The setup of the operation.
    pub(crate) setup: SetupId,
    /// Where it stands in the plan of it.
    pub(crate) before: Before,
    /// What everything cut before it is keyed by ([`crate::path_view::Paths::stock_before`]).
    pub(crate) key: u128,
    /// What it is kept one of: the operation at rest, or a draft of a tool.
    pub(crate) subject: u128,
}

/// THE STOCK THE OPERATIONS BEFORE LEFT, computed by a job off the window's thread and kept one of each operation: a
/// value typed at a cut by the rest asks the path again and not the work before it.
pub(crate) fn found_seen(asked: FoundAsked<'_>, facts: &dyn DerivedFacts) -> Seen<Arc<StockLeft>> {
    let FoundAsked { paths, setup, before, key, subject } = asked;
    let mut hash = Fnv128::new();
    hash.bytes(FOUND_TAG.as_bytes());
    hash.bytes(&key.to_le_bytes());
    let key = hash.value();
    let (keeps, unfinished) = (Keeps::LastOf(LastOf { name: FOUND_TAG, of: subject }), key!("cam-path-unfinished"));
    // the work of a whole setup is planned only for a stock never asked: every row of the plan asks at every frame
    if let Some(held) = seen_before(facts, KnownAsk { key, keeps, unfinished }) {
        return held;
    }
    // no machine is asked: what is left does not depend on how fast it flies
    let rates = match rapid_rates(None) {
        Ok(rapids) => rapids.rates,
        Err(refusal) => return Seen::Refused(refusal.phrase()),
    };
    let planned = match work_planned(WorkAsked { paths, setup, until: before, rates }, facts) {
        Ok(Some(planned)) => planned,
        Ok(None) => return Seen::Waiting,
        Err(refusal) => return Seen::Refused(refusal.phrase()),
    };
    let make = || -> Arc<dyn Derive> { Arc::new(FoundMade { work: planned.clone().made(paths.of().held) }) };
    seen(facts, &DeriveAsk { key, make: &make, keeps }, unfinished)
}

/// The work before an operation, done to tell what it leaves.
struct FoundMade {
    work: WorkMade,
}

impl Derive for FoundMade {
    fn derive(&self, stop: &dyn Stop) -> Result<Arc<dyn Any + Send + Sync>, Phrase> {
        let left = self.work.left_at_end(stop).map_err(|refusal| refusal.phrase())?;
        Ok(Arc::new(Arc::new(left)))
    }
}
