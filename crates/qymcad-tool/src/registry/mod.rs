//! The registry: what every workbench that is on contributes, gathered once and checked once. The one job owned here:
//! a workbench contributes only through the [`Registrar`] its `register` is handed, the registry is built from the
//! list of workbenches and the switches of the add-ons, and everything the bars, menus, search, keys, help, settings,
//! cards, panels and the harness show comes from it. An add-on switched off is never asked to register, so it leaves
//! nothing anywhere but its own switch.

mod build;
mod check;
mod shelves;

use std::collections::BTreeMap;
use std::fmt;
use std::sync::Arc;

use qymcad_doc::{DocView, FeatureCode};
use qymcad_help::WorkbenchHelp;
use qymcad_phrase::{MessageKey, Notice, Phrase, Said, Tone};
use qymcad_settings::hotkeys::ActionId;

pub use check::{KeyKind, SpecFault};
pub use shelves::{BuiltinHelp, WordsOf};

use crate::said::{self, HostSaid};
use crate::{
    ActDoor, ActOutcome, ActionCode, ArticleRef, BenchAsk, BenchHead, BenchKind, BenchView, BodyGrab, CardKey,
    CardSpec, CatalogueSource, CommandId, CommandRow, Commands, ContractGap, DeclaredCard, DeclaredPanel, GrabBy,
    IconSource, Lit, OpCode, Origin, PanelCode, PanelSpec, PathSwitchSpec, Pick, PressKey, ReopenTarget, Reopens,
    SectionCode, SectionOp, SettingsSectionSpec, StartKind, TakeRequest, Tool, ToolContract, ToolId, ToolTable,
    UiEvent, Workbench, WorkbenchId,
};

/// Why a workbench refused to register.
#[derive(Clone, Debug, PartialEq)]
pub struct RegisterRefusal {
    /// What it says.
    pub cause: Notice,
}

impl Said for RegisterRefusal {
    fn phrase(&self) -> Phrase {
        self.cause.phrase.clone()
    }

    fn tone(&self) -> Tone {
        self.cause.tone
    }
}

/// What a workbench is handed to register what it contributes. Everything is gathered and checked when the registry
/// is built; a contribution under another workbench's id is refused.
pub struct Registrar {
    bench: WorkbenchId,
    kind: BenchKind,
    found: Found,
}

/// What the registrar gathered.
#[derive(Default)]
struct Found {
    commands: Vec<CommandRow>,
    tools: Vec<Arc<dyn Tool>>,
    cards: Vec<CardSpec>,
    panels: Vec<PanelSpec>,
    path_switches: Vec<PathSwitchSpec>,
    help: Vec<WorkbenchHelp>,
    settings: Vec<SettingsSectionSpec>,
    words: Vec<CatalogueSource>,
    icons: Vec<IconSource>,
    contracts: Vec<ToolContract>,
    grabs: Vec<BodyGrab>,
    section_ops: Vec<Arc<dyn SectionOp>>,
    errors: Vec<RegistryError>,
}

impl Registrar {
    fn new(bench: WorkbenchId, kind: BenchKind) -> Registrar {
        Registrar { bench, kind, found: Found::default() }
    }

    /// The workbench registering.
    #[must_use]
    pub fn bench(&self) -> &WorkbenchId {
        &self.bench
    }

    fn foreign(&mut self, what: CodeKind, owner: &WorkbenchId, code: &str) -> bool {
        let foreign = *owner != self.bench;
        if foreign {
            self.found.errors.push(RegistryError::ForeignId { bench: self.bench.clone(), what, code: code.to_owned() });
        }
        foreign
    }

    /// A command.
    pub fn command(&mut self, row: CommandRow) {
        if !self.foreign(CodeKind::Command, &row.id.bench, row.id.command.as_str()) {
            self.found.commands.push(row);
        }
    }

    /// A tool.
    pub fn tool(&mut self, tool: Arc<dyn Tool>) {
        let id = tool.spec().id.clone();
        if !self.foreign(CodeKind::Tool, &id.bench, id.tool.as_str()) {
            self.found.tools.push(tool);
        }
    }

    /// A card of the properties.
    pub fn card(&mut self, card: CardSpec) {
        self.found.cards.push(card);
    }

    /// A panel.
    pub fn panel(&mut self, panel: PanelSpec) {
        self.found.panels.push(panel);
    }

