//! Where a row stands in the settings window: its page and the group on the page. The one job owned here: the order
//! of the pages and the groups the window lists on the left, read from the rows, so the window names no workbench, no
//! add-on and no plugin - each brings its rows with their place, as a workbench brings its panels to the places of
//! the shell.
//!
//! The page is where a person looks for a setting, not the record that keeps it: the engine of the 3D view is kept
//! with the view's record and shown under "System" beside the other things that take effect at the next start.

use qymcad_phrase::{Key, key};

use crate::layout::WorkbenchCode;
use crate::rows::SettingRow;

/// A page of the settings window.
#[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum PageId {
    /// The language of the interface and of the help.
    General,
    /// The colour scheme, the icons, the scale of the interface.
    Appearance,
    /// Projection, shading, the view cube, ghosts, edges of the model.
    View,
    /// The mouse layout, the wheel, the orbit, the precision of a pick, the keys.
    MouseAndPick,
    /// A workbench's own page, listed in the order the workbenches registered.
    Workbench(WorkbenchCode),
    /// The places of the panels and the look and buttons of the bars.
    Panels,
    /// Start, recent files, autosave, undo, imports.
    FilesAndWork,
    /// What draws the view, the cores, the update check, the profile, the settings file.
    System,
    /// The switches of every add-on: the node the pages of the add-ons hang under.
    AddOns,
    /// An add-on's page: listed under "Add-ons", and only while the add-on is on.
    AddOn(WorkbenchCode),
    /// A plugin's page: listed under "Plugins".
    Plugin(WorkbenchCode),
}

/// Where a page hangs in the list on the left.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Shelf {
    /// At the top level.
    Top,
    /// Under the node of the add-ons.
    AddOns,
    /// Under the node of the plugins.
    Plugins,
}

impl Shelf {
    /// The catalogue key of the node a shelf hangs its pages under; none at the top level, and none for the add-ons,
    /// whose node is a page of its own ([`PageId::AddOns`]).
    #[must_use]
    pub fn label(self) -> Option<Key> {
        match self {
            Shelf::Top | Shelf::AddOns => None,
            Shelf::Plugins => Some(key!("settings-sec-plugins")),
        }
    }
}

impl PageId {
    /// The program's own pages listed before the workbenches' pages.
    const BEFORE_BENCHES: [PageId; 4] = [PageId::General, PageId::Appearance, PageId::View, PageId::MouseAndPick];
    /// The program's own pages listed after the workbenches' pages.
    const AFTER_BENCHES: [PageId; 4] = [PageId::Panels, PageId::FilesAndWork, PageId::System, PageId::AddOns];

    /// The catalogue key of an own page's name; a workbench, an add-on and a plugin name their page themselves.
    #[must_use]
    pub fn label(&self) -> Option<Key> {
        match self {
            PageId::General => Some(key!("settings-sec-general")),
            PageId::Appearance => Some(key!("settings-sec-appearance")),
            PageId::View => Some(key!("settings-sec-view")),
            PageId::MouseAndPick => Some(key!("settings-sec-mouse")),
            PageId::Panels => Some(key!("settings-sec-panels")),
            PageId::FilesAndWork => Some(key!("settings-sec-files")),
            PageId::System => Some(key!("settings-sec-system")),
            PageId::AddOns => Some(key!("settings-sec-addons")),
            PageId::Workbench(_) | PageId::AddOn(_) | PageId::Plugin(_) => None,
        }
    }

    /// The workbench, add-on or plugin that owns the page; none for the program's own.
    #[must_use]
    pub fn owner(&self) -> Option<&WorkbenchCode> {
        match self {
            PageId::Workbench(code) | PageId::AddOn(code) | PageId::Plugin(code) => Some(code),
            PageId::General
            | PageId::Appearance
            | PageId::View
            | PageId::MouseAndPick
            | PageId::Panels
            | PageId::FilesAndWork
            | PageId::System
            | PageId::AddOns => None,
        }
    }

    /// Where the page hangs in the list.
    #[must_use]
    pub fn shelf(&self) -> Shelf {
        match self {
            PageId::AddOn(_) => Shelf::AddOns,
            PageId::Plugin(_) => Shelf::Plugins,
            PageId::General
            | PageId::Appearance
            | PageId::View
            | PageId::MouseAndPick
            | PageId::Workbench(_)
            | PageId::Panels
            | PageId::FilesAndWork
            | PageId::System
            | PageId::AddOns => Shelf::Top,
        }
    }
}

/// Where a row stands: its page, and the group on the page it is listed under. A group is a heading on the page and
/// a node under the page in the list on the left ("Mouse and selection -> Keys").
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct RowPlace {
    /// The page.
    pub page: PageId,
    /// The catalogue key of the group's heading; none for a row standing at the top of its page.
    pub group: Option<Key>,
}

impl RowPlace {
    /// At the top of `page`, in no group.
    #[must_use]
    pub const fn on(page: PageId) -> RowPlace {
        RowPlace { page, group: None }
    }

    /// In the group `group` of `page`.
    #[must_use]
    pub const fn in_group(page: PageId, group: Key) -> RowPlace {
        RowPlace { page, group: Some(group) }
    }
}

/// The pages of the list, in order: the program's general, appearance, view and mouse pages, the workbenches' pages
/// in the order their rows came, the panels, files and system pages, the page of the add-ons with their pages under it,
/// and the plugins' pages. An own page is listed even with no row: its rows may be drawn by the window (the folder of
/// the settings file).
#[must_use]
pub fn pages(rows: &[SettingRow]) -> Vec<PageId> {
    let mut listed: Vec<PageId> = PageId::BEFORE_BENCHES.to_vec();
    let later = |shelf: Shelf, listed: &mut Vec<PageId>| {
        for row in rows {
            let page = &row.place.page;
            if page.owner().is_some() && page.shelf() == shelf && !listed.contains(page) {
                listed.push(page.clone());
            }
        }
    };
    later(Shelf::Top, &mut listed);
    listed.extend(PageId::AFTER_BENCHES);
    later(Shelf::AddOns, &mut listed);
    later(Shelf::Plugins, &mut listed);
    listed
}

/// The groups of `page`, in the order their first rows came.
#[must_use]
pub fn groups(rows: &[SettingRow], page: &PageId) -> Vec<Key> {
    let mut found = Vec::new();
    for row in rows.iter().filter(|row| row.place.page == *page) {
        if let Some(group) = row.place.group
            && !found.contains(&group)
        {
            found.push(group);
        }
    }
    found
}

/// Whether the group `group` of `page` is named apart - a heading over its rows and a node of the list: it holds two
/// rows or more, or its one row opens a page of its own (the theme, the icons). The one row of a plain group says the
/// group's name itself: "Bar buttons" stood twice on the page of the panels, a heading over a row of the same name.
#[must_use]
pub fn named_apart(rows: &[SettingRow], page: &PageId, group: Key) -> bool {
    let held: Vec<&SettingRow> =
        rows.iter().filter(|row| row.place.page == *page && row.place.group == Some(group)).collect();
    held.len() > 1 || held.iter().any(|row| row.element == crate::Element::Page)
}
