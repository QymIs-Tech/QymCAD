//! The tool "Machine": the machine and the controller the whole project is written for, chosen before a part is brought
//! in - the table of the machine stands in the view at once - and changed at any time as one step. It picks nothing:
//! its two lists stand on its bar, read off the shelf. What Enter chose is remembered, so the next project starts on
//! the same machine and the tool is not asked for again. The one job owned here: the tool, its spec, its command and
//! its contract, and the row of the plan that opens it; what it makes is a request on the Machining's section, the kit
//! read by [`crate::kit`].

use qymcad_cam::{CamOp, CamRefusal, CamSection, KitHeld, RecordOp};
use qymcad_doc::Refusal;
use qymcad_home::{ResourceId, ResourceKind};
use qymcad_notice::Notice;
use qymcad_phrase::{Arg, DisplayName, Phrase, key};
use qymcad_post::Machine;
use qymcad_scene::PlateFramed;
use qymcad_tool::kit::{KitFault, builtin};
use qymcad_tool::{
    After, AfterApply, Back, BenchAsk, BenchView, BoxLayout, BoxPlace, ChoiceKey, CommandRow, ContextCase, ContextKind,
    ContractPoint, Derived, Draft, Ends, Flow, Follow, FrameHooks, HitAnswer, IconId, IconRef, ListItem, ListPicked,
    LiveChoice, LiveChoices, Made, ModeCase, ModeIs, ModeKey, ModeOutcome, OpCode, Outcome, Pick, PressAnswer,
    PressKey, PreviewKind, Product, ProductKind, ProductSet, Remember, ReopenTarget, RowCode, SectionOutcome,
    SectionRequest, ShelfDoor, Skip, SkipWhy, TakenBy, Tool, ToolContract, ToolId, ToolRead, ToolSpec, ToolStart,
    ToolState, WorkbenchId, usual,
};

use crate::cam_step::CamStep;
use crate::command::{BarCommand, CamGroup, CommandHead, bar_row};
use crate::kept::OwnSection;
use crate::kit::{
    CONTROLLER, KitFrom, KitNow, KitPicked, MACHINE, NO_MACHINE, USUAL, controller_picked, held_by, kit_asked, kit_key,
    kit_now, machine_picked, shelf_item,
};
use crate::named::PLAN;
use crate::table::{Stood, Under, drawn_by, past, stand_of};
use crate::tool_parts::FirstChoice;

/// The code of the tool and of its command.
pub(crate) const TOOL: &str = "machine";
/// The head of its command.
pub(crate) const HEAD: CommandHead = CommandHead {
    code: TOOL,
    word: key!("cam-machine-tool"),
    icon: IconId::MachiningMachine,
    article: "machining/00-machine",
};

/// No machine, first in the group "Machine".
const NO_MACHINE_CHOICE: FirstChoice = FirstChoice { code: NO_MACHINE, word: key!("cam-machine-none") };
/// The built-in router of any size: the machine of the shelf the contract chooses.
const ROUTER: &str = "generic-router";
/// The usual controller, first in the group "Controller".
const USUAL_CHOICE: FirstChoice = FirstChoice { code: USUAL, word: key!("cam-controller-usual") };

/// THE ID OF THE TOOL: what it remembers is kept under it.
///
/// # Errors
///
/// A code of it is no code: a fault of this crate's own data.
pub(crate) fn id() -> Result<ToolId, KitFault> {
    crate::command::tool_id(TOOL)
}

/// What asks for the tool taken afresh.
pub(crate) fn taken() -> Option<BenchAsk> {
    crate::command::taken(TOOL)
}

/// The tool.
pub(crate) struct MachineTool {
    spec: ToolSpec,
    bench: WorkbenchId,
    machine: ModeKey,
    controller: ModeKey,
    choose: OpCode,
    section: OwnSection,
}

/// A group of the bar listing a kind of the shelf.
#[derive(Clone)]
struct ShelfGroup<'a> {
    /// The group.
    group: &'a ModeKey,
    /// The kind of the shelf.
    kind: ResourceKind,
    /// The choice listed before the shelf.
    first: Option<LiveChoice>,
    /// The thing of the shelf the first choice stands for, listed once.
    stands_for: Option<ResourceId>,
    /// The name of the one chosen now, for one the shelf does not hold.
    copied: Option<DisplayName>,
}

