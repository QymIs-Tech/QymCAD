//! WHAT HOLDS AFTER EVERY STEP of every check that drives the program, whatever the step was:
//!
//! - the document passes its own audit ([`qymcad_doc::Document::audit`]);
//! - one action is one undo step: an edit that changed the document adds exactly one step and empties redo, an edit
//!   that changed nothing adds none, an undo and a redo move exactly one step;
//! - a refusal changes nothing, and what the program said has words: no empty notice, no key of the catalogue shown
//!   in place of its words, on the board or anywhere on screen;
//! - the scene and the pick agree: a pick over the view takes only what the scene shows, at a place that projects
//!   back under the pointer;
//! - the picture of the view renders, and a scene that shows something is not drawn as one colour;
//! - once nothing runs, the derived data the window shows is of the head revision (a result of an older revision that
//!   lands after a newer one never stays on screen), every node it failed is said in words, and every body the
//!   records say a part leaves is built or its node refused in words.
//!
//! [`Watch`] keeps the snapshot between steps and gathers every violation of a chain with the step it came after, so
//! a chain is not stopped by its first fault.

use qymcad::harness::Busy;
use qymcad_doc::{ComponentKind, DocKey, DocView, Fault, Id, Node};
use qymcad_notice::{Notice, Told};
use qymcad_phrase::{Arg, Phrase, Said, Tone, key};
use qymcad_pick::space::{FacesSeen, SpaceScene, pick_space};
use qymcad_pick::{Hit, PickScope, PointerAt, Reach, ReachTable, WantKind, Wants};
use qymcad_raster::PictureRefused;
use qymcad_rebuild::{Derived, NodeOutcome, part_body_of};
use qymcad_select::Modifiers;
use qymcad_settings::PickPrecision;
use qymcad_tool::Stage;
use qymcad_view::{ScreenPoint, ScreenRect};

use crate::driver::{Driver, words_of};
use crate::error::DriverError;
use crate::picture::{CHECK_PICTURE, blank};

/// The points across and down the view a pick is tried at after every step: 63 picks, a pick every 150 points or so
/// over the view of the window of the checks, so a body of the fixtures is crossed by several.
const PICKS_ACROSS: u32 = 9;
/// See [`PICKS_ACROSS`].
const PICKS_DOWN: u32 = 7;

/// WHAT THE PROGRAM HOLDS between two steps, as far as the checks after a step compare it.
#[derive(Clone, Debug, PartialEq)]
pub struct Snapshot {
    /// The key of the authored document committed (the head): a draft a gesture of a tool shows in the document before
    /// Apply is no change and takes no step until the gesture is finished.
    pub key: DocKey,
    /// The steps undo can take back.
    pub undo: usize,
    /// The steps redo can bring back.
    pub redo: usize,
    /// The last notice of the board's history, where the next step's notices start after.
    pub last_told: Option<Told>,
    /// What the plate of the tool in hand says: a notice standing there before a step is not said by the step.
    pub plate: Vec<Notice>,
    /// The most steps undo keeps (the settings' cap): past it the oldest step is let go as a new one comes.
    pub cap: usize,
    /// Whether a sketch is open: its steps are what undo reaches, and leaving it folds them into one.
    pub scope: UndoScope,
}

/// What undo reaches.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UndoScope {
    /// The steps of the document.
    Document,
    /// The steps of the sketch open, down to the step it was opened on; the document's redo steps wait aside.
    Sketch,
}

/// The workbench a sketch is edited in: active exactly while a sketch is open.
const SKETCH_BENCH: &str = "sketch";

