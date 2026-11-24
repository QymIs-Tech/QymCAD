//! THE FIELDS OF THE VALUES OF A SLOT as a tool's state holds them: the entry and the number of the field of one value,
//! its own or its field's, and the number its entry is kept under - the value's place, or the number of its set. The
//! one job owned here: reading the field of one value.

use qymcad_doc::ValueInput;

use crate::{FieldEntry, FieldKey, ItemField, SlotKey, ToolState};

impl ToolState {
    /// What the field of one value holds: its own entry, else its field's.
    #[must_use]
    pub fn item_entry(&self, field: &FieldKey, item: u32) -> Option<&FieldEntry> {
        self.per_item.get(&ItemField { field: field.clone(), item }).or_else(|| self.entry(field))
    }

    /// THE NUMBER OF THE FIELD OF THE VALUE AT `item` OF `slot`, as its per-item entries are kept: the value's place
    /// for a field given per value, the number of the value's set for one given per set ([`crate::Grouping`]).
    #[must_use]
    pub fn item_number(&self, slot: &SlotKey, grouping: crate::Grouping, item: u32) -> u32 {
        match grouping {
            crate::Grouping::Each => item,
            crate::Grouping::BySet => {
                let value = usize::try_from(item).ok().and_then(|at| self.values(slot).get(at));
                let sets = self.sets.get(slot);
                value.and_then(|value| sets.map(|sets| sets.set_of(value))).unwrap_or(0)
            }
        }
    }

    /// The value the field of one value reads as: its own, else its field's.
    #[must_use]
    pub fn item_input(&self, field: &FieldKey, item: u32) -> Option<&ValueInput> {
        self.item_entry(field, item)?.input.value()
    }
}
