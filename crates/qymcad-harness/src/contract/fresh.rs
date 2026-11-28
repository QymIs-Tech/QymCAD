//! WHAT A CONTRACT LEAVES BEHIND: the state of the window a contract must leave as its own fixture found it - the
//! settings, the windows standing open, a tool in hand. A contract that leaves any of it otherwise starts the next one
//! from another place, and the next contract fails for a fault that is not its own; the run of every contract names
//! the one that left it. The workbench is not of it: every fixture opens its own.

use crate::driver::{Driver, WINDOW};

/// The state of the window a contract must leave as it found it.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct FreshState {
    settings: Option<qymcad_settings::Settings>,
    windows: Vec<String>,
    in_hand: InHand,
}

/// Whether a tool stands in hand.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum InHand {
    Tool,
    Nothing,
}

/// One way a contract left the window otherwise than it found it.
#[derive(Clone, Debug, PartialEq)]
pub enum LeftOver {
    /// The settings changed.
    Settings,
    /// Windows stand open that did not.
    Windows {
        /// Their titles.
        titles: Vec<String>,
    },
    /// A tool stands in hand.
    ToolInHand,
}

impl FreshState {
    /// The state of the window now.
    pub(super) fn of(driver: &Driver) -> FreshState {
        let harness = driver.harness();
        let mut windows: Vec<String> = harness
            .seen()
            .nodes
            .iter()
            .filter(|node| node.role == WINDOW)
            .filter_map(|node| node.label.clone())
            .collect();
        windows.sort();
        let in_hand = if harness.held(|_| ()).is_some() { InHand::Tool } else { InHand::Nothing };
        FreshState { settings: harness.settings().cloned(), windows, in_hand }
    }

    /// What `after` holds otherwise than this state, the one found.
    pub(super) fn left_by(&self, after: &FreshState) -> Vec<LeftOver> {
        let mut left = Vec::new();
        if self.settings != after.settings {
            left.push(LeftOver::Settings);
        }
        let titles: Vec<String> = after.windows.iter().filter(|t| !self.windows.contains(t)).cloned().collect();
        if !titles.is_empty() {
            left.push(LeftOver::Windows { titles });
        }
        if after.in_hand == InHand::Tool && self.in_hand == InHand::Nothing {
            left.push(LeftOver::ToolInHand);
        }
        left
    }
}
