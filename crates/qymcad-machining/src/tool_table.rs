//! The panel "Tools": the table of tools of the Machining's section, each tool a row "T1 Flat end mill 6 mm, 2
//! flutes" with its cross that takes it out and, for a tool copied from a library, its button that copies the cutter
//! again as the library holds it now; under the list the card of every tool - its cutter, what it is made of and where
//! it came from. The one job owned here: the rows of the panel of the tools read off the section, and the requests its
//! buttons make.

use qymcad_cam::{CamToolId, TableTool, ToolOrigin};
use qymcad_phrase::{Arg, MessageKey, Notice, Phrase, key};
use qymcad_tool::{
    BenchAsk, BenchView, Fold, GroupRow, ItemButton, ItemDelete, ItemExtras, ItemGlyph, ItemLit, ListCarry, ListItem,
    ListPicked, ListRow, ReadoutRow, RowCode, SectionCode, ShelfDoor, UiRow, WorkbenchId,
};
use qymcad_tooling::{described, made_of};

use crate::named::{Named, SectionRecord, ToolSort, record_request, removed};
use crate::section::{CamStep, held_in};
use crate::tools::{library_of, tool_name};

/// The beginning of the code of the card of a tool: the number of its id follows.
const CARD: &str = "tool-card-";

/// THE ROWS OF THE PANEL OF THE TOOLS: the list of the table and the card of every tool, or a word of what to do while
/// the table holds none.
pub(crate) fn rows(view: &BenchView<'_>, code: &SectionCode) -> Vec<UiRow> {
    let section = match held_in(view.doc, code) {
        Ok(section) => section,
        Err(refusal) => return vec![UiRow::Note(Notice::of(&refusal).phrase)],
    };
    let tools: Vec<TableTool<'_>> = section.tools().collect();
    if tools.is_empty() {
        return vec![UiRow::Note(Phrase::new(key!("cam-tools-none")))];
    }
    let Ok(id) = RowCode::new(CamToolId::ROWS) else { return Vec::new() };
    let items = tools.iter().filter_map(|entry| row_of(*entry)).collect();
    let mut rows = vec![UiRow::List(ListRow { id, items, picks: Vec::new(), carry: ListCarry::Fixed })];
    rows.extend(tools.iter().filter_map(|entry| card_of(view.shelves, *entry)));
    rows
}

/// The row of one tool: its name, its cross, and the button of its update for a tool copied from a library.
fn row_of(entry: TableTool<'_>) -> Option<ListItem> {
    let named = Named { id: entry.id, sort: ToolSort::Tool };
    let button = matches!(entry.tool.origin, ToolOrigin::Library(_)).then(|| ItemButton {
        glyph: ItemGlyph::Swap,
        hint: Phrase::new(key!("cam-tool-update-hint")),
        menu: Vec::new(),
    });
    Some(ListItem {
        id: RowCode::numbered(CamToolId::row(named.sort), named.id.raw())?,
        text: tool_name(entry.tool),
        icon: None,
        about: None,
        delete: ItemDelete::Offered,
        lit: ItemLit::Plain,
        extras: ItemExtras { button, ..ItemExtras::default() },
    })
}

/// The card of one tool, folded: its cutter, what it is made of, where it came from.
fn card_of(shelves: &dyn ShelfDoor, entry: TableTool<'_>) -> Option<UiRow> {
    let readout = |caption, reads| UiRow::Readout(ReadoutRow { caption: MessageKey::Builtin(caption), reads });
    let rows = vec![
        readout(key!("cam-tool-card-cutter"), described(&entry.tool.record.shape)),
        readout(key!("cam-tool-card-made-of"), made_of(entry.tool.record.made_of)),
        readout(key!("cam-tool-card-from"), origin_words(shelves, &entry.tool.origin)),
    ];
    Some(UiRow::Group(GroupRow {
        id: RowCode::numbered(CARD, entry.id.raw())?,
        title: tool_name(entry.tool),
        fold: Fold::Folded,
        rows,
    }))
}

/// Where a tool came from, in words: typed, an older file, or its library by its name while the shelf holds it.
fn origin_words(shelves: &dyn ShelfDoor, origin: &ToolOrigin) -> Phrase {
    match origin {
        ToolOrigin::Typed => Phrase::new(key!("cam-tool-from-typed")),
        ToolOrigin::Older { .. } => Phrase::new(key!("cam-tool-from-older")),
        ToolOrigin::Library(from) => match library_of(shelves, &from.library) {
            Some(library) => Phrase::new(key!("cam-tool-from-library")).with("library", Arg::from(library.shown())),
            None => Phrase::new(key!("cam-tool-from-library-gone")),
        },
    }
}

/// What the button of the row of a tool asks: the tool updated from its library, as one step.
pub(crate) fn update_asked(bench: &WorkbenchId, picked: &ListPicked) -> Option<BenchAsk> {
    record_request::<CamToolId>(bench, picked, CamStep::UpdateTool)
}

/// What the cross of the row of a tool asks: the tool taken out of the table, as one step.
pub(crate) fn remove_asked(bench: &WorkbenchId, picked: &ListPicked) -> Option<BenchAsk> {
    removed::<CamToolId>(bench, picked)
}
