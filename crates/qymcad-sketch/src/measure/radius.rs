//! The radius or diameter dimension: a circle clicked takes its diameter, an arc its radius, an ellipse its major half
//! axis. A circle or an arc whose size a dimension holds already has that dimension's value set instead (a request of
//! the values), so a second click never lays a second size on one curve. A click by the circle of a polygon, on no
//! round curve, opens the box of the polygon (its radius, its sides, its turn). A click away from all of them is
//! refused in words.

use qymcad_doc::{
    AnyId, ConstraintKind, DimensionKind, DimensionValue, DistanceAxis, EntityKind, FigureRec, FigureShape, Id,
    InputSlot, Refusal, RoundSize, ValueKey,
};
use qymcad_math::Point2;
use qymcad_ops::{BatchStep, StepDoes};
use qymcad_phrase::{Key, Phrase, key};
use qymcad_pick::SketchKind;
use qymcad_tool::{
    After, AfterApply, Aim, Back, BoxPlace, Condition, Derived, Draft, Ends, FieldCase, FieldKey, FieldSpec, Flow,
    Follow, HandOver, HitAnswer, Lit, Made, ModeCase, ModeIs, ModeOutcome, Need, Pick, PointerPlace, PressAnswer,
    PressKey, PreviewKind, RefusalKind, Remember, ReopenTarget, Reset, Shown, SlotKey, SlotSpec, SwitchCase, SwitchIs,
    SwitchKey, Takes, TakesBefore, Tool, ToolContract, ToolRead, ToolSpec, ToolStart, ToolState, Wanted, WrongAim,
    usual,
};

use super::shared::{Held, RoundShape, Sheet, builtin, note};
use super::sign::{RoundSign, held_round, switch_step};
use super::steps;
use super::value::{
    Laid, Measuring, ValueKeys, as_a_dimension, dimension_draft, measured_default, new_only, put_into,
    reference_switch, value_field,
};
use crate::commands::head;
use crate::common::reopens_no_record;
use crate::common::{
    BUDGET, Counted, EmptySheet, fixture, named, open_sketch, said, set_value, sheet_wants, sketch_or_value,
    steps_draft, tool_id,
};
use crate::names::SketchTool;
use qymcad_tool::FrameHooks;
use qymcad_tool::kit::KitFault;

/// The radius or diameter tool.
pub(super) struct RadiusTool {
    spec: ToolSpec,
    round: SlotKey,
    value: FieldKey,
    reference: SwitchKey,
    sign: RoundSign,
}

/// The words a click away from a round curve is refused with.
fn nearer_circle() -> Refusal {
    said(Phrase::new(key!("sk-click-nearer-circle")))
}

/// How far from the circle of a polygon a click opens its box, points of the screen.
const POLYGON_REACH: f64 = 8.0;

/// The polygon whose circle the click stands by, within [`POLYGON_REACH`] of its rim; the first of the sketch.
fn polygon_by(pick: &Pick, read: &ToolRead<'_>) -> Option<Id<FigureRec>> {
    let PointerPlace::Sheet(place) = pick.at else { return None };
    let sketch = read.doc.sketch(read.sketch?)?;
    let reach = pick.grab.on_screen(POLYGON_REACH);
    sketch.figures.iter().find_map(|figure| {
        let FigureShape::Polygon(frame) = &figure.shape else { return None };
        let EntityKind::Circle { centre, radius } = sketch.entities.get(frame.circle)?.kind else { return None };
        let at = sketch.points.get(centre)?.at;
        ((place.at.distance(at) - radius.mm).abs() <= reach).then_some(figure.id)
    })
}

/// A click that took no round curve: the box of the polygon it stands by, with the words of what to type there
/// (released: `PlacingShape::Poly` and "sk-enter-polygon-radius" as information), else refused in words.
fn polygon_or_refused(pick: &Pick, read: &ToolRead<'_>) -> HitAnswer {
    match polygon_by(pick, read) {
        Some(figure) => HitAnswer::HandOver(Box::new(HandOver {
            target: ReopenTarget::SketchItem(AnyId::Figure(figure)),
            said: note(Phrase::new(key!("sk-enter-polygon-radius"))),
        })),
        None => HitAnswer::Refuse(nearer_circle()),
    }
}

