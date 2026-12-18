//! The faults a tool's spec can hold that the type system does not refuse: keys named twice or named and not
//! declared, a mode with no choice or a default that is not one of its choices, a range declared by the tool for a
//! number the operation stores, a number of a kind the kind never holds, a slot that takes nothing. The registry
//! refuses a tool with any of them.

use qymcad_doc::FeatureCode;
use qymcad_ops::kind_holds;
use qymcad_phrase::{Arg, Phrase, Said, Tone, key};

use crate::{
    BoxPlace, Condition, Drives, FieldAnchor, FieldDefault, FieldKey, FieldValue, Flow, HandleKey, HandleKind, ModeKey,
    OpField, OpKind, PerItemField, Remember, Shown, SlotKey, Takes, ToolSpec,
};

/// A fault of a spec.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SpecFault {
    /// A key declared twice.
    DuplicateKey {
        /// What kind of key.
        what: KeyKind,
        /// The key.
        key: String,
    },
    /// A key named (by a condition, an anchor, a handle, the box's place) and not declared.
    UnknownKey {
        /// What kind of key.
        what: KeyKind,
        /// The key.
        key: String,
    },
    /// A mode group with no choice.
    NoChoices {
        /// The group.
        mode: ModeKey,
    },
    /// A mode group whose default is not one of its choices.
    DefaultNotAChoice {
        /// The group.
        mode: ModeKey,
    },
    /// A field whose default is kept by a tool that keeps nothing.
    KeptWithoutMemory {
        /// The field.
        field: FieldKey,
    },
    /// A field declaring its own range in a tool whose product is an operation: the operation's declaration is the
    /// one place of a range.
    OwnFieldOnOperation {
        /// The field.
        field: FieldKey,
    },
    /// A field naming a number of an operation in a tool that makes no operation.
    OpFieldWithoutOperation {
        /// The field.
        field: FieldKey,
    },
    /// A field naming a number of a kind of node the tool does not make.
    FieldOfOtherKind {
        /// The field.
        field: FieldKey,
    },
    /// A field naming a number the kind of node holds under none of its choices
    /// ([`qymcad_ops::kind_holds`]).
    FieldNotHeld {
        /// The field.
        field: FieldKey,
    },
    /// A slot that takes nothing: no kind of the view, no place, no row.
    SlotTakesNothing {
        /// The slot.
        slot: SlotKey,
    },
    /// A slot that takes at most none.
    SlotOfNone {
        /// The slot.
        slot: SlotKey,
    },
    /// A tool applied by a drag with no handle to drag and no drag of the view that takes it (a [`crate::BodyGrab`]
    /// by [`crate::GrabBy::Drag`]): nothing it holds is ever dragged, so it never applies. Judged by the registry,
    /// which holds the grabs.
    DragWithoutHandles,
    /// A tool applied when its slots are filled with no required slot: it would apply as soon as it is taken.
    ActionWithoutSlots,
    /// A tool that reopens records and makes no operation: what it reopens could not be changed.
    ReopensWithoutOperation,
    /// A field of words whose default is a number: its text is given by the tool's start.
    WordsWithNumber {
        /// The field.
        field: FieldKey,
    },
    /// A handle driving a field of words: a drag is a length or an angle.
    HandleOnWords {
        /// The field.
        field: FieldKey,
    },
    /// A handle driving each item of a field given once, not per item of a slot.
    ItemsOfOneField {
        /// The field.
        field: FieldKey,
    },
    /// An arrow driving a direction: a direction is turned, and only a ring turns.
    DirectionOnArrow {
        /// The handle.
        handle: HandleKey,
    },
}

/// The kind of a key of a spec.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum KeyKind {
    /// A slot.
    Slot,
    /// A field.
    Field,
    /// A mode group.
    Mode,
    /// A choice of a mode group.
    Choice,
    /// A switch.
    Switch,
    /// A press.
    Press,
    /// A handle.
    Handle,
}

