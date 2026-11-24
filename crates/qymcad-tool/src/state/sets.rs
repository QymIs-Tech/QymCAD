//! THE SETS OF THE VALUES OF A SLOT: each value with the number of the set it went into, and the set a value picked
//! now goes into - the sets a person makes with "Add a set" in the box, each with a number of its own
//! ([`crate::Grouping::BySet`]). A set is known by its number, kept while its values stand: a value taken out, or the
//! values of a slot laid again in another order, leave every other value in its set. A set holding no value stands no
//! more, and the sets are shown in the order of their numbers. The one job owned here: which set each value of a slot
//! is in.

use serde::{Deserialize, Serialize};

use crate::SlotValue;

/// The sets of the values of a slot: the set of each value put into one, and the set a value picked now goes into.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct SlotSets {
    /// Each value put into a set and the number of that set.
    held: Vec<ValueInSet>,
    /// The set a value picked now goes into.
    current: u32,
    /// The highest number a set was ever given: a new set takes the next, so no number comes back with the numbers a
    /// set that went held.
    #[serde(default)]
    last: u32,
}

/// A value of a slot and the number of the set it is in.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
struct ValueInSet {
    value: SlotValue,
    set: u32,
}

impl SlotSets {
    /// The set of `value`: the one it was put into, else the set picked into now.
    #[must_use]
    pub fn set_of(&self, value: &SlotValue) -> u32 {
        self.held.iter().find(|one| one.value == *value).map_or(self.current, |one| one.set)
    }

    /// The set a value picked now goes into.
    #[must_use]
    pub fn current(&self) -> u32 {
        self.current
    }

    /// The sets standing among `values`, in the order of their numbers, and the set picked into now even while it
    /// holds none.
    #[must_use]
    pub fn standing(&self, values: &[SlotValue]) -> Vec<u32> {
        let mut sets: Vec<u32> = values.iter().map(|value| self.set_of(value)).collect();
        sets.push(self.current);
        sets.sort_unstable();
        sets.dedup();
        sets
    }

    /// How many of `values` stand in the set `set`.
    #[must_use]
    pub fn held_by(&self, values: &[SlotValue], set: u32) -> usize {
        values.iter().filter(|value| self.set_of(value) == set).count()
    }

    /// Whether the set picked into now holds one of `values`: a new set is opened only past one that holds a value.
    #[must_use]
    pub fn current_holds(&self, values: &[SlotValue]) -> bool {
        values.iter().any(|value| self.set_of(value) == self.current)
    }

    /// Every one of `values` written down in the set it stands in, so a change of the set picked into moves none.
    fn freeze(&mut self, values: &[SlotValue]) {
        for value in values {
            if !self.held.iter().any(|one| one.value == *value) {
                self.held.push(ValueInSet { value: *value, set: self.current });
            }
        }
    }

    /// A new set, picked into from now on: the number past every set known; none while the set picked into holds none
    /// of `values`, which is already new.
    pub fn open_new(&mut self, values: &[SlotValue]) {
        if !self.current_holds(values) {
            return;
        }
        self.freeze(values);
        self.last = self.last.max(self.current).saturating_add(1);
        self.current = self.last;
    }

    /// The values no longer among `values` forgotten: a value taken out and picked again goes into the set picked into
    /// then, not the one it left.
    pub fn forget_gone(&mut self, values: &[SlotValue]) {
        self.held.retain(|one| values.contains(&one.value));
    }

    /// The set `set` picked into from now on.
    pub fn choose(&mut self, values: &[SlotValue], set: u32) {
        self.freeze(values);
        self.current = set;
    }

    /// The value `value` put into the set `set`.
    pub fn put(&mut self, value: SlotValue, set: u32) {
        self.last = self.last.max(set);
        match self.held.iter_mut().find(|one| one.value == value) {
            Some(one) => one.set = set,
            None => self.held.push(ValueInSet { value, set }),
        }
    }
}