    /// A switch of the path bar.
    pub fn path_switch(&mut self, switch: PathSwitchSpec) {
        self.found.path_switches.push(switch);
    }

    /// A section of the help.
    pub fn help(&mut self, section: WorkbenchHelp) {
        self.found.help.push(section);
    }

    /// A section of the settings window.
    pub fn settings(&mut self, section: SettingsSectionSpec) {
        self.found.settings.push(section);
    }

    /// The words a plugin brings.
    pub fn words(&mut self, catalogue: CatalogueSource) {
        self.found.words.push(catalogue);
    }

    /// The icons a plugin brings.
    pub fn icons(&mut self, icons: IconSource) {
        self.found.icons.push(icons);
    }

    /// The tool a click or a drag on a thing of the view takes in this workbench with nothing in hand.
    pub fn grab(&mut self, grab: BodyGrab) {
        let tool = grab.tool.tool.clone();
        if !self.foreign(CodeKind::Tool, &tool.bench, tool.tool.as_str()) {
            self.found.grabs.push(grab);
        }
    }

    /// The contract of one of its tools.
    pub fn contract(&mut self, contract: ToolContract) {
        let id = contract.tool.clone();
        if !self.foreign(CodeKind::Contract, &id.bench, id.tool.as_str()) {
            self.found.contracts.push(contract);
        }
    }

    /// An operation on the add-on's own section; refused for a CAD workbench, which keeps no section.
    pub fn section_op(&mut self, op: Arc<dyn SectionOp>) {
        match self.kind {
            BenchKind::AddOn(_) => self.found.section_ops.push(op),
            BenchKind::Cad => self.found.errors.push(RegistryError::SectionOnCad { bench: self.bench.clone() }),
        }
    }
}

/// An add-on as its switch shows it in the settings: all that is known of one switched off.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AddOnRow {
    /// The add-on.
    pub id: WorkbenchId,
    /// Its name, icon and help section.
    pub head: BenchHead,
    /// What the person is warned of before it is trusted ([`crate::Workbench::caution`]).
    pub caution: Option<MessageKey>,
    /// Its switch.
    pub lit: Lit,
}

/// Whether the help holds an article.
pub trait ArticleShelf {
    /// Whether it holds `article`.
    fn has(&self, article: &ArticleRef) -> bool;
}

/// Whether the catalogue holds the words of a key.
pub trait WordShelf {
    /// Whether it holds `key` in English, the catalogue every language falls back to.
    fn has(&self, key: &MessageKey) -> bool;
}

/// What the registry checks names against.
#[derive(Clone, Copy)]
pub struct Shelves<'a> {
    /// The help.
    pub articles: &'a dyn ArticleShelf,
    /// The catalogue.
    pub words: &'a dyn WordShelf,
}

/// A contribution and the workbench it came from.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Owned<T> {
    /// The workbench.
    pub bench: WorkbenchId,
    /// What it contributed.
    pub item: T,
}

/// The kind of a code the registry checks.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum CodeKind {
    /// A workbench.
    Bench,
    /// A tool.
    Tool,
    /// A command.
    Command,
    /// An action of the keys.
    Action,
    /// A card.
    Card,
    /// A panel.
    Panel,
    /// A switch of the path bar.
    PathSwitch,
    /// A section of the document.
    Section,
    /// An operation on a section.
    SectionOp,
    /// A contract.
    Contract,
}

/// Who names a help article.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ArticleUser {
    /// A command.
    Command(CommandId),
    /// The head of a tool.
    Tool(ToolId),
}

