//! The panel "Work plan": the parts brought into the machining, each with its mark when its part changed in the CAD or
//! was deleted there, its button that brings it in again and its cross that takes it out. The one job owned here: the
//! rows of the plan read off the Machining's section, and the requests on the section its buttons make.

use qymcad_cam::{Drift, ImportedPart, PartEntry, Seen, drift};
use qymcad_doc::{AnyId, ItemRef, display_name, shown_name};
use qymcad_phrase::{Arg, DisplayName, Notice, Phrase, Tone, key};
use qymcad_pick::WantKind;
use qymcad_select::Picked;
use qymcad_tool::{
    BenchAsk, BenchView, ItemButton, ItemDelete, ItemExtras, ItemGlyph, ItemLit, ListCarry, ListItem, ListPicked,
    ListRow, OpCode, RowCode, SectionCode, SectionRequest, SlotKey, SlotPut, SlotValue, UiRow, WorkbenchId,
};

use crate::section::{CamStep, held_in};

/// The code of the list of the parts.
pub(crate) const PARTS: &str = "parts";
/// The beginning of the code of the item of a part: the number of its id follows.
const PART_ITEM: &str = "part-";
/// The slot the part a row names is put in, in a request of a row.
const PART_SLOT: &str = "part";

/// How the source of `part` stands now, by its recipe alone, so the panel copies nothing as it is drawn: whether its part
/// is gone is told for sure; a recipe that moved is told a change only once the shape is compared.
fn standing(view: &BenchView<'_>, part: &ImportedPart) -> Drift {
    let component = part.source.component;
    let seen = match view.doc.component(component).and(view.facts.part_body(component)) {
        Some(body) => view.facts.body_recipe(body).map_or(Seen::Gone, Seen::Recipe),
        None => Seen::Gone,
    };
    drift(part.print, seen)
}

/// The mark of a part whose source moved: changed in the CAD, or gone from it.
fn mark(drift: Drift) -> Option<Notice> {
    let key = match drift {
        // a recipe moves with the quality of the meshes too: a change is marked only once the shape says so
        Drift::Same | Drift::Rebuilt | Drift::AskShape => return None,
        Drift::Changed => key!("cam-part-changed"),
        Drift::SourceGone => key!("cam-part-source-gone"),
    };
    Some(Notice { tone: Tone::Warning, phrase: Phrase::new(key) })
}

/// The name a row of a part shows: its part's as the CAD names it now, the name kept when it came in once the part is
/// gone.
fn name_of(view: &BenchView<'_>, part: &ImportedPart) -> Arg {
    let component = part.source.component;
    let name: DisplayName = if view.doc.component(component).is_some() {
        display_name(&view.doc, AnyId::Component(component))
    } else {
        shown_name(&part.name)
    };
    Arg::from(name)
}

/// The row of one part.
fn row_of(view: &BenchView<'_>, entry: PartEntry<'_>) -> Option<ListItem> {
    let id = RowCode::numbered(PART_ITEM, entry.id.raw())?;
    Some(ListItem {
        id,
        text: Phrase::new(key!("cam-plan-part-row")).with("name", name_of(view, entry.part)),
        icon: None,
        about: Some(AnyId::Component(entry.part.source.component)),
        delete: ItemDelete::Offered,
        lit: ItemLit::Plain,
        extras: ItemExtras {
            mark: mark(standing(view, entry.part)),
            button: Some(ItemButton {
                glyph: ItemGlyph::Swap,
                hint: Phrase::new(key!("cam-reimport-hint")),
                menu: Vec::new(),
            }),
            ..ItemExtras::default()
        },
    })
}

/// The rows of the plan: the parts brought in, or a word of what to do while there is none.
pub(crate) fn rows(view: &BenchView<'_>, code: &SectionCode) -> Vec<UiRow> {
    let section = match held_in(view.doc, code) {
        Ok(section) => section,
        Err(refusal) => return vec![UiRow::Note(Notice::of(&refusal).phrase)],
    };
    let items: Vec<ListItem> = section.parts().filter_map(|entry| row_of(view, entry)).collect();
    if items.is_empty() {
        return vec![UiRow::Note(Phrase::new(key!("cam-plan-no-parts")))];
    }
    let Ok(id) = RowCode::new(PARTS) else { return Vec::new() };
    vec![UiRow::List(ListRow { id, items, picks: vec![WantKind::Body], carry: ListCarry::Fixed })]
}

/// What a row of the plan asks of the Machining.
pub(crate) struct RowAsk<'a> {
    /// The add-on.
    pub(crate) bench: &'a WorkbenchId,
    /// Its section.
    pub(crate) code: &'a SectionCode,
    /// The operation the button of the row runs.
    pub(crate) step: CamStep,
}

/// THE REQUEST A ROW OF THE PLAN MAKES: its part brought in again, or taken out, as a request on the section naming the
/// part by the body it was copied from; `None` for an item that is no part of the section.
pub(crate) fn row_request(view: &BenchView<'_>, ask: &RowAsk<'_>, picked: &ListPicked) -> Option<BenchAsk> {
    if picked.row.as_str() != PARTS {
        return None;
    }
    let raw = picked.item.number(PART_ITEM)?;
    let section = held_in(view.doc, ask.code).ok()?;
    let part = section.parts().find(|entry| entry.id.raw() == raw)?;
    // the part named by the body it was copied from: one part to a body
    let value = SlotValue::Item(Picked::whole(ItemRef::Body(part.part.source.body)));
    Some(BenchAsk::Section(SectionRequest {
        bench: ask.bench.clone(),
        op: OpCode::new(ask.step.code()).ok()?,
        choices: Vec::new(),
        switches: Vec::new(),
        values: Vec::new(),
        picks: vec![SlotPut { slot: SlotKey::new(PART_SLOT).ok()?, value }],
    }))
}
