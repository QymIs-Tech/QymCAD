//! The Machining workbench: the work of a part on a machine tool, in setups and operations. The one job owned here:
//! say to the program what the Machining contributes and when it is the workbench worked in. It is an add-on: off until
//! the person ticks it on the page of the add-ons, and then its panel, the ticks of that panel on its page of the
//! settings and its help come with it. It holds its head, its panels "Work plan" and
//! "Tools", its window the parts are brought in from and its window of the libraries.

mod aside_fields;
mod box_arrows;
mod cam_step;
mod card_fields;
mod carry;
mod chain;
mod chamfer_tool;
mod chamfers;
mod clash_view;
mod clear_fields;
mod command;
mod compare;
mod compare_tool;
mod controller_card;
mod copy_index;
mod cut_side;
mod cut_tool;
mod cuts;
mod cutter_card;
mod derived;
mod doc_desk;
mod drill_tool;
mod drills;
mod engrave_tool;
mod engraves;
mod entry_fields;
mod eyes;
mod find_tool;
mod fixture_strikes;
mod fixture_tool;
mod fixtures;
mod flats;
mod foot;
mod helical_tool;
mod helicals;
mod holder_card;
mod import_rows;
mod import_window;
mod kept;
mod kit;
mod kit_sample;
mod kit_text;
mod kit_window;
mod laid;
mod lay_tool;
mod lead;
mod let_go;
mod library_desk;
mod library_window;
mod machine_card;
mod machine_tool;
mod manual_tool;
mod manuals;
mod marks;
mod material_card;
mod menu;
mod named;
mod op_bar;
mod op_between;
mod op_choice;
mod op_compensation;
mod op_coolant;
mod op_cuts;
mod op_heights;
mod op_layout;
mod op_rates;
mod op_setup;
mod op_spindle;
mod op_zero;
mod output;
mod past_part;
mod path_view;
mod pattern_centre;
mod pattern_points;
mod pattern_tool;
mod patterns;
mod picked;
mod plan;
mod plan_asks;
mod preset_card;
mod program_asks;
mod program_records;
mod program_writes;
mod programs;
mod programs_tree;
mod programs_window;
mod rim;
mod row_state;
mod same_diameter;
mod section;
mod setup_bodies;
mod setup_face;
mod setup_sheet;
mod setup_sizes;
mod setup_stock;
mod setup_tool;
mod setup_work;
mod setup_zero;
mod setups;
mod sheet;
mod shelved;
mod sides;
mod sim_colours;
mod sim_tiles;
mod sim_view;
mod simulate_tool;
mod sketch_holes;
mod sketch_rows;
mod stage;
mod start_pick;
mod surface_fields;
mod surface_sorts;
mod surface_tool;
mod surfaces;
mod swept;
mod tab_fields;
mod table;
mod taken;
mod template_card;
mod template_tool;
mod templates;
mod tool_parts;
mod tool_table;
mod tools;
mod wall_fields;
mod window_rows;

use std::sync::Arc;

use qymcad_help::{SectionId, WorkbenchHelp};
use qymcad_phrase::{Key, MessageKey, Notice, Phrase, key};
use qymcad_tool::kit::{KitFault, bench_id, builtin};
use qymcad_tool::{
    ActOutcome, ActionCode, AddOnSwitch, BenchAsk, BenchHead, BenchKind, BenchView, CardKey, Claim, DeclaredCard,
    DeclaredPanel, IconId, IconRef, Lit, PanelCode, PanelSlot, PanelSpec, RegisterRefusal, Registrar, SectionUse,
    UiEvent, ViewLayout, ViewOver, WindowRoom, Workbench, WorkbenchId,
};

use crate::command::{BarCommand, CamGroup, action_row, offer};
use crate::kept::OwnSection;
use crate::menu::PlanMenu;
use crate::picked::{OnePicked, PlanPicked};
use crate::row_state::{RowsOf, RowsRead};