/// Why the registry cannot be built as the workbenches registered.
#[derive(Clone, Debug, PartialEq)]
pub enum RegistryError {
    /// A workbench refused to register.
    Refused {
        /// The workbench.
        bench: WorkbenchId,
        /// Why.
        refusal: RegisterRefusal,
    },
    /// A tool's spec holds a fault.
    BadSpec {
        /// The tool.
        tool: ToolId,
        /// The fault.
        fault: SpecFault,
    },
    /// A code registered twice.
    Duplicate {
        /// What kind of code.
        what: CodeKind,
        /// The code.
        code: String,
    },
    /// A contribution registered under another workbench's id.
    ForeignId {
        /// The workbench registering.
        bench: WorkbenchId,
        /// What kind of contribution.
        what: CodeKind,
        /// Its code.
        code: String,
    },
    /// Two tools reopen one kind of record.
    TwoReopeners {
        /// The kind.
        kind: Reopens,
        /// The tools.
        tools: Vec<ToolId>,
    },
    /// A command takes a tool the registry does not hold.
    UnknownTool {
        /// The command.
        command: CommandId,
        /// The tool.
        tool: ToolId,
    },
    /// A help article named and not in the help.
    MissingArticle {
        /// The article.
        article: ArticleRef,
        /// Who names it.
        by: ArticleUser,
    },
    /// A catalogue key shown and with no English words.
    MissingWord {
        /// The key.
        key: MessageKey,
    },
    /// A command whose keys act outside its workbench's area.
    ActionOutsideArea {
        /// The command.
        command: CommandId,
        /// Its action.
        action: ActionId,
    },
    /// A CAD workbench with a section of its own or an operation on one.
    SectionOnCad {
        /// The workbench.
        bench: WorkbenchId,
    },
    /// A contract of a tool the registry does not hold.
    ContractOfNoTool {
        /// The tool.
        tool: ToolId,
    },
    /// A contract that lacks something or says something against its tool's spec.
    ContractGap {
        /// The tool.
        tool: ToolId,
        /// The gap.
        gap: ContractGap,
    },
    /// A grab of a tool the registry does not hold.
    GrabOfNoTool {
        /// The workbench.
        bench: WorkbenchId,
        /// The tool.
        tool: ToolId,
    },
    /// A workbench that names two tools for one press of one kind of thing.
    TwoGrabs {
        /// The workbench.
        bench: WorkbenchId,
        /// The press.
        by: GrabBy,
    },
    /// A command presses a button no tool of its workbench declares.
    UnknownPress {
        /// The command.
        command: CommandId,
        /// The button.
        press: PressKey,
    },
    /// A contract whose node downstream is laid by a tool the registry does not hold.
    DownstreamOfNoTool {
        /// The tool of the contract.
        tool: ToolId,
        /// The tool that lays the node downstream.
        downstream: ToolId,
    },
}

/// Everything the workbenches that are on contribute.
pub struct Registry {
    benches: Vec<Arc<dyn Workbench>>,
    add_ons: Vec<AddOnRow>,
    commands: Commands,
    tools: Arc<ToolTable>,
    reopeners: BTreeMap<Reopens, ToolId>,
    cards: Vec<Owned<CardSpec>>,
    panels: Vec<Owned<PanelSpec>>,
    path_switches: Vec<Owned<PathSwitchSpec>>,
    help: Vec<WorkbenchHelp>,
    settings: Vec<Owned<SettingsSectionSpec>>,
    words: Vec<CatalogueSource>,
    icons: Vec<IconSource>,
    contracts: Vec<ToolContract>,
    grabs: Vec<Owned<BodyGrab>>,
    sections: Vec<Owned<SectionCode>>,
    section_ops: Vec<Owned<Arc<dyn SectionOp>>>,
}

impl fmt::Debug for Registry {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let benches: Vec<WorkbenchId> = self.benches.iter().map(|b| b.id()).collect();
        formatter
            .debug_struct("Registry")
            .field("benches", &benches)
            .field("tools", &self.tools)
            .finish_non_exhaustive()
    }
}

impl Registry {
    /// The registry of `benches`, in the order given (the order decides which workbench is active when several claim
    /// a context): every CAD workbench and every add-on whose switch is on registers; the contributions are checked
    /// against each other, against the help and against the catalogue.
    ///
    /// # Errors
    ///
    /// Every [`RegistryError`] found, all at once.
    pub fn build(
        benches: &[Arc<dyn Workbench>],
        switches: &qymcad_settings::AddOnStates,
        shelves: &Shelves<'_>,
    ) -> Result<Registry, Vec<RegistryError>> {
        build::build(benches, switches, shelves)
    }

    /// The workbenches that are on, in the program's order.
    pub fn benches(&self) -> impl Iterator<Item = &Arc<dyn Workbench>> {
        self.benches.iter()
    }

    /// Every add-on, on or off, as its switch shows it.
    #[must_use]
    pub fn add_ons(&self) -> &[AddOnRow] {
        &self.add_ons
    }

    /// The workbench worked in: the first, in the program's order, that claims the context; `None` when none does.
    /// Derived once per frame, never stored.
    #[must_use]
    pub fn active(&self, view: &BenchView<'_>) -> Option<WorkbenchId> {
        self.benches.iter().find(|bench| bench.claims(view) == crate::Claim::Active).map(|bench| bench.id())
    }

