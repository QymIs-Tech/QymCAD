//! What the tools of the Machining share: the spec of a number a field takes, the budget their contracts hold them to,
//! the request a tool of the section holds, the check of its path before Enter, and a group of the bar whose spec holds
//! one choice listed first before the live ones, and the beginning and the end of the preview of an operation. The one
//! job owned here: the parts
//! every tool of the section is made of, written once.

use std::ops::RangeInclusive;
use std::sync::Arc;

use qymcad_cam::{Before, OperationId};
use qymcad_doc::{Refusal, Section, ValueInput};
use qymcad_math::{Angle, tol};
use qymcad_notice::Notice;
use qymcad_ops::DerivedFacts;
use qymcad_phrase::Phrase;
use qymcad_raster::{Overlay, OverlayList};
use qymcad_tool::kit::{KitFault, builtin};
use qymcad_tool::{
    Aim, BoxRow, Budget, Condition, Derived, Draft, DraftRefusal, FieldAnchor, FieldDefault, FieldEntry, FieldKey,
    FieldOrigin, FieldSet, FieldSpec, FieldValue, InputRef, Lit, ModeIs, Naming, OpCode, OptionOf, OptionWords,
    Product, SectionRequest, Shown, SlotKey, SlotPut, SlotSpec, SwitchIs, SwitchKey, SwitchLook, SwitchSpec,
    ToolContract, ToolRead, ToolSpec, ToolState, Wanted, WorkbenchId, usual,
};
use qymcad_value::{NumberKind, Quantity, Range, ValueSpec, ZeroRule};

use crate::chain::{ChainRead, SectionHeld};
use crate::cuts::{OperationAsked, operation_asked};
use crate::kept::OwnSection;
use crate::kit::KitAt;
use crate::named::{OperationSort, named, put_of, reopened};
use crate::op_bar::{Going, OpBar};
use crate::op_rates::Rates;
use crate::path_view::{PathFound, PathKeys, PathSaid, Paths, draft_seen};
use crate::picked::PathLook;
use crate::section::told;
use crate::setup_bodies::BodiesOf;

/// How long Apply of a tool of the Machining may take in its contract, and one frame: one step of the document's
/// section takes well under 10 s, a frame of the preview under 2 s, on the machine that runs the contracts.
pub(crate) const CONTRACT_BUDGET: Budget =
    Budget { apply: std::time::Duration::from_secs(10), frame: std::time::Duration::from_millis(2000) };

/// The most a length of a tool takes, mm: a metre, past any part of a router's table.
pub(crate) const MOST_LENGTH: f64 = 1000.0;

/// A CONSTANT RANGE OF A FIELD of the Machining. It always makes a range; were it to fail, the field would take any
/// number (the range of a parameter) and the section's check would refuse what the toolpath does not take.
pub(crate) fn field_range(range: RangeInclusive<f64>) -> Range {
    Range::new(range).unwrap_or(qymcad_ops::param_spec().range)
}

/// The spec of a number of `quantity` above 0 up to `most`.
pub(crate) fn bounded_spec(quantity: Quantity, most: f64) -> ValueSpec {
    let range = field_range(tol::WELD.mm..=most);
    ValueSpec { quantity, range, number: NumberKind::Real, zero: ZeroRule::Refused }
}

/// The spec of a count from 1 up to `most`.
pub(crate) fn count_spec(most: u32) -> ValueSpec {
    let range = field_range(1.0..=f64::from(most));
    ValueSpec { quantity: Quantity::Count, range, number: NumberKind::Whole, zero: ZeroRule::Refused }
}

/// A field in the box of a tool, shown once something is picked.
pub(crate) struct BoxField {
    /// Its code.
    pub(crate) code: &'static str,
    /// Its words.
    pub(crate) caption: qymcad_phrase::Key,
    /// What it takes.
    pub(crate) value: ValueSpec,
    /// What it first holds.
    pub(crate) default: FieldDefault,
    /// What else it is shown by; `None` for one shown at all times.
    pub(crate) when: Option<Condition>,
}

