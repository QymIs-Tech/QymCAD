//! The Sketch workbench as the program lists it. The one job owned here: say what the workbench is (CAD, always on,
//! no section of its own), when it is the one worked in (while a sketch is open), and hand the registrar everything it
//! contributes: the tools of its three groups and their contracts, its command rows, its card, its path-bar switches
//! and its help section.
//!
//! Every name is checked once, when the workbench is made, so the trait's methods answer without a fault to report.

use std::sync::{Arc, Mutex, PoisonError};

use qymcad_doc::{AnyId, ItemRef, SketchRec};
use qymcad_help::{SectionId, WorkbenchHelp};
use qymcad_notice::Notice;
use qymcad_phrase::{MessageKey, Phrase, key};
use qymcad_pick::{Hit, SketchHit};
use qymcad_select::{SelectionChange, SelectionOp};
use qymcad_tool::{
    ActOutcome, ActionCode, BarTells, BenchAsk, BenchHead, BenchKind, BenchView, BodyGrab, CardKey, Claim, CommandRow,
    DeclaredCard, DeclaredPanel, IconId, IconRef, OpenFreedom, PanelCode, PathSwitchSpec, PointsShown, RegisterRefusal,
    Registrar, RestBar, SNAP_SWITCH, SectionUse, SettingsSectionSpec, SwitchHeld, SwitchKey, SwitchShown, TintedRow,
    ToolHint, ToolRequest, UiEvent, ViewLayout, ViewMenu, ViewOver, Workbench, WorkbenchId,
};

use crate::SketchPrefs;
use crate::card::{self, CardCodes};
use crate::common::{AUTO_CONSTRAINTS, SHOW_CONSTRAINTS, bench_id, named};
use crate::constraint_badges::{BadgesAsk, Marked, SketchBadges, Standings};
use crate::dimension_marks::{DimsAsk, SketchDims};
use crate::handle_marks::{HandlesAsk, SketchHandles};
use crate::menu::MenuCommands;
use crate::names::SketchAction;
use crate::note_marks::SketchNotes;
use crate::point_numbers::SketchPointNumbers;
use crate::prefs::PrefField;
use crate::reading::{Known, ReadFrom, Reading, Readings, SketchMemory};
use crate::{ToolGroup, commands, drag, draw, edit, measure};
use qymcad_settings::{FieldId, Switched};
use qymcad_tool::kit::KitFault;

/// The folder of its help section.
const HELP_SECTION: &str = "sketch";

/// The place of its section in the contents of the help: after the lessons and the groundwork, before the part.
const HELP_ORDER: u16 = 2;

/// What a fault of the table of the Sketch's settings rows is named by when the workbench is refused.
const SETTINGS_TABLE: &str = "settings";

/// The Sketch workbench.
pub struct SketchBench {
    id: WorkbenchId,
    help: SectionId,
    rows: Vec<CommandRow>,
    groups: Vec<ToolGroup>,
    card: CardCodes,
    closed: crate::closed::ClosedCodes,
    /// The codes of the card of a free contour.
    contour: crate::contour_card::ContourCodes,
    switches: Vec<PathSwitchSpec>,
    grabs: Vec<BodyGrab>,
    menu: MenuCommands,
    settings: Vec<qymcad_settings::SettingRow>,
    /// The last reading of a sketch, shared by the panel, the status line, the badges and the card of a frame.
    reading: Readings,
    /// The names of the curves of the sketches shown last.
    names: crate::common::NamesKept,
    /// The last lines of what the node of a sketch is built on and what is built on it.
    lineage: SketchMemory<Vec<qymcad_tool::UiRow>>,
    /// The layouts over the sheet of the last frame, kept while nothing they are laid from changes.
    laid: Mutex<Option<KeptLayouts>>,
}