/// The code of the Machining: its workbench, its settings, its panels and its section of the document are kept under
/// it.
pub const CODE: &str = "machining";
/// The folder of the Machining's section of the help.
const HELP_SECTION: &str = "machining";
/// The code of the panel of the plan of work: the setups and their operations in the order they are cut.
const PLAN_PANEL: &str = "plan";
/// The code of the panel of the tools: the table of tools of the section.
const TOOLS_PANEL: &str = "tools";
/// The code of the command that opens the window of the libraries.
const KITS: &str = "kits";
/// The head of "Open libraries".
const KITS_HEAD: command::CommandHead = command::CommandHead {
    code: KITS,
    word: key!("cam-kits"),
    icon: IconId::MachiningKits,
    article: "machining/10-machines",
};
/// The code of the command that writes the programs of the active setup.
const WRITE: &str = "write";
/// The head of "Write programs".
const WRITE_HEAD: command::CommandHead = command::CommandHead {
    code: WRITE,
    word: key!("cam-write"),
    icon: IconId::MachiningProgram,
    article: "machining/04-program",
};
/// The place of the Machining's section in the contents of the help: after the Assembly's (4), the reading order.
const HELP_ORDER: u16 = 5;

/// The Machining workbench, as the program's list of built-in workbenches holds it.
#[derive(Debug)]
pub struct MachiningBench {
    id: WorkbenchId,
    help: SectionId,
    plan: PanelCode,
    tools: PanelCode,
    import: import_window::ImportWindow,
    libraries: library_window::LibraryWindow,
    programs: programs_window::ProgramsWindow,
    menu: PlanMenu,
    section: OwnSection,
}

impl MachiningBench {
    /// The marks of the setups shown, laid over the space `over` shows.
    fn marks_laid(&self, view: &BenchView<'_>, over: &ViewOver<'_>) -> Option<marks::SetupMarks> {
        marks::SetupMarks::lay(view, over, &self.section)
    }

    /// THE ROWS OF THE WINDOW `panel` - "Programs", the libraries or the import - off the section the document holds,
    /// or why it does not read; `None` for a panel of none of them.
    fn window_rows(&self, panel: &PanelCode, view: &BenchView<'_>) -> Option<Vec<qymcad_tool::UiRow>> {
        let ours = *panel == self.programs.panel || *panel == self.libraries.panel || *panel == self.import.panel;
        if !ours {
            return None;
        }
        let section = match self.section.held_in(view.doc) {
            Ok(section) => section,
            Err(refusal) => return Some(vec![qymcad_tool::UiRow::Say(Notice::of(&refusal))]),
        };
        let of = programs_window::WindowOf { section: &section, own: &self.section };
        Some(if *panel == self.programs.panel {
            self.programs.rows(view, of)
        } else if *panel == self.import.panel {
            self.import.rows(view, &section)
        } else {
            self.libraries.rows(view, of)
        })
    }

    /// The rows of the plan: the bar of a setup sheet kept waiting over the tree of the plan, its ticks as the view
    /// shows the setups and operations.
    fn plan_rows(&self, view: &BenchView<'_>) -> Vec<qymcad_tool::UiRow> {
        let mut rows: Vec<qymcad_tool::UiRow> = self.programs.sheet_bar(view).into_iter().collect();
        rows.extend(plan::rows(view, &self.id, &self.section));
        rows
    }

    /// What `event` asks of the windows and the rows of sketches - the libraries, the import, the programs - before
    /// the rows of the panels; `None` for an event of none of them.
    fn window_event(&self, event: &UiEvent, view: &BenchView<'_>) -> Option<Vec<BenchAsk>> {
        if let Some(asks) = self.libraries.event(event, view, &self.id) {
            return Some(asks);
        }
        let section = self.section.held_in(view.doc).ok()?;
        if let Some(ask) = sketch_rows::event(event, view, &section) {
            return Some(vec![ask]);
        }
        if let Some(asks) = self.import.event(event, view, &section) {
            return Some(asks);
        }
        self.programs.event(event, view, programs_window::WindowOf { section: &section, own: &self.section })
    }