impl Snapshot {
    /// The snapshot of the program now.
    ///
    /// # Errors
    /// [`DriverError::NotRunning`] when the program has ended.
    pub fn of(driver: &Driver) -> Result<Snapshot, DriverError> {
        let harness = driver.harness();
        let plate = harness.held(|tool| tool.told.to_vec()).unwrap_or_default();
        let cap = harness
            .settings()
            .map(|settings| usize::try_from(settings.general.undo_cap.0).unwrap_or(usize::MAX))
            .ok_or(DriverError::NotRunning)?;
        let scope = match harness.bench() {
            Some(bench) if bench.to_string() == SKETCH_BENCH => UndoScope::Sketch,
            Some(_) | None => UndoScope::Document,
        };
        harness
            .read(|read| {
                let names = read.names();
                Snapshot {
                    key: read.head().key,
                    undo: names.undo.len(),
                    redo: names.redo.len(),
                    last_told: read.board().history().last().cloned(),
                    plate,
                    cap,
                    scope,
                }
            })
            .ok_or(DriverError::NotRunning)
    }
}

/// What a step was, for the rule of undo steps.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StepKind {
    /// An action that may change the document: a click, a key, an Apply. A change is one undo step.
    Edit,
    /// An undo: one step taken back.
    Undo,
    /// A redo: one step brought back.
    Redo,
    /// A step taken back and forgotten: one the tool made, as it is put down (a joint made at its second click, let
    /// go by Esc), or a new sketch left empty, left by Esc: one step fewer to undo, none more to redo.
    TakeBack,
    /// An action of the view or the selection: the document stays as it was.
    Look,
    /// A file opened or a document made: the history starts again, its steps are not compared.
    File,
}

/// One thing that does not hold after a step.
#[derive(Clone, Debug)]
pub enum Violation {
    /// The step itself could not be done.
    Action {
        /// Why.
        error: DriverError,
    },
    /// The document fails its own audit.
    Audit {
        /// What the audit found.
        faults: Vec<Fault>,
    },
    /// The undo steps did not move as the step's kind says.
    UndoSteps {
        /// The kind of the step.
        kind: StepKind,
        /// Whether the document changed.
        changed: Changed,
        /// The undo steps before and after.
        undo: Count,
        /// The redo steps before and after.
        redo: Count,
    },
    /// A refusal was said and the document changed.
    RefusalChanged {
        /// The words of the refusal.
        words: String,
    },
    /// A notice of the board said nothing.
    Wordless {
        /// Its tone.
        tone: Tone,
    },
    /// A key of the catalogue stands on screen in place of its words.
    RawKey {
        /// The words shown.
        words: String,
    },
    /// The pick took something the scene does not show.
    PickNotShown {
        /// The hit.
        hit: Hit,
    },
    /// The pick took a place that does not project back under the pointer.
    PickOffPointer {
        /// The hit.
        hit: Hit,
        /// Where the pointer was.
        pointer: ScreenPoint,
        /// Where the place of the hit projects.
        back: ScreenPoint,
    },
    /// The picture of the view was refused.
    Picture {
        /// The raster's refusal.
        refused: PictureRefused,
    },
    /// The scene shows something and the picture is one colour.
    BlankPicture,
    /// Nothing runs and the derived data shown is not of the head revision: a stale result stays on screen.
    Stale {
        /// The authored key of the revision the derived data was made from; none for the derived data of nothing.
        derived: Option<DocKey>,
        /// The key of the head.
        head: DocKey,
    },
    /// A node the rebuild failed is not said in words: red with no reason, or a key of the catalogue as its reason.
    FailedUnsaid {
        /// The node.
        node: Id<Node>,
        /// What its reason says.
        words: String,
    },
    /// A body the records say a part leaves is not built, and the node that makes it is neither refused, nor unbuilt
    /// for an input that is not, nor switched off: the part stands empty with no words.
    BodyUnaccounted {
        /// The node that makes the body.
        node: Id<Node>,
        /// What the rebuild says of it; none when it has no outcome at all.
        outcome: Option<NodeOutcome>,
    },
    /// A tool is in hand and waits for a click, and no bar on screen says which.
    WaitsWithoutBar {
        /// The name of the tool.
        tool: String,
    },
}

/// Whether the document changed in a step.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Changed {
    /// Its key changed.
    Yes,
    /// Its key is as it was.
    No,
}