/// WHAT THE LAYOUTS OVER THE SHEET OF THE OPEN SKETCH ARE LAID FROM: everything [`SketchBench::layouts`] reads. Two
/// frames that read the same lay the same, so the second takes the layouts of the first: a grid of 400 squares holds
/// 2 800 badges and 800 dimensions to measure, word and spread.
#[derive(Clone, Debug, PartialEq)]
struct LaidFrom {
    /// The document as read: the values, the names and the standings follow it.
    key: qymcad_doc::DocKey,
    /// The head of the history: a draft is read by the reading of the head while that one is kept, by its own after.
    head: qymcad_doc::DocKey,
    /// The sketch open.
    sketch: qymcad_doc::Id<SketchRec>,
    /// Whether the reading of the sketch was found: a frame before its first solve lays every badge holding.
    judged: Judged,
    /// The sheet as it stands on the screen.
    sheet: qymcad_view::Sheet,
    /// What the pointer is over.
    hover: qymcad_pick::Hover,
    /// The row of the list the pointer is over.
    listed: Option<AnyId>,
    /// The request the tool in hand drafts.
    drafted: Option<qymcad_ops::OpRequest>,
    /// What is selected.
    picked: Vec<qymcad_select::Picked>,
    /// The switches of the view.
    switches: qymcad_tool::PathSwitches,
    /// How numbers are written.
    numbers: qymcad_value::NumberStyle,
    /// The settings of the sketch.
    prefs: SketchPrefs,
    /// What a drag carries of the sketch.
    carried: Option<qymcad_ops::CarriedSketch>,
}

/// Whether the reading of a sketch was found for the layouts.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Judged {
    /// Found.
    Read,
    /// Not found yet.
    Unread,
}

/// The layouts of the last frame and what they were laid from.
struct KeptLayouts {
    from: LaidFrom,
    laid: Vec<Arc<dyn ViewLayout>>,
}

impl SketchBench {
    /// The workbench, its names checked.
    ///
    /// # Errors
    ///
    /// The first name of the workbench that could not be made.
    pub fn new() -> Result<SketchBench, KitFault> {
        let id = bench_id()?;
        let help = SectionId::new(HELP_SECTION).ok_or(KitFault::Section { name: HELP_SECTION })?;
        let rows = commands::rows(&id)?;
        let switches = path_switches(&id)?;
        let mut groups = vec![draw::tools()?, edit::tools()?, measure::tools()?, drag::tools()?];
        // every contract with its contexts of work and its cases of every kind of curve
        for group in &mut groups {
            let contracts = std::mem::take(&mut group.contracts);
            group.contracts = contracts
                .into_iter()
                .map(|contract| {
                    crate::curves::with_curves(qymcad_tool::kit::with_contexts(
                        contract,
                        qymcad_tool::ContextKind::PartInAssembly,
                    ))
                })
                .collect();
        }
        let mut grabs = measure::grabs()?;
        grabs.push(drag::grab()?);
        let menu = MenuCommands::new(&rows)?;
        let closed = crate::closed::ClosedCodes::new()?;
        let contour = crate::contour_card::ContourCodes::new()?;
        let settings = crate::prefs::settings_rows(id.settings_code())
            .map_err(|_refused| KitFault::Setting { name: SETTINGS_TABLE })?;
        Ok(SketchBench {
            id,
            help,
            rows,
            groups,
            card: CardCodes::new()?,
            closed,
            contour,
            switches,
            grabs,
            menu,
            settings,
            reading: Readings::default(),
            names: crate::common::NamesKept::default(),
            laid: Mutex::new(None),
            lineage: SketchMemory::default(),
        })
    }
}

