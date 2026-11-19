//! GENERATED CHAINS OF EDITS through the driver: a chain is drawn from [`edit_chain`] and run on a new part by
//! [`run_chain`], with everything that holds after every step checked after every step ([`crate::check_all`]: the
//! stale-result rule among them), and the round trips at its end: every step undone brings the document of the start
//! back, every step redone the document of the end, and a save and an open the same document. A failing chain is
//! shrunk by the generator to the shortest that still fails.
//!
//! The axes of a step ([`EditStep`]), each with the edges of its range (zero, negative, past every range) as often as
//! the ordinary range:
//! - blocks, holes and fillets of any size; a node reopened and given a number; text no field takes typed into one;
//! - a sketch drawn by its tools (a line, a circle, a rectangle anywhere on the sheet, a line of no length among
//!   them), a constraint laid on it and a dimension typed;
//! - every tool of the registry used on its contract's document (patterns, mirrors, a piece made a part, every sketch
//!   tool), with one of its modes and its typical numbers scaled, applied or let go by Esc after some of its clicks;
//! - a joint of every kind the joint tool offers between two blocks of an assembly;
//! - tools taken and let go, clicks anywhere on the view, undo, redo, a save and an open;
//! - an edit applied and, while the rebuild it started still runs, an undo or a save.
//!
//! How many chains a run draws and how long they are follows the run's [`Tier`] ([`ChainBudget::of`]); a failing
//! chain's seed is kept beside the check's source and run first by the next run.

mod moves;

use proptest::prelude::{Just, Strategy, prop_oneof};
use proptest::strategy::BoxedStrategy;
use qymcad_doc::DocKey;
use qymcad_math::Point2;

use crate::check::{Snapshot, StepFault, StepKind, Watch};
use crate::driver::Driver;
use crate::error::DriverError;
use crate::machine::Tier;
use crate::measure::{DerivedSeen, Mismatch, derived_differ, derived_now};
use crate::person::NewDoc;

/// How many chains a run draws, the most steps of each, and whether the heavy steps are among them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ChainBudget {
    /// The chains drawn.
    pub cases: u32,
    /// The most steps of one chain.
    pub most_steps: usize,
    /// Whether a step builds a document afresh (a contract's document, two blocks of an assembly for a joint).
    pub heavy: Heavy,
}

/// Whether a chain draws the steps that build a document afresh: measured on the window of the checks, two blocks
/// of an assembly take about 100 s to build through the window, a block about 50 s (each dimension typed about 14 s),
/// any other step a few seconds.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Heavy {
    /// Drawn with the rest.
    Drawn,
    /// Left out.
    LeftOut,
}

impl ChainBudget {
    /// The budget of a run of `tier`: on every change one short chain of the light steps (about a minute); before a
    /// merge many longer chains of every step; long chains before a release.
    #[must_use]
    pub fn of(tier: Tier) -> ChainBudget {
        match tier {
            Tier::Fast => ChainBudget { cases: 1, most_steps: 3, heavy: Heavy::LeftOut },
            Tier::Full | Tier::Time => ChainBudget { cases: 8, most_steps: 40, heavy: Heavy::Drawn },
            Tier::Release => ChainBudget { cases: 32, most_steps: 150, heavy: Heavy::Drawn },
        }
    }
}

/// The places a generated step names a tool of the registry by, wrapped round the registry's list of contracts: more
/// than the registry holds, so every registered tool is reached.
pub const TOOL_PLACES: usize = 1024;