/// A count before and after a step.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Count {
    /// Before.
    pub before: usize,
    /// After.
    pub after: usize,
}

/// CHECK EVERYTHING THAT HOLDS AFTER A STEP of kind `kind` taken from `before`; the snapshot after it is answered with
/// what does not hold.
#[must_use]
pub fn check_all(driver: &mut Driver, before: &Snapshot, kind: StepKind) -> Checked {
    let after = match Snapshot::of(driver) {
        Ok(after) => after,
        Err(error) => return Checked { after: before.clone(), violations: vec![Violation::Action { error }] },
    };
    let mut violations = Vec::new();
    let faults = driver.harness().read(|read| read.state().doc.audit()).unwrap_or_default();
    if !faults.is_empty() {
        violations.push(Violation::Audit { faults });
    }
    let changed = if after.key == before.key { Changed::No } else { Changed::Yes };
    let steps = Steps {
        undo: Count { before: before.undo, after: after.undo },
        redo: Count { before: before.redo, after: after.redo },
    };
    let moved_right = if after.scope == before.scope || kind == StepKind::File {
        undo_moved_right(kind, changed, steps, after.cap)
    } else {
        scope_moved_right(after.scope, changed, steps)
    };
    if !moved_right {
        violations.push(Violation::UndoSteps { kind, changed, undo: steps.undo, redo: steps.redo });
    }
    violations.extend(words_said(driver, before, StepChange { kind, changed }));
    violations.extend(keys_on_screen(driver));
    violations.extend(bar_of_the_tool(driver));
    violations.extend(pick_agrees(driver));
    violations.extend(picture_renders(driver));
    violations.extend(derived_holds(driver));
    Checked { after, violations }
}

/// What [`check_all`] answers.
#[derive(Clone, Debug)]
pub struct Checked {
    /// The snapshot after the step.
    pub after: Snapshot,
    /// What does not hold.
    pub violations: Vec<Violation>,
}

/// The undo and redo steps before and after a step.
#[derive(Clone, Copy)]
struct Steps {
    undo: Count,
    redo: Count,
}

/// Whether undo and redo moved as a step of `kind` that `changed` the document moves them. Undo keeps at most `cap`
/// steps: an edit at the cap lets the oldest go, so the count stays at the cap.
fn undo_moved_right(kind: StepKind, changed: Changed, steps: Steps, cap: usize) -> bool {
    let Steps { undo, redo } = steps;
    let stays = undo.after == undo.before && redo.after == redo.before;
    match (kind, changed) {
        (StepKind::Edit, Changed::Yes) => undo.after == (undo.before + 1).min(cap) && redo.after == 0,
        (StepKind::Edit | StepKind::Look | StepKind::TakeBack, Changed::No) => stays,
        (StepKind::Look, Changed::Yes) => false,
        (StepKind::Undo, _) if undo.before == 0 => stays && changed == Changed::No,
        (StepKind::Undo, _) => undo.after + 1 == undo.before && redo.after == redo.before + 1,
        (StepKind::Redo, _) if redo.before == 0 => stays && changed == Changed::No,
        (StepKind::Redo, _) => redo.after + 1 == redo.before && undo.after == undo.before + 1,
        (StepKind::TakeBack, Changed::Yes) => undo.after + 1 == undo.before && redo.after == redo.before,
        (StepKind::File, _) => true,
    }
}

/// Whether undo and redo moved as a step into or out of a sketch moves them. Opened, the sketch's own steps are what
/// undo reaches - none yet, the step that made a sketch just made included, which stays below its floor - and the
/// document's redo steps wait aside; left, its steps fold into one step of the document, and the document stays as the
/// sketch left it.
fn scope_moved_right(now: UndoScope, changed: Changed, steps: Steps) -> bool {
    match now {
        UndoScope::Sketch => steps.undo.after == 0 && steps.redo.after == 0,
        UndoScope::Document => changed == Changed::No,
    }
}

