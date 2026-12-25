//! The points a tool's contract is checked at, generated from its spec and its contract, and what a contract lacks
//! or says against its spec.

mod facts;

use qymcad_phrase::{Arg, Phrase, Said, Tone, key};

use super::{
    About, Aim, CaseNumber, Check, CheckPoint, ContractPoint, CurveKind, EntryDoor, Outcome, SequenceOutcome, Skip,
    SkipWhy, TakenBy, ToolContract,
};
use crate::{FieldKey, FieldValue, ModeIs, Origin, PressKey, SlotKey, SwitchIs, ToolSpec, ToolStart, usual};
use facts::Facts;

/// What a contract lacks or says against its spec.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ContractGap {
    /// The contract is of another tool.
    OtherTool,
    /// The tool has slots and no wrong pick is described.
    NoWrongPicks,
    /// A field of the tool has no typical value.
    NoTypical {
        /// The field.
        field: FieldKey,
    },
    /// A typical value of a field the tool does not have.
    TypicalOfNoField {
        /// The field.
        field: FieldKey,
    },
    /// A mode case of a mode the tool does not have.
    ModeOfNoMode {
        /// The mode.
        mode: ModeIs,
    },
    /// A tool that changes the document with no named undo step, or not exactly one step per Apply.
    UndoNotOneStep,
    /// A tool that reopens a kind of node and puts another, or none.
    NodeNotReopened,
    /// A tool that changes the view or nothing with a result other than unchanged.
    ViewToolChanges,
    /// A node tool with no change upstream described.
    NoUpstream,
    /// A node tool with no node downstream described.
    NoDependency,
    /// A skip whose reason does not hold for the tool.
    SkipContradicted {
        /// The skip.
        skip: Skip,
    },
    /// A switch case of a switch the tool does not have.
    SwitchOfNoSwitch {
        /// The switch.
        switch: SwitchIs,
    },
    /// A field of words with no text described.
    NoWords {
        /// The field.
        field: FieldKey,
    },
    /// A text described for a field that is not of words.
    WordsOfNoField {
        /// The field.
        field: FieldKey,
    },
    /// A value typed on the reopened record of a field the tool does not have, or of a tool that reopens nothing.
    ReopenedOfNoField {
        /// The field.
        field: FieldKey,
    },
    /// A click on a one-shot button the tool's bar does not have.
    PressOfNoPress {
        /// The button.
        press: PressKey,
    },
    /// A number of one value given for a field that does not take a number per value.
    ItemOfNoField {
        /// The field.
        field: FieldKey,
    },
    /// A run of clicks said to fill a slot the tool does not have.
    HeldOfNoSlot {
        /// The slot.
        slot: SlotKey,
    },
    /// A run of clicks for a tool with no slot: a click takes nothing.
    SequenceWithoutSlots,
    /// A choice of a mode group shown on a fresh take, other than the one it starts with, that no mode case shows.
    ModeWithoutCase {
        /// The mode.
        mode: ModeIs,
    },
    /// A tool that changes the document with no context of work described.
    NoContexts,
    /// A tool whose slot takes the curves of a sketch with no case for a kind of curve.
    NoCurveCase {
        /// The kind of curve.
        curve: CurveKind,
    },
    /// A case of a kind of curve for a tool none of whose slots takes the curves of a sketch.
    CurveOfNoSlot {
        /// The kind of curve.
        curve: CurveKind,
    },
}

/// What a mode walk takes: a mode of the contract to start and end at, and another choice of its group to take between.
#[derive(Clone, Debug, PartialEq)]
pub struct ModeWalkPair {
    /// The choice the walk starts and ends at.
    pub start: ModeIs,
    /// The other choice of its group, taken between.
    pub between: crate::ChoiceKey,
}

impl ModeWalkPair {
    /// The choice taken between, as a mode.
    #[must_use]
    pub fn second(&self) -> ModeIs {
        ModeIs { group: self.start.group.clone(), choice: self.between.clone() }
    }
}

/// The pair a mode walk takes: the first mode of the contract whose group has another choice cased, and the first such
/// choice; `None` when no group of the contract has two.
#[must_use]
pub fn mode_walk_pair(contract: &ToolContract) -> Option<ModeWalkPair> {
    contract.modes.iter().find_map(|a| {
        let other = contract.modes.iter().find(|b| b.mode.group == a.mode.group && b.mode != a.mode)?;
        Some(ModeWalkPair { start: a.mode.clone(), between: other.mode.choice.clone() })
    })
}