/// The switches of the path bar and of the panel the Sketch declares: the snap, the ties laid while drawing,
/// construction, "In context", the bodies and the other sketches shown, and the badges of the constraints.
fn path_switches(id: &WorkbenchId) -> Result<Vec<PathSwitchSpec>, KitFault> {
    let switch = |text: &'static str| named(text, SwitchKey::new);
    // the snap of the cursor, the ties laid while drawing and the badges of the constraints shown: each the value
    // of its row of the settings, on by factory, as the path bar and the card offered them
    let row_of = |field: PrefField| SwitchHeld::Setting { field: field.setting(id.settings_code()) };
    Ok(vec![
        PathSwitchSpec {
            key: switch(SNAP_SWITCH)?,
            word: MessageKey::Builtin(key!("wb-snap")),
            held: SwitchHeld::Setting { field: FieldId::SnapInference },
            shown: SwitchShown::PathBar,
        },
        PathSwitchSpec {
            key: switch(AUTO_CONSTRAINTS)?,
            word: MessageKey::Builtin(key!("wb-auto-constraints")),
            held: row_of(PrefField::AutoConstraints),
            shown: SwitchShown::PathBar,
        },
        // construction, one mode of the sketch: a chip of the bar with nothing in hand, and the switch of every
        // drawing tool, set together, as the released sketch held it (`tool.construction`)
        PathSwitchSpec {
            key: switch(crate::common::CONSTRUCTION)?,
            word: MessageKey::Builtin(key!("opt-construction-short")),
            held: SwitchHeld::Bar { default: qymcad_tool::Lit::Off },
            shown: SwitchShown::RestBar,
        },
        // the part whose face the sketch lies on, shown beside it as in the Part, one switch with the Part's
        PathSwitchSpec {
            key: switch(qymcad_tool::IN_CONTEXT_SWITCH)?,
            word: MessageKey::Builtin(key!("wb-in-context")),
            held: SwitchHeld::Shared { default: qymcad_tool::Lit::Off },
            shown: SwitchShown::PathBar,
        },
        // the bodies behind the sketch, put aside while they are in the way of the drawing
        PathSwitchSpec {
            key: switch(crate::common::SHOW_BODIES)?,
            word: MessageKey::Builtin(key!("sk-show-bodies")),
            held: SwitchHeld::Bar { default: qymcad_tool::Lit::On },
            shown: SwitchShown::PathBar,
        },
        // every other sketch, a neighbour's too, off at first: a sketch is drawn in alone; on, they stand as their
        // own ticks say
        PathSwitchSpec {
            key: switch(crate::common::SHOW_SKETCHES)?,
            word: MessageKey::Builtin(key!("sk-show-sketches")),
            held: SwitchHeld::Bar { default: qymcad_tool::Lit::Off },
            shown: SwitchShown::PathBar,
        },
        PathSwitchSpec {
            key: switch(SHOW_CONSTRAINTS)?,
            word: MessageKey::Builtin(key!("sk-show-constraints")),
            held: row_of(PrefField::ShowConstraints),
            shown: SwitchShown::Panel,
        },
        PathSwitchSpec {
            key: switch(crate::common::SHOW_DIMENSIONS)?,
            word: MessageKey::Builtin(key!("sk-show-dimensions")),
            held: row_of(PrefField::ShowDimensions),
            shown: SwitchShown::Panel,
        },
    ])
}

impl SketchBench {
    /// The reading of `sketch` as the document of `view` stands: remembered by the document's key.
    fn read(&self, view: &BenchView<'_>, sketch: &SketchRec) -> Option<Arc<Reading>> {
        crate::reading::read(
            &self.reading,
            &ReadFrom { key: view.key, head: view.head, sketch, evaluation: view.evaluation, probe: view.probe },
        )
    }

    /// What `sketch` is known by in the panel and the card: its reading and the lines of its lineage.
    fn known(&self, view: &BenchView<'_>, sketch: &SketchRec) -> Known {
        // while a gesture is held the lineage of the head is shown: no drag changes what a sketch stands on, and an
        // add-on that seats it elsewhere in a gesture of its own is read at the end of it
        let before = if view.key == view.head { None } else { self.lineage.kept(view.head, sketch.id) };
        let lineage = before.or_else(|| self.lineage.found(view.key, sketch.id, || Some(card::lineage(view, sketch))));
        Known { reading: self.read(view, sketch), lineage: lineage.unwrap_or_default(), names: self.names.of(sketch) }
    }
}

impl Workbench for SketchBench {
    fn id(&self) -> WorkbenchId {
        self.id.clone()
    }

    fn kind(&self) -> BenchKind {
        BenchKind::Cad
    }

    fn head(&self) -> BenchHead {
        BenchHead {
            name: MessageKey::Builtin(key!("wb-sketch")),
            icon: IconRef::Builtin(IconId::SketchPickPlane),
            help: self.help.clone(),
        }
    }