    /// The workbench.
    ///
    /// # Errors
    ///
    /// A code of the workbench, of its panel or of its help section that is no code: a fault of this crate's own
    /// data, said rather than panicked on.
    pub fn new() -> Result<MachiningBench, KitFault> {
        let id = bench_id(CODE)?;
        let help = SectionId::new(HELP_SECTION).ok_or(KitFault::Section { name: HELP_SECTION })?;
        let plan = PanelCode::new(PLAN_PANEL)?;
        let tools = PanelCode::new(TOOLS_PANEL)?;
        let section = OwnSection::new()?;
        let import = import_window::ImportWindow::new(&id, &section)?;
        let libraries = library_window::LibraryWindow::new(&id)?;
        let programs = programs_window::ProgramsWindow::new(&id)?;
        let menu = PlanMenu::new(&id)?;
        Ok(MachiningBench { id, help, plan, tools, import, libraries, programs, menu, section })
    }

    /// Whose rows the plan shows.
    fn rows_of(&self) -> RowsOf<'_> {
        RowsOf { bench: &self.id, own: &self.section }
    }

    /// What of the plan is selected, when the section reads.
    fn picked(&self, view: &BenchView<'_>) -> PlanPicked {
        PlanPicked::of(view.selection.items(), &self.section)
    }

    /// WHAT OPENS THE WINDOW OF THE PROGRAMS on the one thing selected: the program of a setup, the file of an
    /// operation, a program over an old copy written as `old` says; `None` for nothing that is cut.
    fn picked_opened(&self, view: &BenchView<'_>, asked: program_writes::WriteAsked) -> Option<BenchAsk> {
        let on = match self.picked(view).one()? {
            OnePicked::Part(_) | OnePicked::Fixture(_) => return None,
            OnePicked::Setup(setup) => programs_window::OpenedOn::Setup(setup),
            OnePicked::Row(row) => programs_window::OpenedOn::Operation(menu::is_cut(row)?),
        };
        Some(self.programs_opened(view, on, asked))
    }

    /// WHAT WRITES THE SETUP SHEET of the one setup selected; `None` for anything else selected.
    fn picked_sheet(&self, view: &BenchView<'_>) -> Option<BenchAsk> {
        let OnePicked::Setup(setup) = self.picked(view).one()? else { return None };
        Some(match self.section.held_in(view.doc) {
            Ok(section) => self.programs.sheet_written(
                view,
                programs_window::WindowOf { section: &section, own: &self.section },
                setup,
            ),
            Err(refusal) => BenchAsk::Say(Notice::of(&refusal)),
        })
    }

    /// THE ROWS SELECTED KEPT AS A TEMPLATE of operations in the person's library of templates
    /// ([`templates::saved`]), or why not, said.
    fn template_saved(&self, view: &BenchView<'_>) -> BenchAsk {
        let section = match self.section.held_in(view.doc) {
            Ok(section) => section,
            Err(refusal) => return BenchAsk::Say(Notice::of(&refusal)),
        };
        let rows: Vec<_> = self.picked(view).rows_of(&section).iter().map(|row| row.id).collect();
        templates::saved(view, &section, &rows).unwrap_or_else(BenchAsk::Say)
    }

    /// The window of the programs opened on `on`.
    fn programs_opened(
        &self,
        view: &BenchView<'_>,
        on: programs_window::OpenedOn,
        asked: program_writes::WriteAsked,
    ) -> BenchAsk {
        match self.section.held_in(view.doc) {
            Ok(section) => self.programs.opened(view, &section, on, asked),
            Err(refusal) => BenchAsk::Say(Notice::of(&refusal)),
        }
    }

    /// What "Write programs" opens: the window of the programs, on the program of the active setup.
    fn active_opened(&self, view: &BenchView<'_>) -> BenchAsk {
        let section = match self.section.held_in(view.doc) {
            Ok(section) => section,
            Err(refusal) => return BenchAsk::Say(Notice::of(&refusal)),
        };
        match section.active_setup() {
            Some(active) => self.programs.opened(
                view,
                &section,
                programs_window::OpenedOn::Setup(active.id),
                program_writes::WriteAsked::default(),
            ),
            None => BenchAsk::Say(Notice::of(&section::told(&output::OutputSaid::EmptySetup))),
        }
    }

    /// Everything the Machining registers: its panels, its tools, the operations of its section of the document and
    /// its section of the help.
    fn contribute(&self, reg: &mut Registrar) -> Result<(), KitFault> {
        for step in cam_step::CamStep::ALL {
            reg.section_op(Arc::new(section::CamSectionOp::new(step, &self.section)?));
        }
        self.register_commands(reg)?;
        reg.panel(PanelSpec { key: self.plan.clone(), slot: PanelSlot::Left, title: builtin(key!("cam-plan-title")) });
        reg.panel(PanelSpec {
            key: self.tools.clone(),
            // in the place of the cards, after them: a second column on the left would narrow the view
            slot: PanelSlot::Cards,
            title: builtin(key!("cam-tools-title")),
        });
        reg.panel(PanelSpec {
            key: self.libraries.panel.clone(),
            slot: PanelSlot::Window(WindowRoom::Wide),
            title: builtin(key!("cam-kits-title")),
        });
        reg.panel(PanelSpec {
            key: self.programs.panel.clone(),
            slot: PanelSlot::Window(WindowRoom::Wide),
            title: builtin(key!("cam-programs-title")),
        });
        reg.panel(PanelSpec {
            key: self.import.panel.clone(),
            slot: PanelSlot::Window(WindowRoom::BesideView),
            title: builtin(key!("cam-import-title")),
        });
        reg.help(WorkbenchHelp {
            section: self.help.clone(),
            title: builtin(key!("help-section-machining")),
            order: HELP_ORDER,
        });
        Ok(())
    }

    /// The commands of the Machining in the order of its bar, those of a group together; a tool with its contract.
    fn register_commands(&self, reg: &mut Registrar) -> Result<(), KitFault> {
        let id = &self.id;
        let section = &self.section;
        offer(reg, machine_tool::MachineTool::new(id, section)?)?;
        reg.command(self.import.command()?);
        offer(reg, setup_tool::SetupTool::new(id, section)?)?;
        offer(reg, lay_tool::LayTool::new(id, section)?)?;
        offer(reg, manual_tool::ManualTool::new(id, section)?)?;
        offer(reg, fixture_tool::FixtureTool::new(id, section)?)?;
        offer(reg, pattern_tool::PatternTool::new(id, section)?)?;
        offer(reg, compare_tool::CompareTool::new(id, section)?)?;
        for sort in cut_tool::CutTool::SORTS {
            offer(reg, cut_tool::CutTool::new(id, section, sort)?)?;
        }
        for sort in engraves::LineSort::ALL {
            offer(reg, engrave_tool::EngraveTool::new(id, section, sort)?)?;
        }
        offer(reg, chamfer_tool::ChamferTool::new(id, section)?)?;
        for sort in surface_sorts::SurfaceSort::ALL {
            offer(reg, surface_tool::SurfaceTool::new(id, section, sort)?)?;
        }
        offer(reg, drill_tool::DrillTool::new(id, section)?)?;
        for sort in helicals::HelicalSort::ALL {
            offer(reg, helical_tool::HelicalTool::new(id, section, sort)?)?;
        }
        offer(reg, find_tool::FindTool::new(id, section)?)?;
        offer(reg, simulate_tool::SimulateTool::new(id, section)?)?;
        let write = BarCommand { head: WRITE_HEAD, hint: key!("cam-write-hint"), group: CamGroup::Output };
        reg.command(action_row(&self.id, &write)?);
        let open = BarCommand { head: KITS_HEAD, hint: key!("cam-kits-hint"), group: CamGroup::Library };
        reg.command(action_row(&self.id, &open)?);
        offer(reg, template_tool::TemplateTool::new(id, section)?)?;
        for command in menu::commands(&self.id)? {
            reg.command(command);
        }
        Ok(())
    }
}

