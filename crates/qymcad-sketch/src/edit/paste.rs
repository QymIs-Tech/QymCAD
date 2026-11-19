//! Insert: the sketch geometry the clipboard holds laid into the open sketch, its base point landing where the person
//! clicks, snapped to what stands there; until the click the geometry follows the pointer as it would land. A copy
//! lays its curves again; a cut takes its originals out in the same step. The tool is taken only while the clipboard
//! holds sketch geometry, says what it waits for, lays the geometry on the click and is put down; taking it again
//! lays it once more. The one job owned here: the insert tool, its spec, hooks and contract; the paste request itself
//! is the clipboard's ([`qymcad_ops::ClipDoor::paste_geometry`]).

use qymcad_doc::{Refusal, SketchRec};
use qymcad_math::Point2;
use qymcad_notice::Notice;
use qymcad_phrase::{Phrase, key};
use qymcad_pick::SketchKind;
use qymcad_tool::{
    AfterApply, Aim, ContractPoint, Draft, Follow, HitAnswer, OpKind, Pick, PreviewKind, Product, ProductKind, Skip,
    SkipWhy, SlotKey, SlotPut, SlotValue, ToolRead, ToolSpec, ToolStart, ToolState, Wanted, code, usual,
};

use super::kit::{Built, EditHooks, SlotShape, base_contract, base_spec, built, slot};
use crate::common::{Counted, EmptySheet, fixture, place_in, said, sheet_point, sheet_wants, told};
use crate::ghost;
use crate::names::SketchTool;
use qymcad_tool::kit::KitFault;

/// Where the base point of the geometry lands.
const AT: SlotKey = SlotKey::of(code!("at"));

/// The fixture: the line from (10, 5) to (30, 25) and the upright line from (0, -20) to (0, 20) of
/// `line-and-axis-picked`, the first line copied to the clipboard by the base point (10, 5).
const LINE_COPIED: &str = "line-and-axis-copied";

/// Insert.
struct Paste {
    spec: ToolSpec,
}

impl EditHooks for Paste {
    fn spec(&self) -> &ToolSpec {
        &self.spec
    }

    /// A paste laid says so.
    fn done(&self, _state: &ToolState, _sketch: &SketchRec, _read: &ToolRead<'_>) -> Option<Notice> {
        Some(told(Phrase::new(key!("sk-pasted"))))
    }

    /// Esc or Cancel lets the insert go in words.
    fn cancelled(&self) -> Option<Notice> {
        Some(told(Phrase::new(key!("in-insert-cancelled"))))
    }

    /// A click on the sheet is where the base point lands, snapped to the point, the curve, the middle or the
    /// quadrant under it.
    fn hit(&self, state: &ToolState, pick: &Pick, sketch: &SketchRec) -> HitAnswer {
        match sheet_point(pick, sketch).map(SlotValue::Sheet) {
            Some(value) => HitAnswer::Fill(SlotPut { slot: AT, value }),
            None => usual::fill_by_wants(&self.spec, state, pick),
        }
    }

    fn request(&self, state: &ToolState, sketch: &SketchRec, read: &ToolRead<'_>) -> Draft {
        let Some(at) = place_in(state, &AT) else { return Draft::Waiting(Wanted::Slot(AT)) };
        match read.clip.paste_geometry(sketch.id, at) {
            Some(request) => Draft::Ready(Product::Operation(Box::new(request))),
            None => Draft::Waiting(Wanted::Slot(AT)),
        }
    }

    /// The geometry the clipboard holds follows the pointer, its base point where a click would land: its curves as
    /// they stand in the sketch they were taken from, shifted, and a dot at the base point, in the colour of the
    /// clipboard.
    fn pointer(&self, _state: &ToolState, at: &Pick, sketch: &SketchRec, read: &ToolRead<'_>) -> Follow {
        let Some(clip) = read.clip.geometry() else { return Follow::Nothing };
        let Some(point) = sheet_point(at, sketch) else { return Follow::Nothing };
        let Some(from) = read.doc.sketch(clip.from) else { return Follow::Nothing };
        let laid = ghost::Ghost::Laid(ghost::Shade::Copied);
        let mut drawn = ghost::shifted(sketch.id, from, &clip.entities, point.at - clip.base, laid);
        drawn.items.extend(ghost::points(sketch.id, &[point.at], ghost::Shade::Copied.base()).items);
        Follow::Ghost(drawn)
    }

    /// Taken only while the clipboard holds sketch geometry: with nothing to lay the tool is refused in words, never
    /// held waiting for a click that cannot lay anything.
    fn start(&self, start: &ToolStart, read: &ToolRead<'_>) -> Result<ToolState, Refusal> {
        if read.clip.geometry().is_none() {
            return Err(said(Phrase::new(key!("sk-paste-nothing-held"))));
        }
        Ok(usual::start_from_selection(&self.spec, start))
    }
}

/// Insert: one click lays the clipboard's geometry by its base point, and the tool is put down.
fn paste() -> Result<Built, KitFault> {
    let mut spec = base_spec(SketchTool::Paste)?;
    spec.product = ProductKind::Operation(OpKind::Paste);
    spec.after_apply = AfterApply::PutDown;
    // the click lays at once; before it the geometry follows the pointer as its ghost ([`Paste::pointer`]), nothing
    // tried in the document, as the released insert drew it following the pointer
    spec.preview = PreviewKind::InputsOnly;
    let kinds =
        [SketchKind::Point, SketchKind::Curve, SketchKind::Midpoint, SketchKind::Quadrant, SketchKind::Crossing];
    spec.slots = vec![slot(AT, key!("g-insert-click"), sheet_wants(&kinds, EmptySheet::Taken), SlotShape::ONE_CLICKED)];
    // the copied line laid again with its base point at (50, 0): a third line from (50, 0) to (70, 20)
    let laid = Counted { points: 6, lines: 3, arcs: 0, circles: 0, ..Counted::default() }.outcome();
    let mut contract = base_contract(&spec, fixture(LINE_COPIED)?, key!("op-paste-geometry"));
    contract.picks = vec![Aim::Sheet(Point2 { x: 50.0, y: 0.0 })];
    // every click is a place of the sheet the base point lands on, as move and copy take it
    contract.skips.push(Skip { point: ContractPoint::WrongPicks, why: SkipWhy::TakesEveryClick });
    contract.result = laid;
    Ok(built(Paste { spec }, contract))
}

/// The tool of the module.
pub(super) fn tools() -> Vec<Result<Built, KitFault>> {
    vec![paste()]
}
