//! The panel "Work plan": the parts brought into the machining, each with its mark when its part changed in the CAD or
//! was deleted there, its button that brings it in again and its cross that takes it out; the setups and the operations
//! with the manual steps between them, each reopened by a double click and removed by its cross, each marked with what
//! its row says ([`crate::row_said`]). The one job owned here: the rows of the plan read off the Machining's section,
//! and the requests on the section its buttons make.

use qymcad_cam::{
    CamSection, Drift, Fingerprint, ImportedPart, OperationEntry, OperationId, PartCopyId, PartEntry, PlanRow, Seen,
    SetupId, drift,
};
use qymcad_doc::SideFile;
use qymcad_doc::{AnyId, ItemRef, display_name, shown_name};
use qymcad_math::Bits128;
use qymcad_phrase::{Arg, DisplayName, Key, Notice, Phrase, Tone, key};
use qymcad_pick::WantKind;
use qymcad_select::Picked;
use qymcad_tool::{
    BenchAsk, BenchView, BodyShapes, ItemButton, ItemDelete, ItemExtras, ItemGlyph, ItemLit, ListCarry, ListItem,
    ListPicked, ListRow, OpCode, RowCode, SectionRequest, SlotKey, SlotPut, SlotValue, UiRow, Watched, WorkbenchId,
};

use crate::kept::OwnSection;
use crate::named::{
    Named, OperationSort, PlanRecord, RowSort, SetupSort, opened, operation_name, record_picked, record_request,
    record_row, removed, setup_name,
};
use crate::row_said::{RowSaid, RowsRead};
use crate::section::CamStep;
use crate::stage::Stage;

/// The code of the list of the parts.
pub(crate) const PARTS: &str = "parts";
/// The beginning of the code of the item of a part: the number of its id follows.
const PART_ITEM: &str = "part-";

/// The code of the row of the part `id`.
pub(crate) fn part_row(id: PartCopyId) -> Option<RowCode> {
    RowCode::numbered(PART_ITEM, id.raw())
}

/// The slot the part a row names is put in, in a request of a row.
const PART_SLOT: &str = "part";

/// WHAT STANDS OF THE PARTS after a rebuild: a part whose source changed in the CAD, or is gone from it, with the words
/// that say so. A recipe that moved is told a change only by the shape: the body is copied as the kernel saves it and
/// its digest compared with the copy kept, as the recipe moves with the quality of the meshes too.
pub(crate) fn watched(view: &BenchView<'_>, own: &OwnSection, shapes: &dyn BodyShapes) -> Vec<Watched> {
    let Ok(section) = own.held_in(view.doc) else { return Vec::new() };
    let mut watched: Vec<Watched> = section.parts().filter_map(|entry| watched_part(view, shapes, entry)).collect();
    watched.extend(crate::engraves::watched(view, &section));
    watched
}

/// What stands of one part: its words when its source changed in the CAD or is gone, and the recipe it was compared
/// at, kept to the next rebuild so a recipe that moved while the shape stayed - the quality of the meshes changed - is
/// compared once, not at every revision until the part is brought in again.
fn watched_part(view: &BenchView<'_>, shapes: &dyn BodyShapes, entry: PartEntry<'_>) -> Option<Watched> {
    let part = entry.part;
    let about = part_row(entry.id)?;
    let before = view.standing.iter().map(|owned| &owned.item).find(|watched| watched.about == about);
    let component = part.source.component;
    let Some(body) = view.doc.component(component).and(view.facts.part_body(component)) else {
        return Some(said(view, part, about, key!("cam-part-source-gone-notice"), None));
    };
    let Some(recipe) = view.facts.body_recipe(body) else {
        return Some(said(view, part, about, key!("cam-part-source-gone-notice"), None));
    };
    if recipe == part.print.recipe {
        return None;
    }
    // compared at this recipe already: what stood then stands
    if let Some(before) = before.filter(|before| before.kept == Some(recipe)) {
        return Some(before.clone());
    }
    // the kernel busy: what stood of the part stands on, rather than its mark going and its words said again later
    let Some(copy) = shapes.copy_bodies(&[body]).ok().and_then(|copies| copies.into_iter().next()) else {
        return before.cloned();
    };
    let shape = Bits128::of(SideFile::new(copy.bytes).digest());
    match drift(part.print, Seen::Shape(Fingerprint { recipe, shape })) {
        Drift::Changed => Some(said(view, part, about, key!("cam-part-changed-notice"), Some(recipe))),
        Drift::Same | Drift::Rebuilt | Drift::AskShape | Drift::SourceGone => {
            Some(Watched { about, notice: None, kept: Some(recipe) })
        }
    }
}