/// The switch `code` on: what a field is shown by.
///
/// # Errors
///
/// The code is no code.
pub(crate) fn switch_on(code: &str) -> Result<Condition, KitFault> {
    Ok(Condition::Switch(SwitchIs { key: SwitchKey::new(code)?, is: Lit::On }))
}

/// THE FIELD `field` PUT INTO THE BOX OF `spec`, shown once something is picked in `picked` and what else it
/// is shown by holds.
///
/// # Errors
///
/// A code is no code: a fault of this crate's own data.
pub(crate) fn put_field(spec: &mut ToolSpec, picked: &SlotKey, field: BoxField) -> Result<(), KitFault> {
    let BoxField { code, caption, value, default, when } = field;
    let mut shown = vec![Condition::Filled(picked.clone())];
    shown.extend(when);
    spec.fields.push(FieldSpec {
        key: FieldKey::new(code)?,
        caption: builtin(caption),
        value: FieldValue::Own(value),
        default,
        anchor: FieldAnchor::InBox,
        naming: Naming::Plain,
        shown: Shown::When(Condition::All(shown)),
    });
    Ok(())
}

/// The row of the field `code` in the box of the tool of `spec`; `None` for a tool that has no such field.
pub(crate) fn field_row(spec: &ToolSpec, code: &str) -> Option<BoxRow> {
    spec.fields.iter().find(|field| field.key.as_str() == code).map(|field| BoxRow::of(&field.key))
}

/// The words of a switch of the bar.
pub(crate) struct TickWords {
    /// What it is called.
    pub(crate) word: qymcad_phrase::Key,
    /// What it does.
    pub(crate) hint: qymcad_phrase::Key,
}

/// A switch on the bar of a tool, off until pressed.
pub(crate) fn tick(key: &SwitchKey, words: &TickWords) -> SwitchSpec {
    SwitchSpec {
        key: key.clone(),
        word: builtin(words.word),
        default: Lit::Off,
        shown: Shown::Always,
        hint: Some(builtin(words.hint)),
        look: SwitchLook::Tick,
    }
}

/// A field holding the number `held` of the record reopened.
pub(crate) fn kept(held: f64) -> FieldEntry {
    FieldEntry::of_input(&ValueInput::Literal(held), FieldOrigin::Reopened)
}

/// `state` with the field `code` holding `held` of the record reopened.
pub(crate) fn with_number(state: ToolState, code: &str, held: f64) -> ToolState {
    let mut state = state;
    if let Ok(key) = FieldKey::new(code) {
        state.fields.insert(key, kept(held));
    }
    state
}

/// `state` with the switch `code` standing `is`.
pub(crate) fn with_switch(state: ToolState, code: &str, is: Lit) -> ToolState {
    let mut state = state;
    if let Ok(key) = SwitchKey::new(code) {
        state.switches.insert(key, is);
    }
    state
}

/// What the request of a tool of the section is made of.
pub(crate) struct DraftAsk<'a> {
    /// The tool's spec: its fields are read.
    pub(crate) spec: &'a ToolSpec,
    /// The workbench.
    pub(crate) bench: &'a WorkbenchId,
    /// The slot its picks stand in.
    pub(crate) slot: &'a SlotKey,
    /// What it holds in its other slots.
    pub(crate) also: Vec<SlotPut>,
    /// The operation that makes a record, and the one that changes the record reopened.
    pub(crate) ops: Ops<'a>,
    /// The choices of its bar.
    pub(crate) choices: Vec<ModeIs>,
    /// The switches of its bar.
    pub(crate) switches: Vec<SwitchIs>,
}

/// The operation that makes a record of a tool, and the one that changes the one reopened.
#[derive(Clone, Copy)]
pub(crate) struct Ops<'a> {
    /// Makes one.
    pub(crate) add: &'a OpCode,
    /// Changes the one reopened.
    pub(crate) change: &'a OpCode,
}