/// What the person is warned of before a program of the Machining is run on a machine.
const CAUTION: Key = key!("cam-caution");

impl Workbench for MachiningBench {
    fn id(&self) -> WorkbenchId {
        self.id.clone()
    }

    /// An add-on, off until the person ticks it: a person who never machines never meets it.
    fn kind(&self) -> BenchKind {
        BenchKind::AddOn(AddOnSwitch { default: Lit::Off })
    }

    fn head(&self) -> BenchHead {
        BenchHead {
            name: builtin(key!("wb-machining")),
            icon: IconRef::Builtin(IconId::MachiningBench),
            help: self.help.clone(),
        }
    }

    fn caution(&self) -> Option<MessageKey> {
        Some(builtin(CAUTION))
    }

    fn register(&self, reg: &mut Registrar) -> Result<(), RegisterRefusal> {
        self.contribute(reg).map_err(|fault| RegisterRefusal { cause: Notice::of(&fault) })
    }

    /// Never taking the window by itself: the Machining is worked in when it is the add-on chosen on the path bar, and
    /// offered in every other context.
    fn claims(&self, view: &BenchView<'_>) -> Claim {
        if view.add_on.is_some_and(|chosen| *chosen == self.id) { Claim::Active } else { Claim::Available }
    }

    /// "Bring part in" brings in what is selected or opens its window, "Open libraries" opens its
    /// window, "Write programs" writes the active setup, the commands on what is selected write and copy it; every
    /// other command of the Machining takes a tool.
    fn act(&self, action: &ActionCode, view: &BenchView<'_>, _origin: &qymcad_tool::Origin) -> ActOutcome {
        let ask = match action.as_str() {
            import_window::BRING_IN => match self.section.held_in(view.doc) {
                Ok(section) => self.import.asked(view, &section),
                Err(refusal) => Some(BenchAsk::Say(Notice::of(&refusal))),
            },
            KITS => Some(self.libraries.opened()),
            WRITE => Some(self.active_opened(view)),
            menu::WRITE_PICKED => self.picked_opened(view, program_writes::WriteAsked::default()),
            menu::WRITE_COPIED => self.picked_opened(
                view,
                program_writes::WriteAsked { old: program_writes::Asked::Written, ..Default::default() },
            ),
            menu::WRITE_SHEET => self.picked_sheet(view),
            menu::SAVE_TEMPLATE => Some(self.template_saved(view)),
            menu::DUPLICATE => self.menu.duplicated(&self.picked(view)),
            _ => None,
        };
        ActOutcome { asks: ask.into_iter().collect() }
    }