/// A step as the check of its words reads it: its kind and whether the document changed in it.
#[derive(Clone, Copy)]
struct StepChange {
    /// The kind of the step.
    kind: StepKind,
    /// Whether the document changed.
    changed: Changed,
}

/// The notices of the step: each has words, none is a key, and a refusal leaves the document as it was - but for the
/// tool's answer to undo or redo taking away what it held ("What was picked is gone from the document", a refusal as
/// released): the change is the step's own. The words of the tool's plate are read with the board's.
fn words_said(driver: &Driver, before: &Snapshot, step: StepChange) -> Vec<Violation> {
    let harness = driver.harness();
    let gone = harness.say(&Phrase::new(key!("cmd-picks-gone")).with("ask", Arg::Text(String::new())));
    let gone = gone.trim_end();
    let answers_the_step =
        |words: &str| matches!(step.kind, StepKind::Undo | StepKind::Redo) && words.starts_with(gone);
    let history: Vec<Told> = harness.read(|read| read.board().history().cloned().collect()).unwrap_or_default();
    let start =
        before.last_told.as_ref().and_then(|last| history.iter().rposition(|told| told == last)).map_or(0, |at| at + 1);
    let mut said: Vec<Heard> = history[start.min(history.len())..]
        .iter()
        .map(|told| Heard { tone: told.notice.tone, words: harness.say(&told.notice.phrase) })
        .collect();
    // A notice the plate showed before the step is the step's only when it is new: a refusal left standing from an
    // earlier click is not said by a later click that changes the document.
    let plate = harness.held(|tool| {
        tool.told
            .iter()
            .filter(|notice| !before.plate.contains(notice))
            .map(|notice| Heard { tone: notice.tone, words: harness.say(&notice.phrase) })
            .collect::<Vec<_>>()
    });
    said.extend(plate.unwrap_or_default());
    let mut violations = Vec::new();
    for Heard { tone, words } in said {
        if words.trim().is_empty() {
            violations.push(Violation::Wordless { tone });
        } else if looks_like_key(&words) && !harness.is_catalogue_words(&words) {
            violations.push(Violation::RawKey { words: words.clone() });
        }
        if tone == Tone::Refusal && step.changed == Changed::Yes && !answers_the_step(&words) {
            violations.push(Violation::RefusalChanged { words });
        }
    }
    violations
}

/// A notice as the person reads it.
struct Heard {
    tone: Tone,
    words: String,
}

/// A tool in hand has its bar on screen, its name on it: a tool that waits for a click with no bar saying so swallows
/// every click a person makes and leaves them nothing to read or press.
fn bar_of_the_tool(driver: &Driver) -> Option<Violation> {
    let name = driver.harness().held(|tool| tool.spec.head.name.clone())?;
    let tool = driver.say_message(&name);
    driver.widget(&tool).is_none().then_some(Violation::WaitsWithoutBar { tool })
}

/// Every widget on screen whose words are a key of the catalogue and not words: the labels of buttons, rows and
/// fields, and the values of the captions.
fn keys_on_screen(driver: &Driver) -> Vec<Violation> {
    let seen = driver.harness().seen();
    seen.nodes
        .iter()
        .filter_map(words_of)
        .filter(|label| {
            looks_like_key(label)
                && !driver.harness().is_catalogue_words(label)
                && !driver.harness().is_help_words(label)
        })
        .map(|label| Violation::RawKey { words: label.to_owned() })
        .collect()
}

/// Whether shown words are a key of the catalogue: kebab-case of two words or more, nothing else. Words of a person
/// are written with spaces; a key never is.
fn looks_like_key(words: &str) -> bool {
    let words = words.trim();
    words.contains('-')
        && !words.starts_with('-')
        && words.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
        && words.chars().any(|c| c.is_ascii_lowercase())
}

