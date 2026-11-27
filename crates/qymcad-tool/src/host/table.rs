//! The table of the tools the registry holds, by id: the one job owned here is that table, and the refusal of two tools
//! registered under one id.

use std::collections::BTreeMap;
use std::collections::btree_map::Entry;
use std::fmt;
use std::sync::Arc;

use qymcad_phrase::Said;

use crate::{Tool, ToolId};

/// Every tool the registry holds, by id.
#[derive(Clone, Default)]
pub struct ToolTable {
    tools: BTreeMap<ToolId, Arc<dyn Tool>>,
}

/// Tools registered twice under one id.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DuplicateTools {
    /// The ids registered more than once.
    pub tools: Vec<ToolId>,
}

impl Said for DuplicateTools {
    fn phrase(&self) -> qymcad_phrase::Phrase {
        qymcad_phrase::Phrase::new(qymcad_phrase::key!("tool-registered-twice"))
            .with("count", qymcad_phrase::Arg::count(self.tools.len()))
    }

    fn tone(&self) -> qymcad_phrase::Tone {
        qymcad_phrase::Tone::Error
    }
}

impl ToolTable {
    /// The table of these tools.
    ///
    /// # Errors
    ///
    /// [`DuplicateTools`] when two tools carry one id.
    pub fn of(tools: Vec<Arc<dyn Tool>>) -> Result<ToolTable, DuplicateTools> {
        let mut table = ToolTable::default();
        let mut twice = Vec::new();
        for tool in tools {
            match table.tools.entry(tool.spec().id.clone()) {
                Entry::Occupied(held) => twice.push(held.key().clone()),
                Entry::Vacant(free) => {
                    free.insert(tool);
                }
            }
        }
        if twice.is_empty() { Ok(table) } else { Err(DuplicateTools { tools: twice }) }
    }

    /// The tool `id`.
    #[must_use]
    pub fn get(&self, id: &ToolId) -> Option<&Arc<dyn Tool>> {
        self.tools.get(id)
    }

    /// Every tool, by id.
    pub fn iter(&self) -> impl Iterator<Item = &Arc<dyn Tool>> {
        self.tools.values()
    }

    /// How many tools the table holds.
    #[must_use]
    pub fn len(&self) -> usize {
        self.tools.len()
    }

    /// Whether the table holds no tool.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.tools.is_empty()
    }
}

impl fmt::Debug for ToolTable {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.debug_list().entries(self.tools.keys()).finish()
    }
}