impl ToolSpec {
    /// Every fault of the spec; empty for a sound one.
    #[must_use]
    pub fn faults(&self) -> Vec<SpecFault> {
        let mut faults = Vec::new();
        duplicates(&mut faults, KeyKind::Slot, self.slots.iter().map(|s| s.key.as_str()));
        duplicates(&mut faults, KeyKind::Field, self.fields.iter().map(|f| f.key.as_str()));
        duplicates(&mut faults, KeyKind::Mode, self.modes.iter().map(|m| m.key.as_str()));
        duplicates(&mut faults, KeyKind::Switch, self.switches.iter().map(|s| s.key.as_str()));
        duplicates(&mut faults, KeyKind::Press, self.presses.iter().map(|p| p.key.as_str()));
        duplicates(&mut faults, KeyKind::Handle, self.handles.iter().map(|h| h.key.as_str()));
        for mode in &self.modes {
            duplicates(&mut faults, KeyKind::Choice, mode.choices.iter().map(|c| c.key.as_str()));
            if mode.choices.is_empty() {
                faults.push(SpecFault::NoChoices { mode: mode.key.clone() });
            } else if !mode.choices.iter().any(|c| c.key == mode.default) {
                faults.push(SpecFault::DefaultNotAChoice { mode: mode.key.clone() });
            }
        }
        self.shown_faults(&mut faults);
        self.slot_faults(&mut faults);
        self.field_faults(&mut faults);
        for handle in &self.handles {
            for field in handle.drives.fields() {
                if self.field(field).is_none() {
                    faults.push(unknown(KeyKind::Field, field.as_str()));
                }
            }
            if let Drives::Sided(sided) = &handle.drives
                && self.switch(&sided.side).is_none()
            {
                faults.push(unknown(KeyKind::Switch, sided.side.as_str()));
            }
            if let Drives::EachItem(field) = &handle.drives
                && self.field(field).is_some_and(|spec| !matches!(spec.value, FieldValue::PerItem(_)))
            {
                faults.push(SpecFault::ItemsOfOneField { field: field.clone() });
            }
            // a direction or the turns of a placement turn about the axis of a ring; an arrow has none
            if matches!(handle.drives, Drives::Direction(_) | Drives::Turn(_)) && handle.kind == HandleKind::Arrow {
                faults.push(SpecFault::DirectionOnArrow { handle: handle.key.clone() });
            }
        }
        match &self.box_place {
            BoxPlace::BySlot(slot) if self.slot(slot).is_none() => faults.push(unknown(KeyKind::Slot, slot.as_str())),
            BoxPlace::ByHandle(handle) if self.handle(handle).is_none() => {
                faults.push(unknown(KeyKind::Handle, handle.as_str()));
            }
            BoxPlace::BySlot(_)
            | BoxPlace::ByHandle(_)
            | BoxPlace::ByPicks
            | BoxPlace::ViewCorner
            | BoxPlace::OnSheet => {}
        }
        match self.flow {
            Flow::Action if !self.slots.iter().any(|s| s.need == crate::Need::Required) => {
                faults.push(SpecFault::ActionWithoutSlots);
            }
            Flow::Command | Flow::Drawing(_) | Flow::Action | Flow::Drag => {}
        }
        if !self.reopens.is_empty() && !self.product.operates() {
            faults.push(SpecFault::ReopensWithoutOperation);
        }
        faults
    }

    /// The keys named by the conditions of every part.
    fn shown_faults(&self, faults: &mut Vec<SpecFault>) {
        let shown = self
            .modes
            .iter()
            .map(|m| &m.shown)
            .chain(self.switches.iter().map(|s| &s.shown))
            .chain(self.presses.iter().map(|p| &p.shown))
            .chain(self.slots.iter().map(|s| &s.shown))
            .chain(self.fields.iter().map(|f| &f.shown));
        for shown in shown {
            if let Shown::When(condition) = shown {
                self.condition_faults(condition, faults);
            }
        }
    }

    fn condition_faults(&self, condition: &Condition, faults: &mut Vec<SpecFault>) {
        match condition {
            Condition::Mode(mode) => match self.mode(&mode.group) {
                None => faults.push(unknown(KeyKind::Mode, mode.group.as_str())),
                Some(group) if !group.choices.iter().any(|c| c.key == mode.choice) => {
                    faults.push(unknown(KeyKind::Choice, mode.choice.as_str()));
                }
                Some(_) => {}
            },
            Condition::Switch(switch) if self.switch(&switch.key).is_none() => {
                faults.push(unknown(KeyKind::Switch, switch.key.as_str()));
            }
            Condition::Filled(slot) | Condition::Empty(slot) if self.slot(slot).is_none() => {
                faults.push(unknown(KeyKind::Slot, slot.as_str()));
            }
            Condition::All(all) | Condition::Any(all) => {
                for condition in all {
                    self.condition_faults(condition, faults);
                }
            }
            Condition::Not(not) => self.condition_faults(not, faults),
            Condition::Switch(_)
            | Condition::Filled(_)
            | Condition::Empty(_)
            | Condition::Editing(_)
            | Condition::Fact(_) => {}
        }
    }