    fn register(&self, reg: &mut Registrar) -> Result<(), RegisterRefusal> {
        for group in &self.groups {
            for tool in &group.tools {
                reg.tool(Arc::clone(tool));
            }
            for contract in &group.contracts {
                reg.contract(contract.clone());
            }
        }
        for row in &self.rows {
            reg.command(row.clone());
        }
        reg.panel(self.card.spec());
        for switch in &self.switches {
            reg.path_switch(switch.clone());
        }
        for grab in &self.grabs {
            reg.grab(grab.clone());
        }
        reg.help(WorkbenchHelp {
            section: self.help.clone(),
            title: MessageKey::Builtin(key!("help-section-sketch")),
            order: HELP_ORDER,
        });
        reg.settings(SettingsSectionSpec {
            title: MessageKey::Builtin(key!("wb-sketch")),
            rows: self.settings.clone(),
        });
        Ok(())
    }

    /// The other sketches hidden while a sketch is open and "Show sketches" is off; the open one, and what a tool
    /// takes, always stand.
    fn outlines(&self, view: &BenchView<'_>) -> qymcad_scene::HelperOutlines {
        let shown = crate::common::path_switch(crate::common::SHOW_SKETCHES)
            .ok()
            .and_then(|switch| view.switches.lit(&switch))
            .unwrap_or(qymcad_tool::Lit::Off);
        let sketches = match (view.sketch, shown) {
            (Some(_), qymcad_tool::Lit::Off) => qymcad_scene::Outlines::OnlyInHand,
            (Some(_), qymcad_tool::Lit::On) | (None, _) => qymcad_scene::Outlines::Shown,
        };
        qymcad_scene::HelperOutlines { sketches, ..qymcad_scene::HelperOutlines::default() }
    }

    fn claims(&self, context: &BenchView<'_>) -> Claim {
        // a sketch open is worked in by the Sketch workbench, whatever component holds it; it is never offered on
        // the path bar, a sketch being entered from the tree or a new sketch
        if context.sketch.is_some() { Claim::Active } else { Claim::No }
    }

    fn act(&self, action: &ActionCode, view: &BenchView<'_>, origin: &qymcad_tool::Origin) -> ActOutcome {
        let known = SketchAction::ALL.into_iter().find(|known| known.code() == action.as_str());
        match known {
            // the arrow holds nothing: the tool in hand is put down and the view selects as with no tool
            Some(SketchAction::Select) => ActOutcome { asks: vec![BenchAsk::Tool(ToolRequest::PutDown)] },
            Some(SketchAction::Construction) => construction(view, origin),
            None => ActOutcome::default(),
        }
    }

    fn card(&self, _card: &CardKey, _view: &BenchView<'_>) -> DeclaredCard {
        // the workbench declares no card: what the sketch shows besides its tools is its panel
        DeclaredCard { title: Phrase::new(key!("sk-props")), rows: Vec::new() }
    }

    fn panel(&self, panel: &PanelCode, view: &BenchView<'_>) -> DeclaredPanel {
        if self.card.is(panel) {
            card::content(view, &self.card, |sketch| self.known(view, sketch))
        } else {
            DeclaredPanel { rows: Vec::new() }
        }
    }

    fn ui_event(&self, event: &UiEvent, view: &BenchView<'_>) -> ActOutcome {
        crate::closed::event(event, view, &self.closed)
            .or_else(|| crate::contour_card::event(event, view, &self.contour, &self.id))
            .unwrap_or_else(|| card::event(event, view, &self.card))
    }

    /// The card of a sketch picked and not open.
    fn record_card(&self, record: AnyId, view: &BenchView<'_>) -> Option<DeclaredCard> {
        crate::closed::card(record, view, &self.closed, |sketch| self.known(view, sketch))
            .or_else(|| crate::contour_card::card(record, view, &self.contour, &self.id))
    }

    fn section(&self) -> SectionUse {
        SectionUse::None
    }

    /// With nothing in hand a sketch selects: the bar names it and says how.
    fn rest_bar(&self) -> Option<RestBar> {
        Some(RestBar {
            name: MessageKey::Builtin(key!("tool-select")),
            icon: IconRef::Builtin(IconId::SketchSelect),
            hint: MessageKey::Builtin(key!("opt-select-hint")),
        })
    }

    /// Every bar of the sketch tells how many things are selected: a constraint or a dimension takes what is selected.
    fn bar_tells(&self) -> BarTells {
        BarTells::Selection
    }