    /// THE MACHINE COMES FIRST: entered with none ever chosen - not for the project, not by the person before - the
    /// Machining asks for it, its tool in hand; the parts are brought onto its table after.
    fn entered(&self, view: &BenchView<'_>) -> Vec<BenchAsk> {
        let Ok(section) = self.section.held_in(view.doc) else { return Vec::new() };
        let from = kit::KitFrom::of_view(view, &self.section);
        let known = kit::kit_now(&section, from, view.settings).is_some();
        if known { Vec::new() } else { machine_tool::taken().into_iter().collect() }
    }

    /// Why a command is too early: no part brought in, no setup made, no operation to write ([`stage::early`]); the
    /// programs of a picked setup or row refused when nothing of it is worked ([`stage::setup_unwritten`],
    /// [`stage::operation_unwritten`]); a section that does not read is said by every command but the one of the files
    /// of the machines.
    fn lacks(&self, command: &qymcad_value::Code, view: &BenchView<'_>) -> Option<qymcad_doc::Refusal> {
        if command.as_str() == KITS {
            return None;
        }
        let section = match self.section.held_in(view.doc) {
            Ok(section) => section,
            Err(refusal) => return Some(refusal),
        };
        let one = self.picked(view).one();
        let not_picked = || Some(section::told(&stage::StageSaid::NotPicked));
        match command.as_str() {
            menu::DUPLICATE => match one {
                Some(OnePicked::Setup(_) | OnePicked::Row(_)) => None,
                Some(OnePicked::Part(_) | OnePicked::Fixture(_)) | None => not_picked(),
            },
            menu::WRITE_PICKED | menu::WRITE_COPIED => match one {
                Some(OnePicked::Row(row)) => match menu::is_cut(row) {
                    Some(operation) => stage::operation_unwritten(&section, operation),
                    None => not_picked(),
                },
                Some(OnePicked::Setup(setup)) => stage::setup_unwritten(&section, setup),
                Some(OnePicked::Part(_) | OnePicked::Fixture(_)) | None => not_picked(),
            },
            other => stage::early(other, &section),
        }
    }

