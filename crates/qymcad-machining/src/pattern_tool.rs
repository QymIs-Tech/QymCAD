//! The tool "Pattern": operations of the plan cut again at copies laid in a row, a grid or round a centre - parts on
//! one sheet, the pockets of a flange - or cut once again. The operations selected before the command are taken at
//! once; with none selected the tool waits for rows of the plan. The kind is chosen on the bar, its counts, steps,
//! angle and centre typed in the fields; before Enter the path of every copy is drawn. The one job owned here: the
//! tool, its spec and its command; what it makes is a request on the Machining's section, read by
//! [`crate::patterns::copies_asked`].

use qymcad_cam::{CopiesAsk, OperationId};
use qymcad_doc::{Refusal, ValueInput};
use qymcad_notice::Notice;
use qymcad_phrase::{Key, key};
use qymcad_pick::{PickScope, WantKind, Wants};
use qymcad_tool::kit::{KitFault, builtin};
use qymcad_tool::{
    After, AfterApply, Aim, Back, BoxLayout, BoxPlace, ChoiceKey, CommandRow, Condition, Derived, Draft, DraftRefusal,
    Ends, FieldAnchor, FieldDefault, FieldKey, FieldSet, FieldSpec, FieldValue, Flow, Follow, FrameHooks, HitAnswer,
    IconId, InputRef, Made, ModeIs, ModeKey, Naming, Need, OpCode, Pick, PressAnswer, PressKey, PreviewKind, Product,
    ProductKind, Remember, ReopenTarget, Reset, SectionRequest, Shown, SlotKey, SlotSpec, Takes, TakesBefore, Tool,
    ToolContract, ToolRead, ToolSpec, ToolStart, ToolState, Wanted, WorkbenchId, usual,
};
use qymcad_tool::{FieldCase, ModeCase, ModeOutcome};
use qymcad_value::{NumberKind, Quantity, ValueSpec, ZeroRule};

use crate::cam_step::CamStep;
use crate::command::{BarCommand, CamGroup, CommandHead, bar_row};
use crate::kept::OwnSection;
use crate::named::SectionRecord;
use crate::path_view::Paths;
use crate::patterns::{
    ANGLE, CENTRE_X, CENTRE_Y, COUNT, GRID, KIND, KINDS, MOST_COUNT, ONCE, ROW, ROW_STEP_X, ROW_STEP_Y, ROWS, STEP_X,
    STEP_Y, TURN, copies_asked,
};
use crate::setup_stock::group_of;
use crate::tool_parts::{ChangeOn, ContractOn};
use crate::tool_parts::{Drafted, DraftsAt, count_spec, drafted, drafts_drawn, field_range};

/// The words of the row of the operation the contract cuts at copies: the first contour of the plan.
const CONTOUR_ROW: &str = "Contour 1";

/// The code of the tool and of its command.
pub(crate) const TOOL: &str = "pattern";
/// The head of its command.
pub(crate) const HEAD: CommandHead = CommandHead {
    code: TOOL,
    word: key!("cam-pattern"),
    icon: IconId::MachiningPattern,
    article: "machining/20-pattern",
};
/// The farthest a step or a centre stands from the zero of the setup, mm: past the longest table of a machine.
const MOST_OFF: f64 = 10_000.0;

/// A field of the tool: its code, its caption, what it holds and the kinds it is shown for.
struct CopiesField {
    code: &'static str,
    caption: Key,
    value: FieldNumber,
    first: f64,
    kinds: &'static [&'static str],
    /// The value the contract types into it: three copies 45 apart along X, two rows 40 apart along Y, three copies
    /// round (20, 15) over 120 deg - each another value than the first.
    typical: f64,
}

/// What a field holds.
#[derive(Clone, Copy)]
enum FieldNumber {
    /// A count of copies.
    Count,
    /// A length along an axis of the setup.
    Length,
    /// An angle.
    Angle,
}

