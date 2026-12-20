//! The circle tool and the arc tool. A circle by its centre and a point of its rim, by the two ends of a diameter, by
//! three points of its rim, or touching two curves at a radius; an arc by its centre, start and end, by three points,
//! or leaving the end of a line or an arc along its tangent. Once laid, and on a double click, the size of the curve
//! opens in the box. The one job owned here: the ways of laying a round curve and the edit of its size.
//!
//! A circle touching two curves takes its two curves first and refuses an ordinary click until both are taken, then a
//! click near where it should stand. A tangent arc refuses to start where no line or arc ends.
//!
//! The size of a round curve is kept as a dimension: a circle by its diameter, an arc by its radius, or the way the
//! dimension that holds it already measures it. A construction curve carries no dimension and opens no box when it is
//! laid.

use qymcad_curve2::{Arc2, Curve, Sweep};
use qymcad_doc::{
    AnyId, ConstraintKind, DimMode, DimensionKind, DimensionValue, EntityKind, EntityRec, EntityUse, Id, ItemRef,
    RoundSize, SketchPointRec, SketchRec, Turning,
};
use qymcad_math::{Angle, tol};
use qymcad_ops::{ArcBy, BatchStep, CircleBy, Shape, SheetLine, SketchSize, Spot};
use qymcad_phrase::{MessageKey, key};
use qymcad_pick::{Hit, PickScope, SketchHit, SketchKind, WantKind, Wants};
use qymcad_select::Picked;
use qymcad_tool::Memo;
use qymcad_tool::{
    AfterApply, BoxCell, BoxField, BoxLayout, BoxRow, BoxSection, ChoiceKey, Condition, Derived, Draft, Drawing,
    EditingKind, FieldAnchor, FieldDefault, FieldKey, FieldSpec, FieldValue, Finish, GroupPlace, HitAnswer, Lays, Lit,
    Made, ModeChoice, ModeGroup, ModeKey, Naming, Need, OpField, Pick, Reopens, Reset, Shown, SketchReopen, SlotKey,
    SlotPut, SlotSpec, SlotValue, SwitchKey, SwitchSpec, Takes, TakesBefore, ToolRead, ToolSpec, ToolState,
};

use super::arc_place::ArcPlace;
use super::frame::{
    DrawKinds, DrawParts, DrawSaid, ShapeRule, choice, drawing_spec, head, hinted, made_where, mode_group, named,
    point_slot, sketch_or_value, tool_id, waiting_on_first, when_any_mode, when_existing, when_mode,
};
use super::sizes::{SizeAsk, reopened, size_field, size_steps, steps_draft};
use super::snap::{self, spot_in};
use crate::common::{curve_of, place_in, round_dimensions};
use crate::measure::switch_step;
use crate::names::SketchTool;
use qymcad_tool::kit::KitFault;
use qymcad_tool::kit::builtin;

/// The radius of a fresh circle touching two curves, in millimetres: what a new window offered before any use.
const FIRST_TOUCHING_RADIUS: f64 = 5.0;

/// A round curve of the sketch: its centre, its radius as it stands, and whether it is geometry.
struct Round {
    /// The centre.
    centre: Id<SketchPointRec>,
    /// The radius.
    radius: f64,
    /// Geometry or a construction aid.
    usage: EntityUse,
}

/// The round curve `item` is, when it is a circle or an arc of the open sketch.
fn round_of(read: &ToolRead<'_>, item: AnyId) -> Option<Round> {
    let AnyId::Entity(entity) = item else { return None };
    let sketch = read.doc.sketch(read.doc.sketch_of(item)?)?;
    let rec = sketch.entities.get(entity)?;
    match &rec.kind {
        EntityKind::Circle { centre, radius } => Some(Round { centre: *centre, radius: radius.mm, usage: rec.usage }),
        EntityKind::Arc(arc) => {
            let Curve::Round(round) = sketch.curve(rec)? else { return None };
            Some(Round { centre: arc.centre, radius: round.radius, usage: rec.usage })
        }
        EntityKind::Line(_) | EntityKind::Ellipse { .. } | EntityKind::Spline { .. } => None,
    }
}

/// The mode of the dimension a box edits, when it edits one.
fn held_mode(state: &ToolState, read: &ToolRead<'_>) -> Option<DimMode> {
    let Some(AnyId::Constraint(constraint)) = state.editing.record() else { return None };
    let sketch = read.doc.sketch(read.doc.sketch_of(AnyId::Constraint(constraint))?)?;
    Some(sketch.constraints.get(constraint)?.dimension.as_ref()?.mode)
}

