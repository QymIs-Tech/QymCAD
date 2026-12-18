//! The tool "Find holes": every hole of a copy of a part that is drilled from the top of its setup found, grouped by
//! diameter, a drilling made of each group as one step. The copy selected before the
//! command is taken at once; with nothing selected the tool waits for a click on a copy. Before Enter every drilling
//! is drawn and each group is said with its diameter and count, and the holes left out are counted. The one job owned
//! here: the tool, its spec and its command; what it makes is a request on the Machining's section, read by
//! [`crate::drills::found_asked`].

use qymcad_cam::OperationKind;
use qymcad_doc::Refusal;
use qymcad_notice::Notice;
use qymcad_phrase::key;
use qymcad_pick::{PickScope, WantKind, Wants};
use qymcad_raster::OverlayList;
use qymcad_tool::IconId;
use qymcad_tool::kit::{KitFault, builtin};
use qymcad_tool::{
    After, AfterApply, Aim, Back, BoxLayout, BoxPlace, CommandRow, ContextCase, ContextKind, Derived, Draft,
    DraftRefusal, Ends, Flow, Follow, FrameHooks, HitAnswer, InputRef, Made, ModeOutcome, Need, OpCode, Outcome, Pick,
    PressAnswer, PressKey, PreviewKind, Product, ProductKind, RefusalKind, Remember, ReopenTarget, Reset,
    SectionOutcome, SectionRequest, Shown, SlotKey, SlotPut, SlotSpec, TakenBy, Takes, TakesBefore, Tool, ToolContract,
    ToolRead, ToolSpec, ToolStart, ToolState, Wanted, WorkbenchId, WrongAim, usual,
};

use crate::command::{BarCommand, CamGroup, CommandHead, bar_row};
use crate::drills::{COPY, FoundAsked, FoundSaid, found_asked};
use crate::kept::OwnSection;
use crate::kit::KitAt;
use crate::laid::{CopiesRead, copies_alone, hit_meant};
use crate::op_coolant::COOLANT;
use crate::op_setup::SetupChoice;
use crate::path_view::path_in_world;
use crate::section::CamStep;
use crate::sketch_rows::KINDS;
use crate::tool_parts::{Drafted, drafted};

/// The code of the tool and of its command.
pub(crate) const TOOL: &str = "find-holes";
/// The head of its command.
pub(crate) const HEAD: CommandHead = CommandHead {
    code: TOOL,
    word: key!("cam-find-holes"),
    icon: IconId::MachiningFindHoles,
    article: "machining/06-drill",
};

/// The tool.
pub(crate) struct FindTool {
    spec: ToolSpec,
    bench: WorkbenchId,
    copy: SlotKey,
    find: OpCode,
    section: OwnSection,
    setup: SetupChoice,
}

impl FindTool {
    /// The tool of the workbench `bench`.
    ///
    /// # Errors
    ///
    /// A code of the tool, its slot or its operation is no code: a fault of this crate's own data.
    pub(crate) fn new(bench: &WorkbenchId, section: &OwnSection) -> Result<FindTool, KitFault> {
        let copy = SlotKey::new(COPY)?;
        let setup = SetupChoice::new()?;
        let find = OpCode::new(CamStep::FindHoles.code())?;
        let spec = ToolSpec {
            id: qymcad_tool::kit::tool_id(bench, TOOL)?,
            head: HEAD.tool_head()?,
            flow: Flow::Command,
            modes: vec![setup.spec()?, COOLANT.spec()?],
            switches: Vec::new(),
            presses: Vec::new(),
            slots: vec![SlotSpec {
                key: copy.clone(),
                ask: builtin(key!("cam-find-holes-ask")),
                readout: builtin(key!("opt-selected-n")),
                wants: Wants {
                    kinds: vec![WantKind::Laid, WantKind::Face, WantKind::Edge],
                    scope: PickScope::AnyVisible,
                },
                rows: KINDS.to_vec(),
                takes: Takes::Many { max: None },
                need: Need::Required,
                before: TakesBefore::FromSelection,
                reset: Reset::Offered,
                shown: Shown::Always,
                picks: Shown::Always,
            }],
            fields: Vec::new(),
            handles: Vec::new(),
            ends: Ends::ApplyCancel,
            after_apply: AfterApply::Fresh,
            product: ProductKind::Section(find.clone()),
            reopens: Vec::new(),
            remembers: Remember::ModesAndFields,
            box_place: BoxPlace::ByPicks,
            preview: PreviewKind::InputsOnly,
            layout: BoxLayout::default(),
        };
        let section = section.clone();
        Ok(FindTool { spec, bench: bench.clone(), copy, find, section, setup })
    }