/// The points the harness checks for a tool: generated from its spec and its contract. Each point is run, or skipped
/// with a reason the spec proves; a skip the contract gives is taken only when its reason holds.
///
/// # Errors
///
/// Every [`ContractGap`] of the contract against the spec.
pub fn contract_points(spec: &ToolSpec, contract: &ToolContract) -> Result<Vec<CheckPoint>, Vec<ContractGap>> {
    let facts = Facts::of(spec, contract);
    every_gap(spec, contract, facts)?;
    let mut gathered = Gathered { contract, points: Vec::new() };
    for planned in taking_points(contract, facts) {
        gathered.add(planned.point, planned.about, planned.reason);
    }
    pick_points(&mut gathered, facts);
    field_points(&mut gathered, spec, facts);
    result_points(&mut gathered, facts);
    case_points(&mut gathered);
    Ok(gathered.points)
}

/// The points of a contract gathered in their order.
struct Gathered<'c> {
    contract: &'c ToolContract,
    points: Vec<CheckPoint>,
}

impl Gathered<'_> {
    /// One point: run, or skipped by `reason`, else by the contract's own skip of the whole point. A skip of a part of
    /// a point runs the point: the fields hidden by default are taken field by field, a panel widened by the list
    /// judged by the point itself.
    fn add(&mut self, point: ContractPoint, about: About, reason: Option<SkipWhy>) {
        let explicit = self.contract.skips.iter().find(|s| s.point == point && !s.why.in_part()).map(|s| s.why);
        let check = reason.or(explicit).map_or(Check::Run, Check::Skipped);
        self.points.push(CheckPoint { point, about, check });
    }
}

/// The points every tool has, and those of picking, refusing, stepping back and Enter.
fn pick_points(gathered: &mut Gathered<'_>, facts: Facts<'_>) {
    let contract = gathered.contract;
    let held_drag = contract.taken.drags().then_some(SkipWhy::DragHeld);
    // a press of the view is the tool's first pick, a reopen reads the picks from the node: a take never stands with
    // nothing picked, so Enter waits for nothing
    let pressed = contract.taken.fills().then_some(SkipWhy::TakenByGrab);
    // a tool only reopened has no command to take after a selection, and no click of its own to refuse
    let reopened = matches!(contract.taken, TakenBy::Reopen(_)).then_some(SkipWhy::TakenByGrab);
    let always = [
        ContractPoint::Bar,
        ContractPoint::Cancel,
        ContractPoint::CancelLeavesNoTrace,
        ContractPoint::CancelByButton,
        ContractPoint::Help,
        ContractPoint::Budget,
        ContractPoint::BarStays,
        ContractPoint::Exclusive,
    ];
    for point in always {
        gathered.add(point, About::Tool, None);
    }
    let no_slots = (!facts.slots()).then_some(SkipWhy::NoSlots);
    gathered.add(ContractPoint::Picks, About::Tool, no_slots);
    gathered.add(ContractPoint::WrongPicks, About::Tool, no_slots.or(reopened));
    gathered.add(ContractPoint::EscSteps, About::Tool, no_slots.or(held_drag));
    gathered.add(
        ContractPoint::TakenBefore,
        About::Tool,
        no_slots.or(reopened).or((!facts.taken_before()).then_some(SkipWhy::NothingTakenBefore)),
    );
    gathered.add(
        ContractPoint::EnterWaits,
        About::Tool,
        no_slots.or((!facts.required()).then_some(SkipWhy::NoSlots)).or(held_drag).or(pressed),
    );
}