/// The pick over a grid of the view: every hit is shown by the scene, and the place it took projects back under the
/// pointer within the reach of its kind.
fn pick_agrees(driver: &mut Driver) -> Vec<Violation> {
    let Ok(view) = driver.view() else { return Vec::new() };
    let camera = view.camera;
    let space = SpaceScene { scene: &view.scene, camera: &camera, layouts: &[], sketch: None, faces: FacesSeen::Front };
    let wants = Wants {
        kinds: vec![WantKind::Face, WantKind::Edge, WantKind::Corner, WantKind::Body],
        scope: PickScope::AnyVisible,
    };
    let reach = ReachTable { precision: PickPrecision::Normal };
    let mut violations = Vec::new();
    for at in grid(camera.viewport) {
        let Some(hit) = pick_space(&space, PointerAt { screen: at, modifiers: Modifiers::NONE }, &wants, &reach) else {
            continue;
        };
        let taken = match &hit {
            Hit::Face { item, at, .. } => Taken { item: *item, place: Some(*at), within: Reach::Point },
            Hit::Edge { item, at, .. } => Taken { item: *item, place: Some(*at), within: Reach::Curve },
            Hit::Corner { item, at, .. } => Taken { item: *item, place: Some(*at), within: Reach::Corner },
            Hit::Body { item } => Taken { item: *item, place: None, within: Reach::Point },
            Hit::Plane { .. }
            | Hit::Axis { .. }
            | Hit::DatumPoint { .. }
            | Hit::Sketch { .. }
            | Hit::Contour { .. }
            | Hit::Glyph { .. }
            | Hit::Handle { .. }
            | Hit::Row { .. }
            | Hit::Place { .. } => continue,
        };
        if view.scene.item(taken.item).is_none() {
            violations.push(Violation::PickNotShown { hit });
            continue;
        }
        if let Some(place) = taken.place {
            let back = camera.project(place).screen;
            let off = (back.x - at.x).hypot(back.y - at.y);
            if off > reach.px(taken.within).points {
                violations.push(Violation::PickOffPointer { hit, pointer: at, back });
            }
        }
    }
    violations
}

/// What a hit of a body took: the item, the place under the pointer, and the reach that place is taken within.
struct Taken {
    item: qymcad_doc::ItemRef,
    place: Option<qymcad_math::Point3>,
    within: Reach,
}

/// The points of the grid of picks over a viewport, inside its edges.
fn grid(viewport: ScreenRect) -> Vec<ScreenPoint> {
    let across = viewport.max.x - viewport.min.x;
    let down = viewport.max.y - viewport.min.y;
    let mut points = Vec::new();
    for row in 1..=PICKS_DOWN {
        for column in 1..=PICKS_ACROSS {
            let x = viewport.min.x + across * f64::from(column) / f64::from(PICKS_ACROSS + 1);
            let y = viewport.min.y + down * f64::from(row) / f64::from(PICKS_DOWN + 1);
            points.push(ScreenPoint { x, y });
        }
    }
    points
}

/// The picture of the view renders; a scene that shows something is not one colour.
fn picture_renders(driver: &mut Driver) -> Vec<Violation> {
    let shows = driver.view().is_ok_and(|view| !view.scene.items().is_empty());
    match driver.picture(CHECK_PICTURE) {
        Ok(picture) if shows && blank(&picture) => vec![Violation::BlankPicture],
        Ok(_) => Vec::new(),
        Err(DriverError::Picture { refused }) => vec![Violation::Picture { refused }],
        Err(error) => vec![Violation::Action { error }],
    }
}