/// The box of the size of a round curve: its diameter and its radius, one of them shown, and the sign before it that
/// switches between them.
struct RoundBox {
    /// The diameter.
    diameter: FieldKey,
    /// The radius.
    radius: FieldKey,
    /// The sign of the size shown: "\u{d8}" or "R", pressed to switch.
    sign: ModeKey,
    /// The sign of the diameter.
    by_diameter: ChoiceKey,
    /// The sign of the radius.
    by_radius: ChoiceKey,
    /// The size the curve is kept by when no dimension holds it: a circle its diameter, an arc its radius.
    natural: RoundSize,
    /// The "ref." of the row: on, Enter lays the size as a reference.
    reference: SwitchKey,
}

impl RoundBox {
    /// The box, its names checked.
    fn new(natural: RoundSize) -> Result<RoundBox, KitFault> {
        Ok(RoundBox {
            diameter: named("diameter", FieldKey::new)?,
            radius: named("radius", FieldKey::new)?,
            sign: named("sign", ModeKey::new)?,
            by_diameter: named("by-diameter", ChoiceKey::new)?,
            by_radius: named("by-radius", ChoiceKey::new)?,
            natural,
            reference: named("size-ref", SwitchKey::new)?,
        })
    }

    /// The sign before the size, in the box and not on the bar: the sign of the size the curve is kept by first.
    fn sign_group(&self) -> ModeGroup {
        let hint = Some(MessageKey::Builtin(key!("sk-toggle-rad-dia")));
        let diameter = ModeChoice {
            key: self.by_diameter.clone(),
            word: MessageKey::Builtin(key!("sk-sign-diameter")),
            icon: None,
            hint: hint.clone(),
        };
        let radius = ModeChoice {
            key: self.by_radius.clone(),
            word: MessageKey::Builtin(key!("sk-sign-radius")),
            icon: None,
            hint,
        };
        let default = match self.natural {
            RoundSize::Diameter => self.by_diameter.clone(),
            RoundSize::Radius => self.by_radius.clone(),
        };
        ModeGroup {
            place: GroupPlace::Row,
            key: self.sign.clone(),
            caption: None,
            choices: vec![diameter, radius],
            default,
            shown: Shown::Always,
        }
    }

    /// The row of the size: the sign in the place of its caption, the diameter or the radius after it, as the released
    /// box of a circle and of an arc laid it.
    fn layout(&self) -> BoxLayout {
        let referred = |key: &FieldKey| {
            BoxCell::Field(BoxField { key: key.clone(), tag: None, reference: Some(self.reference.clone()) })
        };
        let mut row = BoxRow { caption: None, cells: Vec::new() }.led(&self.sign);
        row.cells.extend([referred(&self.diameter), referred(&self.radius)]);
        BoxLayout { sections: vec![BoxSection::plain(vec![row])], foot: Vec::new() }
    }

    /// The spec of a round tool with its sign and its "ref." in the box.
    fn signed(&self, mut spec: ToolSpec) -> ToolSpec {
        spec.modes.push(self.sign_group());
        spec.switches.push(SwitchSpec {
            look: qymcad_tool::SwitchLook::Tick,
            key: self.reference.clone(),
            word: MessageKey::Builtin(key!("sk-ref-short")),
            default: Lit::Off,
            shown: when_existing(),
            hint: None,
        });
        spec.layout = self.layout();
        spec
    }

    /// The two fields, ranged as the dimension that keeps them.
    fn fields(&self) -> Vec<FieldSpec> {
        let round = OpField::Dimension(DimensionKind::Diameter);
        vec![
            size_field(self.diameter.clone(), key!("sk-diameter"), round),
            size_field(self.radius.clone(), key!("sk-radius"), round),
        ]
    }

    /// The field of a size.
    fn field(&self, size: RoundSize) -> &FieldKey {
        match size {
            RoundSize::Diameter => &self.diameter,
            RoundSize::Radius => &self.radius,
        }
    }

    /// The size the box shows: the sign chosen; before any, the way the dimension it edits measures, else the curve's
    /// own.
    fn shown(&self, state: &ToolState, read: &ToolRead<'_>) -> RoundSize {
        match state.choice(&self.sign) {
            Some(sign) if *sign == self.by_diameter => return RoundSize::Diameter,
            Some(sign) if *sign == self.by_radius => return RoundSize::Radius,
            Some(_) | None => {}
        }
        self.held(state, read)
    }