    /// The menu of what is selected in the plan ([`PlanMenu::over`]).
    fn view_menu(&self, view: &BenchView<'_>) -> Option<qymcad_tool::ViewMenu> {
        let section = self.section.held_in(view.doc).ok()?;
        let read = RowsRead::of(view, &self.rows_of(), &section);
        self.menu.over(&menu::MenuOver { section: &section, read, picked: &self.picked(view) })
    }

    /// The name of a setup, of an operation or the words of a manual step.
    fn laid_name(&self, item: qymcad_doc::LaidRef, view: &BenchView<'_>) -> Option<Phrase> {
        menu::name_shown(&*self.section.held_in(view.doc).ok()?, item)
    }

    fn laid_renamed(&self, named: &qymcad_tool::LaidNamed, view: &BenchView<'_>) -> Option<BenchAsk> {
        self.menu.renamed(&*self.section.held_in(view.doc).ok()?, named)
    }

    fn laid_deleted(&self, view: &BenchView<'_>) -> Vec<BenchAsk> {
        let Ok(section) = self.section.held_in(view.doc) else { return Vec::new() };
        self.menu.deleted(&section, &self.picked(view))
    }

    /// The Machining declares no card yet.
    fn card(&self, _card: &CardKey, _view: &BenchView<'_>) -> DeclaredCard {
        DeclaredCard { title: Phrase::new(key!("wb-machining")), rows: Vec::new() }
    }

    /// The plan of work: the parts brought in, each with its mark, or a word of what to do while there is none; the
    /// table of tools.
    fn panel(&self, panel: &PanelCode, view: &BenchView<'_>) -> DeclaredPanel {
        if *panel == self.plan {
            DeclaredPanel { rows: self.plan_rows(view) }
        } else if *panel == self.tools {
            DeclaredPanel { rows: tool_table::rows(view, &self.section) }
        } else {
            DeclaredPanel { rows: self.window_rows(panel, view).unwrap_or_default() }
        }
    }

    /// A setup sheet asked while its paths or pictures were drawn, written as they stand.
    fn ready(&self, view: &BenchView<'_>) -> Vec<BenchAsk> {
        if !self.programs.sheet_waits(view) {
            return Vec::new();
        }
        let Ok(section) = self.section.held_in(view.doc) else { return Vec::new() };
        self.programs.ready(view, programs_window::WindowOf { section: &section, own: &self.section })
    }

