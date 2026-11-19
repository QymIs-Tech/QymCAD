//! The mirror of curves and of points standing alone in a sketch: what is reflected picked or selected first, then a
//! click on what it is reflected about - a line of the sketch, a point of it, or an axis of the sheet. Shift+click adds
//! geometry while the axis is awaited. The reflection is made by that click, and the tool stays in hand. The one job
//! owned here: the mirror tool, its spec, hooks and contract.

use qymcad_doc::{AnyId, Axis2, EntityRec, Id, MirrorAbout, PatternKind, Refusal, SketchPointRec, SketchRec};
use qymcad_math::Point2;
use qymcad_notice::Notice;
use qymcad_ops::{MirrorItems, SketchOp};
use qymcad_phrase::{Phrase, key};
use qymcad_pick::{SheetAxis, SketchHit, SketchKind};
use qymcad_tool::{
    Aim, Back, Condition, Draft, HitAnswer, Pick, ReopenTarget, SheetPoint, Shown, SlotFill, SlotKey, SlotPut,
    SlotValue, ToolRead, ToolSpec, ToolState, Wanted, code, usual,
};

use super::kit::{
    Built, EditHooks, Reopened, SlotShape, adds, base_contract, base_spec, built, curve_at, edited_pattern, lone_held,
    lone_point_at, point_at, point_rec_of, reopened_pattern, sketch_draft, slot, source_values,
};
use crate::common::hint_first;
use crate::common::{
    Counted, EmptySheet, curve_of, fixture, missed_at, pick_not_taken, sheet_point, sheet_wants, whole_figures,
};
use crate::names::SketchTool;
use qymcad_tool::kit::KitFault;

/// What is reflected.
const WHAT: SlotKey = SlotKey::of(code!("what"));
/// What it is reflected about.
const ABOUT: SlotKey = SlotKey::of(code!("about"));

/// The mirror.
struct Mirror {
    spec: ToolSpec,
}

impl EditHooks for Mirror {
    fn spec(&self) -> &ToolSpec {
        &self.spec
    }

    /// The first Esc lets every pick go, the next puts the tool down, as every tool steps back
    /// ([`usual::release_every_pick`]): one pick let go at a time, a pattern of ten curves took twelve presses.
    fn back(&self, state: &ToolState) -> Back {
        usual::release_every_pick(&self.spec, state)
    }

    /// Close puts the editing tool down in words, Esc in none.
    fn closed(&self) -> Option<Notice> {
        Some(crate::common::told(Phrase::new(key!("in-modify-cancelled"))))
    }

    fn done(&self, _state: &ToolState, _sketch: &SketchRec, _read: &ToolRead<'_>) -> Option<Notice> {
        Some(crate::common::told(Phrase::new(key!("sk-mirror-done"))))
    }

    /// The hint of the released bar of the mirror, on the plate.
    fn says(&self, state: &ToolState, _sketch: &SketchRec) -> Vec<Notice> {
        hint_first(state, key!("opt-mirror-axis-hint"), Vec::new())
    }

    /// With nothing to reflect, or with Shift held, a curve clicked goes into what is reflected; otherwise the click
    /// is what it is reflected about: a line, a point, an axis of the sheet.
    fn hit(&self, state: &ToolState, pick: &Pick, sketch: &SketchRec) -> HitAnswer {
        if Reflected::of(state, sketch).is_empty() || adds(pick) {
            return match (curve_at(pick, sketch).or_else(|| lone_point_at(pick, sketch)), point_at(pick, sketch.id)) {
                (Some(value), _) => HitAnswer::Toggle(SlotPut { slot: WHAT, value }),
                // a point a curve ends or turns about, or a place held on a shape, is no shape to reflect
                (None, Some(_)) => HitAnswer::Refuse(pick_not_taken()),
                (None, None) => usual::fill_by_wants(&self.spec, state, pick),
            };
        }
        let axis = sheet_point(pick, sketch)
            .map(SlotValue::Sheet)
            .filter(|value| matches!(value, SlotValue::Sheet(SheetPoint { on: Some(SketchHit::Axis(_)), .. })));
        match point_at(pick, sketch.id).or_else(|| curve_at(pick, sketch)).or(axis) {
            Some(value) => HitAnswer::Fill(SlotPut { slot: ABOUT, value }),
            None => usual::fill_by_wants(&self.spec, state, pick),
        }
    }