    /// The way the dimension the box edits measures, else the curve's own.
    fn held(&self, state: &ToolState, read: &ToolRead<'_>) -> RoundSize {
        let Some(AnyId::Constraint(constraint)) = state.editing.record() else { return self.natural };
        let held = read
            .doc
            .sketch_of(AnyId::Constraint(constraint))
            .and_then(|sketch| read.doc.sketch(sketch))
            .and_then(|sketch| sketch.constraints.get(constraint));
        match held.map(|c| &c.kind) {
            Some(ConstraintKind::Diameter { centre: _, size }) => *size,
            Some(_) | None => self.natural,
        }
    }

    /// The field the box hides: the other size.
    fn derive(&self, state: &ToolState, read: &ToolRead<'_>) -> Derived {
        if state.editing.kind() == EditingKind::New {
            return Derived::default();
        }
        let hidden = match self.shown(state, read) {
            RoundSize::Diameter => self.radius.clone(),
            RoundSize::Radius => self.diameter.clone(),
        };
        Derived { hidden: vec![hidden], ..Derived::default() }
    }

    /// A round curve laid as geometry opens its size.
    fn opens(applied: &Made, read: &ToolRead<'_>) -> Option<AnyId> {
        made_where(applied, |id| round_of(read, id).is_some_and(|round| round.usage == EntityUse::Geometry))
    }

    /// A round curve opens its size: the dimension that holds it, or the curve itself when none does.
    fn edits(item: AnyId, read: &ToolRead<'_>) -> Option<AnyId> {
        let round = round_of(read, item)?;
        let sketch = read.doc.sketch(read.doc.sketch_of(item)?)?;
        Some(round_dimensions(sketch, round.centre).next().map_or(item, |held| AnyId::Constraint(held.constraint)))
    }

    /// Both sizes as the curve stands, and the sign of the one it is held by.
    fn read_sizes(&self, record: AnyId, read: &ToolRead<'_>, state: &mut ToolState) {
        let reference = match held_mode(state, read) {
            Some(DimMode::Driven) => Lit::On,
            Some(DimMode::Driving) | None => Lit::Off,
        };
        state.switches.insert(self.reference.clone(), reference);
        let sign = match self.held(state, read) {
            RoundSize::Diameter => self.by_diameter.clone(),
            RoundSize::Radius => self.by_radius.clone(),
        };
        state.modes.insert(self.sign.clone(), sign);
        if let Some(round) = round_of(read, record) {
            state.fields.insert(self.diameter.clone(), reopened(2.0 * round.radius));
            state.fields.insert(self.radius.clone(), reopened(round.radius));
        }
    }

    /// The size shown set: on the dimension edited, or as a new one about the curve's centre.
    /// A dimension held in the other size is switched to the size shown first, as Enter in the released box of a
    /// round dimension switched it (`dim_rows`, the sign pressed).
    fn resize(&self, spec: &ToolSpec, state: &ToolState, read: &ToolRead<'_>, record: AnyId) -> Draft {
        steps_draft(self.resize_steps(spec, state, read, record), self.field(self.shown(state, read)))
    }

    /// The radius typed in the box, from the size shown: half the diameter where the box shows a diameter.
    fn typed_radius(&self, state: &ToolState, read: &ToolRead<'_>) -> Option<f64> {
        let size = self.shown(state, read);
        let typed = read.number(state.input(self.field(size))?).ok()?;
        Some(match size {
            RoundSize::Diameter => typed / 2.0,
            RoundSize::Radius => typed,
        })
    }

    /// The steps of [`RoundBox::resize`].
    fn resize_steps(&self, spec: &ToolSpec, state: &ToolState, read: &ToolRead<'_>, record: AnyId) -> Vec<BatchStep> {
        let size = self.shown(state, read);
        let field = self.field(size);
        let lays = round_of(read, record).map(|round| ConstraintKind::Diameter { centre: round.centre, size });
        let held = if let AnyId::Constraint(constraint) = record {
            read.doc.sketch_of(record).map(|sketch| DimensionValue { sketch, constraint })
        } else {
            None
        };
        let mut steps: Vec<BatchStep> =
            held.and_then(|held| switch_step(held, Some(size), field, read)).into_iter().collect();
        steps.extend(size_steps(spec, state, read, SizeAsk { field, reference: Some(&self.reference), lays }));
        steps
    }
}

