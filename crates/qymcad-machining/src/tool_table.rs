//! The panel "Tools": the table of tools of the Machining's section, each tool one folded row "T1 Flat end mill 6 mm, 2
//! flutes" that opens on its card - its number, typed in place, its cutter, what it is made of, where it came from and
//! what cuts with it - and its buttons: the one that takes it out of the table and, for a tool copied from a library,
//! the one that copies the cutter again as the library holds it now. The one job owned here: the rows of the panel of
//! the tools read off the section, and the requests its buttons make.

use qymcad_cam::{CamSection, CamToolId, TableTool, ToolOrigin};
use qymcad_doc::ValueInput;
use qymcad_phrase::{Arg, MessageKey, Notice, Phrase, key};
use qymcad_tool::{
    BenchAsk, BenchView, FieldKey, FieldSet, Fold, GroupRow, NumberRow, Numbered, OpCode, ReadoutRow, RowCode,
    SectionRequest, ShelfDoor, UiRow, WorkbenchId,
};
use qymcad_tooling::{described, made_of};
use qymcad_toolpath::ToolNumber;

use crate::cam_step::CamStep;
use crate::kept::OwnSection;
use crate::named::{Named, SectionRecord, ToolSort, put_of, request_on, used_by};
use crate::tool_parts::count_spec;
use crate::tools::{cutter_of, tool_name};
use crate::window_rows::{Face, button, buttons};

/// The beginning of the code of the card of a tool: the number of its id follows.
const CARD: &str = "tool-card-";

/// The beginning of the code of the row of the number of a tool: the number of its id follows.
const NUMBER_ROW: &str = "tool-number-";
/// The beginning of the code of the button that copies a tool again from its library: the number of its id follows.
const UPDATE: &str = "tool-update-";
/// The beginning of the code of the button that takes a tool out of the table: the number of its id follows.
const REMOVE: &str = "tool-remove-";

/// The field of the number of a request that gives a tool another.
pub(crate) const NUMBER: &str = "number";

/// What a number typed on the card of a tool asks: the tool numbered so, as one step; `None` for another row.
pub(crate) fn number_asked(bench: &WorkbenchId, given: &Numbered) -> Option<BenchAsk> {
    let id = CamToolId::of_raw(given.row.number(NUMBER_ROW)?);
    let set = FieldSet { field: FieldKey::new(NUMBER).ok()?, input: ValueInput::Literal(given.value?) };
    Some(BenchAsk::Section(SectionRequest {
        picks: vec![put_of(Named { id, sort: ToolSort::Tool })?],
        values: vec![set],
        ..SectionRequest::of(bench, &OpCode::new(CamStep::NumberTool.code()).ok()?)
    }))
}

/// THE ROWS OF THE PANEL OF THE TOOLS: the card of every tool, one folded row each, or a word of what to do while the
/// table holds none.
pub(crate) fn rows(view: &BenchView<'_>, own: &OwnSection) -> Vec<UiRow> {
    let section = match own.held_in(view.doc) {
        Ok(section) => section,
        Err(refusal) => return vec![UiRow::Note(Notice::of(&refusal).phrase)],
    };
    let tools: Vec<TableTool<'_>> = section.tools().collect();
    if tools.is_empty() {
        return vec![UiRow::Note(Phrase::new(key!("cam-tools-none")))];
    }
    tools.iter().filter_map(|entry| card_of(view.shelves, &section, *entry)).collect()
}

/// The card of one tool, folded under its name: its number, its cutter, what it is made of, where it came from, what
/// cuts with it, and its buttons.
fn card_of(shelves: &dyn ShelfDoor, section: &CamSection, entry: TableTool<'_>) -> Option<UiRow> {
    let readout = |caption, reads| UiRow::Readout(ReadoutRow { caption: MessageKey::Builtin(caption), reads });
    let mut rows = vec![
        UiRow::Number(NumberRow {
            id: RowCode::numbered(NUMBER_ROW, entry.id.raw())?,
            caption: MessageKey::Builtin(key!("cam-tool-card-number")),
            value: Some(f64::from(entry.tool.number)),
            spec: count_spec(ToolNumber::MOST),
            empty: qymcad_tool::NumberEmpty::Refused,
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
    let mut pressed = Vec::new();
    if matches!(entry.tool.origin, ToolOrigin::Library(_)) {
        let face = Face { word: key!("cam-tool-update"), hint: key!("cam-tool-update-hint") };
        pressed.push(button(&RowCode::numbered(UPDATE, entry.id.raw())?, &face));
    }
    let face = Face { word: key!("cam-tool-remove"), hint: key!("cam-tool-remove-hint") };
    pressed.push(button(&RowCode::numbered(REMOVE, entry.id.raw())?, &face));
    rows.push(buttons(pressed));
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

/// WHAT A BUTTON OF THE CARD OF A TOOL ASKS: the tool copied again from its library, or taken out of the table, as
/// one step; `None` for another button.
pub(crate) fn button_asked(bench: &WorkbenchId, code: &RowCode) -> Option<BenchAsk> {
    let on = |raw: u64, step: CamStep| {
        let named = Named { id: CamToolId::of_raw(raw), sort: ToolSort::Tool };
        request_on(bench, step, vec![put_of(named)?]).map(BenchAsk::Section)
    };
    match code.number(UPDATE) {
        Some(raw) => on(raw, CamStep::UpdateTool),
        None => on(code.number(REMOVE)?, CamToolId::REMOVE),
    }
}