/// What the slot `slot` of `state` holds, as a request carries it.
pub(crate) fn slot_puts(state: &ToolState, slot: &SlotKey) -> Vec<SlotPut> {
    state.values(slot).iter().map(|value| SlotPut { slot: slot.clone(), value: *value }).collect()
}

/// What `slot` asks for while it is shown and holds nothing, for the plate of its tool.
pub(crate) fn slot_asks(slot: &SlotSpec, state: &ToolState) -> Option<OptionWords> {
    (slot.shown.holds(state) && state.values(&slot.key).is_empty()).then(|| OptionWords {
        of: OptionOf::Slot(slot.key.clone()),
        word: Phrase::of_key(slot.ask.clone()),
        hint: None,
    })
}

/// THE REQUEST A TOOL OF THE SECTION HOLDS NOW: the picks of its slot, the numbers its fields read (a formula of the
/// document's names worked out here, as the section reads no names; a field not worked out yet, and one the tool
/// itself offers that nobody typed, left out: the reading takes what it offers now), its choices and switches;
/// reopened on an operation, it changes that operation, named in its slot, else it makes one. Waiting while nothing
/// is picked.
pub(crate) fn section_draft(state: &ToolState, read: &ToolRead<'_>, ask: DraftAsk<'_>) -> Draft {
    let DraftAsk { spec, bench, slot, also, ops, choices, switches } = ask;
    let mut picks = slot_puts(state, slot);
    if picks.is_empty() {
        return Draft::Waiting(Wanted::Slot(slot.clone()));
    }
    if let Some(field) = usual::unread(spec, state, read) {
        return Draft::Waiting(field);
    }
    picks.extend(also);
    let values = spec
        .fields
        .iter()
        .filter(|field| !(field.default.by_hook() && state.untouched(&field.key)))
        .filter_map(|field| {
            let number = usual::field_number(state, &field.key, read)?;
            Some(FieldSet { field: field.key.clone(), input: ValueInput::Literal(number) })
        })
        .collect();
    let op = match reopened::<OperationId>(state.editing).and_then(put_of) {
        Some(named) => {
            picks.push(named);
            ops.change.clone()
        }
        None => ops.add.clone(),
    };
    Draft::Ready(Product::Section(SectionRequest {
        bench: bench.clone(),
        op,
        choices,
        switches,
        values,
        words: Vec::new(),
        picks,
    }))
}

/// What a tool holds now, read off the section, with the data it was read against.
pub(crate) struct Drafted<A> {
    /// What it asks: an operation, the drillings found.
    pub(crate) asked: A,
    /// The section as the document holds it.
    pub(crate) held: Arc<qymcad_cam::CamSection>,
    /// The section as the document keeps it, with the copies of the parts; `None` for a document that holds none.
    pub(crate) sides: Option<Section>,
    /// Where it stands in the plan of its setup: before the operation a request to change names, at the end for one
    /// added.
    pub(crate) before: Before,
    /// What the paths of the section and the stock between them are held under.
    pub(crate) keys: Arc<PathKeys>,
}

impl<A> Drafted<A> {
    /// The paths of the section it is read against, and where its parts are read from.
    pub(crate) fn paths(&self) -> Paths<'_> {
        Paths::new(BodiesOf { held: &self.held, sides: self.sides.as_ref() }, Arc::clone(&self.keys))
    }
}