/// The machine and the controller chosen on the bar, read off the shelf or the copy the project keeps.
struct Chosen<'a> {
    /// The machine read.
    machine: Option<&'a Machine>,
    /// The name of the machine chosen: as its file names it, else its id.
    machine_named: Option<DisplayName>,
    /// The name of the controller chosen: as its file names it, else its id.
    controller_named: Option<DisplayName>,
}

/// THE RESOURCES OF THE KIND OF `at` ON THE SHELF as the choices of its group, after the first: each by its key
/// ([`kit_key`]), named as its author named it; the one chosen now listed by its key when the shelf holds it no more,
/// under the name its copy tells, else its id, so the bar shows what the project is written for.
fn shelf_choices(at: ShelfGroup<'_>, state: &ToolState, shelves: &dyn ShelfDoor) -> LiveChoices {
    let listed = shelves
        .items(at.kind)
        .iter()
        .filter(|item| at.stands_for.as_ref() != Some(&item.id))
        .filter_map(|item| Some(LiveChoice { key: kit_key(&item.id)?, name: item.name.clone() }));
    let choices = at.first.into_iter().chain(listed).collect();
    let chosen = state.choice(at.group).map(|key| match at.copied {
        Some(name) => LiveChoice { key: key.clone(), name },
        None => LiveChoice::coded(key),
    });
    LiveChoices::keeping(at.group.clone(), choices, chosen)
}

impl MachineTool {
    /// The tool of the workbench `bench`.
    ///
    /// # Errors
    ///
    /// A code of the tool, its groups or its operation is no code: a fault of this crate's own data.
    pub(crate) fn new(bench: &WorkbenchId, section: &OwnSection) -> Result<MachineTool, KitFault> {
        let machine = ModeKey::new(MACHINE)?;
        let controller = ModeKey::new(CONTROLLER)?;
        let choose = OpCode::new(CamStep::ChooseKit.code())?;
        let spec = ToolSpec {
            id: qymcad_tool::kit::tool_id(bench, TOOL)?,
            head: HEAD.tool_head()?,
            flow: Flow::Command,
            modes: vec![
                // the spec holds the first choice of each, the take lists those of the shelf after it
                NO_MACHINE_CHOICE.group(&machine, key!("cam-machine-group"))?,
                USUAL_CHOICE.group(&controller, key!("cam-controller-group"))?,
            ],
            switches: Vec::new(),
            presses: Vec::new(),
            slots: Vec::new(),
            fields: Vec::new(),
            handles: Vec::new(),
            ends: Ends::ApplyCancel,
            after_apply: AfterApply::PutDown,
            // the machine the project is written for already chosen again makes no step
            product: ProductKind::Several(ProductSet::of(vec![
                ProductKind::Section(choose.clone()),
                ProductKind::Nothing,
            ])?),
            reopens: Vec::new(),
            remembers: Remember::AppliedModes,
            box_place: BoxPlace::ViewCorner,
            preview: PreviewKind::InputsOnly,
            layout: BoxLayout::default(),
        };
        Ok(MachineTool { spec, bench: bench.clone(), machine, controller, choose, section: section.clone() })
    }

    /// What is chosen on its bar now.
    fn chosen(&self, state: &ToolState) -> Vec<ModeIs> {
        [&self.machine, &self.controller].into_iter().filter_map(|group| state.chosen(group)).collect()
    }