    /// The tool that reopens a record: the tool of the record's own choice when one reopens it (the cylinder tool a
    /// cylinder node), else the tool of its kind ([`Reopens::of`]).
    #[must_use]
    pub fn reopener(&self, target: &ReopenTarget, doc: &DocView<'_>) -> Option<&ToolId> {
        Reopens::of(target, doc).iter().find_map(|kind| self.reopeners.get(kind))
    }

    /// Every press of the view a workbench registered with the tool it takes: a tool no command row takes (the drag of
    /// the geometry of a sketch, the drag of a dimension's label) is in hand by one of these.
    pub fn grabs(&self) -> impl Iterator<Item = &Owned<BodyGrab>> {
        self.grabs.iter()
    }

    /// The take of the tool a press on `pick`, on a thing standing as `stands` in the scene
    /// ([`qymcad_scene::Standing`]), takes in the workbench `bench` with nothing in hand (a body clicked takes the
    /// gizmo, a body dragged the drag), started on the press. `None` when the workbench takes no tool by that press on
    /// that thing: the press selects.
    #[must_use]
    pub fn grab(
        &self,
        bench: &WorkbenchId,
        by: GrabBy,
        pick: &Pick,
        stands: qymcad_scene::Standing,
    ) -> Option<TakeRequest> {
        let grab = self.grabs.iter().find(|g| g.bench == *bench && g.item.by == by && g.item.takes(pick, stands))?;
        let run = &grab.item.tool;
        Some(TakeRequest {
            tool: run.tool.clone(),
            preset: run.preset.clone(),
            start: StartKind::Grabbed(Box::new(crate::GrabStart { pick: *pick, hands: grab.item.hands })),
            origin: Origin::Grab(by),
        })
    }

    /// The request that reopens a record: the one door of the tree's double click, its menu's Edit, the properties'
    /// Edit, a glyph and a double click on a sketch item.
    #[must_use]
    pub fn reopen(&self, target: &ReopenTarget, doc: &DocView<'_>, origin: Origin) -> Option<TakeRequest> {
        let tool = self.reopener(target, doc)?.clone();
        Some(TakeRequest { tool, preset: None, start: StartKind::Reopen(*target), origin })
    }

    /// The request that opens the tool of a record with its values as a new operation: the paste of a node copied
    /// ([`StartKind::Again`]), by the tool that reopens it.
    #[must_use]
    pub fn again(&self, target: &ReopenTarget, doc: &DocView<'_>, origin: Origin) -> Option<TakeRequest> {
        let tool = self.reopener(target, doc)?.clone();
        Some(TakeRequest { tool, preset: None, start: StartKind::Again(*target), origin })
    }

    /// The kinds of node no tool reopens, the sketch left out (a sketch is entered, not reopened): a kind is reopened
    /// by a tool of its kind, or by a tool for each of its choices (each shape of a primitive). The contract of the
    /// registry wants this empty.
    #[must_use]
    pub fn nodes_without_reopener(&self) -> Vec<FeatureCode> {
        let covered = |code: FeatureCode| {
            let choices = Reopens::choices_of(code);
            self.reopeners.contains_key(&Reopens::Node(code))
                || (!choices.is_empty() && choices.iter().all(|kind| self.reopeners.contains_key(kind)))
        };
        FeatureCode::ALL.into_iter().filter(|code| *code != FeatureCode::Sketch && !covered(*code)).collect()
    }

    /// The tools with no contract: the contract of the registry wants this empty.
    #[must_use]
    pub fn tools_without_contract(&self) -> Vec<ToolId> {
        self.tools
            .iter()
            .map(|tool| tool.spec().id.clone())
            .filter(|id| !self.contracts.iter().any(|c| c.tool == *id))
            .collect()
    }

    /// The commands.
    #[must_use]
    pub fn commands(&self) -> &Commands {
        &self.commands
    }

    /// The tools, for the host.
    #[must_use]
    pub fn tools(&self) -> Arc<ToolTable> {
        Arc::clone(&self.tools)
    }

    /// The cards.
    #[must_use]
    pub fn cards(&self) -> &[Owned<CardSpec>] {
        &self.cards
    }

    /// The panels.
    #[must_use]
    pub fn panels(&self) -> &[Owned<PanelSpec>] {
        &self.panels
    }

