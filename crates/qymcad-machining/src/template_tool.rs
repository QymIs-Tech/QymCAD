//! The tool "Apply template": a template of operations of the person's libraries laid on a part - each step on the
//! geometry its rule finds: the curves selected, the flat areas of the parts of the setup, the holes of its diameter -
//! its rows added to the setup as one step. What was selected before the command is taken at once; the template is
//! chosen on the bar. Before Enter the path of every step laid is drawn and the steps that found nothing are said. The
//! one job owned here: the tool, its spec and its command; what it makes is a request on the Machining's section, read
//! by [`crate::templates::template_asked`].

use qymcad_cam::{Before, OpTemplate, RowDraft};
use qymcad_doc::Refusal;
use qymcad_notice::Notice;
use qymcad_phrase::key;
use qymcad_raster::OverlayList;
use qymcad_tool::kit::KitFault;
use qymcad_tool::{
    After, AfterApply, Aim, Back, BoxLayout, BoxPlace, CommandRow, Derived, Draft, DraftRefusal, Ends, Flow, Follow,
    FrameHooks, HitAnswer, IconId, InputRef, LiveChoices, Made, ModeIs, ModeKey, Need, OpCode, Pick, PressAnswer,
    PressKey, PreviewKind, Product, ProductKind, Remember, ReopenTarget, SectionRequest, SlotKey, SlotPut, Tool,
    ToolContract, ToolRead, ToolSpec, ToolStart, ToolState, WorkbenchId, usual,
};

use crate::cam_step::CamStep;
use crate::command::{BarCommand, CamGroup, CommandHead, bar_row};
use crate::kept::OwnSection;
use crate::kit::KitAt;
use crate::op_setup::SetupChoice;
use crate::shelved::{chosen_of, shelved};
use crate::taken::{CURVES, curves_slot};
use crate::templates::{NO_TEMPLATE, TEMPLATE, TemplateAsked, TemplateSaid, template_asked};
use crate::tool_parts::{ChangeOn, ContractOn};
use crate::tool_parts::{Drafted, DraftsAt, FirstChoice, drafted, drafts_drawn};

/// The code of the tool and of its command.
pub(crate) const TOOL: &str = "apply-template";
/// The head of its command.
pub(crate) const HEAD: CommandHead = CommandHead {
    code: TOOL,
    word: key!("cam-apply-template"),
    icon: IconId::MachiningTemplate,
    article: "machining/19-templates",
};
/// No template, first in the group "Template".
const NO_TEMPLATE_CHOICE: FirstChoice = FirstChoice { code: NO_TEMPLATE, word: key!("cam-template-choose") };

/// The tool.
pub(crate) struct TemplateTool {
    spec: ToolSpec,
    bench: WorkbenchId,
    curves: SlotKey,
    template: ModeKey,
    lay: OpCode,
    section: OwnSection,
    setup: SetupChoice,
}

impl TemplateTool {
    /// The tool of the workbench `bench`.
    ///
    /// # Errors
    ///
    /// A code of the tool, its slot, its groups or its operation is no code: a fault of this crate's own data.
    pub(crate) fn new(bench: &WorkbenchId, section: &OwnSection) -> Result<TemplateTool, KitFault> {
        let curves = SlotKey::new(CURVES)?;
        let template = ModeKey::new(TEMPLATE)?;
        let setup = SetupChoice::new()?;
        let lay = OpCode::new(CamStep::LayTemplate.code())?;
        // a template of holes or of flat areas alone finds them on the one part of its setup: nothing need be picked
        let slot = qymcad_tool::SlotSpec { need: Need::Optional, ..curves_slot(&curves, key!("cam-template-ask")) };
        let spec = ToolSpec {
            id: qymcad_tool::kit::tool_id(bench, TOOL)?,
            head: HEAD.tool_head()?,
            flow: Flow::Command,
            modes: vec![NO_TEMPLATE_CHOICE.group(&template, key!("cam-template-group"))?, setup.spec()?],
            switches: Vec::new(),
            presses: Vec::new(),
            slots: vec![slot],
            fields: Vec::new(),
            handles: Vec::new(),
            ends: Ends::ApplyCancel,
            after_apply: AfterApply::Fresh,
            product: ProductKind::Section(lay.clone()),
            reopens: Vec::new(),
            remembers: Remember::ModesAndFields,
            box_place: BoxPlace::ByPicks,
            preview: PreviewKind::InputsOnly,
            layout: BoxLayout::default(),
        };
        let section = section.clone();
        Ok(TemplateTool { spec, bench: bench.clone(), curves, template, lay, section, setup })
    }

