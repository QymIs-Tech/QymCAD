//! The switches of the add-ons as the person set them: the one record the registry of the workbenches is built from.
//! An add-on the record does not name stands as its own default says.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::choice::Switched;
use crate::layout::WorkbenchCode;

/// The switches of the add-ons the person set, by the code of each add-on.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct AddOnStates {
    set: BTreeMap<WorkbenchCode, Switched>,
}

impl AddOnStates {
    /// The switch of `add_on` as the person set it; `None` while it stands as its default.
    #[must_use]
    pub fn of(&self, add_on: &WorkbenchCode) -> Option<Switched> {
        self.set.get(add_on).copied()
    }

    /// The record with `add_on` switched to `state`.
    #[must_use]
    pub fn with(mut self, add_on: WorkbenchCode, state: Switched) -> AddOnStates {
        let _was = self.set.insert(add_on, state);
        self
    }
}