    /// The command that takes the tool: on the bar of the Machining.
    ///
    /// # Errors
    ///
    /// A code of the command is no code.
    pub(crate) fn command(&self) -> Result<CommandRow, KitFault> {
        bar_row(&self.spec, &BarCommand { head: HEAD, hint: key!("cam-find-holes-hint"), group: CamGroup::Holes })
    }

    /// The request the tool holds now: the copy picked; what Enter asks and the preview reads.
    fn drafted_request(&self, state: &ToolState) -> Draft {
        let picks: Vec<SlotPut> =
            state.values(&self.copy).iter().map(|value| SlotPut { slot: self.copy.clone(), value: *value }).collect();
        if picks.is_empty() {
            return Draft::Waiting(Wanted::Slot(self.copy.clone()));
        }
        Draft::Ready(Product::Section(SectionRequest {
            picks,
            choices: self.setup.asked(state).into_iter().chain(COOLANT.chosen(state)).collect(),
            ..SectionRequest::of(&self.bench, &self.find)
        }))
    }

    /// The preview of the drillings found, before the choices of the bar are put on it ([`Tool::derive`]).
    fn preview(&self, state: &ToolState, read: &ToolRead<'_>) -> Derived {
        let drafted = match self.drafted(state, read) {
            Ok(Some(drafted)) => drafted,
            Ok(None) => return Derived::default(),
            Err(refusal) => return Derived { says: vec![Notice::of(&refusal)], ..Derived::default() },
        };
        let Drafted { asked: found, held } = drafted;
        let goes = found.operations().first().map(|op| op.setup);
        let mut derived = goes
            .map(|goes| self.setup.shown_in(state, &held, KitAt::of_read(read, &self.section, goes)))
            .unwrap_or_default();
        let mut lines = OverlayList::default();
        for (drilling, op) in found.drillings.iter().zip(found.operations()) {
            let count = match &drilling.kind {
                OperationKind::Drill(record) => record.holes.holes.len(),
                OperationKind::Contour(_)
                | OperationKind::Pocket(_)
                | OperationKind::Flats(_)
                | OperationKind::Face(_)
                | OperationKind::Slot(_)
                | OperationKind::Engrave(_)
                | OperationKind::VCarve(_)
                | OperationKind::Chamfer(_) => 0,
            };
            derived.says.push(Notice::of(&FoundSaid::Group { diameter: drilling.tool.diameter(), count }));
            derived.says.extend(drilling.said.iter().cloned());
            match path_in_world(&op, &held) {
                Ok(drawn) => lines = drawn.into_iter().fold(lines, OverlayList::with),
                Err(refusal) => derived.says.push(Notice::of(&refusal)),
            }
        }
        if found.left > 0 {
            derived.says.push(Notice::of(&FoundSaid::Left { count: found.left }));
        }
        derived.inputs = lines;
        derived
    }

    /// The drillings found, read off the section; `Ok(None)` while the tool waits for a copy.
    fn drafted(&self, state: &ToolState, read: &ToolRead<'_>) -> Result<Option<Drafted<FoundAsked>>, Refusal> {
        drafted(self.drafted_request(state), read, &self.section, found_asked)
    }
}

impl Tool for FindTool {
    fn spec(&self) -> &ToolSpec {
        &self.spec
    }

    /// What was selected before the command is taken at once: the copy of it.
    fn start(&self, start: &ToolStart, read: &ToolRead<'_>) -> Result<ToolState, Refusal> {
        let mut state = usual::start_from_selection(&self.spec, start);
        copies_alone(&mut state, &self.copy, CopiesRead { doc: read.doc, own: &self.section });
        Ok(state)
    }

    fn hit(&self, state: &ToolState, pick: &Pick, read: &ToolRead<'_>) -> HitAnswer {
        let answer = usual::fill_by_wants(&self.spec, state, pick);
        hit_meant(answer, CopiesRead { doc: read.doc, own: &self.section })
    }

