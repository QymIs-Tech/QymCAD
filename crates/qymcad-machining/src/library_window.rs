//! THE WINDOW OF THE LIBRARIES: the cutters, the materials, the machines with their controllers, one part at a time,
//! chosen by the tabs at its top. The one job owned here: the window, its tabs, and the tools of the project a cutter
//! shown may be put in place of.

use std::sync::{Mutex, MutexGuard, PoisonError};

use qymcad_cam::{CamSection, CamToolId};
use qymcad_phrase::{Arg, Key, Notice, Phrase, key};
use qymcad_tool::kit::{KitFault, builtin};
use qymcad_tool::{
    BenchAsk, BenchView, ChoiceKey, ChoiceLook, ChoiceRow, DialogKey, ItemButton, ItemGlyph, ListPicked, ModeChoice,
    ModeIs, ModeKey, PanelCode, RowCode, SectionRequest, UiEvent, UiRow, WorkbenchId, window_key,
};
use qymcad_toolpath::{MaterialRecord, ToolRecord};

use crate::card_fields::FieldGiven;
use crate::kit_text::KitTextSaid;
use crate::kit_window::KitWindow;
use crate::library_desk::{Changed, DeskCodes, RecordDesk, ShownRecord};
use crate::named::{Named, ToolSort, put_of, request_on, used_by};
use crate::section::CamStep;
use crate::shelved::shelved_key;
use crate::tools::{GROUP, tool_name};
use crate::window_rows::{group, list_of, plain};

/// The code of the window among the panels of the Machining.
const PANEL: &str = "kits";
/// The beginning of the code of an item of the list of the tools of the project: the number of the tool follows.
const TOOL: &str = "in-place-";

/// The parts of the window.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Part {
    #[default]
    Cutters,
    Materials,
    Kits,
}

impl Part {
    /// Every part, in the order of the tabs.
    const ALL: [Part; 3] = [Part::Cutters, Part::Materials, Part::Kits];

    fn code(self) -> &'static str {
        match self {
            Part::Cutters => "cutters",
            Part::Materials => "materials",
            Part::Kits => "kits",
        }
    }

    fn word(self) -> Key {
        match self {
            Part::Cutters => key!("cam-lib-cutters"),
            Part::Materials => key!("cam-lib-materials"),
            Part::Kits => key!("cam-lib-kits"),
        }
    }
}

/// The window of the libraries.
#[derive(Debug)]
pub(crate) struct LibraryWindow {
    /// Its panel.
    pub(crate) panel: PanelCode,
    /// What opens it.
    key: DialogKey,
    /// The row of the tabs.
    tabs: RowCode,
    /// The list of the tools of the project under the card of a cutter.
    in_place: RowCode,
    kits: KitWindow,
    desk: Mutex<Desk>,
}

/// What the person has on the desks of the window.
#[derive(Debug)]
struct Desk {
    part: Part,
    cutters: RecordDesk<ToolRecord>,
    materials: RecordDesk<MaterialRecord>,
    /// The cutter whose card is shown: the one a tool of the project is replaced by.
    shown: Option<ChoiceKey>,
}

impl LibraryWindow {
    /// The window of the workbench `bench`.
    ///
    /// # Errors
    ///
    /// A code of the window that is no code.
    pub(crate) fn new(bench: &WorkbenchId) -> Result<LibraryWindow, KitFault> {
        let panel = PanelCode::new(PANEL)?;
        let key = window_key(bench, &panel)?;
        let desk = Desk {
            part: Part::default(),
            cutters: RecordDesk::new(DeskCodes::new(Part::Cutters.code())?),
            materials: RecordDesk::new(DeskCodes::new(Part::Materials.code())?),
            shown: None,
        };
        Ok(LibraryWindow {
            panel,
            key,
            tabs: RowCode::new("lib-tabs")?,
            in_place: RowCode::new("cutters-in-place")?,
            kits: KitWindow::new()?,
            desk: Mutex::new(desk),
        })
    }

    /// What opens the window.
    pub(crate) fn opened(&self) -> BenchAsk {
        BenchAsk::Dialog(self.key.clone())
    }