/// The points of the fields.
fn field_points(gathered: &mut Gathered<'_>, spec: &ToolSpec, facts: Facts<'_>) {
    let no_fields = (!facts.fields()).then_some(SkipWhy::NoFields);
    for point in [ContractPoint::AtGeometry, ContractPoint::Tab, ContractPoint::EveryField] {
        gathered.add(point, About::Tool, no_fields);
    }
    for field in &spec.fields {
        let words = (field.value == FieldValue::Words).then_some(SkipWhy::Words);
        let hidden = facts.hidden_skip(field);
        gathered.add(ContractPoint::ValidValues, About::Field(field.key.clone()), hidden);
        let step = is_placement_step(&field.value).then_some(SkipWhy::PlacementStep);
        // a field hidden on a fresh take is typed into only where a case shows it: its values are checked there
        for point in [ContractPoint::InvalidValues, ContractPoint::ByParameter] {
            gathered.add(point, About::Field(field.key.clone()), words.or(hidden));
        }
        // an operation of an add-on keeps the number its formula came to, not the formula
        let add_on = facts.not_reopened().filter(|why| *why == SkipWhy::AddOnRecord);
        let kept = words.or(step).or(hidden).or(add_on);
        gathered.add(ContractPoint::FormulaKept, About::Field(field.key.clone()), kept);
    }
}

/// Whether a field is a step of a placement: a number the tool writes into the placement of what it makes, stored as
/// a number and reopened at zero.
fn is_placement_step(value: &FieldValue) -> bool {
    matches!(value, FieldValue::Op(crate::OpField::Placement(_)))
}

/// The points of applying, the preview, reopening, what stands upstream and the kernel.
fn result_points(gathered: &mut Gathered<'_>, facts: Facts<'_>) {
    let contract = gathered.contract;
    let view_only = (!facts.operates()).then_some(SkipWhy::ViewOnly);
    for point in [ContractPoint::Apply, ContractPoint::ApplyByButton, ContractPoint::Result, ContractPoint::SaveOpen] {
        gathered.add(point, About::Tool, view_only);
    }
    for case in &contract.contexts {
        gathered.add(ContractPoint::Contexts, About::Context(case.context), view_only);
    }
    gathered.add(ContractPoint::Undo, About::Tool, view_only.map(|_| SkipWhy::NoUndo));
    let previews = view_only.or((!facts.previews()).then_some(SkipWhy::InputsOnly));
    gathered.add(ContractPoint::Preview, About::Tool, previews);
    gathered.add(ContractPoint::PreviewIsResult, About::Tool, previews);
    for point in [ContractPoint::Reopen, ContractPoint::ReopenRoundTrip] {
        gathered.add(point, About::Tool, facts.not_reopened());
    }
    let no_node = facts.no_node().then_some(SkipWhy::NoNode);
    for point in [ContractPoint::Upstream, ContractPoint::Dependency] {
        gathered.add(point, About::Tool, no_node);
    }
    // a tool that only reopens what stands makes no node of its own to stand on a base
    gathered.add(ContractPoint::BaseGone, About::Tool, no_node.or(contract.node.is_none().then_some(SkipWhy::NoNode)));
    for case in &contract.reopened {
        gathered.add(ContractPoint::ReopenedValues, About::Field(case.field.clone()), None);
    }
    let kernel = view_only.or(contract.kernel_refusal.is_none().then_some(SkipWhy::NoKernelWork));
    gathered.add(ContractPoint::KernelRefusal, About::Tool, kernel);
}

/// The points of the cases the contract lists: modes, switches, items, sequences, fixtures and kinds of curve.
fn case_points(gathered: &mut Gathered<'_>) {
    let contract = gathered.contract;
    for mode in &contract.modes {
        gathered.add(ContractPoint::Result, About::Mode(mode.mode.clone()), None);
    }
    if mode_walk_pair(contract).is_some() {
        gathered.add(ContractPoint::ModeWalk, About::Tool, None);
    }
    for switch in &contract.switches {
        gathered.add(ContractPoint::Result, About::Switch(switch.switch.clone()), None);
    }
    for case in &contract.items {
        gathered.add(ContractPoint::ItemValues, About::Item(case.at.clone()), None);
    }
    for number in numbers(contract.sequences.len()) {
        gathered.add(ContractPoint::Sequence, About::Case(number), None);
    }
    for number in numbers(contract.fixtures.len()) {
        gathered.add(ContractPoint::OtherFixture, About::Case(number), None);
    }
    for case in &contract.curves {
        gathered.add(ContractPoint::CurveKinds, About::Curve(case.curve), None);
    }
}

/// The places of `count` cases of a list, first at zero.
fn numbers(count: usize) -> impl Iterator<Item = CaseNumber> {
    (0..count).map(|at| CaseNumber { number: qymcad_value::count32(at) })
}

