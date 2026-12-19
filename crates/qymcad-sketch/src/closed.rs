//! THE CARD OF A SKETCH PICKED AND NOT OPEN, as the released panel of a sketch out of editing read (`sketch_props`):
//! the head every panel of a sketch has (its name typed in place, what it is built on and what on it, the plane, the
//! contours, the file it was read from), the line of its freedom, the way into it, how a body is made of it, and its
//! deletion through the program's one question. The one job owned here: the rows of that card and what its buttons
//! ask; the sketch is the one picked, read again when a row answers.

use qymcad_doc::{AnyId, FeatureKind, ItemRef, SketchRec};
use qymcad_phrase::{MessageKey, Phrase, key};
use qymcad_tool::{
    ActOutcome, BenchAsk, BenchView, ButtonDoes, ButtonRow, DeclaredCard, IconRef, ItemGlyph, RowCode, UiEvent, UiRow,
};

use crate::card::{freedom_line, head, rename};
use crate::reading::Known;
use qymcad_tool::kit::KitFault;

/// The codes of the rows of the card that answer events.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct ClosedCodes {
    /// The name.
    name: RowCode,
    /// The button that opens the sketch.
    edit: RowCode,
    /// The button that deletes it.
    delete: RowCode,
}

impl ClosedCodes {
    /// The codes, checked once.
    pub(crate) fn new() -> Result<ClosedCodes, KitFault> {
        let row = |text: &'static str| RowCode::new(text).map_err(KitFault::from);
        Ok(ClosedCodes { name: row("closed-name")?, edit: row("closed-edit")?, delete: row("closed-delete")? })
    }
}

/// The sketch `record` stands for, when it is a sketch or the node that lays one, and it is not the one open.
fn sketch_of<'v>(view: &BenchView<'v>, record: AnyId) -> Option<&'v SketchRec> {
    let sketch = if let AnyId::Sketch(sketch) = record {
        sketch
    } else if let AnyId::Node(node) = record
        && let FeatureKind::Sketch(sketch) = view.doc.node(node)?.kind
    {
        sketch
    } else {
        return None;
    };
    (view.sketch != Some(sketch)).then(|| view.doc.sketch(sketch)).flatten()
}

/// THE CARD of `record` when it is a sketch not open: the head, the line of its freedom, Edit, how a body is made of
/// it, Delete. `None` for any other record.
pub(crate) fn card(
    record: AnyId,
    view: &BenchView<'_>,
    codes: &ClosedCodes,
    known: impl Fn(&SketchRec) -> Known,
) -> Option<DeclaredCard> {
    let sketch = sketch_of(view, record)?;
    let known = known(sketch);
    let mut rows = head(view, sketch, &codes.name, &known.lineage);
    rows.push(UiRow::Line);
    if let Some(reading) = &known.reading {
        rows.push(UiRow::Tinted(freedom_line(&reading.freedom)));
    }
    rows.push(UiRow::Button(ButtonRow {
        word: MessageKey::Builtin(key!("sk-edit-btn")),
        icon: Some(IconRef::Glyph(ItemGlyph::Pencil)),
        does: ButtonDoes::Event(codes.edit.clone()),
        hint: None,
        can: qymcad_tool::ButtonCan::Pressable,
    }));
    rows.push(UiRow::Note(Phrase::new(key!("sk-body-from-sketch"))));
    rows.push(UiRow::Line);
    rows.push(UiRow::Button(ButtonRow {
        word: MessageKey::Builtin(key!("act-delete-sketch")),
        icon: Some(IconRef::Glyph(ItemGlyph::Trash)),
        does: ButtonDoes::Event(codes.delete.clone()),
        hint: None,
        can: qymcad_tool::ButtonCan::Pressable,
    }));
    Some(DeclaredCard { title: Phrase::new(key!("sk-props")), rows })
}

/// What a row of the card asks, for the sketch picked: the name typed renames it as the tree does; Edit opens it as
/// the tree's double click does; Delete asks the program's one question, as the tree's delete
/// does. `None` for an event of no row of this card.
pub(crate) fn event(event: &UiEvent, view: &BenchView<'_>, codes: &ClosedCodes) -> Option<ActOutcome> {
    let picked = view.selection.items().iter().find_map(|picked| match picked.item {
        ItemRef::Record(record) => sketch_of(view, record),
        ItemRef::Body(_) | ItemRef::Laid(_) => None,
    });
    let asks = if let UiEvent::Renamed(renamed) = event
        && renamed.row == codes.name
    {
        rename(view, picked?, &renamed.text)
    } else if let UiEvent::Button(row) = event
        && *row == codes.edit
    {
        vec![BenchAsk::OpenSketch(picked?.id)]
    } else if let UiEvent::Button(row) = event
        && *row == codes.delete
    {
        vec![BenchAsk::Delete(vec![AnyId::Sketch(picked?.id)])]
    } else {
        return None;
    };
    Some(ActOutcome { asks })
}
