//! A NUMBER AND ITS "REF.": a value a record keeps (a size of a shape, a number of a pattern of a sketch or of
//! components), its tick "ref." beside its name in the box, as the released box gave every value a record keeps
//! (`item_field_name`): on, the field is locked and the name reads what the record holds.

use qymcad_doc::{DimMode, ValueInput, ValueKey};
use qymcad_phrase::{MessageKey, key};

use crate::{
    BoxCell, BoxField, BoxRow, Condition, EditingKind, FieldEntry, FieldKey, FieldOrigin, Lit, NameEntry, Shown,
    SwitchIs, SwitchKey, SwitchSpec, ToolRead, ToolSpec, ToolState,
};

/// A NUMBER OF A BOX AND ITS "REF." SWITCH.
#[derive(Clone, Debug)]
pub struct Referable {
    /// The field of the number.
    pub field: FieldKey,
    /// Its "ref." switch.
    pub switch: SwitchKey,
}

impl Referable {
    /// The number of the field `code` and its switch `<code>-ref`, the one rule every box names them by.
    ///
    /// # Errors
    ///
    /// The code is not a code.
    pub fn of(code: &str) -> Result<Referable, qymcad_value::CodeError> {
        Ok(Referable { field: FieldKey::new(code)?, switch: SwitchKey::new(&format!("{code}-ref"))? })
    }

    /// The switch, off on a fresh take, shown while the tool edits what it laid or reopened.
    #[must_use]
    pub fn spec(&self) -> SwitchSpec {
        SwitchSpec {
            look: crate::SwitchLook::Tick,
            key: self.switch.clone(),
            word: MessageKey::Builtin(key!("sk-ref-short")),
            default: Lit::Off,
            shown: when_existing(),
            hint: None,
        }
    }

    /// The cell of its field in a row, the switch beside its name.
    #[must_use]
    pub fn cell(&self) -> BoxCell {
        BoxCell::Field(BoxField { key: self.field.clone(), tag: None, reference: Some(self.switch.clone()) })
    }

    /// The row of the number.
    #[must_use]
    pub fn row(&self) -> BoxRow {
        BoxRow { caption: None, cells: vec![self.cell()] }
    }

    /// The mode its switch asks.
    #[must_use]
    pub fn mode(&self, state: &ToolState) -> DimMode {
        mode_of(state, &self.switch)
    }

    /// Its "ref." set as the value its field stands for stands in the record edited ([`value_mode`]), on a box opened;
    /// the mode read, or `None` for a field of no value of the record (a size a dimension holds), its switch left as
    /// it is.
    pub fn read_item(&self, spec: &ToolSpec, read: &ToolRead<'_>, state: &mut ToolState) -> Option<DimMode> {
        let mode = record_value(spec, state, read, &self.field).map(|at| value_mode(read, &at))?;
        state.switches.insert(self.switch.clone(), lit_of(mode));
        Some(mode)
    }

    /// THE FIELD LOCKED WHILE ITS "REF." IS ON: it holds the number its value stands at, its name kept, so the box
    /// shows the number the name reads and Enter writes that number, not a formula it held. Nothing for a field of no
    /// stored value, a value with no number, or a "ref." that is off.
    pub fn lock(&self, spec: &ToolSpec, read: &ToolRead<'_>, state: &mut ToolState) {
        if self.mode(state) == DimMode::Driving {
            return;
        }
        let Some(at) = record_value(spec, state, read, &self.field) else { return };
        let Ok(number) = read.stored(&at) else { return };
        let name = state.entry(&self.field).map_or(NameEntry::None, |entry| entry.name.clone());
        let locked = FieldEntry::of_input(&ValueInput::Literal(number), FieldOrigin::Reopened).named(name);
        state.fields.insert(self.field.clone(), locked);
    }
}

/// The key of the value `field` of `spec` holds in the record the tool edits, by the one rule of the operations from
/// a record and a field ([`super::value_key`]); `None` while the tool edits no record that keeps that value.
#[must_use]
pub fn stored_key(spec: &ToolSpec, state: &ToolState, read: &ToolRead<'_>, field: &FieldKey) -> Option<ValueKey> {
    super::value_key(spec.field(field)?.value.op()?, &state.editing, &read.doc)
}

/// The value `field` stands for in the record edited, when it is the record's own: a size a dimension of a sketch holds
/// is that dimension's, its "ref." read from the dimension, not from a value of a record.
fn record_value(spec: &ToolSpec, state: &ToolState, read: &ToolRead<'_>, field: &FieldKey) -> Option<ValueKey> {
    stored_key(spec, state, read, field).filter(|key| !matches!(key, ValueKey::Dimension(_)))
}

/// Shown while the tool edits what it laid or reopened.
#[must_use]
pub fn when_existing() -> Shown {
    Shown::When(Condition::Editing(EditingKind::Existing))
}

/// The mode the "ref." switch `reference` asks of a number: a reference while it is on.
#[must_use]
pub fn mode_of(state: &ToolState, reference: &SwitchKey) -> DimMode {
    match state.lit(reference) {
        Lit::On => DimMode::Driven,
        Lit::Off => DimMode::Driving,
    }
}

/// The light of a "ref." for `mode`: on for a reference.
#[must_use]
pub fn lit_of(mode: DimMode) -> Lit {
    match mode {
        DimMode::Driven => Lit::On,
        DimMode::Driving => Lit::Off,
    }
}

/// THE STATE A "REF." OF `numbers` SWITCHED MOVES A TOOL TO ([`crate::FrameHooks::switched`]): its field locked at the
/// number its value stands at when switched on ([`Referable::lock`]); `None` for a switch of no number.
#[must_use]
pub fn lock_switched(
    numbers: &[&Referable],
    spec: &ToolSpec,
    state: &ToolState,
    switch: &SwitchIs,
    read: &ToolRead<'_>,
) -> Option<ToolState> {
    let number = numbers.iter().find(|number| number.switch == switch.key)?;
    let mut locked = state.clone();
    number.lock(spec, read, &mut locked);
    Some(locked)
}

/// Whether a stored value stands as a reference, the released rule of a value named with no formula
/// (`item_field_name`): a place that reads the geometry ([`qymcad_doc::reads_geometry`]) standing empty under a name,
/// a number no point measures (the sides of a polygon, the height of a text, a number of a pattern) held as a plain
/// number under a name. An empty place with no name is a value left to the geometry the box shows, a number with no
/// name or with a formula a value that drives.
#[must_use]
pub fn value_mode(read: &ToolRead<'_>, key: &ValueKey) -> DimMode {
    let stored = qymcad_doc::stored_value(&read.doc, key);
    let named = read.doc.names().name_of(key).is_some();
    let stands = if qymcad_doc::reads_geometry(key) {
        stored.is_none()
    } else {
        stored.is_some_and(|value| value.input().is_plain_number())
    };
    if named && stands { DimMode::Driven } else { DimMode::Driving }
}