/// Every gap of the contract against the spec, the skips whose reasons do not hold among them.
fn every_gap(spec: &ToolSpec, contract: &ToolContract, facts: Facts<'_>) -> Result<(), Vec<ContractGap>> {
    let mut gaps = gaps(spec, contract, facts);
    for skip in &contract.skips {
        if !facts.proves(*skip) {
            gaps.push(ContractGap::SkipContradicted { skip: *skip });
        }
    }
    if gaps.is_empty() { Ok(()) } else { Err(gaps) }
}

/// A point to add with the reason it is skipped, if any.
struct Planned {
    point: ContractPoint,
    about: About,
    reason: Option<SkipWhy>,
}

/// The points of how the tool is taken: every door of entry, the key against the button, the language changed with
/// the tool in hand. A tool a press of the view takes has no door of a command; one a drag takes reaches no menu.
fn taking_points(contract: &ToolContract, facts: Facts<'_>) -> Vec<Planned> {
    let grabbed = (contract.taken != TakenBy::Command).then_some(SkipWhy::TakenByGrab);
    let held_drag = contract.taken.drags().then_some(SkipWhy::DragHeld);
    let mut planned: Vec<Planned> = EntryDoor::ALL
        .into_iter()
        .map(|door| Planned {
            point: ContractPoint::Entry,
            about: About::Door(door),
            reason: door_skipped(door, facts, grabbed),
        })
        .collect();
    planned.push(Planned { point: ContractPoint::KeyEqualsButton, about: About::Tool, reason: grabbed });
    planned.push(Planned { point: ContractPoint::LanguageKeepsBox, about: About::Tool, reason: held_drag });
    planned
}

/// Why a door of entry does not apply: the double click on a row of a tool that reopens nothing, a door of a command
/// for a tool a press of the view takes.
fn door_skipped(door: EntryDoor, facts: Facts<'_>, grabbed: Option<SkipWhy>) -> Option<SkipWhy> {
    match door {
        EntryDoor::Reopen => facts.not_reopened(),
        EntryDoor::Button
        | EntryDoor::Key
        | EntryDoor::Search
        | EntryDoor::Menu
        | EntryDoor::RowMenu
        | EntryDoor::CanvasMenu => grabbed,
    }
}

/// What the contract lacks against the spec.
fn gaps(spec: &ToolSpec, contract: &ToolContract, facts: Facts<'_>) -> Vec<ContractGap> {
    let mut gaps = Vec::new();
    if contract.tool != spec.id {
        gaps.push(ContractGap::OtherTool);
    }
    gaps.extend(lacking_cases(spec, contract, facts));
    gaps.extend(names_of_nothing(spec, contract, facts));
    gaps.extend(cases_of_nothing(spec, contract, facts));
    gaps.extend(coverage_gaps(spec, contract, facts));
    gaps.extend(step_gaps(contract, facts));
    gaps
}

/// The cases the spec requires that the contract lacks: wrong picks, words, typical values.
fn lacking_cases(spec: &ToolSpec, contract: &ToolContract, facts: Facts<'_>) -> Vec<ContractGap> {
    let mut gaps = Vec::new();
    let every_click = contract.skips.iter().any(|skip| skip.why == SkipWhy::TakesEveryClick);
    // a tool only reopened takes its slots from the node, and no click of its own is refused
    let reopened = matches!(contract.taken, TakenBy::Reopen(_));
    if facts.slots() && contract.wrong.is_empty() && !every_click && !reopened {
        gaps.push(ContractGap::NoWrongPicks);
    }
    let hidden_skipped = facts.hidden_skipped();
    for field in &spec.fields {
        let words = field.value == FieldValue::Words;
        if words && !contract.words.iter().any(|case| case.field == field.key) {
            gaps.push(ContractGap::NoWords { field: field.key.clone() });
        }
        let excused = words || (hidden_skipped && facts.hidden_by_default(field));
        if !excused && !contract.typical.iter().any(|case| case.field == field.key) {
            gaps.push(ContractGap::NoTypical { field: field.key.clone() });
        }
    }
    gaps
}