/// The circle tool.
pub(super) struct CircleRule {
    spec: ToolSpec,
    kinds: DrawKinds,
    mode: ModeKey,
    two: ChoiceKey,
    three: ChoiceKey,
    touching: ChoiceKey,
    first: SlotKey,
    second: SlotKey,
    third: SlotKey,
    curves: SlotKey,
    near: SlotKey,
    touching_radius: FieldKey,
    size: RoundBox,
}

impl CircleRule {
    /// The tool, its names checked.
    pub(super) fn new(kinds: DrawKinds) -> Result<CircleRule, KitFault> {
        let mode = named("mode", ModeKey::new)?;
        let centre = named("centre", ChoiceKey::new)?;
        let two = named("two-points", ChoiceKey::new)?;
        let three = named("three-points", ChoiceKey::new)?;
        let touching = named("touching", ChoiceKey::new)?;
        let first = named("first", SlotKey::new)?;
        let second = named("second", SlotKey::new)?;
        let third = named("third", SlotKey::new)?;
        let curves = named("curves", SlotKey::new)?;
        let near = named("near", SlotKey::new)?;
        let touching_radius = named("touching-radius", FieldKey::new)?;
        let size = RoundBox::new(RoundSize::Diameter)?;
        let modes = vec![mode_group(
            mode.clone(),
            Some(key!("opt-circle-mode")),
            choice(&centre, builtin(key!("opt-circle-centre-radius"))),
            vec![
                hinted(choice(&two, builtin(key!("opt-circle-2pt"))), builtin(key!("opt-circle-diameter-ends"))),
                hinted(choice(&touching, builtin(key!("opt-tangent-m"))), builtin(key!("opt-tangent-hint"))),
                hinted(choice(&three, builtin(key!("opt-rect-3pt"))), builtin(key!("opt-circle-3pt-hint"))),
            ],
        )];
        let clicks = when_any_mode(&mode, &[&centre, &two, &three]);
        let ask = key!("tb-circle-hint");
        let slots = vec![
            point_slot(first.clone(), ask, clicks.clone()),
            point_slot(second.clone(), ask, clicks),
            point_slot(third.clone(), ask, when_any_mode(&mode, &[&three])),
            SlotSpec {
                key: curves.clone(),
                ask: MessageKey::Builtin(key!("sk-tangent-pick-base")),
                readout: MessageKey::Builtin(key!("opt-selected-n")),
                wants: Wants { kinds: vec![WantKind::Sketch(SketchKind::Curve)], scope: PickScope::InContext },
                rows: Vec::new(),
                takes: Takes::Exactly { count: 2 },
                need: Need::Required,
                before: TakesBefore::FromSelection,
                reset: Reset::Offered,
                shown: when_any_mode(&mode, &[&touching]),
                picks: Shown::Always,
            },
            point_slot(near.clone(), key!("sk-tangent-place"), when_any_mode(&mode, &[&touching])),
        ];
        let mut fields = vec![FieldSpec {
            key: touching_radius.clone(),
            caption: MessageKey::Builtin(key!("opt-radius")),
            value: FieldValue::Op(OpField::SketchSize(SketchSize::TouchingRadius)),
            default: FieldDefault::Kept { first: FIRST_TOUCHING_RADIUS },
            anchor: FieldAnchor::InBox,
            naming: Naming::Plain,
            shown: Shown::When(Condition::All(vec![Condition::Editing(EditingKind::New), when_mode(&mode, &touching)])),
        }];
        fields.extend(size.fields());
        let parts = DrawParts {
            id: tool_id(SketchTool::Circle)?,
            head: head(SketchTool::Circle)?,
            drawing: Drawing { lays: Lays::EachShape, finish: Finish::LastClick },
            modes,
            slots,
            fields,
            after_apply: AfterApply::Continue,
            product: sketch_or_value()?,
            reopens: vec![Reopens::SketchItem(SketchReopen::Circle)],
        };
        Ok(CircleRule {
            spec: size.signed(drawing_spec(parts, &kinds)),
            kinds,
            mode,
            two,
            three,
            touching,
            first,
            second,
            third,
            curves,
            near,
            touching_radius,
            size,
        })
    }