impl RadiusTool {
    fn new() -> Result<RadiusTool, KitFault> {
        let round = named("round", SlotKey::new)?;
        let value = named("value", FieldKey::new)?;
        let reference = named("reference", SwitchKey::new)?;
        let sign = RoundSign::new()?;
        let spec = ToolSpec {
            id: tool_id(SketchTool::DimRadius)?,
            head: head(SketchTool::DimRadius)?,
            flow: Flow::Command,
            // the sign before the size of a circle or an arc picked, pressed to switch it
            modes: vec![sign.group(Shown::When(Condition::Filled(round.clone())))],
            switches: vec![reference_switch(reference.clone())],
            presses: Vec::new(),
            slots: vec![SlotSpec {
                key: round.clone(),
                ask: builtin(key!("tb-dim-radius-hint")),
                readout: builtin(key!("opt-selected-n")),
                // a click on empty sheet comes to the tool too: by the circle of a polygon it opens the polygon, else it
                // is refused in the words of the tool
                wants: sheet_wants(&[SketchKind::Curve], EmptySheet::Taken),
                rows: Vec::new(),
                takes: Takes::One,
                need: Need::Required,
                before: TakesBefore::FromSelection,
                reset: Reset::Never,
                shown: new_only(),
                picks: Shown::Always,
            }],
            // the box of the value stands once a round is picked: the bar closes until then, as the released one did
            fields: vec![FieldSpec {
                shown: Shown::When(Condition::Filled(round.clone())),
                ..value_field(value.clone(), DimensionKind::Diameter, round.clone())
            }],
            handles: Vec::new(),
            ends: Ends::ByBox,
            after_apply: AfterApply::Fresh,
            product: sketch_or_value()?,
            reopens: Vec::new(),
            remembers: Remember::Nothing,
            box_place: BoxPlace::BySlot(round.clone()),
            // the dimension laid in the pending revision while its value is typed, the geometry following it, the
            // head kept until Enter
            preview: PreviewKind::Gesture,
            layout: sign.layout(&value, &reference),
        };
        Ok(RadiusTool { spec, round, value, reference, sign })
    }

    /// The curve picked, as it stands.
    fn picked(&self, state: &ToolState, read: &ToolRead<'_>) -> Option<Held> {
        Sheet::open(read)?.held(state.values(&self.round).first()?)
    }

    /// The size the curve picked takes, in the size its sign shows.
    fn laid(&self, state: &ToolState, read: &ToolRead<'_>) -> Result<Laid, Wanted> {
        let mut kind = self.picked(state, read).and_then(size_of).ok_or_else(|| Wanted::Slot(self.round.clone()))?;
        if let (ConstraintKind::Diameter { centre: _, size }, Some(shown)) = (&mut kind, self.sign.size(state)) {
            *size = shown;
        }
        Ok(Laid { kind, place: None })
    }

    /// The dimension that holds the size of the circle or the arc picked already, when one does.
    fn held_size(&self, state: &ToolState, read: &ToolRead<'_>) -> Option<DimensionValue> {
        held_size_of(self.picked(state, read)?, read)
    }
}

/// The size the sign shows first on a curve picked: the size of the dimension that holds it, else a circle's
/// diameter and an arc's radius (released: the dimension laid at the pick, its sign leading its box).
fn first_shown(held: Held, read: &ToolRead<'_>) -> Option<RoundSize> {
    let ConstraintKind::Diameter { centre: _, size: natural } = size_of(held)? else { return None };
    Some(held_size_of(held, read).and_then(|dimension| held_round(dimension, read)).unwrap_or(natural))
}