    /// The desk; one a panic left is read as it stands.
    fn desk(&self) -> MutexGuard<'_, Desk> {
        self.desk.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// THE ROWS OF THE WINDOW: its tabs and the part chosen.
    pub(crate) fn rows(&self, view: &BenchView<'_>, section: &CamSection) -> Vec<UiRow> {
        let mut desk = self.desk();
        let desk = &mut *desk;
        let mut rows: Vec<UiRow> = self.tab_row(desk.part).into_iter().collect();
        rows.push(UiRow::Line);
        rows.extend(match desk.part {
            Part::Cutters => {
                let shown = &mut desk.shown;
                desk.cutters.rows(view, |cutter| {
                    *shown = shelved_key(&cutter.from);
                    self.in_place_of(cutter, section).into_iter().collect()
                })
            }
            Part::Materials => desk.materials.rows(view, |_| Vec::new()),
            Part::Kits => self.kits.rows(view, section),
        });
        rows
    }

    /// The tabs, `part` standing.
    fn tab_row(&self, part: Part) -> Option<UiRow> {
        let tab = |part: Part| {
            let key = ChoiceKey::new(part.code()).ok()?;
            Some(ModeChoice { key, word: builtin(part.word()), icon: None, hint: None })
        };
        Some(UiRow::Choice(ChoiceRow {
            id: self.tabs.clone(),
            caption: builtin(key!("cam-kits-title")),
            choices: Part::ALL.into_iter().filter_map(tab).collect(),
            chosen: ChoiceKey::new(part.code()).ok()?,
            look: ChoiceLook::Tabs,
        }))
    }

    /// THE TOOLS OF THE PROJECT `cutter` may be put in place of: each with the operations that cut with it and the
    /// button that replaces it in every one of them. One that is this cutter already is not listed.
    /// A cutter changed and not written yet is put nowhere: its file holds another.
    fn in_place_of(&self, cutter: &ShownRecord<ToolRecord>, section: &CamSection) -> Option<UiRow> {
        if cutter.changed == Changed::NotWritten {
            return None;
        }
        let others = section.tools().filter(|held| held.tool.record != cutter.entry.record);
        let items: Vec<_> = others
            .filter_map(|held| {
                let mut item = plain(RowCode::numbered(TOOL, held.id.raw())?, tool_name(held.tool));
                let used = used_by(section, held.id);
                item.extras.note =
                    (!used.is_empty()).then(|| Phrase::new(key!("choice-named")).with("name", Arg::List(used)));
                item.extras.button = Some(ItemButton {
                    glyph: ItemGlyph::Swap,
                    hint: Phrase::new(key!("cam-lib-replace-hint")),
                    menu: Vec::new(),
                });
                Some(item)
            })
            .collect();
        (!items.is_empty()).then(|| group(key!("cam-lib-in-project"), list_of(&self.in_place, items)))
    }

    /// WHAT AN EVENT OF THE WINDOW ASKS of the workbench `bench`; `None` for an event of another panel.
    pub(crate) fn event(&self, event: &UiEvent, view: &BenchView<'_>, bench: &WorkbenchId) -> Option<Vec<BenchAsk>> {
        let mut desk = self.desk();
        // a number typed and left by a click on a tab is told after the tab stands: it names its record by itself
        if let Some(given) = FieldGiven::of(event) {
            let of_cutter = desk.cutters.given(&given, view);
            return Some(of_cutter.or_else(|| desk.materials.given(&given, view)).into_iter().collect());
        }
        if let UiEvent::ChoiceMade(made) = event
            && made.row == self.tabs
        {
            let part = Part::ALL.into_iter().find(|part| part.code() == made.choice.as_str())?;
            desk.part = part;
            return Some(Vec::new());
        }
        if let UiEvent::ListPressed(picked) = event
            && picked.row == self.in_place
        {
            return Some(match desk.cutters.shown_changed(view) {
                Changed::NotWritten => vec![BenchAsk::Say(Notice::of(&KitTextSaid::WriteFirst))],
                Changed::No => replaced(bench, picked, desk.shown.clone()?).into_iter().collect(),
            });
        }
        match desk.part {
            Part::Cutters => desk.cutters.event(event, view),
            Part::Materials => desk.materials.event(event, view),
            Part::Kits => self.kits.event(event, view),
        }
    }
}

/// The request that puts the cutter `cutter` of a library in place of the tool `picked` names, as one step.
fn replaced(bench: &WorkbenchId, picked: &ListPicked, cutter: ChoiceKey) -> Option<BenchAsk> {
    let id = CamToolId::of_raw(picked.item.number(TOOL)?);
    let request = request_on(bench, CamStep::ReplaceTool, vec![put_of(Named { id, sort: ToolSort::Tool })?])?;
    let choices = vec![ModeIs { group: ModeKey::new(GROUP).ok()?, choice: cutter }];
    Some(BenchAsk::Section(SectionRequest { choices, ..request }))
}