    /// THE LISTS OF THE BAR: the machines after none; the controllers after the usual one, which is named by the
    /// controller it is - that of the machine chosen.
    fn live(&self, state: &ToolState, shelves: &dyn ShelfDoor, chosen: Chosen<'_>) -> Vec<LiveChoices> {
        let machine = chosen.machine;
        let usual = crate::kit::usual_controller(machine);
        let named = shelf_item(shelves, ResourceKind::Controller, &usual).map(|item| item.name.clone());
        let first = named.and_then(|name| Some(LiveChoice { key: ChoiceKey::new(USUAL).ok()?, name }));
        let machines = ShelfGroup {
            group: &self.machine,
            kind: ResourceKind::Machine,
            first: NO_MACHINE_CHOICE.live(),
            stands_for: None,
            copied: chosen.machine_named,
        };
        let controllers = ShelfGroup {
            group: &self.controller,
            kind: ResourceKind::Controller,
            first: first.or_else(|| USUAL_CHOICE.live()),
            stands_for: Some(usual),
            copied: chosen.controller_named,
        };
        vec![shelf_choices(machines, state, shelves), shelf_choices(controllers, state, shelves)]
    }
}

/// Whether `picked` is what the project of `section` is written for already, its files the same.
fn unchanged(picked: &KitPicked, section: &CamSection, from: KitFrom<'_>) -> bool {
    let held = held_by(section);
    kit_asked(picked, &held, from).is_ok_and(|ask| {
        let op = CamOp::Record(RecordOp::ChooseKit(ask));
        qymcad_cam::check(section, &op) == Some(CamRefusal::KitUnchanged)
    })
}

impl Tool for MachineTool {
    fn spec(&self) -> &ToolSpec {
        &self.spec
    }

    fn hooks(&self) -> Option<&dyn FrameHooks> {
        Some(self)
    }

    /// Opens on the machine worked with now: the project's, else the one chosen last.
    fn start(&self, start: &ToolStart, read: &ToolRead<'_>) -> Result<ToolState, Refusal> {
        let section = self.section.held_in(read.doc)?;
        let from = KitFrom::of_read(read, &self.section);
        let mut state = usual::start_from_selection(&self.spec, start);
        let picked = match kit_now(&section, from, read.settings) {
            Some(KitNow::Held(held)) => Some(KitPicked::of_held(&held, from)),
            Some(KitNow::Remembered(picked)) => Some(picked),
            None => None,
        };
        for ModeIs { group, choice } in picked.iter().flat_map(KitPicked::choices) {
            state.modes.insert(group, choice);
        }
        Ok(state)
    }

    /// The tool picks nothing: a click in the view is not its own.
    fn hit(&self, _state: &ToolState, _pick: &Pick, _read: &ToolRead<'_>) -> HitAnswer {
        HitAnswer::Pass
    }

    fn pressed(&self, _state: &ToolState, _press: &PressKey, _read: &ToolRead<'_>) -> PressAnswer {
        PressAnswer::Pass
    }

    fn pointer(&self, _state: &ToolState, _at: &Pick, _read: &ToolRead<'_>) -> Follow {
        Follow::Nothing
    }

    /// The live preview: the table of the machine chosen under the parts as they stand, and word of what of the active
    /// setup goes past it and of a table whose size its maker does not give.
    fn derive(&self, state: &ToolState, read: &ToolRead<'_>) -> Derived {
        let section = match self.section.held_in(read.doc) {
            Ok(section) => section,
            Err(refusal) => return Derived { says: vec![Notice::of(&refusal)], ..Derived::default() },
        };
        let from = KitFrom::of_read(read, &self.section);
        let held = held_by(&section);
        let picked = KitPicked::of(&self.chosen(state), from, Some(&held));
        let machine = picked.as_ref().and_then(|picked| machine_picked(picked, Some(&held), from));
        let controller = picked.as_ref().and_then(|picked| controller_picked(picked, Some(&held), from));
        let given = |id: Option<&ResourceId>| id.map(|id| DisplayName::Given(id.as_str().to_owned()));
        let chosen = Chosen {
            machine: machine.as_deref(),
            machine_named: machine
                .as_deref()
                .map(Machine::shown)
                .or_else(|| given(picked.as_ref().and_then(|picked| picked.machine.as_ref()))),
            controller_named: controller
                .as_ref()
                .map(|controller| DisplayName::Given(controller.name().to_owned()))
                .or_else(|| given(picked.as_ref().and_then(|picked| picked.controller.as_ref()))),
        };
        let laid = section.active_setup().and_then(|entry| section.measured(entry.setup).ok());
        let size = machine.as_deref().and_then(drawn_by).map(|said| Notice::of(&said));
        let beyond = laid.zip(machine.as_deref()).map(|(laid, machine)| past(laid, machine)).unwrap_or_default();
        let mut stand = stand_of(&Stood {
            under: Under::of(laid, &section, crate::table::PartsSeen::EVERY),
            machine: machine.as_deref(),
        });
        // the table is what is chosen: the whole of it is looked at; with no machine there is none to look at, and the
        // question asked on entering the machining leaves the view on the parts
        if machine.is_some() {
            stand.plate.framed = PlateFramed::Whole;
        }
        Derived {
            says: size.into_iter().chain(beyond).collect(),
            choices: self.live(state, read.shelves, chosen),
            stand: Some(stand),
            ..Derived::default()
        }
    }