/// The fields of the tool, in the order of the box.
const FIELDS: [CopiesField; 9] = [
    CopiesField {
        code: COUNT,
        caption: key!("cam-copies-count"),
        value: FieldNumber::Count,
        first: 2.0,
        kinds: &[ROW, GRID, TURN],
        typical: 3.0,
    },
    CopiesField {
        code: STEP_X,
        caption: key!("cam-copies-step-x"),
        value: FieldNumber::Length,
        first: 50.0,
        kinds: &[ROW, GRID],
        typical: 45.0,
    },
    CopiesField {
        code: STEP_Y,
        caption: key!("cam-copies-step-y"),
        value: FieldNumber::Length,
        first: 0.0,
        kinds: &[ROW, GRID],
        typical: 10.0,
    },
    CopiesField {
        code: ROWS,
        caption: key!("cam-copies-rows"),
        value: FieldNumber::Count,
        first: 2.0,
        kinds: &[GRID],
        typical: 3.0,
    },
    CopiesField {
        code: ROW_STEP_X,
        caption: key!("cam-copies-row-step-x"),
        value: FieldNumber::Length,
        first: 0.0,
        kinds: &[GRID],
        typical: 5.0,
    },
    CopiesField {
        code: ROW_STEP_Y,
        caption: key!("cam-copies-row-step-y"),
        value: FieldNumber::Length,
        first: 50.0,
        kinds: &[GRID],
        typical: 40.0,
    },
    CopiesField {
        code: ANGLE,
        caption: key!("cam-copies-angle"),
        value: FieldNumber::Angle,
        first: 360.0,
        kinds: &[TURN],
        typical: 120.0,
    },
    CopiesField {
        code: CENTRE_X,
        caption: key!("cam-copies-centre-x"),
        value: FieldNumber::Length,
        first: 0.0,
        kinds: &[TURN],
        typical: 20.0,
    },
    CopiesField {
        code: CENTRE_Y,
        caption: key!("cam-copies-centre-y"),
        value: FieldNumber::Length,
        first: 0.0,
        kinds: &[TURN],
        typical: 15.0,
    },
];

impl FieldNumber {
    /// The spec of the number.
    fn spec(self) -> ValueSpec {
        match self {
            FieldNumber::Count => count_spec(MOST_COUNT),
            FieldNumber::Length => ValueSpec {
                quantity: Quantity::Length,
                range: field_range(-MOST_OFF..=MOST_OFF),
                number: NumberKind::Real,
                zero: ZeroRule::Takes,
            },
            FieldNumber::Angle => ValueSpec {
                quantity: Quantity::Angle,
                range: field_range(-360.0..=360.0),
                number: NumberKind::Real,
                zero: ZeroRule::Refused,
            },
        }
    }
}

/// The tool.
pub(crate) struct PatternTool {
    spec: ToolSpec,
    bench: WorkbenchId,
    rows: SlotKey,
    kind: ModeKey,
    fields: Vec<FieldKey>,
    lay: OpCode,
    section: OwnSection,
}

impl PatternTool {
    /// The tool of the workbench `bench`.
    ///
    /// # Errors
    ///
    /// A code of the tool, its slot, its group, its fields or its operation is no code: a fault of this crate's data.
    pub(crate) fn new(bench: &WorkbenchId, section: &OwnSection) -> Result<PatternTool, KitFault> {
        let rows = SlotKey::new(OperationId::SLOT)?;
        let kind = ModeKey::new(KIND)?;
        let lay = OpCode::new(CamStep::ChangeCopies.code())?;
        let mut fields = Vec::new();
        let mut keys = Vec::new();
        for field in &FIELDS {
            let key = FieldKey::new(field.code)?;
            let shown = field
                .kinds
                .iter()
                .map(|code| Ok(Condition::Mode(ModeIs { group: kind.clone(), choice: ChoiceKey::new(code)? })))
                .collect::<Result<Vec<Condition>, KitFault>>()?;
            fields.push(FieldSpec {
                key: key.clone(),
                caption: builtin(field.caption),
                value: FieldValue::Own(field.value.spec()),
                default: FieldDefault::Kept { first: field.first },
                anchor: FieldAnchor::InBox,
                naming: Naming::Plain,
                shown: Shown::When(Condition::Any(shown)),
            });
            keys.push(key);
        }
        let spec = ToolSpec {
            id: qymcad_tool::kit::tool_id(bench, TOOL)?,
            head: HEAD.tool_head()?,
            flow: Flow::Command,
            modes: vec![group_of(KIND, key!("cam-copies-kind"), &KINDS)?],
            switches: Vec::new(),
            presses: Vec::new(),
            slots: vec![SlotSpec {
                key: rows.clone(),
                ask: builtin(key!("cam-pattern-ask")),
                readout: builtin(key!("opt-selected-n")),
                wants: Wants { kinds: vec![WantKind::Body, WantKind::Laid], scope: PickScope::AnyVisible },
                rows: Vec::new(),
                takes: Takes::Many { max: None },
                need: Need::Required,
                before: TakesBefore::FromSelection,
                reset: Reset::Offered,
                shown: Shown::Always,
                picks: Shown::Always,
            }],
            fields,
            handles: Vec::new(),
            ends: Ends::ApplyCancel,
            after_apply: AfterApply::Fresh,
            product: ProductKind::Section(lay.clone()),
            reopens: Vec::new(),
            remembers: Remember::ModesAndFields,
            box_place: BoxPlace::ViewCorner,
            preview: PreviewKind::InputsOnly,
            layout: BoxLayout::default(),
        };
        let section = section.clone();
        Ok(PatternTool { spec, bench: bench.clone(), rows, kind, fields: keys, lay, section })
    }