    /// The switches of the path bar.
    #[must_use]
    pub fn path_switches(&self) -> &[Owned<PathSwitchSpec>] {
        &self.path_switches
    }

    /// The switches workbench `bench` holds on its bar with nothing in hand ([`crate::SwitchShown::RestBar`]).
    pub fn rest_switches(&self, bench: &WorkbenchId) -> impl Iterator<Item = &PathSwitchSpec> {
        let bench = bench.clone();
        self.path_switches
            .iter()
            .filter(move |owned| owned.bench == bench && owned.item.shown == crate::SwitchShown::RestBar)
            .map(|owned| &owned.item)
    }

    /// The switches a chip of `switch` set on the path bar sets: itself, or for a switch shared by its key
    /// ([`crate::SwitchHeld::Shared`]) the same key of every workbench that declares it.
    #[must_use]
    pub fn held_as(&self, switch: &crate::PathSwitchRef) -> Vec<crate::PathSwitchRef> {
        let declared = self.path_switches.iter().find(|o| o.bench == switch.bench && o.item.key == switch.key);
        match declared.map(|owned| &owned.item.held) {
            Some(crate::SwitchHeld::Shared { default: _ }) => self
                .path_switches
                .iter()
                .filter(|owned| owned.item.key == switch.key)
                .map(|owned| crate::PathSwitchRef { bench: owned.bench.clone(), key: switch.key.clone() })
                .collect(),
            Some(crate::SwitchHeld::Bar { default: _ } | crate::SwitchHeld::Setting { field: _ }) | None => {
                vec![switch.clone()]
            }
        }
    }

    /// The sections of the help: the help shows these and nothing else.
    #[must_use]
    pub fn help(&self) -> &[WorkbenchHelp] {
        &self.help
    }

    /// The sections of the settings window.
    #[must_use]
    pub fn settings(&self) -> &[Owned<SettingsSectionSpec>] {
        &self.settings
    }

    /// The words of plugins.
    #[must_use]
    pub fn words(&self) -> &[CatalogueSource] {
        &self.words
    }

    /// The icons of plugins.
    #[must_use]
    pub fn icons(&self) -> &[IconSource] {
        &self.icons
    }

    /// The contracts of the tools.
    #[must_use]
    pub fn contracts(&self) -> &[ToolContract] {
        &self.contracts
    }

    /// The code of the section the add-on `bench` keeps, when it is on and keeps one.
    #[must_use]
    pub fn section_of(&self, bench: &WorkbenchId) -> Option<&SectionCode> {
        self.sections.iter().find(|s| s.bench == *bench).map(|s| &s.item)
    }

    /// An operation of an add-on on its section.
    #[must_use]
    pub fn section_op(&self, bench: &WorkbenchId, op: &OpCode) -> Option<&dyn SectionOp> {
        self.section_ops.iter().find(|s| s.bench == *bench && s.item.head().op == *op).map(|s| s.item.as_ref())
    }

    /// WHAT STANDS AFTER A REBUILD for every workbench that is on ([`crate::Workbench::after_rebuild`]), each under its
    /// workbench, in the program's order.
    #[must_use]
    pub fn standing(&self, view: &BenchView<'_>, shapes: &dyn crate::ShapeDoor) -> Vec<Owned<crate::Watched>> {
        self.benches
            .iter()
            .flat_map(|bench| {
                let id = bench.id();
                bench.after_rebuild(view, shapes).into_iter().map(move |item| Owned { bench: id.clone(), item })
            })
            .collect()
    }

    /// The content of a card.
    #[must_use]
    pub fn card(&self, bench: &WorkbenchId, card: &CardKey, view: &BenchView<'_>) -> Option<DeclaredCard> {
        self.bench(bench).map(|b| b.card(card, view))
    }

    /// The card a workbench shows for a record of its own picked outside its work ([`Workbench::record_card`]), with
    /// the workbench its events go back to; the first workbench that has one.
    #[must_use]
    pub fn record_card(&self, record: qymcad_doc::AnyId, view: &BenchView<'_>) -> Option<Owned<DeclaredCard>> {
        self.benches
            .iter()
            .find_map(|bench| bench.record_card(record, view).map(|item| Owned { bench: bench.id(), item }))
    }

