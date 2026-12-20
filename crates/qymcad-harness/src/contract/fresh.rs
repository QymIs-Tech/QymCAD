//! WHAT A CONTRACT LEAVES BEHIND: the state of the window a contract must leave as its own fixture found it - the
//! settings, the windows standing open, a tool in hand. A contract that leaves any of it otherwise starts the next one
//! from another place, and the next contract fails for a fault that is not its own; the run of every contract names
//! the one that left it. The workbench is not of it: every fixture opens its own.

use qymcad_settings::SectionId;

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
    /// The settings changed, in these sections.
    Settings {
        /// The sections changed.
        sections: Vec<SectionId>,
    },
    /// The settings were read in one state and not in the other.
    SettingsRead,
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
        if let Some(found) = &self.settings
            && let Some(now) = &after.settings
        {
            let sections = Between { found, after: now }.sections();
            if !sections.is_empty() {
                left.push(LeftOver::Settings { sections });
            }
        } else if self.settings.is_some() != after.settings.is_some() {
            left.push(LeftOver::SettingsRead);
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

/// The settings a contract found and the ones it left.
struct Between<'a> {
    found: &'a qymcad_settings::Settings,
    after: &'a qymcad_settings::Settings,
}

impl Between<'_> {
    /// The sections the settings left hold otherwise than the ones found, each workbench's by its code.
    fn sections(&self) -> Vec<SectionId> {
        // every section of the settings is named: a section added to them stops this until it is compared too
        let qymcad_settings::Settings {
            general: _,
            appearance: _,
            viewport: _,
            snap: _,
            graphics: _,
            update: _,
            layout: _,
            hotkeys: _,
            keyboard: _,
            workbenches,
        } = self.found;
        let codes: std::collections::BTreeSet<_> = workbenches.keys().chain(self.after.workbenches.keys()).collect();
        let benches = codes.into_iter().map(|code| SectionId::Workbench(code.clone()));
        OWN_SECTIONS.iter().cloned().chain(benches).filter(|section| !self.same(section)).collect()
    }

    /// Whether the section `section` stands alike in both.
    fn same(&self, section: &SectionId) -> bool {
        let Between { found, after } = *self;
        match section {
            SectionId::General => found.general == after.general,
            SectionId::Appearance => found.appearance == after.appearance,
            SectionId::Viewport => found.viewport == after.viewport,
            SectionId::Snap => found.snap == after.snap,
            SectionId::Graphics => found.graphics == after.graphics,
            SectionId::Update => found.update == after.update,
            SectionId::Layout => found.layout == after.layout,
            // the record of how the keyboard behaves is written by a row of the keys' section
            SectionId::Hotkeys => found.hotkeys == after.hotkeys && found.keyboard == after.keyboard,
            SectionId::Workbench(code) => found.workbenches.get(code) == after.workbenches.get(code),
        }
    }
}

/// The program's own sections of the settings, a workbench's aside.
const OWN_SECTIONS: [SectionId; 8] = [
    SectionId::General,
    SectionId::Appearance,
    SectionId::Viewport,
    SectionId::Snap,
    SectionId::Graphics,
    SectionId::Update,
    SectionId::Layout,
    SectionId::Hotkeys,
];
