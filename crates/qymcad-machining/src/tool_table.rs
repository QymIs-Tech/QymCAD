//! The panel "Tools": the table of tools of the Machining's section, each tool a row "T1 Flat end mill 6 mm, 2
//! flutes" with its cross that takes it out and, for a tool copied from a library, its button that copies the cutter
//! again as the library holds it now; under the list the card of every tool - its number, typed in place, its cutter,
//! what it is made of, where it came from and what cuts with it. The one job owned here: the rows of the panel of the
//! tools read off the section, and the requests its buttons make.

use qymcad_cam::{CamSection, CamToolId, TableTool, ToolOrigin};
use qymcad_doc::ValueInput;
use qymcad_phrase::{Arg, MessageKey, Notice, Phrase, key};
use qymcad_tool::{
    BenchAsk, BenchView, FieldKey, FieldSet, Fold, GroupRow, ItemButton, ItemDelete, ItemExtras, ItemGlyph, ItemLit,
    ListCarry, ListItem, ListPicked, ListRow, NumberRow, Numbered, OpCode, ReadoutRow, RowCode, SectionRequest,
    ShelfDoor, UiRow, WorkbenchId,
};
use qymcad_tooling::{described, made_of};
use qymcad_toolpath::ToolNumber;
use qymcad_value::{NumberKind, Quantity, ValueSpec, ZeroRule};

use crate::kept::OwnSection;
use crate::named::{Named, SectionRecord, ToolSort, put_of, record_request, removed, used_by};
use crate::section::CamStep;
use crate::tool_parts::field_range;
use crate::tools::{cutter_of, tool_name};

/// The beginning of the code of the card of a tool: the number of its id follows.
const CARD: &str = "tool-card-";

/// The beginning of the code of the row of the number of a tool: the number of its id follows.
const NUMBER_ROW: &str = "tool-number-";
/// The field of the number of a request that gives a tool another.
pub(crate) const NUMBER: &str = "number";

/// What the number of a tool takes: a whole one from 1.
fn number_spec() -> ValueSpec {
    let range = field_range(1.0..=f64::from(ToolNumber::MOST));
    ValueSpec { quantity: Quantity::Count, range, number: NumberKind::Whole, zero: ZeroRule::Refused }
}

/// What a number typed on the card of a tool asks: the tool numbered so, as one step; `None` for another row.
pub(crate) fn number_asked(bench: &WorkbenchId, given: &Numbered) -> Option<BenchAsk> {
    let id = CamToolId::of_raw(given.row.number(NUMBER_ROW)?);
    let set = FieldSet { field: FieldKey::new(NUMBER).ok()?, input: ValueInput::Literal(given.value) };
    Some(BenchAsk::Section(SectionRequest {
        picks: vec![put_of(Named { id, sort: ToolSort::Tool })?],
        values: vec![set],
        ..SectionRequest::of(bench, &OpCode::new(CamStep::NumberTool.code()).ok()?)
    }))
}

/// THE ROWS OF THE PANEL OF THE TOOLS: the list of the table and the card of every tool, or a word of what to do while
/// the table holds none.
pub(crate) fn rows(view: &BenchView<'_>, own: &OwnSection) -> Vec<UiRow> {
    let section = match own.held_in(view.doc) {
        Ok(section) => section,
        Err(refusal) => return vec![UiRow::Note(Notice::of(&refusal).phrase)],
    };
    let tools: Vec<TableTool<'_>> = section.tools().collect();
    if tools.is_empty() {
        return vec![UiRow::Note(Phrase::new(key!("cam-tools-none")))];
    }
    let Ok(id) = RowCode::new(CamToolId::ROWS) else { return Vec::new() };
    let items = tools.iter().filter_map(|entry| row_of(*entry)).collect();
    let mut rows = vec![UiRow::List(ListRow { id, items, picks: Vec::new(), carry: ListCarry::Fixed, search: None })];
    rows.extend(tools.iter().filter_map(|entry| card_of(view.shelves, &section, *entry)));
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

/// The card of one tool, folded: its number, its cutter, what it is made of, where it came from.
fn card_of(shelves: &dyn ShelfDoor, section: &CamSection, entry: TableTool<'_>) -> Option<UiRow> {
    let readout = |caption, reads| UiRow::Readout(ReadoutRow { caption: MessageKey::Builtin(caption), reads });
    let mut rows = vec![
        UiRow::Number(NumberRow {
            id: RowCode::numbered(NUMBER_ROW, entry.id.raw())?,
            caption: MessageKey::Builtin(key!("cam-tool-card-number")),
            value: f64::from(entry.tool.number),
            spec: number_spec(),
        }),
        readout(key!("cam-tool-card-cutter"), described(&entry.tool.record)),
        readout(key!("cam-tool-card-made-of"), made_of(entry.tool.record.made_of)),
        readout(key!("cam-tool-card-from"), origin_words(shelves, &entry.tool.origin)),
    ];
    let used = used_by(section, entry.id);
    if !used.is_empty() {
        let names = Phrase::new(key!("choice-named")).with("name", Arg::List(used));
        rows.push(readout(key!("cam-tool-card-used-by"), names));
    }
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
        ToolOrigin::Library(from) => match cutter_of(shelves, from) {
            Some(cutter) => Phrase::new(key!("cam-tool-from-library")).with("library", Arg::from(cutter.library)),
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