/// Words, reopened cases, switches and presses of the contract that name nothing of the spec.
fn names_of_nothing(spec: &ToolSpec, contract: &ToolContract, facts: Facts<'_>) -> Vec<ContractGap> {
    let mut gaps = Vec::new();
    for case in &contract.words {
        if spec.field(&case.field).is_none_or(|field| field.value != FieldValue::Words) {
            gaps.push(ContractGap::WordsOfNoField { field: case.field.clone() });
        }
    }
    for case in &contract.reopened {
        if spec.field(&case.field).is_none() || !facts.reopens() {
            gaps.push(ContractGap::ReopenedOfNoField { field: case.field.clone() });
        }
    }
    for case in &contract.switches {
        if spec.switch(&case.switch.key).is_none() {
            gaps.push(ContractGap::SwitchOfNoSwitch { switch: case.switch.clone() });
        }
    }
    let aims = contract
        .picks
        .iter()
        .chain(contract.wrong.iter().map(|wrong| &wrong.aim))
        .chain(contract.sequences.iter().flat_map(|case| case.clicks.iter()))
        .chain(contract.fixtures.iter().flat_map(|case| case.picks.iter()));
    for aim in aims {
        if let Aim::Press(press) = aim
            && spec.press(press).is_none()
        {
            gaps.push(ContractGap::PressOfNoPress { press: press.clone() });
        }
    }
    gaps
}

/// Typical values, items, sequences, held slots and modes of the contract that name nothing of the spec.
fn cases_of_nothing(spec: &ToolSpec, contract: &ToolContract, facts: Facts<'_>) -> Vec<ContractGap> {
    let mut gaps = Vec::new();
    for case in &contract.typical {
        if spec.field(&case.field).is_none() {
            gaps.push(ContractGap::TypicalOfNoField { field: case.field.clone() });
        }
    }
    for case in &contract.items {
        if !spec.field(&case.at.field).is_some_and(|field| matches!(field.value, FieldValue::PerItem(_))) {
            gaps.push(ContractGap::ItemOfNoField { field: case.at.field.clone() });
        }
    }
    if !facts.slots() && !contract.sequences.is_empty() {
        gaps.push(ContractGap::SequenceWithoutSlots);
    }
    for case in &contract.sequences {
        let SequenceOutcome::Holds(held) = &case.outcome else { continue };
        for one in held.iter().filter(|one| spec.slot(&one.slot).is_none()) {
            gaps.push(ContractGap::HeldOfNoSlot { slot: one.slot.clone() });
        }
    }
    // every choice a case sets, of its own or before its clicks, a switch or a value, names a choice of the spec
    let modes = contract
        .modes
        .iter()
        .map(|case| &case.mode)
        .chain(contract.sequences.iter().filter_map(|case| case.mode.as_ref()))
        .chain(contract.switches.iter().filter_map(|case| case.mode.as_ref()))
        .chain(contract.items.iter().filter_map(|case| case.mode.as_ref()));
    for mode in modes.filter(|mode| !known_mode(spec, mode)) {
        gaps.push(ContractGap::ModeOfNoMode { mode: mode.clone() });
    }
    for switch in contract.items.iter().filter_map(|case| case.switch.as_ref()) {
        if spec.switch(&switch.key).is_none() {
            gaps.push(ContractGap::SwitchOfNoSwitch { switch: switch.clone() });
        }
    }
    gaps
}

/// Whether `mode` names a group of the spec and a choice of it. A group whose spec holds one choice alone is a list the
/// take fills ([`crate::LiveChoices`]): its spec cannot tell a choice of the shelf from a misspelt one, so any is
/// taken here and the run, which chooses it on the bar, refuses the one not listed.
fn known_mode(spec: &ToolSpec, mode: &ModeIs) -> bool {
    spec.mode(&mode.group).is_some_and(|group| match group.choices.as_slice() {
        [_only] => true,
        choices => choices.iter().any(|choice| choice.key == mode.choice),
    })
}