/// WHAT THE REQUEST `draft` OF A TOOL ASKS, read by `asked` off the section `own` of the document `read` shows: what
/// the preview draws. `Ok(None)` while the request waits for a pick.
///
/// # Errors
///
/// The section that does not read, the refusal of a request that names nothing to make.
pub(crate) fn drafted<A>(
    draft: Draft,
    read: &ToolRead<'_>,
    own: &OwnSection,
    asked: impl FnOnce(&SectionRequest, ChainRead<'_>) -> Result<A, Refusal>,
) -> Result<Option<Drafted<A>>, Refusal> {
    let Draft::Ready(Product::Section(request)) = draft else { return Ok(None) };
    let held = own.held_in(read.doc)?;
    let before = named::<OperationId>(&request).map_or(Before::End, Before::Op);
    let asked = asked(&request, ChainRead::of_tool(read, SectionHeld { section: &held, own }))?;
    let sides = read.doc.section(own.code()).cloned();
    let keys = own.paths_of(BodiesOf { held: &held, sides: sides.as_ref() }).keys();
    Ok(Some(Drafted { asked, held, sides, before, keys }))
}

/// THE OPERATION OF `sort` A TOOL HOLDS NOW: its request `draft` read ([`drafted`]) by the one reading of an operation.
///
/// # Errors
///
/// Those of [`drafted`].
pub(crate) fn operation_drafted(
    draft: Draft,
    read: &ToolRead<'_>,
    own: &OwnSection,
    sort: OperationSort,
) -> Result<Option<Drafted<OperationAsked>>, Refusal> {
    drafted(draft, read, own, |request, chain| operation_asked(request, chain, sort))
}

/// THE OPERATIONS OF `sort` A TOOL HOLDS NOW, one to each request its add is read as ([`crate::cuts::asks_of`]: for
/// holes on several copies, one to a copy), each read by [`operation_drafted`]; the first is what the bar shows. One
/// entry for a request that waits or is refused.
pub(crate) fn operations_drafted(
    draft: Draft,
    read: &ToolRead<'_>,
    own: &OwnSection,
    sort: OperationSort,
) -> Vec<Result<Option<Drafted<OperationAsked>>, Refusal>> {
    let Draft::Ready(Product::Section(request)) = &draft else {
        return vec![operation_drafted(draft, read, own, sort)];
    };
    // only an add is split: a change of one operation reopened stays one request, its refusal of two copies seen
    // before Enter as at Enter
    if request.op.as_str() != crate::cam_step::CamStep::Add(sort).code() {
        return vec![operation_drafted(draft, read, own, sort)];
    }
    crate::cuts::asks_of(request, own, sort)
        .into_iter()
        .map(|one| operation_drafted(Draft::Ready(Product::Section(one)), read, own, sort))
        .collect()
}

/// THE PATHS OF THE OPERATIONS `rest` drawn into `derived` beside the one its preview was finished with: what a tool of
/// holes picked on several copies shows of the copies after the first, with what the reading of each said; a refusal
/// said.
pub(crate) fn with_rest(mut derived: Derived, rest: Rest<'_>) -> Derived {
    // the first draft is the one the preview was finished with: the rest stand after it
    let mut drafted = rest.drafted.into_iter();
    for place in 1_u32.. {
        let Some(one) = drafted.next() else { break };
        match one {
            Ok(Some(drafted)) => {
                derived.says.extend(drafted.asked.said.iter().cloned());
                let path = draft_seen(&drafted.asked.operation(), &drafted.paths(), rest.facts, place, drafted.before);
                derived = drawn_into(derived, &path);
            }
            Ok(None) => {}
            Err(refusal) => derived.says.push(Notice::of(&refusal)),
        }
    }
    derived
}

/// The operations a tool of holes drafted on the copies after the first, and the seat their paths are asked of.
pub(crate) struct Rest<'a> {
    /// Each operation drafted, or why not.
    pub(crate) drafted: Vec<Result<Option<Drafted<OperationAsked>>, Refusal>>,
    /// The seat of derived values.
    pub(crate) facts: &'a dyn DerivedFacts,
}