    /// The circle the clicks lay, by the mode.
    fn by(&self, state: &ToolState) -> Option<CircleBy> {
        let mode = state.choice(&self.mode);
        if mode == Some(&self.touching) {
            let curves = state.values(&self.curves).iter().filter_map(curve_of).collect();
            let radius = state.input(&self.touching_radius)?.clone();
            return Some(CircleBy::Touching { curves, near: place_in(state, &self.near)?, radius });
        }
        if mode == Some(&self.three) {
            return Some(CircleBy::ThreePoints {
                first: place_in(state, &self.first)?,
                second: place_in(state, &self.second)?,
                third: place_in(state, &self.third)?,
            });
        }
        if mode == Some(&self.two) {
            let first = place_in(state, &self.first)?;
            let rim = place_in(state, &self.second)?;
            // the two ends of a diameter: the centre stands half way between them
            return Some(CircleBy::Centre { centre: Spot::At(first.lerp(rim, 0.5)), rim });
        }
        Some(CircleBy::Centre { centre: spot_in(state, &self.first)?, rim: place_in(state, &self.second)? })
    }
}

impl ShapeRule for CircleRule {
    fn spec(&self) -> &ToolSpec {
        &self.spec
    }

    fn kinds(&self) -> &DrawKinds {
        &self.kinds
    }

    fn draft(&self, state: &ToolState, read: &ToolRead<'_>, sketch: Id<SketchRec>) -> Draft {
        match self.by(state) {
            Some(by) => self.kinds.draw(sketch, Shape::Circle(by), state, read),
            None => waiting_on_first(&self.spec),
        }
    }

    /// Touching two curves: the curves come first, and an ordinary click before both are taken is refused in words.
    fn hit(&self, state: &ToolState, pick: &Pick, read: &ToolRead<'_>) -> HitAnswer {
        if state.choice(&self.mode) == Some(&self.touching) && snap::waits(&self.spec, state, &self.curves) {
            return match pick.on {
                Hit::Sketch { sketch: _, hit: SketchHit::Curve { curve, at: _ } } => HitAnswer::Toggle(SlotPut {
                    slot: self.curves.clone(),
                    value: SlotValue::Item(Picked::whole(ItemRef::Record(AnyId::Entity(curve)))),
                }),
                Hit::Sketch { .. }
                | Hit::Face { .. }
                | Hit::Edge { .. }
                | Hit::Corner { .. }
                | Hit::Body { .. }
                | Hit::Plane { .. }
                | Hit::Axis { .. }
                | Hit::DatumPoint { .. }
                | Hit::Contour { .. }
                | Hit::Glyph { .. }
                | Hit::Handle { .. }
                | Hit::Row { .. }
                | Hit::Place { .. } => HitAnswer::Refuse(DrawSaid::TouchingCurveFirst.refusal()),
            };
        }
        let value = snap::sheet_value(pick, read, self.kinds.snapping(state));
        // a circle through three points on one line is refused at its third click
        let by_three = |next: &ToolState| {
            (next.choice(&self.mode) == Some(&self.three)).then(|| self.by(next)).flatten().map(Shape::Circle)
        };
        no_size_at_click(snap::fill_point(&self.spec, state, value), state, read, by_three)
    }

    /// A way of drawing chosen starts the circle anew.
    fn derive(&self, state: &ToolState, read: &ToolRead<'_>) -> Derived {
        Derived { restarts_on: vec![self.mode.clone()], ways: Some(self.mode.clone()), ..self.size.derive(state, read) }
    }

    fn opens(&self, _state: &ToolState, applied: &Made, read: &ToolRead<'_>) -> Option<AnyId> {
        RoundBox::opens(applied, read)
    }

    fn edits(&self, item: AnyId, read: &ToolRead<'_>) -> Option<AnyId> {
        RoundBox::edits(item, read)
    }

    fn read_sizes(&self, record: AnyId, read: &ToolRead<'_>, state: &mut ToolState) {
        self.size.read_sizes(record, read, state);
    }

    fn resize(&self, state: &ToolState, read: &ToolRead<'_>, record: AnyId) -> Draft {
        self.size.resize(&self.spec, state, read, record)
    }
}

/// The arc tool.
pub(super) struct ArcRule {
    spec: ToolSpec,
    kinds: DrawKinds,
    mode: ModeKey,
    three: ChoiceKey,
    tangent: ChoiceKey,
    first: SlotKey,
    second: SlotKey,
    third: SlotKey,
    from: SlotKey,
    end: SlotKey,
    size: RoundBox,
    place: ArcPlace,
}