/// One step of a generated chain.
#[derive(Clone, Debug, PartialEq)]
pub enum EditStep {
    /// A block from the origin, in the part: a rectangle drawn on XY within the view, given these sizes by its
    /// dimensions, extruded by the last.
    Block {
        /// Along X.
        width: f64,
        /// Along Y.
        depth: f64,
        /// Up.
        height: f64,
    },
    /// A hole of this diameter down the middle of the top of the first block, through.
    Hole {
        /// Across.
        diameter: f64,
    },
    /// The front top edge of the first block rounded.
    Fillet {
        /// The radius.
        radius: f64,
    },
    /// A sketch on XY: a shape drawn by its tool, a constraint laid on it, a dimension of it typed, the sketch
    /// finished.
    Sketched {
        /// The shape.
        shape: Drawn,
        /// The constraint.
        tie: Tie,
        /// The number its dimension is given.
        size: f64,
    },
    /// A tool of the registry used on its contract's document, built afresh.
    Contract {
        /// Its place in the registry's list of contracts, wrapped round.
        tool: usize,
        /// Which of its contract's modes is chosen first, wrapped round; one past them chooses none.
        mode: usize,
        /// What its typical numbers are multiplied by before they are typed.
        scale: f64,
        /// How it ends.
        ending: Ending,
    },
    /// Two blocks of an assembly joined by a joint of one of the kinds the joint tool offers.
    Joint {
        /// The place of the kind among the tool's choices, wrapped round.
        kind: usize,
    },
    /// A tool of the registry taken and let go: its place in the registry's list of contracts, wrapped round.
    TakeAndLetGo {
        /// The place.
        tool: usize,
    },
    /// A click on the view with nothing in hand, at a share of its width and height.
    Click {
        /// Share of the width, 0 to 1.
        across: f64,
        /// Share of the height, 0 to 1.
        down: f64,
    },
    /// Undo.
    Undo,
    /// Redo.
    Redo,
    /// The last node reopened and its first field given a number.
    Retype {
        /// The number.
        value: f64,
    },
    /// The last node reopened and text no number field takes typed into its first field, Enter pressed.
    TypedRefused {
        /// The text.
        text: String,
    },
    /// The last node reopened, its first field given a number and applied; while the rebuild it started runs, a
    /// second action.
    Hurried {
        /// The number.
        value: f64,
        /// The action while the rebuild runs.
        then: Hurry,
    },
    /// The document saved and opened again.
    SaveOpen,
}

/// A shape a sketch step draws, on the sheet of XY.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Drawn {
    /// A line between two clicks; the two may be one place.
    Line {
        /// The first click.
        from: Point2,
        /// The second.
        to: Point2,
    },
    /// A circle by its centre and a point of its rim `radius` along X.
    Circle {
        /// The centre.
        centre: Point2,
        /// The radius; zero among them.
        radius: f64,
    },
    /// A rectangle by two opposite corners.
    Rectangle {
        /// The first corner.
        from: Point2,
        /// The corner across.
        to: Point2,
    },
}

/// The constraint a sketch step lays on its shape, by the constraint's own command.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tie {
    /// None.
    Nothing,
    /// Level: the curve clicked.
    Horizontal,
    /// Upright: the curve clicked.
    Vertical,
    /// Fixed where it stands: the curve clicked.
    Fix,
    /// Equal: the curve clicked and a second side (for a rectangle its left side; else the same curve again).
    Equal,
}

/// How a contract's tool ends.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ending {
    /// Applied the way it applies.
    Applied,
    /// Let go by Esc after this many of its clicks (wrapped round its clicks) and its numbers typed.
    EscAfter {
        /// The clicks made first.
        clicks: usize,
    },
}

/// What is done while a rebuild runs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Hurry {
    /// The edit undone.
    Undo,
    /// The document saved (asked for its file when it has none).
    Save,
}

/// A round trip at the end of a chain.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RoundTrip {
    /// Every step undone: the document of the start.
    UndoAll,
    /// Every step redone: the document of the end.
    RedoAll,
    /// Saved and opened: the document of the end.
    SaveOpen,
}

/// A round trip that did not come back.
#[derive(Clone, Debug)]
pub struct RoundTripFault {
    /// The round trip.
    pub trip: RoundTrip,
    /// The gesture that failed on the way, when one did.
    pub error: Option<DriverError>,
    /// What differs in the derived data the view shows (the bodies' volumes, faces, edges and boxes), when the
    /// document came back and its derived data did not.
    pub derived: Vec<Mismatch>,
}

/// What a chain came to.
#[derive(Clone, Debug)]
pub struct ChainReport {
    /// The faults after its steps.
    pub faults: Vec<StepFault>,
    /// The round trips that did not come back.
    pub trips: Vec<RoundTripFault>,
}

impl ChainReport {
    /// Whether everything held.
    #[must_use]
    pub fn holds(&self) -> bool {
        self.faults.is_empty() && self.trips.is_empty()
    }
}

/// A size of the generator: the edges (zero, negative, past every range) as often as the ordinary range.
fn size() -> BoxedStrategy<f64> {
    prop_oneof![Just(0.0), Just(-5.0), Just(1e9), 0.01..0.5_f64, 0.5..200.0_f64].boxed()
}

/// A share of the view, 0 to 1.
fn share() -> BoxedStrategy<f64> {
    (0.0..=1.0_f64).boxed()
}

/// A place on the sheet of a new part's XY, within the view the sheet is seen in (around the 40 x 30 rectangle of a
/// block).
fn on_sheet() -> BoxedStrategy<Point2> {
    (0.0..=40.0_f64, 0.0..=30.0_f64).prop_map(|place| Point2 { x: place.0, y: place.1 }).boxed()
}

