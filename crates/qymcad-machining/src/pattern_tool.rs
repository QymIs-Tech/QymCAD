//! The tool "Pattern": operations of the plan cut again at copies laid in a row, a grid, round a centre or at the
//! points of a sketch - parts on one sheet, the pockets of a flange - or cut once again; the copies of several
//! operations are cut each operation at all of them, or whole parts one after another. The operations selected before
//! the command are taken at once; with none selected the tool waits for rows of the plan. The kind is chosen on the
//! bar, its counts, steps, angle and centre typed in the fields, or the centre clicked in the view
//! ([`crate::pattern_centre`]); before Enter the path of every copy is drawn. The one job owned here: the tool, its
//! spec and its command; what it makes is a request on the Machining's section, read by
//! [`crate::patterns::copies_asked`].

use qymcad_cam::{CamOperation, CopiesAsk, CopiesOrder, CutsWhat, OperationId};
use qymcad_doc::{Refusal, ValueInput};
use qymcad_notice::Notice;
use qymcad_phrase::{Key, Phrase, Tone, key};
use qymcad_pick::{PickScope, WantKind, Wants};
use qymcad_tool::kit::{KitFault, builtin};
use qymcad_tool::{
    After, AfterApply, Aim, Back, BoxLayout, BoxPlace, ChoiceKey, CommandRow, Condition, Derived, Draft, DraftRefusal,
    Ends, FieldAnchor, FieldDefault, FieldKey, FieldSet, FieldSpec, FieldValue, Flow, Follow, FrameHooks, HitAnswer,
    IconId, InputRef, Made, ModeGroup, ModeIs, ModeKey, Naming, Need, OpCode, Pick, PressAnswer, PressKey, PreviewKind,
    Product, ProductKind, Remember, ReopenTarget, Reset, SectionRequest, Shown, SlotFill, SlotKey, SlotSpec, Takes,
    TakesBefore, Tool, ToolContract, ToolRead, ToolSpec, ToolStart, ToolState, Wanted, WorkbenchId, usual,
};
use qymcad_tool::{FieldCase, ModeCase, ModeOutcome, RefusalKind};
use qymcad_value::{NumberKind, Quantity, ValueSpec, ZeroRule};

use crate::cam_step::CamStep;
use crate::chain::{ChainRead, SectionHeld};
use crate::command::{BarCommand, CamGroup, CommandHead, bar_row};
use crate::kept::OwnSection;
use crate::named::{SectionRecord, record_in};
use crate::path_view::Paths;
use crate::pattern_centre::{CENTRE, centre_hit, centre_slot};
use crate::pattern_points::{AT, points_slot};
use crate::patterns::{
    ANGLE, CENTRE_X, CENTRE_Y, COUNT, EACH, GRID, KIND, KINDS, MOST_COUNT, ONCE, ORDER, ORDERS, POINTS, ROW,
    ROW_STEP_X, ROW_STEP_Y, ROWS, STEP_X, STEP_Y, TURN, WHOLE, copies_asked, copies_shown,
};
use crate::setup_stock::group_of;
use crate::taken::curves_refused;
use crate::tool_parts::{ChangeOn, ContractOn};
use crate::tool_parts::{
    Drafted, DraftsAt, count_spec, drafted, drafts_drawn, field_range, slot_asks, slot_puts, with_number,
};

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

/// The group of the order of the copies, shown unless the operations are cut once: the group `kind` says so.
///
/// # Errors
///
/// A code is no code: a fault of this crate's own data.
fn order_group(kind: &ModeKey) -> Result<ModeGroup, KitFault> {
    let once = Condition::Mode(ModeIs { group: kind.clone(), choice: ChoiceKey::new(ONCE)? });
    let shown = Shown::When(Condition::Not(Box::new(once)));
    Ok(ModeGroup { shown, ..group_of(ORDER, key!("cam-copies-order"), &ORDERS)? })
}

/// The slot of the operations, `rows`: any number of them, those selected before the command taken at once.
fn rows_slot(rows: &SlotKey) -> SlotSpec {
    SlotSpec {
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
    }
}

