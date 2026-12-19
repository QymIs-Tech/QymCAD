//! THE CARD OF A FREE CONTOUR PICKED, as the released panel of a contour read (`contour_props`): whether it closes,
//! how many points it runs through and the area it holds, then its edits that make a copy - the offset outwards or
//! inwards by the distance of the offset of the Sketch's settings (the released `defaults.offset_2d`), each one step
//! of undo. The one job owned here: the rows of that card and what its buttons ask.

use qymcad_doc::{AnyId, FreeContourRec, Id, ItemRef};
use qymcad_math::Length;
use qymcad_ops::{ContourFrom, FreeContourOp, FreeOffset, OffsetWay, OpRequest};
use qymcad_phrase::{Arg, Measure, MessageKey, Phrase, Precision, key};
use qymcad_tool::{
    ActOutcome, BenchAsk, BenchView, ButtonDoes, ButtonRow, DeclaredCard, ReadoutRow, RowCode, UiEvent, UiRow,
    WorkbenchId,
};

use crate::prefs::SketchPrefs;
use qymcad_tool::kit::KitFault;

/// The sag a contour is walked by for its count of points, mm: the drawing's own.
const SAG: f64 = 0.05;

/// The codes of the buttons of the card.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct ContourCodes {
    /// The copy offset outwards.
    outwards: RowCode,
    /// The copy offset inwards.
    inwards: RowCode,
}

impl ContourCodes {
    /// The codes, checked once.
    pub(crate) fn new() -> Result<ContourCodes, KitFault> {
        let row = |text: &'static str| RowCode::new(text).map_err(KitFault::from);
        Ok(ContourCodes { outwards: row("contour-outwards")?, inwards: row("contour-inwards")? })
    }
}

/// The free contour `record` stands for.
fn contour_of<'v>(view: &BenchView<'v>, record: AnyId) -> Option<&'v FreeContourRec> {
    let AnyId::FreeContour(id) = record else { return None };
    view.doc.free_contour(id)
}

/// THE CARD of `record` when it is a free contour; `None` for any other record.
pub(crate) fn card(
    record: AnyId,
    view: &BenchView<'_>,
    codes: &ContourCodes,
    bench: &WorkbenchId,
) -> Option<DeclaredCard> {
    let contour = contour_of(view, record)?;
    let mut rows = Vec::new();
    if let Ok(shape) = contour.contour() {
        let state = match shape.closure() {
            qymcad_curve2::Closure::Closed => key!("cp-closed"),
            qymcad_curve2::Closure::Open => key!("cp-open"),
        };
        let points = shape.points(Length { mm: SAG }).len();
        let area = Measure { value: shape.signed_area().abs(), precision: Precision::Tenths };
        let summary = Phrase::new(key!("cp-summary"))
            .with("state", Arg::Phrase(Box::new(Phrase::new(state))))
            .with("n", Arg::count(points))
            .with("area", Arg::Number(area));
        rows.push(UiRow::Note(summary));
    }
    rows.push(UiRow::Line);
    rows.push(UiRow::Heading(Phrase::new(key!("cp-edits"))));
    let distance = SketchPrefs::of(view.settings, bench).offset_distance;
    rows.push(UiRow::Readout(ReadoutRow {
        caption: MessageKey::Builtin(key!("cp-offset-mm")),
        reads: Phrase::new(key!("cp-offset-value"))
            .with("mm", Arg::Number(Measure { value: distance, precision: Precision::Hundredths })),
    }));
    rows.push(offset_button(&codes.outwards, key!("cp-outwards")));
    rows.push(offset_button(&codes.inwards, key!("cp-inwards")));
    Some(DeclaredCard { title: Phrase::new(key!("props-contour")), rows })
}

/// A button of an offset, `word` on it.
fn offset_button(code: &RowCode, word: qymcad_phrase::Key) -> UiRow {
    UiRow::Button(ButtonRow {
        word: MessageKey::Builtin(word),
        icon: None,
        does: ButtonDoes::Event(code.clone()),
        hint: Some(MessageKey::Builtin(key!("cp-offset-hint"))),
        can: qymcad_tool::ButtonCan::Pressable,
    })
}

/// What a button of the card asks, for the free contour picked: a copy offset outwards or inwards by the distance of
/// the settings. `None` for an event of no row of this card.
pub(crate) fn event(
    event: &UiEvent,
    view: &BenchView<'_>,
    codes: &ContourCodes,
    bench: &WorkbenchId,
) -> Option<ActOutcome> {
    let UiEvent::Button(row) = event else { return None };
    let way = if *row == codes.outwards {
        OffsetWay::Outwards
    } else if *row == codes.inwards {
        OffsetWay::Inwards
    } else {
        return None;
    };
    let picked: Id<FreeContourRec> = view.selection.items().iter().find_map(|picked| match picked.item {
        ItemRef::Record(AnyId::FreeContour(id)) => Some(id),
        ItemRef::Record(_) | ItemRef::Body(_) | ItemRef::Laid(_) => None,
    })?;
    let distance = Length { mm: SketchPrefs::of(view.settings, bench).offset_distance };
    let offset = FreeOffset { contour: ContourFrom::Free(picked), distance, way };
    Some(ActOutcome {
        asks: vec![BenchAsk::Operation(OpRequest::Doc(qymcad_ops::DocOp::Contour(FreeContourOp::Offset(offset))))],
    })
}