/// THE PATHS OF THE DRAFTS `ops` OF ONE TOOL drawn into `derived`, each asked of the seat at its place from
/// `at.first` on ([`draft_seen`]): its runs laid, nothing while it is computed, its refusal said.
pub(crate) fn drafts_drawn<'o>(
    mut derived: Derived,
    ops: impl Iterator<Item = &'o qymcad_cam::OperationDraft>,
    at: DraftsAt<'_>,
) -> Derived {
    let mut ops = ops;
    for place in at.first.. {
        let Some(op) = ops.next() else { break };
        derived = drawn_into(derived, &draft_seen(op, at.paths, at.facts, place, at.before));
    }
    derived
}

/// Where the drafts of one tool are asked for their paths: the section, the seat, and the place of the first.
#[derive(Clone, Copy)]
pub(crate) struct DraftsAt<'a> {
    /// The section the drafts are read against.
    pub(crate) paths: &'a Paths<'a>,
    /// The seat of derived values.
    pub(crate) facts: &'a dyn DerivedFacts,
    /// The place of the first draft among those of its tool.
    pub(crate) first: u32,
    /// Where the drafts stand in the plan of their setup.
    pub(crate) before: Before,
}

/// Why the path `seen` keeps Enter from applying: refused, or still being computed; `None` once it stands.
fn refusal_of(seen: crate::derived::Seen<Arc<PathFound>>) -> Option<Refusal> {
    match seen {
        crate::derived::Seen::Ready(_) => None,
        crate::derived::Seen::Waiting => Some(told(&PathSaid::Computing)),
        crate::derived::Seen::Refused(why) => Some(told(&PathSaid::Refused { why })),
    }
}

/// THE FIRST REFUSAL OF THE PATHS OF `ops`, drafts of one tool in their order, asked of the seat `facts`
/// ([`draft_seen`]): refused, or still being computed; `None` once every one stands.
pub(crate) fn paths_refused<'o>(
    ops: impl Iterator<Item = &'o qymcad_cam::OperationDraft>,
    paths: &Paths<'_>,
    facts: &dyn DerivedFacts,
    before: Before,
) -> Option<Refusal> {
    let mut ops = ops;
    for place in 0_u32.. {
        let op = ops.next()?;
        if let Some(refusal) = refusal_of(draft_seen(op, paths, facts, place, before)) {
            return Some(refusal);
        }
    }
    None
}

/// Where the path of a draft is asked: the seat of derived values, and the place of the draft among those of its tool.
#[derive(Clone, Copy)]
struct DraftAt<'a> {
    facts: &'a dyn DerivedFacts,
    place: u32,
}

/// `path` drawn into `derived`: its runs laid in the world and what it leaves uncut said, nothing while it is computed,
/// its refusal said.
fn drawn_into(mut derived: Derived, path: &crate::derived::Seen<Arc<PathFound>>) -> Derived {
    match path {
        crate::derived::Seen::Ready(found) => {
            derived.inputs =
                std::mem::take(&mut derived.inputs).with(Overlay::Kept(found.runs.looking(PathLook::Bright)));
            derived.says.extend(found.path.uncut.as_ref().map(|uncut| Notice::of(uncut)));
        }
        crate::derived::Seen::Waiting => {}
        crate::derived::Seen::Refused(phrase) => {
            derived.says.push(Notice { tone: qymcad_phrase::Tone::Refusal, phrase: phrase.clone() });
        }
    }
    derived
}

/// THE REQUESTS OF A TOOL CHECKED BEFORE ENTER, each as [`checked`] checks one: the request `draft` makes while every
/// operation `drafted` reads and computes its path; else the first refusal.
pub(crate) fn checked_each(drafted: Rest<'_>, draft: impl FnOnce() -> Draft) -> Draft {
    let facts = drafted.facts;
    let mut every = drafted.drafted.into_iter();
    let mut refused = None;
    for place in 0_u32.. {
        let Some(one) = every.next() else { break };
        refused = path_refused(one, DraftAt { facts, place });
        if refused.is_some() {
            break;
        }
    }
    match refused {
        None => draft(),
        Some(refusal) => Draft::Refused(DraftRefusal { refusal, at: InputRef::Whole }),
    }
}