/// A shape on the sheet: a line (of no length among them), a circle (of no radius among them), a rectangle.
fn drawn() -> BoxedStrategy<Drawn> {
    prop_oneof![
        (on_sheet(), on_sheet()).prop_map(|ends| Drawn::Line { from: ends.0, to: ends.1 }),
        on_sheet().prop_map(|at| Drawn::Line { from: at, to: at }),
        (on_sheet(), prop_oneof![Just(0.0), 0.5..15.0_f64])
            .prop_map(|round| Drawn::Circle { centre: round.0, radius: round.1 }),
        (on_sheet(), on_sheet()).prop_map(|corners| Drawn::Rectangle { from: corners.0, to: corners.1 }),
    ]
    .boxed()
}

/// A constraint of a sketch step.
fn tie() -> BoxedStrategy<Tie> {
    prop_oneof![Just(Tie::Nothing), Just(Tie::Horizontal), Just(Tie::Vertical), Just(Tie::Fix), Just(Tie::Equal)]
        .boxed()
}

/// A multiplier of a contract's typical numbers: as they are most often, and the edges.
fn scale() -> BoxedStrategy<f64> {
    prop_oneof![4 => Just(1.0), 1 => Just(0.0), 1 => Just(-1.0), 1 => Just(1e6), 1 => 0.01..3.0_f64].boxed()
}

/// How a contract's tool ends: applied mostly, let go by Esc after some of its clicks.
fn ending() -> BoxedStrategy<Ending> {
    prop_oneof![3 => Just(Ending::Applied), 1 => (0..4_usize).prop_map(|clicks| Ending::EscAfter { clicks })].boxed()
}

/// What is done while a rebuild runs.
fn hurry() -> BoxedStrategy<Hurry> {
    prop_oneof![Just(Hurry::Undo), Just(Hurry::Save)].boxed()
}

/// Text a number field refuses: empty, blank, words, a broken formula, a division by zero, a number past every
/// range, a sign alone, letters of another script.
pub const REFUSED_TEXTS: [&str; 9] = ["", "   ", "abc", "1/0", "(", "2 *", "1e999", "-", "\u{0434}\u{043b}\u{0438}"];

/// ONE GENERATED STEP of every axis. Each axis weighs about as much as the work a person does with it; the heavy
/// steps (a document of a contract built afresh, an assembly of two blocks) are drawn less often.
pub fn edit_step() -> BoxedStrategy<EditStep> {
    prop_oneof![
        2 => (0..TOOL_PLACES, 0..8_usize, scale(), ending())
            .prop_map(|used| EditStep::Contract { tool: used.0, mode: used.1, scale: used.2, ending: used.3 }),
        1 => (0..16_usize).prop_map(|kind| EditStep::Joint { kind }),
        21 => light_step(),
    ]
    .boxed()
}

/// One generated step of the axes that work on the document the chain has: no document built afresh.
fn light_step() -> BoxedStrategy<EditStep> {
    prop_oneof![
        3 => (size(), size(), size())
            .prop_map(|sizes| EditStep::Block { width: sizes.0, depth: sizes.1, height: sizes.2 }),
        2 => size().prop_map(|diameter| EditStep::Hole { diameter }),
        2 => size().prop_map(|radius| EditStep::Fillet { radius }),
        3 => (drawn(), tie(), size())
            .prop_map(|sketch| EditStep::Sketched { shape: sketch.0, tie: sketch.1, size: sketch.2 }),
        1 => (0..TOOL_PLACES).prop_map(|tool| EditStep::TakeAndLetGo { tool }),
        1 => (share(), share()).prop_map(|shares| EditStep::Click { across: shares.0, down: shares.1 }),
        2 => Just(EditStep::Undo),
        1 => Just(EditStep::Redo),
        2 => size().prop_map(|value| EditStep::Retype { value }),
        1 => proptest::sample::select(REFUSED_TEXTS.to_vec())
            .prop_map(|text| EditStep::TypedRefused { text: text.to_owned() }),
        2 => (size(), hurry()).prop_map(|hurried| EditStep::Hurried { value: hurried.0, then: hurried.1 }),
        1 => Just(EditStep::SaveOpen),
    ]
    .boxed()
}

/// A GENERATED CHAIN of one step up to the most steps of a run of `tier`, of the steps its budget draws.
pub fn edit_chain(tier: Tier) -> BoxedStrategy<Vec<EditStep>> {
    let budget = ChainBudget::of(tier);
    let step = match budget.heavy {
        Heavy::Drawn => edit_step(),
        Heavy::LeftOut => light_step(),
    };
    proptest::collection::vec(step, 1..=budget.most_steps).boxed()
}