/// The dimension that holds the size of round curve `held`, when one does.
fn held_size_of(held: Held, read: &ToolRead<'_>) -> Option<DimensionValue> {
    let Held::Round(round) = held else { return None };
    let sheet = Sheet::open(read)?;
    let constraint = sheet.size_dimension(round.centre)?;
    Some(DimensionValue { sketch: sheet.rec().id, constraint })
}

/// What the released tool said of the curve picked (`dim_click_inner`): a circle's diameter or an arc's radius to type,
/// an ellipse's dimension placed.
fn step_words(held: &Held) -> Option<Key> {
    match held {
        Held::Round(round) => Some(match round.shape {
            RoundShape::Circle => key!("sk-enter-diameter"),
            RoundShape::Arc(_) => key!("sk-enter-arc-radius"),
        }),
        Held::Oval(_) => Some(key!("sk-dim-placed")),
        Held::Point(_) | Held::Straight(_) | Held::Spline(_) | Held::Middle(_) | Held::Spot(_) => None,
    }
}

/// The size a curve takes: the diameter of a circle, the radius of an arc, the major half axis of an ellipse.
fn size_of(held: Held) -> Option<ConstraintKind> {
    match held {
        Held::Round(round) => Some(ConstraintKind::Diameter {
            centre: round.centre,
            size: match round.shape {
                RoundShape::Circle => RoundSize::Diameter,
                RoundShape::Arc(_) => RoundSize::Radius,
            },
        }),
        Held::Oval(oval) => Some(ConstraintKind::Distance {
            first: oval.frame.centre,
            second: oval.frame.major,
            axis: DistanceAxis::Aligned,
        }),
        Held::Point(_) | Held::Straight(_) | Held::Spline(_) | Held::Middle(_) | Held::Spot(_) => None,
    }
}

impl Tool for RadiusTool {
    fn hooks(&self) -> Option<&dyn FrameHooks> {
        Some(self)
    }

    fn spec(&self) -> &ToolSpec {
        &self.spec
    }

    fn start(&self, start: &ToolStart, read: &ToolRead<'_>) -> Result<ToolState, Refusal> {
        open_sketch(read)?;
        Ok(usual::start_from_selection(&self.spec, start))
    }

    fn hit(&self, state: &ToolState, pick: &Pick, read: &ToolRead<'_>) -> HitAnswer {
        let answer = usual::fill_by_wants(&self.spec, state, pick);
        let Some(value) = put_into(&answer, &self.round) else {
            return match answer {
                HitAnswer::Refuse(_) => polygon_or_refused(pick, read),
                HitAnswer::Fill(_)
                | HitAnswer::Toggle(_)
                | HitAnswer::Replace(_)
                | HitAnswer::Finish(_)
                | HitAnswer::HandOver(_)
                | HitAnswer::Pass => answer,
            };
        };
        let Some(held) = Sheet::open(read).and_then(|sheet| sheet.held(value)) else {
            return polygon_or_refused(pick, read);
        };
        if size_of(held).is_none() {
            return polygon_or_refused(pick, read);
        }
        // a round curve picked: its sign set to the size it shows first
        let Some(shown) = first_shown(held, read) else { return answer };
        let mut next = state.clone();
        next.slots.entry(self.round.clone()).or_default().values = vec![*value];
        self.sign.set(&mut next, shown);
        HitAnswer::Replace(Box::new(next))
    }

    fn pressed(&self, _state: &ToolState, _press: &PressKey, _read: &ToolRead<'_>) -> PressAnswer {
        PressAnswer::Pass
    }

    fn pointer(&self, _state: &ToolState, _at: &Pick, _read: &ToolRead<'_>) -> Follow {
        Follow::Nothing
    }

    fn derive(&self, state: &ToolState, read: &ToolRead<'_>) -> Derived {
        let laid = self.laid(state, read).ok();
        let measuring = Measuring { value: &self.value, laid: laid.as_ref(), conflict: None };
        let mut derived = measured_default(read, state, measuring);
        let step = self.picked(state, read).and_then(|held| step_words(&held)).map(Phrase::new);
        derived.says = steps::plate(step, state, key!("opt-dim-hint"), std::mem::take(&mut derived.says));
        as_a_dimension(derived)
    }