/// THE REQUEST OF A TOOL CHECKED BEFORE ENTER: the request `draft` makes once the operation `drafted` reads and its
/// path is computed ([`draft_seen`]); else the refusal, said where the tool is, so Enter makes nothing a path refuses -
/// and nothing while the path is still being computed. A tool waiting for a pick gives its request as it is.
pub(crate) fn checked(
    drafted: Result<Option<Drafted<OperationAsked>>, Refusal>,
    facts: &dyn DerivedFacts,
    draft: impl FnOnce() -> Draft,
) -> Draft {
    checked_each(Rest { drafted: vec![drafted], facts }, draft)
}

/// Why the operation `drafted` makes no path yet: its reading or its path refused, or its path still being computed;
/// `None` while it waits for a pick or once its path stands.
fn path_refused(drafted: Result<Option<Drafted<OperationAsked>>, Refusal>, at: DraftAt<'_>) -> Option<Refusal> {
    let drafted = match drafted {
        Ok(Some(drafted)) => drafted,
        Ok(None) => return None,
        Err(refusal) => return Some(refusal),
    };
    refusal_of(draft_seen(&drafted.asked.operation(), &drafted.paths(), at.facts, at.place, drafted.before))
}

/// THE CHOICE A GROUP OF THE BAR HOLDS IN ITS SPEC, listed first before the choices the take lists live: the fresh tool
/// of the diameter typed, no machine.
#[derive(Clone, Copy)]
pub(crate) struct FirstChoice {
    /// The code of its key.
    pub(crate) code: &'static str,
    /// Its words.
    pub(crate) word: qymcad_phrase::Key,
}

impl FirstChoice {
    /// THE GROUP `key` captioned `caption`: the spec holds this choice alone, the take lists the live ones after it.
    ///
    /// # Errors
    ///
    /// The code of the choice is no code.
    pub(crate) fn group(
        self,
        key: &qymcad_tool::ModeKey,
        caption: qymcad_phrase::Key,
    ) -> Result<qymcad_tool::ModeGroup, KitFault> {
        let first = qymcad_tool::ChoiceKey::new(self.code)?;
        let word = builtin(self.word);
        let choices = vec![qymcad_tool::ModeChoice { key: first.clone(), word, icon: None, hint: None }];
        Ok(qymcad_tool::ModeGroup {
            caption: Some(builtin(caption)),
            ..qymcad_tool::ModeGroup::plain(key.clone(), choices, first)
        })
    }

    /// The choice as the live list shows it, first.
    pub(crate) fn live(self) -> Option<qymcad_tool::LiveChoice> {
        let key = qymcad_tool::ChoiceKey::new(self.code).ok()?;
        Some(qymcad_tool::LiveChoice { key, name: qymcad_phrase::DisplayName::Made(Phrase::new(self.word)) })
    }
}

/// The parts of a degree an angle is shown to: 1e-9, past the last digit an angle kept in radians comes back by - 3 deg
/// comes back as 3.0000000000000004, and a record opened and left alone would be another one.
const DEGREE_PARTS: f64 = 1e9;

/// `angle` in degrees, as it was typed.
pub(crate) fn in_degrees(angle: Angle) -> f64 {
    (angle.to_degrees() * DEGREE_PARTS).round() / DEGREE_PARTS
}

/// What the preview of a tool of the section is drawn from: its bar, the section it reads, the tool as it stands and
/// the document.
#[derive(Clone, Copy)]
pub(crate) struct PreviewOf<'a, 'r> {
    /// The bar of the operation: the setup, the tool and the rest chosen on it.
    pub(crate) bar: &'a OpBar,
    /// The section the tool reads.
    pub(crate) section: &'a OwnSection,
    /// The tool as it stands.
    pub(crate) state: &'a ToolState,
    /// The document.
    pub(crate) read: &'a ToolRead<'r>,
}