/// The tool.
pub(crate) struct PatternTool {
    spec: ToolSpec,
    bench: WorkbenchId,
    rows: SlotKey,
    at: SlotKey,
    kind: ModeKey,
    order: ModeKey,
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
            modes: vec![group_of(KIND, key!("cam-copies-kind"), &KINDS)?, order_group(&kind)?],
            switches: Vec::new(),
            presses: Vec::new(),
            slots: vec![rows_slot(&rows), centre_slot(&rows)?, points_slot(&rows)?],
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
        let at = SlotKey::new(AT)?;
        let order = ModeKey::new(ORDER)?;
        Ok(PatternTool { spec, bench: bench.clone(), rows, at, kind, order, fields: keys, lay, section })
    }

    /// The request the tool holds now: the operations picked, the kind chosen, the numbers typed, the points picked
    /// where the copies stand at points.
    fn drafted_request(&self, state: &ToolState, read: &ToolRead<'_>) -> Draft {
        let mut picks = Vec::new();
        for slot in [&self.rows, &self.at] {
            if self.spec.slot(slot).is_none_or(|spec| !spec.shown.holds(state)) {
                continue;
            }
            let held = slot_puts(state, slot);
            if held.is_empty() {
                return Draft::Waiting(Wanted::Slot(slot.clone()));
            }
            picks.extend(held);
        }
        if let Some(field) = usual::unread(&self.spec, state, read) {
            return Draft::Waiting(field);
        }
        let values = self
            .fields
            .iter()
            .filter_map(|field| {
                let number = usual::field_number(state, field, read)?;
                Some(FieldSet { field: field.clone(), input: ValueInput::Literal(number) })
            })
            .collect();
        let choices = [&self.kind, &self.order].into_iter().filter_map(|group| state.chosen(group)).collect();
        Draft::Ready(Product::Section(SectionRequest {
            picks,
            values,
            choices,
            ..SectionRequest::of(&self.bench, &self.lay)
        }))
    }

    /// The copies asked and the section they are laid in; `Ok(None)` while no operation is picked.
    fn drafted(&self, state: &ToolState, read: &ToolRead<'_>) -> Result<Option<Drafted<CopiesAsk>>, Refusal> {
        drafted(self.drafted_request(state, read), read, &self.section, copies_asked)
    }

    /// `state` showing the copies its operations are cut at; as it is where they are cut once or at unlike copies.
    fn showing_laid(&self, state: ToolState, read: &ToolRead<'_>) -> ToolState {
        let Ok(section) = self.section.held_in(read.doc) else { return state };
        let named = state.values(&self.rows).iter().filter_map(record_in::<OperationId>);
        let laid: Vec<&CamOperation> = named.filter_map(|row| section.operation(row.id)).collect();
        let Some(first) = laid.first() else { return state };
        if first.copies.is_one() || laid.iter().any(|op| op.copies != first.copies) {
            return state;
        }
        let shown = copies_shown(&first.copies);
        let by_parts = laid.iter().any(|op| op.order == CopiesOrder::WholePart);
        let mut state = state;
        if let Ok(choice) = ChoiceKey::new(if by_parts { WHOLE } else { EACH }) {
            state.modes.insert(self.order.clone(), choice);
        }
        if let Ok(choice) = ChoiceKey::new(shown.kind) {
            state.modes.insert(self.kind.clone(), choice);
        }
        state.slots.insert(self.at.clone(), SlotFill::of(shown.picks));
        shown.fields.iter().fold(state, |state, field| with_number(state, field.code, field.number))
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
        let of_rest = |id: &OperationId| held.operation(*id).is_some_and(|op| op.kind.cuts() == CutsWhat::Rest);
        if ask.order == CopiesOrder::WholePart && ask.rows.iter().any(of_rest) {
            let phrase = Phrase::new(key!("cam-copies-rest-together"));
            derived.says.push(Notice { tone: Tone::Info, phrase });
        }
        // each operation keeps its place in the plan: the facings above it leave its top
        let paths = Paths::new(crate::setup_bodies::BodiesOf { held: &held, sides: sides.as_ref() }, keys);
        let mut first = 0_u32;
        for id in &ask.rows {
            let Some(draft) = held.operation(*id).and_then(|op| held.draft(op)) else { continue };
            let draft = qymcad_cam::OperationDraft { copies: ask.copies.clone(), ..draft };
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
    /// reading of the request ([`crate::named::every_named`]). Operations all cut at the same copies already show
    /// those on the bar and in the fields, not the numbers typed last.
    fn start(&self, start: &ToolStart, read: &ToolRead<'_>) -> Result<ToolState, Refusal> {
        let state = usual::start_from_selection(&self.spec, start);
        Ok(self.showing_laid(state, read))
    }

    /// A click on a path in the view or on the row of an operation of the plan - the row a click with the tool in hand
    /// gives as the record itself - toggles the operation; a click on a copy of a part names the centre of copies laid
    /// round one ([`centre_hit`]) and is not taken otherwise, nor is one on a clamp; one on a point or a circle of a
    /// sketch toggles it while the copies stand at points.
    fn hit(&self, state: &ToolState, pick: &Pick, read: &ToolRead<'_>) -> HitAnswer {
        if let Ok(held) = self.section.held_in(read.doc) {
            let chain = ChainRead::of_tool(read, SectionHeld { section: &held, own: &self.section });
            if let Some(centred) = centre_hit(&self.spec, state, pick, chain) {
                return centred;
            }
        }
        match usual::fill_by_wants(&self.spec, state, pick) {
            HitAnswer::Fill(put) | HitAnswer::Toggle(put)
                if put.slot == self.rows && record_in::<OperationId>(&put.value).is_none() =>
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
        let mut derived = self.preview(state, read);
        let centre = self.spec.slots.iter().find(|slot| slot.key.as_str() == CENTRE);
        derived.words.extend(centre.and_then(|slot| slot_asks(slot, state)));
        derived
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
        Some(Refusal::said(Phrase::new(key!("cam-pattern-missed")), qymcad_doc::RefusalPlace::Whole))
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
    /// a count, a step, an angle or a centre typed, do the same; at points of a sketch with none picked it asks for
    /// them. A curve clicked with no operation picked is no operation.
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
        let mut modes = modes;
        modes.push(ModeCase {
            mode: ModeIs { group: self.order.clone(), choice: ChoiceKey::new(WHOLE)? },
            outcome: ModeOutcome::Builds(built),
        });
        modes.push(ModeCase {
            mode: ModeIs { group: self.kind.clone(), choice: ChoiceKey::new(POINTS)? },
            outcome: ModeOutcome::Refuses(RefusalKind::Said(builtin(key!("cam-copies-points-ask")))),
        });
        Ok(ToolContract { typical, modes, curves: curves_refused(key!("cam-pattern-ask")), ..base })
    }
}