impl ArcRule {
    /// The tool, its names checked.
    pub(super) fn new(kinds: DrawKinds) -> Result<ArcRule, KitFault> {
        let mode = named("mode", ModeKey::new)?;
        let centre = named("centre", ChoiceKey::new)?;
        let three = named("three-points", ChoiceKey::new)?;
        let tangent = named("tangent", ChoiceKey::new)?;
        let first = named("first", SlotKey::new)?;
        let second = named("second", SlotKey::new)?;
        let third = named("third", SlotKey::new)?;
        let from = named("from", SlotKey::new)?;
        let end = named("end", SlotKey::new)?;
        let size = RoundBox::new(RoundSize::Radius)?;
        let place = ArcPlace::new()?;
        let modes = vec![mode_group(
            mode.clone(),
            Some(key!("opt-arc-mode")),
            choice(&centre, builtin(key!("opt-arc-cse"))),
            vec![
                hinted(choice(&three, builtin(key!("opt-rect-3pt"))), builtin(key!("opt-arc-3pt"))),
                hinted(choice(&tangent, builtin(key!("opt-tangent"))), builtin(key!("opt-arc-smooth-hint"))),
            ],
        )];
        let clicks = when_any_mode(&mode, &[&centre, &three]);
        let ask = key!("tb-arc-hint");
        let tangent_shown = when_any_mode(&mode, &[&tangent]);
        let slots = vec![
            point_slot(first.clone(), ask, clicks.clone()),
            point_slot(second.clone(), ask, clicks.clone()),
            point_slot(third.clone(), ask, clicks),
            point_slot(from.clone(), key!("sk-tangent-arc-hint"), tangent_shown.clone()),
            point_slot(end.clone(), key!("opt-arc-smooth-hint"), tangent_shown),
        ];
        let parts = DrawParts {
            id: tool_id(SketchTool::Arc)?,
            head: head(SketchTool::Arc)?,
            drawing: Drawing { lays: Lays::EachShape, finish: Finish::LastClick },
            modes,
            slots,
            fields: size.fields().into_iter().chain(place.fields()).collect(),
            after_apply: AfterApply::Continue,
            product: sketch_or_value()?,
            reopens: vec![Reopens::SketchItem(SketchReopen::Arc)],
        };
        let mut spec = size.signed(drawing_spec(parts, &kinds));
        // the centre and the angles of the ends below the size, a row each, as the box of an ellipse lays its values
        let rows: Vec<BoxRow> = place
            .keys()
            .into_iter()
            .map(|key| BoxRow {
                caption: None,
                cells: vec![BoxCell::Field(BoxField { key: key.clone(), tag: None, reference: None })],
            })
            .collect();
        if let Some(section) = spec.layout.sections.first_mut() {
            section.rows.extend(rows);
        }
        Ok(ArcRule { spec, kinds, mode, three, tangent, first, second, third, from, end, size, place })
    }

    /// The arc the clicks lay, by the mode.
    fn by(&self, state: &ToolState, read: &ToolRead<'_>, sketch: Id<SketchRec>) -> Option<ArcBy> {
        let mode = state.choice(&self.mode);
        if mode == Some(&self.tangent) {
            let Some(Spot::On(at)) = spot_in(state, &self.from) else { return None };
            let from = curve_ending_at(read, sketch, at)?;
            return Some(ArcBy::Tangent { from, at, end: place_in(state, &self.end)? });
        }
        if mode == Some(&self.three) {
            // the start, the end, then a point the arc passes through, as the hint and the help say
            return Some(ArcBy::ThreePoints {
                start: spot_in(state, &self.first)?,
                end: spot_in(state, &self.second)?,
                through: place_in(state, &self.third)?,
            });
        }
        self.centre_by(state)
    }

    /// The arc about a centre the clicks lay: the centre, the start, the end, turning the way the pointer swept.
    fn centre_by(&self, state: &ToolState) -> Option<ArcBy> {
        let centre = place_in(state, &self.first)?;
        let start = place_in(state, &self.second)?;
        let end = place_in(state, &self.third)?;
        Some(ArcBy::Centre {
            centre: spot_in(state, &self.first)?,
            start: spot_in(state, &self.second)?,
            end,
            turning: turning_of(state, (start - centre).turn_to(end - centre)),
        })
    }