    /// The request the tool holds now: the operations picked, the kind chosen, the numbers typed.
    fn drafted_request(&self, state: &ToolState, read: &ToolRead<'_>) -> Draft {
        let picks = crate::tool_parts::slot_puts(state, &self.rows);
        if picks.is_empty() {
            return Draft::Waiting(Wanted::Slot(self.rows.clone()));
        }
        let values = self
            .fields
            .iter()
            .filter_map(|field| {
                let number = usual::field_number(state, field, read)?;
                Some(FieldSet { field: field.clone(), input: ValueInput::Literal(number) })
            })
            .collect();
        let choices = state.chosen(&self.kind).into_iter().collect();
        Draft::Ready(Product::Section(SectionRequest {
            picks,
            values,
            choices,
            ..SectionRequest::of(&self.bench, &self.lay)
        }))
    }

    /// The copies asked and the section they are laid in; `Ok(None)` while no operation is picked.
    fn drafted(&self, state: &ToolState, read: &ToolRead<'_>) -> Result<Option<Drafted<CopiesAsk>>, Refusal> {
        drafted(self.drafted_request(state, read), read, &self.section, |request, _| copies_asked(request))
    }

    /// The paths of every operation at every copy asked, and what is said of them.
    fn preview(&self, state: &ToolState, read: &ToolRead<'_>) -> Derived {
        let Drafted { asked: ask, held, sides, keys, .. } = match self.drafted(state, read) {
            Ok(Some(drafted)) => drafted,
            Ok(None) => return Derived::default(),
            Err(refusal) => return Derived { says: vec![Notice::of(&refusal)], ..Derived::default() },
        };
        let mut derived = Derived::default();
        if let Some(refusal) = ask.copies.refused() {
            derived.says.push(Notice::of(&refusal));
            return derived;
        }
        // each operation keeps its place in the plan: the facings above it leave its top
        let paths = Paths::new(crate::setup_bodies::BodiesOf { held: &held, sides: sides.as_ref() }, keys);
        let mut first = 0_u32;
        for id in &ask.rows {
            let Some(draft) = held.operation(*id).and_then(|op| held.draft(op)) else { continue };
            let draft = qymcad_cam::OperationDraft { copies: ask.copies, ..draft };
            let at = DraftsAt { paths: &paths, facts: read.facts, first, before: qymcad_cam::Before::Op(*id) };
            derived = drafts_drawn(derived, std::iter::once(&draft), at);
            first += 1;
        }
        derived
    }
}

impl Tool for PatternTool {
    fn spec(&self) -> &ToolSpec {
        &self.spec
    }

    /// The operations selected before the command are taken at once; anything else selected is passed over by the
    /// reading of the request ([`crate::named::every_named`]).
    fn start(&self, start: &ToolStart, _read: &ToolRead<'_>) -> Result<ToolState, Refusal> {
        Ok(usual::start_from_selection(&self.spec, start))
    }