/// A chain being run: its watch, the document its history last started from (a new part, a document opened or built
/// afresh) with the undo steps standing under it then (a document built afresh through the window is built by steps
/// of its own), and the deepest the undo history has stood since.
struct Chain {
    watch: Watch,
    start: DocKey,
    floor: usize,
    deepest: usize,
}

impl Chain {
    /// A step of the chain checked after it.
    fn step(&mut self, driver: &mut Driver, name: &str, done: Result<StepKind, DriverError>) {
        self.watch.step(driver, name, done);
        self.deepest = self.deepest.max(self.watch.now().undo);
    }

    /// The history started again from the document as it stands: every step undone comes back to it.
    fn restarted(&mut self) {
        self.start = self.watch.now().key;
        self.floor = self.watch.now().undo;
        self.deepest = self.floor;
    }
}

/// RUN A CHAIN on a new part: every step checked after it, the round trips at its end.
///
/// # Errors
/// [`DriverError`] when the new part cannot be made or the program has ended.
pub fn run_chain(driver: &mut Driver, steps: &[EditStep]) -> Result<ChainReport, DriverError> {
    driver.new_document(NewDoc::Part)?;
    let start = Snapshot::of(driver)?.key;
    let watch = Watch::start(driver)?;
    let floor = watch.now().undo;
    let mut chain = Chain { watch, start, floor, deepest: floor };
    for step in steps {
        let name = format!("{step:?}");
        let done = moves::last_move(driver, &mut chain, step);
        chain.step(driver, &name, done);
    }
    let _down = driver.put_down();
    let end = Snapshot::of(driver)?;
    let made = derived_now(driver);
    // Undo keeps at most its cap of steps: a chain whose history reached the cap has let its first steps go, and every
    // step undone comes back to where the kept history starts, not to the start of the chain.
    let first = (chain.deepest < end.cap).then_some(chain.start);
    // The steps of the chain since its history last started: the steps under it built the document it started from.
    let steps = end.undo.saturating_sub(chain.floor);
    let mut trips = Vec::new();
    trips.extend(back_to(driver, RoundTrip::UndoAll, first, steps));
    // Redone and opened, the document comes back by its key and its derived data by measure: the bodies a rebuild of
    // the head lays are the bodies the chain left.
    trips.extend(
        back_to(driver, RoundTrip::RedoAll, Some(end.key), steps)
            .or_else(|| derived_back(driver, RoundTrip::RedoAll, &made)),
    );
    trips.extend(save_open(driver, end.key).or_else(|| derived_back(driver, RoundTrip::SaveOpen, &made)));
    Ok(ChainReport { faults: chain.watch.into_faults(), trips })
}

/// Undo (or redo) `steps` times and compare the document with `key`; with no key the steps are taken and nothing is
/// compared. The fault when it did not come back.
fn back_to(driver: &mut Driver, trip: RoundTrip, key: Option<DocKey>, steps: usize) -> Option<RoundTripFault> {
    let fault = |error: Option<DriverError>| Some(RoundTripFault { trip, error, derived: Vec::new() });
    for _ in 0..steps {
        let moved = match trip {
            RoundTrip::UndoAll => driver.undo(),
            RoundTrip::RedoAll | RoundTrip::SaveOpen => driver.redo(),
        };
        if let Err(error) = moved {
            return fault(Some(error));
        }
    }
    match Snapshot::of(driver) {
        Ok(now) if key.is_none_or(|key| now.key == key) => None,
        Ok(_) => fault(None),
        Err(error) => fault(Some(error)),
    }
}

/// The derived data shown, once the program is at rest, against what the chain left; a fault naming what differs.
fn derived_back(driver: &mut Driver, trip: RoundTrip, made: &DerivedSeen) -> Option<RoundTripFault> {
    if let Err(error) = driver.settle() {
        return Some(RoundTripFault { trip, error: Some(error), derived: Vec::new() });
    }
    let derived = derived_differ(crate::Against { want: made, got: &derived_now(driver) });
    (!derived.is_empty()).then_some(RoundTripFault { trip, error: None, derived })
}

/// Save, open, and compare the document with `key`; the fault when it did not come back.
fn save_open(driver: &mut Driver, key: DocKey) -> Option<RoundTripFault> {
    let fault =
        |error: Option<DriverError>| Some(RoundTripFault { trip: RoundTrip::SaveOpen, error, derived: Vec::new() });
    let path = driver.home().file("chain-end.qcad");
    let opened = driver.save_as(&path).and_then(|()| driver.open(&path)).and_then(|()| Snapshot::of(driver));
    match opened {
        Ok(now) if now.key == key => None,
        Ok(_) => fault(None),
        Err(error) => fault(Some(error)),
    }
}