    /// The content of a panel.
    #[must_use]
    pub fn panel(&self, bench: &WorkbenchId, panel: &PanelCode, view: &BenchView<'_>) -> Option<DeclaredPanel> {
        self.bench(bench).map(|b| b.panel(panel, view))
    }

    /// An event of a declared row, to the workbench that declared it.
    #[must_use]
    pub fn ui_event(&self, bench: &WorkbenchId, event: &UiEvent, view: &BenchView<'_>) -> ActOutcome {
        match self.bench(bench) {
            Some(bench) => bench.ui_event(event, view),
            None => off(),
        }
    }

    /// THE LOOKS EVERY WORKBENCH ASKS of the scene where the person stands ([`Workbench::looks`]), in the order the
    /// workbenches were registered.
    #[must_use]
    pub fn looks(&self, view: &BenchView<'_>) -> Vec<qymcad_scene::ItemLook> {
        self.benches.iter().flat_map(|bench| bench.looks(view)).collect()
    }

    /// How a tool waiting for a face takes one: through the near faces when any workbench asks it where the person
    /// stands ([`crate::Workbench::faces_seen`]).
    #[must_use]
    pub fn faces_seen(&self, view: &BenchView<'_>, key: crate::KeyHeld) -> qymcad_pick::space::FacesSeen {
        let through =
            self.benches.iter().any(|bench| bench.faces_seen(view, key) == qymcad_pick::space::FacesSeen::Through);
        if through { qymcad_pick::space::FacesSeen::Through } else { qymcad_pick::space::FacesSeen::Front }
    }

    /// Whether the helper geometry stands: each kind hidden when any workbench hides it where the person stands
    /// ([`crate::Workbench::outlines`]).
    #[must_use]
    pub fn outlines(&self, view: &BenchView<'_>) -> qymcad_scene::HelperOutlines {
        let asked: Vec<qymcad_scene::HelperOutlines> = self.benches.iter().map(|bench| bench.outlines(view)).collect();
        let kind = |of: fn(&qymcad_scene::HelperOutlines) -> qymcad_scene::Outlines| {
            if asked.iter().any(|one| of(one) == qymcad_scene::Outlines::OnlyInHand) {
                qymcad_scene::Outlines::OnlyInHand
            } else {
                qymcad_scene::Outlines::Shown
            }
        };
        let cad = if asked.iter().any(|one| one.cad == qymcad_scene::CadBodies::Aside) {
            qymcad_scene::CadBodies::Aside
        } else {
            qymcad_scene::CadBodies::Shown
        };
        qymcad_scene::HelperOutlines { sketches: kind(|one| one.sketches), datums: kind(|one| one.datums), cad }
    }

    /// What every workbench lays in the view where the person stands ([`crate::Workbench::laid`]), each its own: a
    /// plate is laid under the shapes of the workbench that asks it, and one may name its records with nothing drawn.
    #[must_use]
    pub fn laid(&self, view: &BenchView<'_>) -> Vec<crate::BenchLaid> {
        self.benches.iter().map(|bench| bench.laid(view)).filter(|laid| *laid != crate::BenchLaid::default()).collect()
    }

    /// HOW MANY RECORDS THE SECTION `section` OF THE CODE `code` HOLDS, read by the add-on that keeps it
    /// ([`crate::Workbench::section_records`]); none when no add-on keeps it.
    #[must_use]
    pub fn section_records(&self, code: &SectionCode, section: &qymcad_doc::Section) -> u32 {
        self.benches
            .iter()
            .find(|bench| matches!(bench.section(), crate::SectionUse::Own(own) if own == *code))
            .map_or(0, |bench| bench.section_records(section))
    }

    /// The layouts every workbench lays over the view where the person stands ([`crate::Workbench::layouts`]).
    #[must_use]
    pub fn layouts(&self, view: &BenchView<'_>, over: &crate::ViewOver<'_>) -> Vec<Arc<dyn crate::ViewLayout>> {
        self.benches.iter().flat_map(|bench| bench.layouts(view, over)).collect()
    }

    /// The bar of workbench `bench` with nothing in hand ([`Workbench::rest_bar`]).
    #[must_use]
    pub fn rest_bar(&self, bench: &WorkbenchId) -> Option<crate::RestBar> {
        self.bench(bench).and_then(|b| b.rest_bar())
    }

    /// What the bars of workbench `bench` tell beside their ends ([`Workbench::bar_tells`]).
    #[must_use]
    pub fn bar_tells(&self, bench: &WorkbenchId) -> crate::BarTells {
        self.bench(bench).map_or(crate::BarTells::Nothing, |b| b.bar_tells())
    }

