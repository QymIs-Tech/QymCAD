//! What one slot of a tool holds: its values in the order picked and the descriptions they were found by - of the
//! whole slot, or of single sets of it. The one job owned here: a description stands only while the values stand as it
//! gave them.

use serde::{Deserialize, Serialize};

use super::SlotValue;

/// What one slot holds: its values and, where the menu of a pick gave them, the description they were found by.
/// Every change of the values goes through [`SlotFill::values_mut`], which lets the description go: a description
/// stands only while the values stand as it gave them.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct SlotFill {
    /// The values, in the order picked.
    values: Vec<SlotValue>,
    /// The description the values were found by (the seam of two faces): kept while the values stand as given, so the
    /// operation records the description and its set follows the part.
    #[serde(default)]
    described: Option<qymcad_doc::TopoQuery>,
    /// The descriptions single sets of the slot were found by (the menu of a pick filling one set beside others): the
    /// operation records each set by its description, so the set follows the part.
    #[serde(default)]
    sets_described: Vec<SetDescription>,
}

/// The description one set of a slot was found by.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SetDescription {
    /// The set, as [`crate::SlotSets`] numbers it.
    pub set: u32,
    /// The description.
    pub query: qymcad_doc::TopoQuery,
}

impl SlotFill {
    /// The values `values`, picked one by one: no description.
    #[must_use]
    pub fn of(values: Vec<SlotValue>) -> SlotFill {
        SlotFill { values, described: None, sets_described: Vec::new() }
    }

    /// The values `values` the description `query` found.
    #[must_use]
    pub fn described(values: Vec<SlotValue>, query: qymcad_doc::TopoQuery) -> SlotFill {
        SlotFill { values, described: Some(query), sets_described: Vec::new() }
    }

    /// The descriptions single sets were found by.
    #[must_use]
    pub fn sets_described(&self) -> &[SetDescription] {
        &self.sets_described
    }

    /// The set `set` described by `query`, in place of a description it had.
    pub fn describe_set(&mut self, set: u32, query: qymcad_doc::TopoQuery) {
        self.sets_described.retain(|one| one.set != set);
        self.sets_described.push(SetDescription { set, query });
    }

    /// The values, in the order picked.
    #[must_use]
    pub fn values(&self) -> &[SlotValue] {
        &self.values
    }

    /// The values to change: the description lets go, since the values no longer stand as it gave them.
    pub fn values_mut(&mut self) -> &mut Vec<SlotValue> {
        self.described = None;
        self.sets_described.clear();
        &mut self.values
    }

    /// The values to change within the set `set`: the description of the whole lets go, and that set's; the
    /// descriptions of the other sets stay, their values standing as they gave them.
    pub fn values_in_set_mut(&mut self, set: u32) -> &mut Vec<SlotValue> {
        self.described = None;
        self.sets_described.retain(|one| one.set != set);
        &mut self.values
    }

    /// The values `keep` holds kept, the others let go: the description lets go only when a value went.
    pub fn retain(&mut self, keep: impl FnMut(&SlotValue) -> bool) {
        let before = self.values.len();
        self.values.retain(keep);
        // the descriptions of single sets stay: a value gone from the body is no change of what its set was found by,
        // which names its edges again as the body stands
        if self.values.len() != before {
            self.described = None;
        }
    }

    /// The description the values were found by, while they stand as it gave them.
    #[must_use]
    pub fn query(&self) -> Option<&qymcad_doc::TopoQuery> {
        self.described.as_ref()
    }
}