    fn slot_faults(&self, faults: &mut Vec<SpecFault>) {
        for slot in &self.slots {
            if slot.wants.kinds.is_empty() && slot.rows.is_empty() {
                faults.push(SpecFault::SlotTakesNothing { slot: slot.key.clone() });
            }
            if matches!(slot.takes, Takes::Exactly { count: 0 } | Takes::Many { max: Some(0) }) {
                faults.push(SpecFault::SlotOfNone { slot: slot.key.clone() });
            }
        }
    }

    fn field_faults(&self, faults: &mut Vec<SpecFault>) {
        let made = self.product.operations();
        for field in &self.fields {
            let key = || field.key.clone();
            if let FieldDefault::Kept { .. } = field.default
                && self.remembers != Remember::ModesAndFields
            {
                faults.push(SpecFault::KeptWithoutMemory { field: key() });
            }
            if let FieldAnchor::AtSlot(slot) = &field.anchor
                && self.slot(slot).is_none()
            {
                faults.push(unknown(KeyKind::Slot, slot.as_str()));
            }
            if let FieldAnchor::AtHandle(handle) = &field.anchor
                && self.handle(handle).is_none()
            {
                faults.push(unknown(KeyKind::Handle, handle.as_str()));
            }
            match &field.value {
                FieldValue::Own(_) if !made.is_empty() => faults.push(SpecFault::OwnFieldOnOperation { field: key() }),
                FieldValue::Own(_) => {}
                FieldValue::Words => {
                    if field.default != FieldDefault::Derived {
                        faults.push(SpecFault::WordsWithNumber { field: key() });
                    }
                    if self.handles.iter().any(|h| h.drives.moves(&field.key)) {
                        faults.push(SpecFault::HandleOnWords { field: key() });
                    }
                }
                FieldValue::PerItem(PerItemField { slot, value, grouping: _ }) => {
                    if self.slot(slot).is_none() {
                        faults.push(unknown(KeyKind::Slot, slot.as_str()));
                    }
                    op_field_faults(*value, &made, key(), faults);
                }
                FieldValue::Op(op) => op_field_faults(*op, &made, key(), faults),
            }
        }
    }
}

/// The faults of a field naming a number of an operation, against the kinds of request the tool makes.
fn op_field_faults(op: OpField, made: &[OpKind], field: FieldKey, faults: &mut Vec<SpecFault>) {
    if made.is_empty() {
        faults.push(SpecFault::OpFieldWithoutOperation { field });
        return;
    }
    let OpField::Feature { kind, field: number } = op else { return };
    // A tool of a body writes the numbers of the move node of that body (a body moved by the gizmo or by numbers
    // typed at it): the fields of a move are its own, every other kind's are not.
    let writes = made.contains(&OpKind::Feature(kind)) || (kind == FeatureCode::Move && made.contains(&OpKind::Body));
    if !writes {
        faults.push(SpecFault::FieldOfOtherKind { field });
    } else if !kind_holds(kind, number) {
        faults.push(SpecFault::FieldNotHeld { field });
    }
}

fn unknown(what: KeyKind, key: &str) -> SpecFault {
    SpecFault::UnknownKey { what, key: key.to_owned() }
}

fn duplicates<'k>(faults: &mut Vec<SpecFault>, what: KeyKind, keys: impl Iterator<Item = &'k str>) {
    let mut seen: Vec<&str> = Vec::new();
    for key in keys {
        if seen.contains(&key) {
            faults.push(SpecFault::DuplicateKey { what, key: key.to_owned() });
        } else {
            seen.push(key);
        }
    }
}

