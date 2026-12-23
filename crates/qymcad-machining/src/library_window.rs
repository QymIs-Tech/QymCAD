//! THE WINDOW OF THE LIBRARIES: the cutters, the holders, the materials, the templates of operations, the machines and
//! the controllers, one part at a time, chosen by the tabs at its top. The one job owned here: the window, its tabs,
//! and the tools of the project a cutter shown may be put in place of.

use std::sync::{Mutex, MutexGuard, PoisonError};

use qymcad_cam::{CamSection, CamToolId, OpTemplate};
use qymcad_phrase::{Arg, Key, Notice, Phrase, key};
use qymcad_tool::kit::{KitFault, builtin, named_choice};
use qymcad_tool::{
    BenchAsk, BenchView, ChoiceKey, ChoiceLook, ChoiceRow, DialogKey, ItemButton, ItemGlyph, ListPicked, ModeChoice,
    ModeIs, ModeKey, PanelCode, RowCode, SectionRequest, ShelfFrom, UiEvent, UiRow, WorkbenchId, window_key,
};
use qymcad_toolpath::{Holder, MaterialRecord, ToolRecord};

use crate::cam_step::CamStep;
use crate::card_fields::{CardOf, FieldGiven};
use crate::kit_text::{KitKind, KitTextSaid};
use crate::kit_window::KitWindow;
use crate::library_desk::{Changed, DeskCodes, RecordDesk, ShownRecord, record_item};
use crate::named::{Named, ToolSort, put_of, request_on, used_by};
use crate::programs_window::WindowOf;
use crate::shelved::{record_number, shelved_key};
use crate::tools::{GROUP, tool_name};
use crate::window_rows::{group, list_of, plain};

/// The code of the window among the panels of the Machining.
const PANEL: &str = "kits";
/// The beginning of the code of an item of the list of the tools of the project: the number of the tool follows.
const TOOL: &str = "in-place-";
/// The beginning of the code of an item of the list of the holders a cutter may be put in: the number of the holder
/// among the records of the libraries follows.
const HOLDER: &str = "holder-of-";

/// The parts of the window.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Part {
    #[default]
    Cutters,
    Holders,
    Materials,
    Templates,
    Machines,
    Controllers,
}

impl Part {
    /// Every part, in the order of the tabs.
    const ALL: [Part; 6] =
        [Part::Cutters, Part::Holders, Part::Materials, Part::Templates, Part::Machines, Part::Controllers];