    /// Whether the clicks stand as an arc about a centre awaiting its end: the centre and the start clicked.
    fn sweeping(&self, state: &ToolState) -> bool {
        let mode = state.choice(&self.mode);
        mode != Some(&self.three)
            && mode != Some(&self.tangent)
            && place_in(state, &self.first).is_some()
            && place_in(state, &self.second).is_some()
            && place_in(state, &self.third).is_none()
    }
}

/// The way an arc about a centre turns from its start to its end, `short` the short turn between them seen from the
/// centre: the way the pointer swept from the start (the angle it turned through, kept in the tool's record as it
/// moved), so an arc goes past half a turn when the pointer is carried round, as other modellers draw it; the short
/// way while the pointer has not swept.
fn turning_of(state: &ToolState, short: Angle) -> Turning {
    let way = swept_of(&state.memo).unwrap_or(short);
    Turning::of_signed(way.to_radians())
}

/// The angle the pointer swept from the start of an arc about its centre, kept as the tool's own record; none while
/// it has not swept.
fn swept_of(memo: &Memo) -> Option<Angle> {
    memo.numbers().first().copied().map(Angle::radians)
}

/// The tool's own record holding the angle `swept`.
fn with_swept(swept: Angle) -> Memo {
    Memo::of_numbers(&[swept.to_radians()])
}

/// A click a drawing tool fills its slot with, refused when the shape it completes is one the check of a drawing
/// refuses: the refusal said in the words of its way of drawing, the points before kept for another click.
fn no_size_at_click(
    answer: HitAnswer,
    state: &ToolState,
    read: &ToolRead<'_>,
    shape: impl FnOnce(&ToolState) -> Option<Shape>,
) -> HitAnswer {
    let (HitAnswer::Fill(put), Some(sketch)) = (&answer, read.sketch) else { return answer };
    let mut next = state.clone();
    next.slots.insert(put.slot.clone(), qymcad_tool::SlotFill::of(vec![put.value]));
    match shape(&next).and_then(|shape| qymcad_ops::shape_refusal(read.doc, sketch, &shape)) {
        Some(refusal) => HitAnswer::Refuse(refusal),
        None => answer,
    }
}

/// The curve of the sketch one of whose ends is `point`, whatever curve it is (a line, an arc, a spline, an arc of an
/// ellipse), as the operation finds the sides of a corner ([`qymcad_ops::curves_ending_at`]): what a tangent arc
/// leaves from, along the way the curve goes on past that end. A construction line is no side of a corner there and
/// no curve a tangent arc goes on from: it is a reference, not a path.
fn curve_ending_at(read: &ToolRead<'_>, sketch: Id<SketchRec>, point: Id<SketchPointRec>) -> Option<Id<EntityRec>> {
    qymcad_ops::curves_ending_at(read.doc.sketch(sketch)?, point).first().copied()
}

impl ShapeRule for ArcRule {
    fn spec(&self) -> &ToolSpec {
        &self.spec
    }

    fn kinds(&self) -> &DrawKinds {
        &self.kinds
    }

    /// The pointer about the centre, past the start: the angle it swept from the start, added up step by step so it
    /// runs past half a turn, kept in the tool's record; anywhere else the record is cleared.
    fn followed(&self, state: &ToolState, at: &Pick, read: &ToolRead<'_>) -> Option<ToolState> {
        if !self.sweeping(state) {
            return (!state.memo.numbers().is_empty()).then(|| {
                let mut next = state.clone();
                next.memo = Memo::empty();
                next
            });
        }
        let centre = place_in(state, &self.first)?;
        let start = place_in(state, &self.second)?;
        let SlotValue::Sheet(at) = snap::sheet_value(at, read, self.kinds.snapping(state))? else { return None };
        let now = (start - centre).turn_to(at.at - centre);
        let swept = swept_of(&state.memo).unwrap_or(Angle::ZERO);
        // the step from the angle swept so far to where the pointer stands now, the short way round
        let step = Angle::radians(now.to_radians() - swept.to_radians()).signed();
        let mut next = state.clone();
        next.memo = with_swept(Angle::radians(swept.to_radians() + step.to_radians()));
        Some(next)
    }