    /// A mirror reopened by its record or by any copy it laid: what it reflects in the first slot, the axis awaited
    /// again, as the mirror is laid by the click on its axis - a click on the same axis or on another lays the copies
    /// anew in place of the old, Esc lets the mirror go as it stands.
    fn reopen(&self, target: &ReopenTarget, read: &ToolRead<'_>) -> Result<ToolState, Refusal> {
        let Reopened { sketch, pattern } = reopened_pattern(target, read)?;
        let PatternKind::Mirror(_) = pattern.kind else {
            // the registry hands a pattern of a layout to its own tool; it is no record of the mirror
            return Err(Refusal::gone(target.record()));
        };
        let mut state =
            usual::reopen_from_values(&self.spec, &ReopenTarget::SketchItem(AnyId::Pattern(pattern.id)), &read.doc)?;
        state.slots.insert(WHAT, SlotFill { values: source_values(pattern, sketch) });
        Ok(state)
    }

    fn request(&self, state: &ToolState, sketch: &SketchRec, _read: &ToolRead<'_>) -> Draft {
        let reflected = Reflected::of(state, sketch);
        if reflected.is_empty() {
            return Draft::Waiting(Wanted::Slot(WHAT));
        }
        let Some(about) = state.values(&ABOUT).first().and_then(about_of) else {
            return Draft::Waiting(Wanted::Slot(ABOUT));
        };
        let Reflected { entities, points } = reflected;
        sketch_draft(SketchOp::Mirror(MirrorItems {
            sketch: sketch.id,
            entities,
            points,
            about,
            mirror: edited_pattern(state),
        }))
    }
}

/// What the mirror reflects: the curves held, and the points held that stand alone.
struct Reflected {
    entities: Vec<Id<EntityRec>>,
    points: Vec<Id<SketchPointRec>>,
}

impl Reflected {
    fn of(state: &ToolState, sketch: &SketchRec) -> Reflected {
        let held = state.values(&WHAT);
        Reflected { entities: whole_figures(held, sketch), points: lone_held(held, sketch) }
    }

    fn is_empty(&self) -> bool {
        self.entities.is_empty() && self.points.is_empty()
    }
}

/// What a held value is reflected about.
fn about_of(value: &SlotValue) -> Option<MirrorAbout> {
    if let Some(point) = point_rec_of(value) {
        return Some(MirrorAbout::Point(point));
    }
    if let Some(line) = curve_of(value) {
        return Some(MirrorAbout::Line(line));
    }
    match value {
        SlotValue::Sheet(SheetPoint { on: Some(SketchHit::Axis(axis)), .. }) => Some(MirrorAbout::Axis(match axis {
            SheetAxis::X => Axis2::X,
            SheetAxis::Y => Axis2::Y,
        })),
        SlotValue::Sheet(_) | SlotValue::Item(_) | SlotValue::Plane(_) | SlotValue::Axis(_) | SlotValue::Space(_) => {
            None
        }
    }
}

/// The mirror: what is reflected, then what it is reflected about.
fn mirror() -> Result<Built, KitFault> {
    let mut spec = base_spec(SketchTool::Mirror)?;
    // the released mirror drew nothing before the click on its axis but the selection lit
    spec.preview = qymcad_tool::PreviewKind::InputsOnly;
    // what was reflected leaves the selection, the tool waiting for the next
    spec.after_apply = qymcad_tool::AfterApply::FreshEmpty;
    spec.reopens = vec![qymcad_tool::Reopens::SketchItem(qymcad_tool::SketchReopen::Mirror)];
    let about_wants = sheet_wants(&[SketchKind::Curve, SketchKind::Point, SketchKind::Axis], EmptySheet::Refused);
    let mut about = slot(ABOUT, key!("sk-mirror-pick-axis"), about_wants, SlotShape::ONE_CLICKED);
    about.shown = Shown::When(Condition::Filled(WHAT));
    spec.slots = vec![
        slot(
            WHAT,
            key!("sk-mirror-pick-what"),
            sheet_wants(&[SketchKind::Curve, SketchKind::Point], EmptySheet::Refused),
            SlotShape::MANY_SELECTED,
        ),
        about,
    ];
    // the picked line from (10, 5) to (30, 25) reflected about the upright line through the origin: a copy from
    // (-10, 5) to (-30, 25) beside the two lines there were
    let mut contract = base_contract(&spec, fixture("line-and-axis-picked")?, key!("tool-mirror"));
    contract.picks = vec![Aim::Sheet(Point2 { x: 0.0, y: 10.0 })];
    contract.wrong = vec![missed_at(Point2 { x: -15.0, y: -15.0 })];
    contract.result = Counted { points: 6, lines: 3, arcs: 0, circles: 0, ..Counted::default() }.outcome();
    Ok(built(Mirror { spec }, contract))
}

/// The tool of the module.
pub(super) fn tools() -> Vec<Result<Built, KitFault>> {
    vec![mirror()]
}