    /// The menu of the view in the open sketch, over what is selected, as the released sketch laid it.
    fn view_menu(&self, view: &BenchView<'_>) -> Option<ViewMenu> {
        crate::menu::view_menu(view, &self.menu)
    }

    /// A press on a thing of the open sketch is taken by the drag when the drag leads it ([`crate::takes_press`]).
    fn press_takes(&self, hit: &Hit, view: &BenchView<'_>) -> bool {
        let Hit::Sketch { sketch, hit } = *hit else { return true };
        match (view.sketch, view.doc.sketch(sketch)) {
            (Some(open), Some(record)) if open == sketch => crate::takes_press(record, hit, view.selection.items()),
            _ => true,
        }
    }

    /// A click with nothing in hand says what it selected, as the released sketch said it (`sketch_select_click`): a
    /// text, a note, a constraint or a dimension selected, a line picked at its middle; a click that lets the line go
    /// says nothing.
    fn picked_said(&self, hit: &Hit, change: &SelectionChange, view: &BenchView<'_>) -> Option<Notice> {
        view.sketch?;
        let record = |kind: fn(&AnyId) -> bool| {
            change.items.iter().any(|picked| matches!(&picked.item, ItemRef::Record(id) if kind(id)))
        };
        let words = if record(|id| matches!(id, AnyId::Text(_))) {
            key!("sk-text-selected")
        } else if record(|id| matches!(id, AnyId::Note(_))) {
            key!("sk-note-selected")
        } else if record(|id| matches!(id, AnyId::Constraint(_))) {
            key!("sk-constraint-selected")
        } else if let Hit::Sketch { sketch: _, hit: SketchHit::Midpoint { line, at: _ } } = *hit {
            let held = ItemRef::Record(AnyId::Entity(line));
            let lets_go = change.op != SelectionOp::Replace && view.selection.items().iter().any(|p| p.item == held);
            if lets_go {
                return None;
            }
            key!("sk-midpoint-picked")
        } else {
            return None;
        };
        Some(crate::common::told(Phrase::new(words)))
    }

    /// The tools of the sketch say the hint the released status line held for each of them on their own plates.
    fn tool_hint(&self) -> ToolHint {
        ToolHint::Own
    }

    /// The line of the degrees of freedom of the sketch open and where it stands, in its colour, as the released
    /// status line showed it beside what was said (`sketch_dof_line`).
    fn status_words(&self, view: &BenchView<'_>) -> Option<TintedRow> {
        let sketch = view.sketch.and_then(|id| view.doc.sketch(id))?;
        self.read(view, sketch).map(|reading| card::freedom_line(&reading.freedom))
    }

    /// The freedom of the sketch open, from the one reading kept of it: the points the view draws as movable,
    /// whether its constraints argue, and which points it draws at rest as the settings ask.
    fn open_freedom(&self, view: &BenchView<'_>) -> Option<OpenFreedom> {
        let sketch = view.sketch.and_then(|id| view.doc.sketch(id))?;
        let shown = match SketchPrefs::of(view.settings, &self.id).geometry_points {
            Switched::On => PointsShown::Every,
            Switched::Off => PointsShown::OfCurvesLit,
        };
        self.read(view, sketch).map(|reading| {
            // the points of the constraints that argue: red and shown, the rest coloured by their freedom
            let mut arguing = std::collections::BTreeSet::new();
            let argues = |c: &&qymcad_doc::ConstraintRec| {
                reading.standings.standing(c.id) == qymcad_pick::BadgeStanding::Conflict
            };
            for constraint in sketch.constraints.iter().filter(argues) {
                constraint.kind.each_point(&mut |point| {
                    let _new = arguing.insert(point);
                });
            }
            OpenFreedom { sketch: sketch.id, freedom: (*reading.freedom).clone(), shown, arguing }
        })
    }