impl KeyKind {
    /// The words of the kind, nested in a fault's words.
    fn phrase(self) -> Phrase {
        Phrase::new(match self {
            KeyKind::Slot => key!("tool-key-slot"),
            KeyKind::Field => key!("tool-key-field"),
            KeyKind::Mode => key!("tool-key-mode"),
            KeyKind::Choice => key!("tool-key-choice"),
            KeyKind::Switch => key!("tool-key-switch"),
            KeyKind::Press => key!("tool-key-press"),
            KeyKind::Handle => key!("tool-key-handle"),
        })
    }
}

impl Said for SpecFault {
    fn phrase(&self) -> Phrase {
        let text = |key: &str| Arg::Text(key.to_owned());
        let what = |kind: &KeyKind| Arg::Phrase(Box::new(kind.phrase()));
        match self {
            SpecFault::DuplicateKey { what: kind, key } => {
                Phrase::new(key!("spec-duplicate-key")).with("what", what(kind)).with("key", text(key))
            }
            SpecFault::UnknownKey { what: kind, key } => {
                Phrase::new(key!("spec-unknown-key")).with("what", what(kind)).with("key", text(key))
            }
            SpecFault::NoChoices { mode } => Phrase::new(key!("spec-no-choices")).with("key", text(mode.as_str())),
            SpecFault::DefaultNotAChoice { mode } => {
                Phrase::new(key!("spec-default-not-a-choice")).with("key", text(mode.as_str()))
            }
            SpecFault::KeptWithoutMemory { field } => {
                Phrase::new(key!("spec-kept-without-memory")).with("key", text(field.as_str()))
            }
            SpecFault::OwnFieldOnOperation { field } => {
                Phrase::new(key!("spec-own-field-on-operation")).with("key", text(field.as_str()))
            }
            SpecFault::OpFieldWithoutOperation { field } => {
                Phrase::new(key!("spec-op-field-without-operation")).with("key", text(field.as_str()))
            }
            SpecFault::FieldNotHeld { field } => {
                Phrase::new(key!("spec-field-not-held")).with("key", text(field.as_str()))
            }
            SpecFault::FieldOfOtherKind { field } => {
                Phrase::new(key!("spec-field-of-other-kind")).with("key", text(field.as_str()))
            }
            SpecFault::SlotTakesNothing { slot } => {
                Phrase::new(key!("spec-slot-takes-nothing")).with("key", text(slot.as_str()))
            }
            SpecFault::SlotOfNone { slot } => Phrase::new(key!("spec-slot-of-none")).with("key", text(slot.as_str())),
            SpecFault::DragWithoutHandles => Phrase::new(key!("spec-drag-without-handles")),
            SpecFault::ActionWithoutSlots => Phrase::new(key!("spec-action-without-slots")),
            SpecFault::ReopensWithoutOperation => Phrase::new(key!("spec-reopens-without-operation")),
            SpecFault::WordsWithNumber { field } => {
                Phrase::new(key!("spec-words-with-number")).with("key", text(field.as_str()))
            }
            SpecFault::HandleOnWords { field } => {
                Phrase::new(key!("spec-handle-on-words")).with("key", text(field.as_str()))
            }
            SpecFault::DirectionOnArrow { handle } => {
                Phrase::new(key!("spec-direction-on-arrow")).with("key", text(handle.as_str()))
            }
            SpecFault::ItemsOfOneField { field } => {
                Phrase::new(key!("spec-items-of-one-field")).with("key", text(field.as_str()))
            }
        }
    }

    fn tone(&self) -> Tone {
        match self {
            SpecFault::DuplicateKey { .. }
            | SpecFault::UnknownKey { .. }
            | SpecFault::NoChoices { .. }
            | SpecFault::DefaultNotAChoice { .. }
            | SpecFault::KeptWithoutMemory { .. }
            | SpecFault::OwnFieldOnOperation { .. }
            | SpecFault::OpFieldWithoutOperation { .. }
            | SpecFault::FieldOfOtherKind { .. }
            | SpecFault::FieldNotHeld { .. }
            | SpecFault::SlotTakesNothing { .. }
            | SpecFault::SlotOfNone { .. }
            | SpecFault::DragWithoutHandles
            | SpecFault::ActionWithoutSlots
            | SpecFault::ReopensWithoutOperation
            | SpecFault::WordsWithNumber { .. }
            | SpecFault::HandleOnWords { .. }
            | SpecFault::DirectionOnArrow { .. }
            | SpecFault::ItemsOfOneField { .. } => Tone::Error,
        }
    }
}