    /// The machine and the controller chosen, asked for the project as one request on the section; nothing for those it
    /// is written for already.
    fn request(&self, state: &ToolState, read: &ToolRead<'_>) -> Draft {
        let choices = self.chosen(state);
        let from = KitFrom::of_read(read, &self.section);
        let same = self.section.held_in(read.doc).is_ok_and(|section| {
            let picked = KitPicked::of(&choices, from, Some(&held_by(&section)));
            picked.is_some_and(|picked| unchanged(&picked, &section, from))
        });
        if same {
            return usual::makes_nothing(&self.spec, state);
        }
        Draft::Ready(Product::Section(SectionRequest { choices, ..SectionRequest::of(&self.bench, &self.choose) }))
    }

    fn back(&self, state: &ToolState) -> Back {
        usual::release_every_pick(&self.spec, state)
    }

    /// The machine chosen, the tool is put down: the work goes on with a part.
    fn after(&self, _state: &ToolState, _applied: &Made, _read: &ToolRead<'_>) -> After {
        After::PutDown
    }

    /// It reopens no record: the row of the plan takes it afresh, as it opens on what the project holds.
    fn reopen(&self, target: &ReopenTarget, _read: &ToolRead<'_>) -> Result<ToolState, Refusal> {
        usual::reopens_no_record(target)
    }
}

impl FrameHooks for MachineTool {
    /// Another machine chosen is driven by the controller it names, whatever one was chosen for the machine before.
    fn chose(&self, state: &ToolState, mode: &ModeIs, _read: &ToolRead<'_>) -> Option<ToolState> {
        if mode.group != self.machine {
            return None;
        }
        let mut next = state.clone();
        next.modes.insert(self.controller.clone(), ChoiceKey::new(USUAL).ok()?);
        Some(next)
    }
}

/// The code of the row of the machine in the plan.
const ROW: &str = "machine";

/// THE ROW OF THE MACHINE at the head of the plan of `section`: the machine work is done with, or the controller alone;
/// word that each setup has its own for an older project whose setups were given different ones. A double click on it
/// takes the tool ([`row_opened`]). `None` where none was ever chosen.
pub(crate) fn row(view: &BenchView<'_>, section: &CamSection, own: &OwnSection) -> Option<ListItem> {
    let from = KitFrom::of_view(view, own);
    let now = kit_now(section, from, view.settings)?;
    let picked = match &now {
        KitNow::Held(held) => {
            KitPicked { machine: held.kit.machine().cloned(), controller: Some(held.kit.controller().clone()) }
        }
        KitNow::Remembered(picked) => picked.clone(),
    };
    let name = |kind, id: &ResourceId| {
        let shelved = shelf_item(view.shelves, kind, id).map(|item| item.name.clone());
        // one of another computer is named by the copy the project keeps
        let copied = || now.machine(from).filter(|machine| machine.id() == id).map(|machine| machine.shown());
        Arg::from(shelved.or_else(copied).unwrap_or_else(|| DisplayName::Given(id.as_str().to_owned())))
    };
    let text = if each_its_own(section) {
        Phrase::new(key!("cam-plan-machines-differ"))
    } else if let Some(machine) = &picked.machine {
        Phrase::new(key!("cam-plan-machine-row")).with("name", name(ResourceKind::Machine, machine))
    } else {
        let controller = picked.controller_id(None);
        Phrase::new(key!("cam-plan-controller-row")).with("name", name(ResourceKind::Controller, &controller))
    };
    let mut row = crate::window_rows::plain(RowCode::new(ROW).ok()?, text);
    row.icon = Some(IconRef::Builtin(IconId::MachiningMachine));
    row.extras.hint = Some(Phrase::new(key!("cam-plan-machine-hint")));
    Some(row)
}