    fn pressed(&self, _state: &ToolState, _press: &PressKey, _read: &ToolRead<'_>) -> PressAnswer {
        PressAnswer::Pass
    }

    fn pointer(&self, _state: &ToolState, _at: &Pick, _read: &ToolRead<'_>) -> Follow {
        Follow::Nothing
    }

    /// The live preview: the path of every drilling found; each group said with its diameter and count, the holes
    /// left out counted. A copy with no hole, or a path refused, is said in words.
    fn derive(&self, state: &ToolState, read: &ToolRead<'_>) -> Derived {
        let choices = self.setup.offered(state, read, &self.section).into_iter().collect();
        Derived { choices, ..self.preview(state, read) }
    }

    /// The drillings found, made as one request on the section; nothing while a path is refused.
    fn request(&self, state: &ToolState, read: &ToolRead<'_>) -> Draft {
        let refused = |refusal| Draft::Refused(DraftRefusal { refusal, at: InputRef::Whole });
        match self.drafted(state, read) {
            Ok(Some(drafted)) => {
                let paths = drafted.asked.operations().into_iter().map(|op| path_in_world(&op, &drafted.held));
                match paths.collect::<Result<Vec<_>, Refusal>>() {
                    Ok(_) => self.drafted_request(state),
                    Err(refusal) => refused(refusal),
                }
            }
            Ok(None) => self.drafted_request(state),
            Err(refusal) => refused(refusal),
        }
    }

    fn back(&self, state: &ToolState) -> Back {
        usual::release_every_pick(&self.spec, state)
    }

    /// The drillings made, the tool is put down.
    fn after(&self, _state: &ToolState, _applied: &Made, _read: &ToolRead<'_>) -> After {
        After::PutDown
    }

    fn reopen(&self, target: &ReopenTarget, _read: &ToolRead<'_>) -> Result<ToolState, Refusal> {
        Err(target.gone())
    }

    fn hooks(&self) -> Option<&dyn FrameHooks> {
        Some(self)
    }
}

impl FrameHooks for FindTool {
    /// A click on nothing is refused in words, the tool staying in hand.
    fn missed(&self, _state: &ToolState) -> Option<Refusal> {
        Some(Refusal::said(qymcad_phrase::Phrase::new(key!("cam-find-holes-missed")), qymcad_doc::RefusalPlace::Whole))
    }
}

impl FindTool {
    /// THE CONTRACT of the tool: on the block drilled through on its setup, a click on the top of its copy finds its
    /// hole and makes a drilling of it - one record more in the section, no side file more, one step named "Find
    /// holes"; a click on nothing is a miss.
    ///
    /// # Errors
    ///
    /// The code of the fixture is no code.
    pub(crate) fn contract(&self) -> Result<ToolContract, KitFault> {
        let made = Outcome::Section(SectionOutcome { code: crate::CODE.to_owned(), sides: 1, records: 3 });
        Ok(ToolContract {
            tool: self.spec.id.clone(),
            taken: TakenBy::Command,
            fixture: qymcad_tool::kit::fixture("hole-block-on-setup")?,
            fixtures: Vec::new(),
            picks: vec![Aim::Face(qymcad_math::Point3 { x: 5.0, y: 5.0, z: qymcad_tool::kit::BLOCK.height })],
            wrong: vec![WrongAim { aim: Aim::Space(crate::setup_tool::ABOVE_THE_TABLE), refused: RefusalKind::Missed }],
            typical: Vec::new(),
            items: Vec::new(),
            sequences: Vec::new(),
            reopened: Vec::new(),
            words: Vec::new(),
            modes: COOLANT.cases(&made)?,
            switches: Vec::new(),
            result: made.clone(),
            node: None,
            undo: Some(builtin(CamStep::FindHoles.name())),
            undo_steps: 1,
            kernel_refusal: None,
            upstream: None,
            dependency: None,
            contexts: vec![ContextCase { context: ContextKind::RootPart, outcome: ModeOutcome::Builds(made) }],
            curves: Vec::new(),
            budget: crate::tool_parts::CONTRACT_BUDGET,
            skips: Vec::new(),
        })
    }
}