    fn request(&self, state: &ToolState, read: &ToolRead<'_>) -> Draft {
        if let Some(held) = self.held_size(state, read) {
            // the size the sign shows switched first, then the value typed set in it
            let at = || Some(InputSlot { code: self.value.code().clone() });
            let mut steps: Vec<BatchStep> =
                switch_step(held, self.sign.size(state), &self.value, read).into_iter().collect();
            if let Some(input) = state.input(&self.value) {
                let set = set_value(ValueKey::Dimension(held), input);
                steps.push(BatchStep { at: at(), does: StepDoes::Request(set) });
            }
            return steps_draft(steps, &self.value);
        }
        let keys =
            ValueKeys { spec: &self.spec, value: &self.value, reference: &self.reference, round: None, gap: None };
        dimension_draft(state, read, &keys, self.laid(state, read))
    }

    fn back(&self, state: &ToolState) -> Back {
        usual::release_every_pick(&self.spec, state)
    }

    fn after(&self, _state: &ToolState, _applied: &Made, _read: &ToolRead<'_>) -> After {
        After::PutDown
    }

    fn reopen(&self, target: &ReopenTarget, _read: &ToolRead<'_>) -> Result<ToolState, Refusal> {
        // a dimension is reopened by the dimension tool, whatever tool laid it: the spec reopens nothing
        reopens_no_record(target)
    }
}

impl FrameHooks for RadiusTool {
    fn chose(&self, state: &ToolState, mode: &ModeIs, _read: &ToolRead<'_>) -> Option<ToolState> {
        self.sign.chose(state, mode, &self.value)
    }
}

/// The radius tool and its contract: the circle of the fixture (diameter 20 about the origin) clicked on its rim, 30
/// typed: the circle grows about its centre, which stays as free as it was. 30 rather than the 20 the circle has, as
/// typing what stands there changes nothing and proves nothing.
pub(super) fn dim_radius() -> Result<super::Built, KitFault> {
    let tool = RadiusTool::new()?;
    let circle = Counted { points: 1, lines: 0, circles: 1, ..Counted::default() }.outcome();
    let contract = ToolContract {
        taken: qymcad_tool::TakenBy::Command,
        fixtures: Vec::new(),
        items: Vec::new(),
        sequences: Vec::new(),
        reopened: Vec::new(),
        // laid as a reference the size holds nothing: the circle keeps its 20 and its counts
        switches: vec![SwitchCase {
            switch: SwitchIs { key: tool.reference.clone(), is: Lit::On },
            outcome: ModeOutcome::Builds(circle.clone()),
        }],
        tool: tool.spec.id.clone(),
        fixture: fixture("circle-in-sketch")?,
        picks: vec![Aim::Sheet(Point2 { x: 10.0, y: 0.0 })],
        wrong: vec![WrongAim {
            aim: Aim::Sheet(Point2 { x: 50.0, y: 50.0 }),
            refused: RefusalKind::Said(builtin(key!("sk-click-nearer-circle"))),
        }],
        typical: vec![FieldCase { field: tool.value.clone(), typical: 30.0, outcome: circle.clone() }],
        words: Vec::new(),
        // the sign pressed before the value: the size laid as a radius, the circle the same
        modes: vec![ModeCase {
            mode: tool.sign.showing(RoundSize::Radius),
            outcome: ModeOutcome::Builds(circle.clone()),
        }],
        result: circle,
        node: None,
        undo: Some(builtin(key!("sk-dim"))),
        undo_steps: 1,
        kernel_refusal: None,
        upstream: None,
        dependency: None,
        contexts: Vec::new(),
        curves: Vec::new(),
        budget: BUDGET,
        skips: Vec::new(),
    };
    Ok(super::Built::of(tool, contract))
}