    /// An arc laid: the clicks and the sweep its pointer made let go, the next arc starts from none.
    fn laid(&self, state: &ToolState, _applied: &Made, _read: &ToolRead<'_>) -> ToolState {
        let mut next = state.clone();
        next.slots.clear();
        next.memo = Memo::empty();
        next
    }

    /// About a centre clicked, before the start: the round through the pointer.
    fn pending_lines(&self, state: &ToolState, at: &Pick, read: &ToolRead<'_>) -> Option<Vec<SheetLine>> {
        let mode = state.choice(&self.mode);
        if mode == Some(&self.three) || mode == Some(&self.tangent) || place_in(state, &self.second).is_some() {
            return None;
        }
        let centre = place_in(state, &self.first)?;
        let SlotValue::Sheet(at) = snap::sheet_value(at, read, self.kinds.snapping(state))? else { return None };
        let radius = centre.distance(at.at);
        // the pointer on the centre names no round: the line through the clicks follows it
        if radius <= tol::SAME_POINT.mm {
            return None;
        }
        Some(vec![SheetLine::of_curve(&Curve::Round(Arc2 { centre, radius, start: Angle::ZERO, sweep: Sweep::Whole }))])
    }

    fn draft(&self, state: &ToolState, read: &ToolRead<'_>, sketch: Id<SketchRec>) -> Draft {
        match self.by(state, read, sketch) {
            Some(by) => self.kinds.draw(sketch, Shape::Arc(by), state, read),
            None => waiting_on_first(&self.spec),
        }
    }

    /// A tangent arc starts only on the end of a line or an arc; any other first click is refused in words.
    fn hit(&self, state: &ToolState, pick: &Pick, read: &ToolRead<'_>) -> HitAnswer {
        let value = snap::sheet_value(pick, read, self.kinds.snapping(state));
        let starts_tangent =
            state.choice(&self.mode) == Some(&self.tangent) && snap::waits(&self.spec, state, &self.from);
        if starts_tangent {
            let on_end = value.as_ref().and_then(snap::spot).is_some_and(|spot| match spot {
                Spot::On(point) => read.sketch.and_then(|s| curve_ending_at(read, s, point)).is_some(),
                Spot::At(_) => false,
            });
            if !on_end {
                return HitAnswer::Refuse(DrawSaid::TangentFromEnd.refusal());
            }
        }
        // an arc through three points on one line, or going on smoothly to an end on its tangent line, is refused at
        // its last click; an arc about a centre is sized in its box
        let not_centred = |next: &ToolState| {
            let sketch = read.sketch?;
            let by = self.by(next, read, sketch)?;
            (!matches!(by, ArcBy::Centre { .. })).then_some(Shape::Arc(by))
        };
        no_size_at_click(snap::fill_point(&self.spec, state, value), state, read, not_centred)
    }

    /// A way of drawing chosen starts the arc anew; the place of an arc no field can tell is hidden.
    fn derive(&self, state: &ToolState, read: &ToolRead<'_>) -> Derived {
        let mut derived = Derived {
            restarts_on: vec![self.mode.clone()],
            ways: Some(self.mode.clone()),
            ..self.size.derive(state, read)
        };
        // the place is shown only of an arc it names alone: not of a dimension the pieces of a cut circle share
        if let Some(record) = state.editing.record()
            && !ArcPlace::places(record, read)
        {
            derived.hidden.extend(self.place.keys().into_iter().cloned());
        }
        derived
    }

    fn opens(&self, _state: &ToolState, applied: &Made, read: &ToolRead<'_>) -> Option<AnyId> {
        RoundBox::opens(applied, read)
    }

    fn edits(&self, item: AnyId, read: &ToolRead<'_>) -> Option<AnyId> {
        RoundBox::edits(item, read)
    }

    /// The size of the arc and its place: the centre and the angles of its ends.
    fn read_sizes(&self, record: AnyId, read: &ToolRead<'_>, state: &mut ToolState) {
        self.size.read_sizes(record, read, state);
        self.place.read(record, read, state);
    }

    /// The size set, then the arc placed as typed on the round of that size, as one step.
    fn resize(&self, state: &ToolState, read: &ToolRead<'_>, record: AnyId) -> Draft {
        let mut steps = self.size.resize_steps(&self.spec, state, read, record);
        let radius = self.size.typed_radius(state, read);
        steps.extend(radius.and_then(|radius| self.place.step(state, read, record, radius)));
        steps_draft(steps, self.size.field(self.size.shown(state, read)))
    }
}