    /// A click on a path in the view or on the row of an operation of the plan - the row a click with the tool in hand
    /// gives as the record itself - toggles the operation; a click on a copy of a part or a clamp is no operation
    /// and is not taken.
    fn hit(&self, state: &ToolState, pick: &Pick, _read: &ToolRead<'_>) -> HitAnswer {
        match usual::fill_by_wants(&self.spec, state, pick) {
            HitAnswer::Fill(put) | HitAnswer::Toggle(put)
                if crate::named::record_in::<OperationId>(&put.value).is_none() =>
            {
                HitAnswer::Refuse(usual::pick_not_taken())
            }
            answer @ (HitAnswer::Fill(_)
            | HitAnswer::Toggle(_)
            | HitAnswer::Replace(_)
            | HitAnswer::Finish(_)
            | HitAnswer::Refuse(_)
            | HitAnswer::HandOver(_)
            | HitAnswer::Pass) => answer,
        }
    }

    fn pressed(&self, _state: &ToolState, _press: &PressKey, _read: &ToolRead<'_>) -> PressAnswer {
        PressAnswer::Pass
    }

    fn pointer(&self, _state: &ToolState, _at: &Pick, _read: &ToolRead<'_>) -> Follow {
        Follow::Nothing
    }

    /// The live preview: the path of every operation at every copy; copies that break their law said.
    fn derive(&self, state: &ToolState, read: &ToolRead<'_>) -> Derived {
        self.preview(state, read)
    }

    /// The copies laid, as one request on the section; nothing while they break their law.
    fn request(&self, state: &ToolState, read: &ToolRead<'_>) -> Draft {
        let refused = |refusal| Draft::Refused(DraftRefusal { refusal, at: InputRef::Whole });
        match self.drafted(state, read) {
            Ok(Some(Drafted { asked, .. })) => match asked.copies.refused() {
                Some(refusal) => refused(crate::section::told(&refusal)),
                None => self.drafted_request(state, read),
            },
            Ok(None) => self.drafted_request(state, read),
            Err(refusal) => refused(refusal),
        }
    }

    fn back(&self, state: &ToolState) -> Back {
        usual::release_every_pick(&self.spec, state)
    }

    /// The copies laid, the tool is put down.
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

impl FrameHooks for PatternTool {
    /// A click on nothing is refused in words, the tool staying in hand.
    fn missed(&self, _state: &ToolState) -> Option<Refusal> {
        Some(Refusal::said(qymcad_phrase::Phrase::new(key!("cam-pattern-missed")), qymcad_doc::RefusalPlace::Whole))
    }
}

impl crate::command::Offered for PatternTool {
    /// The command that takes the tool: on the bar of the Machining.
    ///
    /// # Errors
    ///
    /// A code of the command is no code.
    fn command(&self) -> Result<CommandRow, KitFault> {
        bar_row(&self.spec, &BarCommand { head: HEAD, hint: key!("cam-pattern-hint"), group: CamGroup::Prepare })
    }

    /// THE CONTRACT of the tool: the contour of the block on its setup selected by its row of the plan, Enter cuts it
    /// at copies in a row - the same records, one step named "Copies"; a grid, copies round a centre, once again, and
    /// a count, a step, an angle or a centre typed, do the same.
    ///
    /// # Errors
    ///
    /// The code of the fixture is no code.
    fn contract(&self) -> Result<ToolContract, KitFault> {
        let on = ContractOn { fixture: "contour-on-setup", picks: vec![Aim::Named(CONTOUR_ROW.to_owned())] };
        let change = ChangeOn { on, records: 3, undo: CamStep::ChangeCopies.name() };
        let base = crate::tool_parts::changing_contract(&self.spec, change)?;
        let built = base.result.clone();
        let typical = FIELDS
            .iter()
            .map(|field| {
                let field_key = FieldKey::new(field.code)?;
                Ok(FieldCase { field: field_key, typical: field.typical, outcome: built.clone() })
            })
            .collect::<Result<Vec<FieldCase>, KitFault>>()?;
        let modes = [ONCE, GRID, TURN]
            .into_iter()
            .map(|code| {
                let mode = ModeIs { group: self.kind.clone(), choice: ChoiceKey::new(code)? };
                Ok(ModeCase { mode, outcome: ModeOutcome::Builds(built.clone()) })
            })
            .collect::<Result<Vec<ModeCase>, KitFault>>()?;
        Ok(ToolContract { typical, modes, ..base })
    }
}