    /// The request the tool holds now: the template chosen and the curves picked; what Enter asks and the preview
    /// reads.
    fn drafted_request(&self, state: &ToolState) -> Draft {
        let chosen = state.choice(&self.template).filter(|choice| choice.as_str() != NO_TEMPLATE);
        if chosen.is_none() {
            let refusal = crate::section::told(&TemplateSaid::NoneChosen);
            return Draft::Refused(DraftRefusal { refusal, at: InputRef::Mode(self.template.clone()) });
        }
        let picks: Vec<SlotPut> = state
            .values(&self.curves)
            .iter()
            .map(|value| SlotPut { slot: self.curves.clone(), value: *value })
            .collect();
        let choices = state.chosen(&self.template).into_iter().chain(self.setup.asked(state)).collect();
        Draft::Ready(Product::Section(SectionRequest { picks, choices, ..SectionRequest::of(&self.bench, &self.lay) }))
    }

    /// The rows the template lays, read off the section; `Ok(None)` while no template is chosen.
    fn drafted(&self, state: &ToolState, read: &ToolRead<'_>) -> Result<Option<Drafted<TemplateAsked>>, Refusal> {
        drafted(self.drafted_request(state), read, &self.section, template_asked)
    }

    /// The templates of the shelf after none, as the bar lists them.
    fn templates(&self, state: &ToolState, read: &ToolRead<'_>) -> LiveChoices {
        let listed = shelved::<OpTemplate>(read.shelves).into_iter().filter_map(|one| one.choice());
        let chosen = state.choice(&self.template).map(qymcad_tool::LiveChoice::coded);
        LiveChoices::keeping(
            self.template.clone(),
            NO_TEMPLATE_CHOICE.live().into_iter().chain(listed).collect(),
            chosen,
        )
    }

    /// The preview of the rows laid: the path of every operation, the steps that found nothing said.
    fn preview(&self, state: &ToolState, read: &ToolRead<'_>) -> Derived {
        let drafted = match self.drafted(state, read) {
            Ok(Some(drafted)) => drafted,
            Ok(None) => return Derived { says: vec![Notice::of(&TemplateSaid::NoneChosen)], ..Derived::default() },
            Err(refusal) => return Derived { says: vec![Notice::of(&refusal)], ..Derived::default() },
        };
        let Drafted { asked, held, sides, .. } = drafted;
        let ops = asked.drafts.rows.iter().filter_map(|row| match row {
            RowDraft::Operation(op) => Some(op.as_ref()),
            RowDraft::Manual(_) => None,
        });
        let goes = ops.clone().next().map(|op| op.setup);
        let mut derived = goes
            .map(|goes| self.setup.shown_in(state, &held, KitAt::of_read(read, &self.section, goes)))
            .unwrap_or_default();
        // what stands before Enter is the paths alone
        derived.inputs = OverlayList::default();
        let mut derived = drafts_drawn(
            derived,
            ops,
            DraftsAt {
                of: crate::setup_bodies::BodiesOf { held: &held, sides: sides.as_ref() },
                facts: read.facts,
                first: 0,
                before: Before::End,
            },
        );
        if !asked.drafts.missed.is_empty() {
            derived.says.push(Notice::of(&TemplateSaid::Missed { steps: asked.drafts.missed }));
        }
        derived
    }
}

impl Tool for TemplateTool {
    fn spec(&self) -> &ToolSpec {
        &self.spec
    }