/// The preview of a tool of the section opened, or what it shows while no operation is drafted.
pub(crate) enum Opened {
    /// An operation drafted: its bar shown, the tool to add its own and finish it ([`Seen::finished`]).
    Drafted(Box<Seen>),
    /// Nothing drafted: an empty preview while the request waits for a pick, or the refusal said.
    Shown(Box<Derived>),
}

/// An operation drafted by a tool, its bar shown: what the tool adds its own to before the preview is finished.
pub(crate) struct Seen {
    /// The preview so far.
    pub(crate) derived: Derived,
    /// What the request asks.
    pub(crate) asked: OperationAsked,
    /// The section as the document holds it.
    pub(crate) held: Arc<qymcad_cam::CamSection>,
    /// The section as the document keeps it, with the copies of the parts; `None` for a document that holds none.
    pub(crate) sides: Option<Section>,
    /// The operation asked, with its tool whole.
    pub(crate) op: qymcad_cam::OperationDraft,
    /// Where it stands in the plan of its setup.
    pub(crate) before: Before,
    /// What the paths of the section and the stock between them are held under.
    keys: Arc<PathKeys>,
}

/// THE PREVIEW OF THE OPERATION `drafted` OPENED, the one beginning of the preview of every tool of the section:
/// nothing while the request waits for a pick, its refusal said, otherwise its bar shown over the setup it goes into.
pub(crate) fn opened(of: PreviewOf<'_, '_>, drafted: Result<Option<Drafted<OperationAsked>>, Refusal>) -> Opened {
    let Drafted { asked, held, sides, before, keys } = match drafted {
        Ok(Some(drafted)) => drafted,
        Ok(None) => return Opened::Shown(Box::default()),
        Err(refusal) => {
            return Opened::Shown(Box::new(Derived { says: vec![Notice::of(&refusal)], ..Derived::default() }));
        }
    };
    let op = asked.operation();
    let goes = Going { op: &op, kit: KitAt::of_read(of.read, of.section, op.setup) };
    let derived = of.bar.shown_in(of.state, &held, goes);
    Opened::Drafted(Box::new(Seen { derived, asked, held, sides, op, before, keys }))
}

impl Seen {
    /// The path of the operation as the section holds its setup and its part, asked of the seat `facts`
    /// ([`draft_seen`]).
    pub(crate) fn path(&self, facts: &dyn DerivedFacts) -> crate::derived::Seen<Arc<PathFound>> {
        let of = BodiesOf { held: &self.held, sides: self.sides.as_ref() };
        draft_seen(&self.op, &Paths::new(of, Arc::clone(&self.keys)), facts, 0, self.before)
    }

    /// THE PREVIEW FINISHED, the one end of the preview of every tool of the section: the rates the program offers,
    /// what the request said, and `path` drawn in the world, nothing while it is computed, or its refusal said.
    pub(crate) fn finished(self, path: &crate::derived::Seen<Arc<PathFound>>) -> Derived {
        let Seen { mut derived, asked, op, .. } = self;
        derived.defaults.extend(Rates::from(&op.kind).offered());
        derived.defaults.extend(crate::op_heights::offered(&op.kind));
        derived.says.extend(asked.said);
        derived.inputs = OverlayList::default();
        drawn_into(derived, path)
    }
}

/// The fixture a contract of a tool stands on, and what it picks there.
pub(crate) struct ContractOn {
    /// The code of the fixture.
    pub(crate) fixture: &'static str,
    /// What is picked on it before the command.
    pub(crate) picks: Vec<Aim>,
}

/// What a tool that changes the section does on the fixture of its contract.
pub(crate) struct ChangeOn {
    /// The fixture and its picks.
    pub(crate) on: ContractOn,
    /// The records the section holds after Enter ([`crate::Machining`]'s count of the parts, setups, clamps, programs
    /// and rows).
    pub(crate) records: u32,
    /// The name of the one undo step Enter makes.
    pub(crate) undo: qymcad_phrase::Key,
}