    /// The menu of the view workbench `bench` lays out where `view` says ([`Workbench::view_menu`]).
    #[must_use]
    pub fn view_menu(&self, bench: &WorkbenchId, view: &BenchView<'_>) -> Option<crate::ViewMenu> {
        self.bench(bench).and_then(|b| b.view_menu(view))
    }

    /// The name of a record of the workbench `bench` ([`Workbench::laid_name`]).
    #[must_use]
    pub fn laid_name(&self, bench: &WorkbenchId, item: qymcad_doc::LaidRef, view: &BenchView<'_>) -> Option<Phrase> {
        self.bench(bench)?.laid_name(item, view)
    }

    /// What a name typed over that of a record of the workbench `bench` asks ([`Workbench::laid_renamed`]).
    #[must_use]
    pub fn laid_renamed(
        &self,
        bench: &WorkbenchId,
        named: &crate::LaidNamed,
        view: &BenchView<'_>,
    ) -> Option<BenchAsk> {
        self.bench(bench)?.laid_renamed(named, view)
    }

    /// What the general delete asks of the records of the workbench `bench` selected ([`Workbench::laid_deleted`]).
    #[must_use]
    pub fn laid_deleted(&self, bench: &WorkbenchId, view: &BenchView<'_>) -> Vec<BenchAsk> {
        self.bench(bench).map_or_else(Vec::new, |owned| owned.laid_deleted(view))
    }

    /// Whether a bare press of the left button on `hit`, nothing in hand, takes it to drag while `bench` is worked in
    /// ([`Workbench::press_takes`]); a workbench not registered takes everything.
    #[must_use]
    pub fn press_takes(&self, bench: &WorkbenchId, hit: &qymcad_pick::Hit, view: &BenchView<'_>) -> bool {
        self.bench(bench).is_none_or(|b| b.press_takes(hit, view))
    }

    /// The words of a click on `hit` that makes `change` of the selection, nothing in hand, while `bench` is worked in
    /// ([`Workbench::picked_said`]).
    #[must_use]
    pub fn picked_said(
        &self,
        bench: &WorkbenchId,
        hit: &qymcad_pick::Hit,
        change: &qymcad_select::SelectionChange,
        view: &BenchView<'_>,
    ) -> Option<Notice> {
        self.bench(bench).and_then(|b| b.picked_said(hit, change, view))
    }

    /// Whose words stand on the plate as the hint of a tool of `bench` in hand ([`Workbench::tool_hint`]); the row's
    /// for a workbench not registered.
    #[must_use]
    pub fn tool_hint(&self, bench: &WorkbenchId) -> crate::ToolHint {
        self.bench(bench).map_or(crate::ToolHint::Row, |b| b.tool_hint())
    }

    /// What the status line shows beside what was said while `bench` is worked in ([`Workbench::status_words`]).
    #[must_use]
    pub fn status_words(&self, bench: &WorkbenchId, view: &BenchView<'_>) -> Option<crate::TintedRow> {
        self.bench(bench).and_then(|b| b.status_words(view))
    }

    /// How defined the points of the sketch open are while `bench` is worked in ([`Workbench::open_freedom`]).
    #[must_use]
    pub fn open_freedom(&self, bench: &WorkbenchId, view: &BenchView<'_>) -> Option<crate::OpenFreedom> {
        self.bench(bench).and_then(|b| b.open_freedom(view))
    }

    fn bench(&self, id: &WorkbenchId) -> Option<&Arc<dyn Workbench>> {
        self.benches.iter().find(|b| b.id() == *id)
    }
}

/// What an ask of a workbench that is not on answers.
fn off() -> ActOutcome {
    ActOutcome { asks: vec![BenchAsk::Say(said::notice(&HostSaid::BenchOff))] }
}

impl ActDoor for Registry {
    fn act(&self, bench: &WorkbenchId, action: &ActionCode, view: &BenchView<'_>, origin: &Origin) -> ActOutcome {
        match self.bench(bench) {
            Some(bench) => bench.act(action, view, origin),
            None => off(),
        }
    }

    fn lacks(&self, command: &CommandId, view: &BenchView<'_>) -> Option<qymcad_doc::Refusal> {
        self.bench(&command.bench)?.lacks(&command.command, view)
    }
}