    /// The badges of the constraints, the dimensions, the notes and the tangent handles of the splines picked in the
    /// open sketch, laid on its sheet: drawn over it and hit by the picker.
    fn layouts(&self, view: &BenchView<'_>, over: &ViewOver<'_>) -> Vec<Arc<dyn ViewLayout>> {
        let (Some(sheet), Some(sketch)) = (over.sheet, view.sketch.and_then(|id| view.doc.sketch(id))) else {
            return Vec::new();
        };
        let carried = over.carried.filter(|carried| carried.sketch == sketch.id);
        // the standings and the rows of the badges as the one reading of the sketch keeps them, not copied each frame
        let reading = self.read(view, sketch);
        let prefs = SketchPrefs::of(view.settings, &self.id);
        let from = LaidFrom {
            key: view.key,
            head: view.head,
            sketch: sketch.id,
            judged: if reading.is_some() { Judged::Read } else { Judged::Unread },
            sheet: *sheet,
            hover: *over.hover,
            listed: over.listed,
            drafted: over.drafted.cloned(),
            picked: view.selection.items().to_vec(),
            switches: view.switches.clone(),
            numbers: view.numbers,
            prefs,
            carried: carried.cloned(),
        };
        let kept = self.laid.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(kept) = kept.as_ref().filter(|kept| kept.from == from) {
            return kept.laid.clone();
        }
        drop(kept);
        let moved = carried.map(|carried| carried.shown(sketch));
        let sketch = moved.as_ref().unwrap_or(sketch);
        let unread = Standings::default();
        let standings = reading.as_deref().map_or(&unread, |r| r.standings.as_ref());
        // the badges stand on the points: of a sketch carried they are laid where it has been carried
        let carried_rows = moved.as_ref().map(|moved| crate::constraint_badges::badge_rows(moved, standings));
        let rows = carried_rows.as_deref().or(reading.as_deref().map(|r| r.badges.as_slice())).unwrap_or_default();
        let ask = BadgesAsk {
            sketch,
            standings,
            rows,
            switches: view.switches,
            marked: Marked { picked: view.selection.items(), hover: over.hover, listed: over.listed },
        };
        let dims = DimsAsk {
            sketch,
            evaluation: view.evaluation,
            standings,
            marked: ask.marked,
            drafted: over.drafted,
            numbers: view.numbers,
            names: view.doc.names(),
            prefs: &prefs,
            shown: crate::dimension_marks::shown_dimensions(view.switches),
        };
        let mut laid: Vec<Arc<dyn ViewLayout>> = vec![
            Arc::new(SketchBadges::lay(&ask, sheet)),
            Arc::new(SketchDims::lay(&dims, sheet)),
            Arc::new(SketchNotes::lay(sketch, view.selection.items(), sheet)),
            Arc::new(SketchHandles::lay(
                &HandlesAsk { sketch, picked: view.selection.items(), hover: over.hover, drafted: over.drafted },
                sheet,
            )),
        ];
        // the numbers of the points only while the settings of the sketch ask for them, off by factory
        if prefs.point_numbers == Switched::On {
            laid.push(Arc::new(SketchPointNumbers::lay(sketch, sheet)));
        }
        *self.laid.lock().unwrap_or_else(PoisonError::into_inner) = Some(KeptLayouts { from, laid: laid.clone() });
        laid
    }
}

/// CONSTRUCTION, ONE RULE FOR THE BUTTON AND ITS KEY: curves of the sketch selected are turned into construction aids
/// or back by the construction tool, which takes the selection; with none selected the mode of the sketch is switched,
/// so what is drawn next is geometry or construction, as the released toggle did (`construction_toggle`).
fn construction(view: &BenchView<'_>, origin: &qymcad_tool::Origin) -> ActOutcome {
    let curves = view.selection.items().iter().any(|picked| matches!(picked.item, ItemRef::Record(AnyId::Entity(_))));
    let tool = crate::common::tool_id(crate::names::SketchTool::Construction);
    let ask = if let (true, Ok(tool)) = (curves, tool) {
        BenchAsk::Tool(ToolRequest::Take(qymcad_tool::TakeRequest::fresh(tool, None, origin.clone())))
    } else {
        let Some(switch) = crate::common::path_switch(crate::common::CONSTRUCTION).ok() else {
            return ActOutcome::default();
        };
        let lit = view.switches.lit(&switch).unwrap_or(qymcad_tool::Lit::Off).flipped();
        BenchAsk::Switch(qymcad_tool::SwitchSet { switch, lit })
    };
    ActOutcome { asks: vec![ask] }
}