/// THE CONTRACT OF A TOOL THAT CHANGES THE SECTION: [`unchanged_contract`] whose Enter makes `change.records` records
/// in one side file, as one undo step named `change.undo`, in the root part too; a click above the table is a miss.
///
/// # Errors
///
/// The code of the fixture is no code.
pub(crate) fn changing_contract(spec: &ToolSpec, change: ChangeOn) -> Result<ToolContract, KitFault> {
    use qymcad_tool::{ContextCase, ContextKind, ModeOutcome, Outcome, RefusalKind, SectionOutcome, WrongAim};
    let made = Outcome::Section(SectionOutcome { code: crate::CODE.to_owned(), sides: 1, records: change.records });
    Ok(ToolContract {
        wrong: vec![WrongAim { aim: Aim::Space(crate::setup_tool::ABOVE_THE_TABLE), refused: RefusalKind::Missed }],
        result: made.clone(),
        undo: Some(builtin(change.undo)),
        undo_steps: 1,
        contexts: vec![ContextCase { context: ContextKind::RootPart, outcome: ModeOutcome::Builds(made) }],
        ..unchanged_contract(spec, change.on)?
    })
}

/// THE CONTRACT OF A TOOL THAT CHANGES NOTHING ON ITS FIXTURE: taken by its command with `on.picks` picked on
/// `on.fixture`, it stands, and Enter changes nothing - in the root part too. A tool whose fixture holds what it works
/// on asks more than this, its fields over it.
///
/// # Errors
///
/// The code of the fixture is no code.
pub(crate) fn unchanged_contract(spec: &ToolSpec, on: ContractOn) -> Result<ToolContract, KitFault> {
    use qymcad_tool::{ContextCase, ContextKind, ModeOutcome, Outcome, TakenBy};
    Ok(ToolContract {
        tool: spec.id.clone(),
        taken: TakenBy::Command,
        fixture: qymcad_tool::kit::fixture(on.fixture)?,
        fixtures: Vec::new(),
        picks: on.picks,
        wrong: Vec::new(),
        typical: Vec::new(),
        items: Vec::new(),
        sequences: Vec::new(),
        reopened: Vec::new(),
        words: Vec::new(),
        modes: Vec::new(),
        switches: Vec::new(),
        result: Outcome::Unchanged,
        node: None,
        undo: None,
        undo_steps: 0,
        kernel_refusal: None,
        upstream: None,
        dependency: None,
        contexts: vec![ContextCase {
            context: ContextKind::RootPart,
            outcome: ModeOutcome::Builds(Outcome::Unchanged),
        }],
        curves: Vec::new(),
        budget: CONTRACT_BUDGET,
        skips: Vec::new(),
    })
}

/// A CHOICE OF A GROUP OF THE BAR BY THEIR CODES: what a contract tries, what a record reopened puts back, what a
/// request asks - made a mode of the bar by one door.
#[derive(Clone, Debug)]
pub(crate) struct ChoiceOf {
    /// The code of the group.
    pub(crate) group: &'static str,
    /// The code of the choice.
    pub(crate) code: String,
}

impl ChoiceOf {
    /// The choice `code` of the group `group`.
    pub(crate) fn of(group: &'static str, code: &str) -> ChoiceOf {
        ChoiceOf { group, code: code.to_owned() }
    }

    /// The choice as a mode of the bar.
    ///
    /// # Errors
    ///
    /// A code is no code: a fault of this crate's own data.
    pub(crate) fn mode(&self) -> Result<ModeIs, KitFault> {
        Ok(ModeIs { group: qymcad_tool::ModeKey::new(self.group)?, choice: qymcad_tool::ChoiceKey::new(&self.code)? })
    }
}