/// The facts of the steps: one undo step, the node reopened, a view tool that changes nothing, upstream and dependency.
fn step_gaps(contract: &ToolContract, facts: Facts<'_>) -> Vec<ContractGap> {
    let mut gaps = Vec::new();
    // a tool only reopened, applied with the values it read, changes nothing and makes no step: its ordinary use is
    // unchanged, and every value typed on it is a case of its own
    // a tool taken by its command that declares it may make nothing beside its node, whose ordinary click opens a node
    // of its own kind the fixture holds (the move of a body of an older file), applies it as it stands too: only such a
    // tool, by what its spec declares - not every tool that reopens its node
    let opens_held =
        facts.may_make_nothing() && facts.reopens() && contract.node.is_some() && contract.node == facts.node();
    // a tool that reopens nothing and declares it may make nothing - a move of a sketch on its plane, its ordinary use
    // the sketch picked and no number given - moves nothing in its ordinary use; each number typed is a case of its own,
    // and it holds one at least
    let moves_nothing_plainly = facts.may_make_nothing() && !facts.reopens() && !contract.typical.is_empty();
    let reopened_only = (matches!(contract.taken, TakenBy::Reopen(_)) || opens_held || moves_nothing_plainly)
        && contract.result == Outcome::Unchanged
        && contract.undo.is_none()
        && contract.undo_steps == 0;
    if facts.operates() && !reopened_only && (contract.undo.is_none() || contract.undo_steps != 1) {
        gaps.push(ContractGap::UndoNotOneStep);
    }
    if facts.reopens() && facts.node().is_some() && contract.node != facts.node() {
        gaps.push(ContractGap::NodeNotReopened);
    }
    if !facts.operates() && contract.result != Outcome::Unchanged {
        gaps.push(ContractGap::ViewToolChanges);
    }
    if facts.node().is_some() && facts.reopens() {
        let nothing_upstream =
            contract.skips.iter().any(|s| matches!(s.why, SkipWhy::NothingUpstream | SkipWhy::BroughtFromFile));
        if contract.upstream.is_none() && !nothing_upstream {
            gaps.push(ContractGap::NoUpstream);
        }
        if contract.dependency.is_none() {
            gaps.push(ContractGap::NoDependency);
        }
    }
    gaps
}

/// What the contract leaves uncovered of the tool's input space: a choice of a mode with no case, no context of work
/// for a tool that changes the document, a kind of curve with no case for a tool that takes sketch curves (and a case
/// of a curve for a tool that takes none).
fn coverage_gaps(spec: &ToolSpec, contract: &ToolContract, facts: Facts<'_>) -> Vec<ContractGap> {
    let mut gaps = Vec::new();
    let fresh = usual::start_from_selection(spec, &ToolStart::nothing(Origin::Button));
    // A group hidden on a fresh take is chosen only after the switch or the mode that shows it, which a mode case
    // does not set: its choices are cased by the switch cases that show it.
    // the spec's choices: a live choice is data of a take (a file of the shelf), cased by the window probes of its tool
    for group in spec.modes.iter().filter(|group| group.shown.holds(&fresh)) {
        for choice in group.choices.iter().filter(|choice| choice.key != group.default) {
            let mode = ModeIs { group: group.key.clone(), choice: choice.key.clone() };
            // a choice that hides a button the ordinary picks press is cased by a sequence set to it
            let sequenced = contract.sequences.iter().any(|case| case.mode.as_ref() == Some(&mode));
            if !contract.modes.iter().any(|case| case.mode == mode) && !sequenced {
                gaps.push(ContractGap::ModeWithoutCase { mode });
            }
        }
    }
    if facts.operates() && contract.contexts.is_empty() {
        gaps.push(ContractGap::NoContexts);
    }
    let excused = contract.skips.iter().any(|skip| skip.point == ContractPoint::CurveKinds);
    for curve in CurveKind::ALL {
        let cased = contract.curves.iter().any(|case| case.curve == curve);
        if facts.takes_curves() && !cased && !excused {
            gaps.push(ContractGap::NoCurveCase { curve });
        }
        if !facts.takes_curves() && cased {
            gaps.push(ContractGap::CurveOfNoSlot { curve });
        }
    }
    gaps
}