/// The words `key` of `part` standing, with the recipe it was compared at.
fn said(view: &BenchView<'_>, part: &ImportedPart, about: RowCode, key: Key, kept: Option<Bits128>) -> Watched {
    let phrase = Phrase::new(key).with("name", name_of(view, part));
    Watched { about, notice: Some(Notice { tone: Tone::Warning, phrase }), kept }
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
fn row_of(view: &BenchView<'_>, read: &RowsRead<'_>, entry: PartEntry<'_>) -> Option<ListItem> {
    let id = part_row(entry.id)?;
    Some(ListItem {
        id: id.clone(),
        text: Phrase::new(key!("cam-plan-part-row")).with("name", name_of(view, entry.part)),
        icon: None,
        about: Some(AnyId::Component(entry.part.source.component)),
        delete: ItemDelete::Offered,
        lit: ItemLit::Plain,
        extras: ItemExtras {
            mark: read.standing(&id),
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
pub(crate) fn rows(view: &BenchView<'_>, bench: &WorkbenchId, own: &OwnSection) -> Vec<UiRow> {
    let section = match own.held_in(view.doc) {
        Ok(section) => section,
        Err(refusal) => return vec![UiRow::Note(Notice::of(&refusal).phrase)],
    };
    let read = RowsRead::of(view, bench, &section);
    let items: Vec<ListItem> = section.parts().filter_map(|entry| row_of(view, &read, entry)).collect();
    let stage = Stage::of(&section);
    let lead = crate::lead::rows(&section, bench);
    if items.is_empty() {
        return lead;
    }
    let Ok(id) = RowCode::new(PARTS) else { return Vec::new() };
    // the way on over the lists while there is nothing to play, under them once there is
    let (mut rows, under) = if stage < Stage::Planned { (lead, Vec::new()) } else { (Vec::new(), lead) };
    rows.push(UiRow::List(ListRow { id, items, picks: vec![WantKind::Body], carry: ListCarry::Fixed }));
    let active = section.active_setup().map(|entry| entry.id);
    let setups = section.setups().enumerate().map(|(place, entry)| RecordShown {
        named: Named { id: entry.id, sort: SetupSort::Setup },
        text: setup_name(place),
        said: read.setup(entry.id),
        lit: if active == Some(entry.id) { ItemLit::Lit } else { ItemLit::Plain },
        hint: Some(Phrase::new(if active == Some(entry.id) {
            key!("cam-setup-is-active-hint")
        } else {
            key!("cam-setup-activate-hint")
        })),
    });
    rows.extend(record_list(setups));
    rows.extend(record_list(work_rows(&section, &read)));
    rows.extend(under);
    rows
}

/// A record, the words its row shows and what the row says of it.
struct RecordShown<R: PlanRecord> {
    named: Named<R>,
    text: Phrase,
    said: Option<RowSaid>,
    /// Lit for the setup new operations go into.
    lit: ItemLit,
    /// What a click on the row does, said under the pointer.
    hint: Option<Phrase>,
}

/// The operations with the manual steps between them, in the order of the plan: an operation by its kind and its place
/// among the operations, a manual step by its own words.
fn work_rows<'a>(
    section: &'a CamSection,
    read: &'a RowsRead<'a>,
) -> impl Iterator<Item = RecordShown<OperationId>> + 'a {
    let mut place = 0;
    section.rows().map(move |entry| {
        let said = match entry.row {
            PlanRow::Operation(op) => read.operation(OperationEntry { id: entry.id, op }),
            PlanRow::Manual(_) => None,
        };
        let text = match entry.row {
            PlanRow::Operation(op) => {
                let name = operation_name(place, OperationSort::of(&op.kind));
                place += 1;
                name
            }
            PlanRow::Manual(step) => {
                Phrase::new(key!("cam-plan-manual-row")).with("words", Arg::Text(step.words.as_str().to_owned()))
            }
        };
        let named = Named { id: entry.id, sort: RowSort::of(entry.row) };
        RecordShown { named, text, said, lit: ItemLit::Plain, hint: None }
    })
}

/// The list of the plan of `records`, in their order, each marked with what its row says and, over an old copy, its
/// button with the menu that writes by it; none while there is none.
fn record_list<R: PlanRecord>(records: impl Iterator<Item = RecordShown<R>>) -> Option<UiRow> {
    let items: Vec<ListItem> = records
        .filter_map(|shown| {
            let mut row = record_row(shown.named, shown.text)?;
            row.lit = shown.lit;
            row.extras.hint = shown.hint;
            if let Some(said) = shown.said {
                row.extras.mark = Some(said.notice);
                if let Some(button) = row.extras.button.as_mut() {
                    button.menu = said.menu;
                }
            }
            Some(row)
        })
        .collect();
    let id = RowCode::new(R::ROWS).ok()?;
    (!items.is_empty()).then(|| UiRow::List(ListRow { id, items, picks: Vec::new(), carry: R::CARRY }))
}

/// What a double click on the row of a setup or an operation asks: its tool reopened on it.
pub(crate) fn record_opened(picked: &ListPicked) -> Option<BenchAsk> {
    opened::<SetupId>(picked).or_else(|| opened::<OperationId>(picked))
}

/// WHAT A CLICK ON THE ROW OF A SETUP ASKS: it made the active one, as one step; `None` for the active one and for any
/// other row.
pub(crate) fn setup_activated(view: &BenchView<'_>, ask: &RowAsk<'_>, picked: &ListPicked) -> Option<BenchAsk> {
    let setup = record_picked::<SetupId>(picked)?.id;
    let active = ask.own.held_in(view.doc).ok()?.active_setup()?.id;
    if active == setup { None } else { record_request::<SetupId>(ask.bench, picked, ask.step) }
}

/// What the cross of the row of a setup or an operation asks: it removed, as one step.
pub(crate) fn record_removed(bench: &WorkbenchId, picked: &ListPicked) -> Option<BenchAsk> {
    removed::<SetupId>(bench, picked).or_else(|| removed::<OperationId>(bench, picked))
}

/// What a row of the plan asks of the Machining.
pub(crate) struct RowAsk<'a> {
    /// The add-on.
    pub(crate) bench: &'a WorkbenchId,
    /// Its section.
    pub(crate) own: &'a OwnSection,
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
    let section = ask.own.held_in(view.doc).ok()?;
    let part = section.parts().find(|entry| entry.id.raw() == raw)?;
    // the part named by the body it was copied from: one part to a body
    let value = SlotValue::Item(Picked::whole(ItemRef::Body(part.part.source.body)));
    Some(BenchAsk::Section(SectionRequest {
        picks: vec![SlotPut { slot: SlotKey::new(PART_SLOT).ok()?, value }],
        ..SectionRequest::of(ask.bench, &OpCode::new(ask.step.code()).ok()?)
    }))
}