/// ONCE NOTHING RUNS (no job, no check or Apply the tool in hand waits for), the derived data is of the revision shown
/// (the head, or the pending revision of a gesture a tool lays its draft in), and every node it failed has a reason in
/// words. While a job runs the derived data is of an older revision by design, and nothing is compared.
fn derived_holds(driver: &Driver) -> Vec<Violation> {
    let harness = driver.harness();
    let waits =
        harness.held(|tool| matches!(tool.stage, Stage::Checking { .. } | Stage::Applying { .. })).unwrap_or(false);
    if harness.busy() != Busy::Idle || waits {
        return Vec::new();
    }
    harness
        .read(|read| {
            let derived = read.derived();
            let head = read.state().key;
            let mut violations = Vec::new();
            if derived.for_key() != Some(head) {
                violations.push(Violation::Stale { derived: derived.for_key(), head });
            }
            for (node, made) in derived.nodes() {
                if let NodeOutcome::Failed { refusal, .. } = &made.outcome {
                    let words = harness.say(&refusal.phrase());
                    if words.trim().is_empty() || looks_like_key(&words) {
                        violations.push(Violation::FailedUnsaid { node: *node, words });
                    }
                }
            }
            if derived.for_key() == Some(head) {
                violations.extend(bodies_accounted(read.doc(), derived));
            }
            violations
        })
        .unwrap_or_default()
}

/// EVERY BODY THE DOCUMENT SAYS A PART LEAVES ([`part_body_of`], by the records alone) is built, or the node that
/// makes it stands refused, unbuilt for an input that is not, or switched off: a node that should build a body and
/// lands neither the body nor words is a part shown empty and green.
fn bodies_accounted(view: DocView<'_>, derived: &Derived) -> Vec<Violation> {
    let parts = view.components().store().iter().filter(|c| c.kind == ComponentKind::Part).map(|c| c.id);
    parts
        .filter_map(|part| part_body_of(view, part))
        .filter(|body| !derived.bodies().contains_key(body))
        .filter_map(|body| {
            let outcome = derived.nodes().get(&body.node).map(|made| made.outcome.clone());
            let said = matches!(
                outcome,
                Some(NodeOutcome::Failed { .. } | NodeOutcome::Unbuilt { .. } | NodeOutcome::Suppressed)
            );
            (!said).then_some(Violation::BodyUnaccounted { node: body.node, outcome })
        })
        .collect()
}

/// The violations after one step of a chain, with the step's name.
#[derive(Clone, Debug)]
pub struct StepFault {
    /// The step, in the words of the check.
    pub step: String,
    /// What did not hold after it.
    pub violations: Vec<Violation>,
}

/// THE WATCH OVER A CHAIN OF STEPS: the snapshot between steps, and every fault of the chain with its step.
#[derive(Clone, Debug)]
pub struct Watch {
    before: Snapshot,
    faults: Vec<StepFault>,
    steps: u32,
}

impl Watch {
    /// A watch starting from the program as it stands.
    ///
    /// # Errors
    /// [`DriverError::NotRunning`] when the program has ended.
    pub fn start(driver: &Driver) -> Result<Watch, DriverError> {
        Ok(Watch { before: Snapshot::of(driver)?, faults: Vec::new(), steps: 0 })
    }

    /// A STEP DONE: `done` is what the step's action answered; everything is checked after it, whatever it answered.
    pub fn step(&mut self, driver: &mut Driver, step: &str, done: Result<StepKind, DriverError>) {
        self.steps += 1;
        let (kind, mut violations) = match done {
            Ok(kind) => (kind, Vec::new()),
            Err(error) => (StepKind::File, vec![Violation::Action { error }]),
        };
        let checked = check_all(driver, &self.before, kind);
        violations.extend(checked.violations);
        self.before = checked.after;
        if !violations.is_empty() {
            self.faults.push(StepFault { step: step.to_owned(), violations });
        }
    }

    /// The snapshot after the last step.
    #[must_use]
    pub fn now(&self) -> &Snapshot {
        &self.before
    }

    /// How many steps were watched.
    #[must_use]
    pub fn steps(&self) -> u32 {
        self.steps
    }

    /// Every fault of the chain, in the order of its steps.
    #[must_use]
    pub fn faults(&self) -> &[StepFault] {
        &self.faults
    }

    /// The faults, the watch ended.
    #[must_use]
    pub fn into_faults(self) -> Vec<StepFault> {
        self.faults
    }
}