    /// What was selected taken at once; the template chosen last chosen again while the shelf lists it still - a
    /// choice of the shelf the spec does not hold, so the tool, not the host, gives it back.
    fn start(&self, start: &ToolStart, read: &ToolRead<'_>) -> Result<ToolState, Refusal> {
        let mut state = usual::start_from_selection(&self.spec, start);
        let kept = start.kept.iter().flat_map(|kept| kept.modes.iter()).find(|set| set.group == self.template);
        let listed = |set: &&ModeIs| chosen_of(shelved::<OpTemplate>(read.shelves), &set.choice).is_some();
        if let Some(set) = kept.filter(listed) {
            state.modes.insert(set.group.clone(), set.choice.clone());
        }
        Ok(state)
    }

    fn hit(&self, state: &ToolState, pick: &Pick, _read: &ToolRead<'_>) -> HitAnswer {
        usual::fill_by_wants(&self.spec, state, pick)
    }

    fn pressed(&self, _state: &ToolState, _press: &PressKey, _read: &ToolRead<'_>) -> PressAnswer {
        PressAnswer::Pass
    }

    fn pointer(&self, _state: &ToolState, _at: &Pick, _read: &ToolRead<'_>) -> Follow {
        Follow::Nothing
    }

    /// The live preview: the path of every step laid, the steps that found nothing said; the templates of the shelf
    /// and the setups listed on the bar.
    fn derive(&self, state: &ToolState, read: &ToolRead<'_>) -> Derived {
        let mut choices = vec![self.templates(state, read)];
        choices.extend(self.setup.offered(state, read, &self.section));
        Derived { choices, ..self.preview(state, read) }
    }

    /// The rows laid, made as one request on the section; nothing while a path is refused.
    fn request(&self, state: &ToolState, read: &ToolRead<'_>) -> Draft {
        let refused = |refusal| Draft::Refused(DraftRefusal { refusal, at: InputRef::Whole });
        match self.drafted(state, read) {
            Ok(Some(drafted)) => {
                let ops = drafted.asked.drafts.rows.iter().filter_map(|row| match row {
                    RowDraft::Operation(op) => Some(op.as_ref()),
                    RowDraft::Manual(_) => None,
                });
                match crate::tool_parts::paths_refused(ops, drafted.of(), read.facts, Before::End) {
                    None => self.drafted_request(state),
                    Some(refusal) => refused(refusal),
                }
            }
            Ok(None) => self.drafted_request(state),
            Err(refusal) => refused(refusal),
        }
    }

    fn back(&self, state: &ToolState) -> Back {
        usual::release_every_pick(&self.spec, state)
    }

    /// The rows made, the tool is put down.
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

impl FrameHooks for TemplateTool {
    /// A click on nothing is refused in words, the tool staying in hand.
    fn missed(&self, _state: &ToolState) -> Option<Refusal> {
        Some(Refusal::said(
            qymcad_phrase::Phrase::new(key!("cam-template-missed-click")),
            qymcad_doc::RefusalPlace::Whole,
        ))
    }
}

impl crate::command::Offered for TemplateTool {
    /// The command that takes the tool: on the bar of the Machining.
    ///
    /// # Errors
    ///
    /// A code of the command is no code.
    fn command(&self) -> Result<CommandRow, KitFault> {
        bar_row(&self.spec, &BarCommand { head: HEAD, hint: key!("cam-apply-template-hint"), group: CamGroup::Library })
    }

    /// THE CONTRACT of the tool: on the block on its setup whose contour a person kept as a template and chose on the
    /// bar before, the tool taken again keeps the choice; the top picked, Enter lays a contour of the template beside
    /// the first as one step - the part, the setup and two rows. A curve of a sketch with no template chosen is
    /// refused by the ask for one; a click on empty space picks nothing.
    ///
    /// # Errors
    ///
    /// The code of the fixture is no code.
    fn contract(&self) -> Result<ToolContract, KitFault> {
        let on =
            ContractOn { fixture: "template-chosen-on-setup", picks: vec![Aim::Face(qymcad_tool::kit::BLOCK.top())] };
        let change = ChangeOn { on, records: 4, undo: CamStep::LayTemplate.name() };
        Ok(ToolContract {
            curves: crate::taken::curves_refused(key!("cam-template-none-chosen")),
            ..crate::tool_parts::changing_contract(&self.spec, change)?
        })
    }
}