impl Said for ContractGap {
    fn phrase(&self) -> Phrase {
        match self {
            ContractGap::OtherTool => Phrase::new(key!("contract-other-tool")),
            ContractGap::NoWrongPicks => Phrase::new(key!("contract-no-wrong-picks")),
            ContractGap::NoTypical { field } => {
                Phrase::new(key!("contract-no-typical")).with("key", Arg::Text(field.as_str().to_owned()))
            }
            ContractGap::TypicalOfNoField { field } => {
                Phrase::new(key!("contract-typical-of-no-field")).with("key", Arg::Text(field.as_str().to_owned()))
            }
            ContractGap::ModeOfNoMode { mode } => {
                Phrase::new(key!("contract-mode-of-no-mode")).with("key", Arg::Text(mode.choice.as_str().to_owned()))
            }
            ContractGap::UndoNotOneStep => Phrase::new(key!("contract-undo-not-one-step")),
            ContractGap::NodeNotReopened => Phrase::new(key!("contract-node-not-reopened")),
            ContractGap::ViewToolChanges => Phrase::new(key!("contract-view-tool-changes")),
            ContractGap::NoUpstream => Phrase::new(key!("contract-no-upstream")),
            ContractGap::NoDependency => Phrase::new(key!("contract-no-dependency")),
            ContractGap::SkipContradicted { skip: _ } => Phrase::new(key!("contract-skip-contradicted")),
            ContractGap::SwitchOfNoSwitch { switch } => {
                Phrase::new(key!("contract-switch-of-no-switch")).with("key", Arg::Text(switch.key.as_str().to_owned()))
            }
            ContractGap::NoWords { field } => {
                Phrase::new(key!("contract-no-words")).with("key", Arg::Text(field.as_str().to_owned()))
            }
            ContractGap::WordsOfNoField { field } => {
                Phrase::new(key!("contract-words-of-no-field")).with("key", Arg::Text(field.as_str().to_owned()))
            }
            ContractGap::ReopenedOfNoField { field } => {
                Phrase::new(key!("contract-reopened-of-no-field")).with("key", Arg::Text(field.as_str().to_owned()))
            }
            ContractGap::PressOfNoPress { press } => {
                Phrase::new(key!("contract-press-of-no-press")).with("key", Arg::Text(press.as_str().to_owned()))
            }
            ContractGap::ItemOfNoField { field } => {
                Phrase::new(key!("contract-item-of-no-field")).with("key", Arg::Text(field.as_str().to_owned()))
            }
            ContractGap::HeldOfNoSlot { slot } => {
                Phrase::new(key!("contract-held-of-no-slot")).with("key", Arg::Text(slot.as_str().to_owned()))
            }
            ContractGap::SequenceWithoutSlots => Phrase::new(key!("contract-sequence-without-slots")),
            ContractGap::ModeWithoutCase { mode } => {
                Phrase::new(key!("contract-mode-without-case")).with("key", Arg::Text(mode.choice.as_str().to_owned()))
            }
            ContractGap::NoContexts => Phrase::new(key!("contract-no-contexts")),
            ContractGap::NoCurveCase { curve } => {
                Phrase::new(key!("contract-no-curve-case")).with("key", Arg::Text(curve_code(*curve).to_owned()))
            }
            ContractGap::CurveOfNoSlot { curve } => {
                Phrase::new(key!("contract-curve-of-no-slot")).with("key", Arg::Text(curve_code(*curve).to_owned()))
            }
        }
    }

    fn tone(&self) -> Tone {
        match self {
            ContractGap::OtherTool
            | ContractGap::NoWrongPicks
            | ContractGap::NoTypical { .. }
            | ContractGap::TypicalOfNoField { .. }
            | ContractGap::ModeOfNoMode { .. }
            | ContractGap::UndoNotOneStep
            | ContractGap::NodeNotReopened
            | ContractGap::ViewToolChanges
            | ContractGap::NoUpstream
            | ContractGap::NoDependency
            | ContractGap::SkipContradicted { .. }
            | ContractGap::SwitchOfNoSwitch { .. }
            | ContractGap::NoWords { .. }
            | ContractGap::WordsOfNoField { .. }
            | ContractGap::ReopenedOfNoField { .. }
            | ContractGap::PressOfNoPress { .. }
            | ContractGap::ItemOfNoField { .. }
            | ContractGap::HeldOfNoSlot { .. }
            | ContractGap::SequenceWithoutSlots
            | ContractGap::ModeWithoutCase { .. }
            | ContractGap::NoContexts
            | ContractGap::NoCurveCase { .. }
            | ContractGap::CurveOfNoSlot { .. } => Tone::Error,
        }
    }
}

/// The word a kind of curve is named by in the words of a gap.
fn curve_code(curve: CurveKind) -> &'static str {
    match curve {
        CurveKind::Line => "line",
        CurveKind::Arc => "arc",
        CurveKind::Circle => "circle",
        CurveKind::Ellipse => "ellipse",
        CurveKind::Spline => "spline",
    }
}