    fn code(self) -> &'static str {
        match self {
            Part::Cutters => "cutters",
            Part::Holders => "holders",
            Part::Materials => "materials",
            Part::Templates => "templates",
            Part::Machines => "machines",
            Part::Controllers => "controllers",
        }
    }

    fn word(self) -> Key {
        match self {
            Part::Cutters => key!("cam-lib-cutters"),
            Part::Holders => key!("cam-lib-holders"),
            Part::Materials => key!("cam-lib-materials"),
            Part::Templates => key!("cam-lib-templates"),
            Part::Machines => key!("cam-kits-machines"),
            Part::Controllers => key!("cam-kits-controllers"),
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
    /// The list of the holders of the libraries under the card of a cutter of the person's.
    holders_offered: RowCode,
    machines: KitWindow,
    controllers: KitWindow,
    desk: Mutex<Desk>,
}

/// What the person has on the desks of the window.
#[derive(Debug)]
struct Desk {
    part: Part,
    cutters: RecordDesk<ToolRecord>,
    holders: RecordDesk<Holder>,
    materials: RecordDesk<MaterialRecord>,
    templates: RecordDesk<OpTemplate>,
    /// The cutter whose card is shown: the one a tool of the project is replaced by.
    shown: Option<ChoiceKey>,
    /// The number of the cutter whose card is shown, among the records of the libraries.
    shown_number: Option<u64>,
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
            cutters: RecordDesk::new(DeskCodes::new(Part::Cutters.code())?, bench),
            holders: RecordDesk::new(DeskCodes::new(Part::Holders.code())?, bench),
            materials: RecordDesk::new(DeskCodes::new(Part::Materials.code())?, bench),
            templates: RecordDesk::new(DeskCodes::new(Part::Templates.code())?, bench),
            shown: None,
            shown_number: None,
        };
        Ok(LibraryWindow {
            panel,
            key,
            tabs: RowCode::new("lib-tabs")?,
            in_place: RowCode::new("cutters-in-place")?,
            holders_offered: RowCode::new("cutter-holders")?,
            machines: KitWindow::new(KitKind::Machine)?,
            controllers: KitWindow::new(KitKind::Controller)?,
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
    pub(crate) fn rows(&self, view: &BenchView<'_>, of: WindowOf<'_>) -> Vec<UiRow> {
        let mut desk = self.desk();
        let desk = &mut *desk;
        let mut rows: Vec<UiRow> = self.tab_row(desk.part).into_iter().collect();
        rows.push(UiRow::Line);
        rows.extend(match desk.part {
            Part::Cutters => {
                let holders = desk.holders.every(view);
                let shown = &mut desk.shown;
                let shown_number = &mut desk.shown_number;
                desk.cutters.rows(view, |cutter| {
                    *shown = shelved_key(&cutter.from);
                    *shown_number = Some(record_number(&cutter.from));
                    let in_place = self.in_place_of(cutter, of.section);
                    in_place.into_iter().chain(self.holders_of(cutter, &holders)).collect()
                })
            }
            Part::Holders => desk.holders.rows(view, |_| Vec::new()),
            Part::Materials => desk.materials.rows(view, |_| Vec::new()),
            Part::Templates => desk.templates.rows(view, |_| Vec::new()),
            Part::Machines | Part::Controllers => self.kit(desk.part).map(|kit| kit.rows(view, of)).unwrap_or_default(),
        });
        rows
    }

    /// The tab of the files of `part`; `None` for a part of records.
    fn kit(&self, part: Part) -> Option<&KitWindow> {
        match part {
            Part::Machines => Some(&self.machines),
            Part::Controllers => Some(&self.controllers),
            Part::Cutters | Part::Holders | Part::Materials | Part::Templates => None,
        }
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

    /// THE HOLDERS OF THE LIBRARIES a cutter of the person's may be put in, the one it stands in marked; none for a
    /// cutter of a library the person cannot change.
    fn holders_of(&self, cutter: &ShownRecord<ToolRecord>, holders: &[ShownRecord<Holder>]) -> Option<UiRow> {
        if cutter.whose != ShelfFrom::Own || holders.is_empty() {
            return None;
        }
        let items = holders
            .iter()
            .filter_map(|holder| {
                let mut item = record_item(HOLDER, holder)?;
                let standing =
                    cutter.entry.record.holder.as_ref().is_some_and(|on| on.steps == holder.entry.record.steps);
                item.extras.button = Some(ItemButton {
                    glyph: if standing { ItemGlyph::Chosen } else { ItemGlyph::Unchosen },
                    hint: Phrase::new(key!("cam-lib-holder-put-hint")),
                    menu: Vec::new(),
                });
                Some(item)
            })
            .collect();
        Some(group(key!("cam-lib-holders-offered"), list_of(&self.holders_offered, items)))
    }

    /// THE CUTTER SHOWN PUT IN THE HOLDER `picked` NAMES: the library of the cutter changed, not written yet.
    fn holder_put(desk: &mut Desk, picked: &ListPicked, view: &BenchView<'_>) -> Option<BenchAsk> {
        let number = picked.item.number(HOLDER)?;
        let holders = desk.holders.every(view);
        let holder = holders.into_iter().find(|holder| record_number(&holder.from) == number)?.entry.record;
        desk.cutters
            .changed_by(view, desk.shown_number?, |cutter| Some(ToolRecord { holder: Some(holder), ..cutter.clone() }))
    }

    /// AN ITEM OF A LIST OF THE WINDOW'S OWN PRESSED: a holder offered put on the cutter shown, or a tool of the
    /// section replaced by it.
    fn own_list_pressed(
        &self,
        desk: &mut Desk,
        picked: &ListPicked,
        view: &BenchView<'_>,
        bench: &WorkbenchId,
    ) -> Option<Vec<BenchAsk>> {
        if picked.row == self.holders_offered {
            return Some(Self::holder_put(desk, picked, view).into_iter().collect());
        }
        Some(match desk.cutters.shown_changed(view) {
            Changed::NotWritten => vec![BenchAsk::Say(Notice::of(&KitTextSaid::WriteFirst))],
            Changed::No => replaced(bench, picked, desk.shown.clone()?).into_iter().collect(),
        })
    }

    /// WHAT AN EVENT OF THE WINDOW ASKS of the workbench `bench`; `None` for an event of another panel.
    pub(crate) fn event(&self, event: &UiEvent, view: &BenchView<'_>, bench: &WorkbenchId) -> Option<Vec<BenchAsk>> {
        let mut desk = self.desk();
        // a number typed and left by a click on a tab is told after the tab stands: it names its record by itself
        if let Some(given) = FieldGiven::of(event, CardOf::Record) {
            let of_any = desk.cutters.given(&given, view).or_else(|| desk.holders.given(&given, view));
            let of_any = of_any.or_else(|| desk.materials.given(&given, view));
            return Some(of_any.or_else(|| desk.templates.given(&given, view)).into_iter().collect());
        }
        if let UiEvent::ChoiceMade(made) = event
            && made.row == self.tabs
        {
            let part = named_choice(Part::ALL, Part::code, Some(made.choice.as_str()))?;
            desk.part = part;
            return Some(Vec::new());
        }
        if let UiEvent::ListPressed(picked) = event
            && [&self.holders_offered, &self.in_place].contains(&&picked.row)
        {
            return self.own_list_pressed(&mut desk, picked, view, bench);
        }
        match desk.part {
            Part::Cutters => desk.cutters.event(event, view),
            Part::Holders => desk.holders.event(event, view),
            Part::Materials => desk.materials.event(event, view),
            Part::Templates => desk.templates.event(event, view),
            Part::Machines | Part::Controllers => self.kit(desk.part)?.event(event, view),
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