    /// The button of the row of a setup makes it the active one, a double click on a row of the plan reopens its tool,
    /// a row let go on another is carried there, the tick of a part, a setup, an operation or a folder shows or hides
    /// it in the view; the buttons of the card of a tool update it from its library or take it out of the table.
    fn ui_event(&self, event: &UiEvent, view: &BenchView<'_>) -> ActOutcome {
        if let Some(asks) = self.window_event(event, view) {
            return ActOutcome { asks };
        }
        let held = || self.section.held_in(view.doc).ok();
        let ask = match event {
            UiEvent::ListPressed(picked) => {
                held().and_then(|section| plan::setup_activated(&section, &self.id, picked))
            }
            UiEvent::Button(code) => tool_table::button_asked(&self.id, code),
            UiEvent::ListOpened(picked) => {
                // a row of another setup opened: that setup made the active one first, so its tool works over it
                // alone. Reported behaviour: the preview of an operation of another setup was drawn over the active one
                let hidden = held()
                    .map(|section| eyes::Hidden::of(view.eyes, &self.section, &section).activation(picked, &self.id));
                let asks = hidden.flatten().into_iter().chain(plan::record_opened(picked)).collect();
                return ActOutcome { asks };
            }
            UiEvent::ListTicked(picked) => {
                let Some(section) = held() else { return ActOutcome { asks: Vec::new() } };
                let asks = eyes::Hidden::of(view.eyes, &self.section, &section).ticked(picked, &self.id);
                return ActOutcome { asks };
            }
            UiEvent::ListCarried(carry) => held().and_then(|section| named::carried(&self.id, &section, carry)),
            UiEvent::ListPicked(_)
            | UiEvent::ListChosen(_)
            | UiEvent::ListCarriedOut(_)
            | UiEvent::ListDeleted(_)
            | UiEvent::ChoiceMade(_)
            | UiEvent::Toggled(_)
            | UiEvent::Renamed(_)
            | UiEvent::TextGiven(_)
            | UiEvent::FolderChosen(_) => None,
            UiEvent::Numbered(numbered) => tool_table::number_asked(&self.id, numbered),
        };
        ActOutcome { asks: ask.into_iter().collect() }
    }

    /// The CAD stands aside while the Machining is worked in: it shows what it lays itself.
    fn outlines(&self, view: &BenchView<'_>) -> qymcad_scene::HelperOutlines {
        let ours = self.claims(view) == Claim::Active;
        let cad = if ours { qymcad_scene::CadBodies::Aside } else { qymcad_scene::CadBodies::Shown };
        qymcad_scene::HelperOutlines { cad, ..qymcad_scene::HelperOutlines::default() }
    }

    /// The sketches of the parts brought in, standing on their copies while the CAD stands aside, so their curves are
    /// seen and picked by any operation; each hidden by its tick, as one an operation of the CAD is made of is.
    fn looks(&self, view: &BenchView<'_>) -> Vec<qymcad_scene::ItemLook> {
        if self.claims(view) != Claim::Active {
            return Vec::new();
        }
        self.section.held_in(view.doc).map(|section| sketch_rows::looks(view, &section)).unwrap_or_default()
    }

    /// The copies of the parts brought in and the table under them, in place of the CAD; nothing while the CAD is
    /// worked in.
    fn laid(&self, view: &BenchView<'_>) -> qymcad_tool::BenchLaid {
        if self.claims(view) == Claim::Active {
            laid::laid(view, &self.section)
        } else {
            qymcad_tool::BenchLaid::default()
        }
    }

    /// The stock and the zero of every setup, laid over the copies; nothing while the CAD stands.
    fn layouts(&self, view: &BenchView<'_>, over: &ViewOver<'_>) -> Vec<Arc<dyn ViewLayout>> {
        let laid = (self.claims(view) == Claim::Active).then(|| self.marks_laid(view, over)).flatten();
        laid.map(|laid| -> Arc<dyn ViewLayout> { Arc::new(laid) }).into_iter().collect()
    }

    /// A part brought in whose source changed in the CAD, or is gone from it; an engraving whose sketch changed.
    fn after_rebuild(&self, view: &BenchView<'_>, shapes: &dyn qymcad_tool::ShapeDoor) -> Vec<qymcad_tool::Watched> {
        plan::watched(view, &self.section, shapes)
    }

    /// The parts brought in, kept in the Machining's own section of the document.
    fn section(&self) -> SectionUse {
        SectionUse::Own(self.section.key().clone())
    }

    /// The parts brought in, the setups, the clamps, the programs made, the operations and the manual steps the section
    /// holds; none for bytes that do not read.
    fn section_records(&self, section: &qymcad_doc::Section) -> u32 {
        self.section.held(section).map_or(0, |held| {
            let records = held.parts().count() + held.setups().count() + held.fixtures().count();
            let count = records + held.programs().count() + held.rows().count();
            qymcad_value::count32(count)
        })
    }
}