/// Whether the setups of `section` are written for different machines.
fn each_its_own(section: &CamSection) -> bool {
    let mut kits = section.setups().map(|entry| section.kit_in(entry.id));
    let Some(first) = kits.next() else { return false };
    let same =
        |held: KitHeld| held.kit.machine() == first.kit.machine() && held.kit.controller() == first.kit.controller();
    !kits.all(same)
}

/// What a double click on the row of the machine asks: its tool; `None` for any other row.
pub(crate) fn row_opened(picked: &ListPicked) -> Option<BenchAsk> {
    if picked.row.as_str() == PLAN && picked.item.as_str() == ROW { taken() } else { None }
}

impl crate::command::Offered for MachineTool {
    /// The command that takes the tool: on the bar of the Machining, before the part is brought in.
    ///
    /// # Errors
    ///
    /// A code of the command is no code.
    fn command(&self) -> Result<CommandRow, KitFault> {
        bar_row(&self.spec, &BarCommand { head: HEAD, hint: key!("cam-machine-hint"), group: CamGroup::Prepare })
    }

    /// THE CONTRACT of the tool: over the block brought in, Enter chooses no machine and its usual controller for the
    /// project - no record more in the section, no side file more - as one step; the built-in router chosen, two side
    /// files more, the machine and its controller.
    ///
    /// # Errors
    ///
    /// The code of the fixture is no code.
    fn contract(&self) -> Result<ToolContract, KitFault> {
        let made = Outcome::Section(SectionOutcome { code: crate::CODE.to_owned(), sides: 1, records: 1 });
        let kept = Outcome::Section(SectionOutcome { code: crate::CODE.to_owned(), sides: 3, records: 1 });
        Ok(ToolContract {
            tool: self.spec.id.clone(),
            taken: TakenBy::Command,
            fixture: qymcad_tool::kit::fixture("block-in-machining")?,
            fixtures: Vec::new(),
            picks: Vec::new(),
            wrong: Vec::new(),
            typical: Vec::new(),
            items: Vec::new(),
            sequences: Vec::new(),
            reopened: Vec::new(),
            words: Vec::new(),
            // the machines are the choices of the shelf, listed by the take: the built-in router stands for them, and a
            // project written for it keeps a copy of it and of its controller beside the block
            modes: vec![
                ModeCase {
                    mode: ModeIs { group: self.machine.clone(), choice: ChoiceKey::new(NO_MACHINE)? },
                    outcome: ModeOutcome::Builds(made.clone()),
                },
                ModeCase {
                    mode: ModeIs { group: self.machine.clone(), choice: ChoiceKey::new(ROUTER)? },
                    outcome: ModeOutcome::Builds(kept),
                },
                ModeCase {
                    mode: ModeIs { group: self.controller.clone(), choice: ChoiceKey::new(USUAL)? },
                    outcome: ModeOutcome::Builds(made.clone()),
                },
            ],
            switches: Vec::new(),
            result: made.clone(),
            node: None,
            undo: Some(builtin(CamStep::ChooseKit.name())),
            undo_steps: 1,
            kernel_refusal: None,
            upstream: None,
            dependency: None,
            contexts: vec![ContextCase { context: ContextKind::RootPart, outcome: ModeOutcome::Builds(made) }],
            curves: Vec::new(),
            budget: crate::tool_parts::CONTRACT_BUDGET,
            // the whole table of the machine is framed while the tool is in hand
            skips: vec![Skip { point: ContractPoint::BarStays, why: SkipWhy::FramesWhatItLays }],
        })
    }
}
