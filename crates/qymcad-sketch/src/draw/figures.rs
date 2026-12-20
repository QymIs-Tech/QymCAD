//! The polygon, slot and ellipse tools. A regular polygon by its centre and a point of its circle, its corners or the
//! middles of its sides on that circle, or by the two ends of one side; a slot by the centres of its two ends and a
//! third click across that sets its width; an ellipse by its centre, the end of its major semi-axis and a point it
//! passes through. Each opens its sizes in the box once laid and on a double click: a polygon its sides, radius and
//! turn, a slot its length and width, an ellipse its width, height and turn. The one job owned here: the figures of a
//! few clicks and the edit of their sizes.
//!
//! A polygon whose corner is clicked on its centre and a slot or an ellipse below the least size are refused by the
//! operation, at the click that made them so. A name given to a size stays with it through every edit: the box
//! reads the names the record's values hold and the request carries them.

use qymcad_curve2::{Arc2, Curve, Sweep};
use qymcad_doc::{
    AnyId, ConstraintKind, DimMode, DimensionKind, DimensionValue, EntityKind, FigureShape, Id, OnCircle, RoundSize,
    SketchItem, SketchItemKind, SketchPointRec, SketchRec, ValueInput, ValueKey,
};
use qymcad_math::{Angle, Point2, tol};
use qymcad_ops::{
    BatchStep, DeleteItems, DimSwitch, EllipseBy, FigureSize, OpRequest, PolygonBy, PolygonFit, SetDimMode, SetFigure,
    Shape, SheetLine, SketchItems, SketchOp, SketchSize, SlotBy, SwitchDimension,
};
use qymcad_phrase::{MessageKey, Phrase, key};
use qymcad_tool::{
    AfterApply, BoxCell, BoxField, BoxLayout, BoxRow, BoxSection, ChoiceKey, Condition, Derived, Draft, Drawing,
    EditingKind, FactKey, FieldAnchor, FieldDefault, FieldKey, FieldSet, FieldSpec, FieldValue, Finish, FrameHooks,
    GroupPlace, HitAnswer, Lays, Made, ModeChoice, ModeGroup, ModeIs, ModeKey, NameReach, Naming, OpField, OpKind,
    Pick, Product, ProductKind, Reopens, Shown, SketchReopen, SlotKey, SlotValue, SwitchIs, ToolRead, ToolSpec,
    ToolState, Wanted, code, usual,
};

use super::frame::{
    DrawKinds, DrawParts, ShapeRule, choice, drawing_spec, head, made_where, mode_group, named, point_slot,
    sketch_or_value, tool_id, waiting_on_first, when_new,
};
use super::rect::figure_at;
use super::sizes::{
    SizeOf, new_dimension, read_references, references_of, reopened, size_field, step, steps_draft, touched,
};
use super::snap::{self, spot_in};
use crate::common::{
    HeldRound, Referable, lock_switched, place_in, pointer_on_sheet, round_dimensions, said, set_value,
};
use crate::names::SketchTool;
use qymcad_tool::kit::KitFault;
use qymcad_tool::kit::builtin;

mod ellipse;
pub(super) use ellipse::EllipseRule;
use ellipse::measure;

/// The number of sides of a fresh polygon: a hexagon, as a new window offered.
const FIRST_SIDES: f64 = 6.0;

/// The fact of a polygon sized by its side: laid by its two ends, or held by a dimension on its first side. Its box
/// then shows the length of a side in place of the radius of its circle.
const BY_SIDE: FactKey = FactKey::of(code!("by-side"));

/// The polygon tool.
pub(super) struct PolygonRule {
    spec: ToolSpec,
    kinds: DrawKinds,
    fit: ModeKey,
    inscribed: ChoiceKey,
    circumscribed: ChoiceKey,
    edge: ChoiceKey,
    centre: SlotKey,
    rim: SlotKey,
    sides: FieldKey,
    count: Referable,
    radius: Referable,
    side: Referable,
    turn: Referable,
    round: PolygonSign,
}

impl PolygonRule {
    /// The tool, its names checked.
    pub(super) fn new(kinds: DrawKinds) -> Result<PolygonRule, KitFault> {
        let fit = named("fit", ModeKey::new)?;
        let inscribed = named("inscribed", ChoiceKey::new)?;
        let circumscribed = named("circumscribed", ChoiceKey::new)?;
        let edge = named("edge", ChoiceKey::new)?;
        let centre = named("centre", SlotKey::new)?;
        let rim = named("rim", SlotKey::new)?;
        let sides = named("sides", FieldKey::new)?;
        let count = Referable::of("count").map_err(KitFault::from)?;
        let radius = Referable::of("radius").map_err(KitFault::from)?;
        let side = Referable::of("side").map_err(KitFault::from)?;
        let turn = Referable::of("turn").map_err(KitFault::from)?;
        let round = PolygonSign::new()?;
        let existing = Condition::Editing(EditingKind::Existing);
        let by_side = Condition::Fact(BY_SIDE);
        let sized = |key: FieldKey, caption, size, shown: Condition| FieldSpec {
            shown: Shown::When(Condition::All(vec![existing.clone(), shown])),
            ..size_field(key, caption, OpField::SketchSize(size))
        };
        // the way stays on the bar of a polygon reopened: chosen there, it lays the polygon on its circle that way
        let modes = vec![ModeGroup {
            shown: Shown::Always,
            ..mode_group(
                fit.clone(),
                None,
                choice(&inscribed, builtin(key!("opt-polygon-inscribed"))),
                vec![
                    choice(&circumscribed, builtin(key!("opt-polygon-circumscribed"))),
                    choice(&edge, builtin(key!("opt-by-edge"))),
                ],
            )
        }];
        let ask = key!("tb-polygon-hint");
        let parts = DrawParts {
            id: tool_id(SketchTool::Polygon)?,
            head: head(SketchTool::Polygon)?,
            drawing: Drawing { lays: Lays::EachShape, finish: Finish::LastClick },
            modes,
            slots: vec![point_slot(centre.clone(), ask, Shown::Always), point_slot(rim.clone(), ask, Shown::Always)],
            fields: vec![
                FieldSpec {
                    key: sides.clone(),
                    caption: MessageKey::Builtin(key!("opt-sides")),
                    value: FieldValue::Op(OpField::SketchItem(SketchItemKind::PolygonSides)),
                    default: FieldDefault::Kept { first: FIRST_SIDES },
                    anchor: FieldAnchor::InBox,
                    naming: Naming::Nameable(NameReach::Number),
                    shown: when_new(),
                },
                size_field(count.field.clone(), key!("opt-sides"), OpField::SketchItem(SketchItemKind::PolygonSides)),
                sized(
                    radius.field.clone(),
                    key!("sk-radius"),
                    SketchSize::PolygonRadius,
                    Condition::Not(Box::new(by_side.clone())),
                ),
                FieldSpec {
                    shown: Shown::When(Condition::All(vec![
                        existing.clone(),
                        Condition::Not(Box::new(by_side.clone())),
                    ])),
                    ..size_field(
                        round.diameter.clone(),
                        key!("sk-diameter"),
                        OpField::Dimension(DimensionKind::Diameter),
                    )
                },
                sized(side.field.clone(), key!("sk-length"), SketchSize::PolygonSide, by_side),
                size_field(turn.field.clone(), key!("sk-angle"), OpField::SketchItem(SketchItemKind::PolygonTurn)),
            ],
            after_apply: AfterApply::Continue,
            product: sketch_or_value()?,
            reopens: vec![Reopens::SketchItem(SketchReopen::Polygon)],
        };
        // the size first, each the row of its dimension, then the angle and the sides
        let mut spec = drawing_spec(parts, &kinds);
        spec.switches.extend([radius.spec(), side.spec(), turn.spec(), count.spec()]);
        spec.modes.push(round.group());
        // the size led by its sign, "R" or the diameter's, each with the "ref." of the row
        let referred = |key: &FieldKey| {
            BoxCell::Field(BoxField { key: key.clone(), tag: None, reference: Some(radius.switch.clone()) })
        };
        let mut size_row = BoxRow { caption: None, cells: Vec::new() }.led(&round.sign);
        size_row.cells.extend([referred(&radius.field), referred(&round.diameter)]);
        let rows = vec![size_row, side.row(), turn.row(), count.row()];
        spec.layout = BoxLayout { sections: vec![BoxSection::plain(rows)], foot: Vec::new() };
        Ok(PolygonRule {
            spec,
            kinds,
            fit,
            inscribed,
            circumscribed,
            edge,
            centre,
            rim,
            sides,
            count,
            radius,
            side,
            turn,
            round,
        })
    }

    /// What the two clicks are, by the mode.
    fn fit(&self, state: &ToolState) -> PolygonFit {
        let fit = state.choice(&self.fit);
        if fit == Some(&self.circumscribed) {
            PolygonFit::Circumscribed
        } else if fit == Some(&self.edge) {
            PolygonFit::Edge
        } else {
            PolygonFit::Inscribed
        }
    }
}

/// How near the centre a corner of a polygon clicked is on the centre, mm.
const CORNER_ON_CENTRE: f64 = 1e-3;

/// The first side of a polygon: the line between its first two corners, the one its side is measured on.
struct FirstSide {
    /// The first corner.
    start: Point2,
    /// The second corner.
    end: Point2,
}

/// The centre point of a polygon's circle, the circle's radius as it stands and what of the polygon stands on it.
struct PolygonCircle {
    /// The centre.
    centre: Id<SketchPointRec>,
    /// The radius.
    radius: f64,
    /// The corners or the sides.
    on_circle: OnCircle,
}

/// The circle a polygon `record` stands on.
fn polygon_circle(read: &ToolRead<'_>, record: AnyId) -> Option<PolygonCircle> {
    let found = figure_at(read, record)?;
    let FigureShape::Polygon(frame) = &found.figure.shape else { return None };
    let sketch = read.doc.sketch(found.sketch)?;
    let EntityKind::Circle { centre, radius } = sketch.entities.get(frame.circle)?.kind else { return None };
    Some(PolygonCircle { centre, radius: radius.mm, on_circle: frame.on_circle })
}

/// The dimension that holds the size of the circle of polygon `record`, when one does.
fn held_round(read: &ToolRead<'_>, record: AnyId) -> Option<HeldRound> {
    let circle = polygon_circle(read, record)?;
    let sketch = read.doc.sketch(read.doc.sketch_of(record)?)?;
    round_dimensions(sketch, circle.centre).next()
}

/// THE SIGN BEFORE THE SIZE OF A POLYGON in its box: "R" for the radius of its circle, the diameter's sign for its
/// diameter, pressed to switch - the released box led the size of a polygon by its sign as a round size (`dim_rows`),
/// the radius first.
struct PolygonSign {
    /// The sign.
    sign: ModeKey,
    /// The radius shown.
    by_radius: ChoiceKey,
    /// The diameter shown.
    by_diameter: ChoiceKey,
    /// The field of the diameter.
    diameter: FieldKey,
}

impl PolygonSign {
    /// The sign, its names checked.
    fn new() -> Result<PolygonSign, KitFault> {
        Ok(PolygonSign {
            sign: named("sign", ModeKey::new)?,
            by_radius: named("by-radius", ChoiceKey::new)?,
            by_diameter: named("by-diameter", ChoiceKey::new)?,
            diameter: named("diameter", FieldKey::new)?,
        })
    }

    /// The group in the box, the radius first.
    fn group(&self) -> ModeGroup {
        let hint = Some(MessageKey::Builtin(key!("sk-toggle-rad-dia")));
        let sign = |key: &ChoiceKey, word| ModeChoice {
            key: key.clone(),
            word: MessageKey::Builtin(word),
            icon: None,
            hint: hint.clone(),
        };
        ModeGroup {
            place: GroupPlace::Row,
            key: self.sign.clone(),
            caption: None,
            choices: vec![
                sign(&self.by_radius, key!("sk-sign-radius")),
                sign(&self.by_diameter, key!("sk-sign-diameter")),
            ],
            default: self.by_radius.clone(),
            // a polygon by its side has no radius to sign
            shown: Shown::When(Condition::Not(Box::new(Condition::Fact(BY_SIDE)))),
        }
    }

    /// The size the box shows: the sign chosen, else the radius.
    fn shown(&self, state: &ToolState) -> RoundSize {
        if state.choice(&self.sign) == Some(&self.by_diameter) { RoundSize::Diameter } else { RoundSize::Radius }
    }
}

impl PolygonRule {
    /// The field of the size the sign shows.
    fn round_field(&self, state: &ToolState) -> &FieldKey {
        match self.round.shown(state) {
            RoundSize::Radius => &self.radius.field,
            RoundSize::Diameter => &self.round.diameter,
        }
    }

    /// A polygon held by its side held by the radius of its circle again: the dimension of the side let go, the radius
    /// laid at the number the box shows unless the size typed lays it already ([`Self::round_steps`]).
    fn radius_again(
        &self,
        state: &ToolState,
        read: &ToolRead<'_>,
        record: AnyId,
        side: Id<qymcad_doc::ConstraintRec>,
    ) -> Vec<BatchStep> {
        let (Some(circle), Some(sketch)) = (polygon_circle(read, record), read.doc.sketch_of(record)) else {
            return Vec::new();
        };
        let items = SketchItems { constraints: vec![side], ..SketchItems::default() };
        let mut steps =
            vec![step(&self.radius.field, OpRequest::Sketch(SketchOp::DeleteItems(DeleteItems { sketch, items })))];
        let field = self.round_field(state);
        let mode = self.radius.mode(state);
        if !touched(state, field) && mode == DimMode::Driving {
            let input = state.input(field).cloned().unwrap_or(ValueInput::Literal(match self.round.shown(state) {
                RoundSize::Radius => circle.radius,
                RoundSize::Diameter => 2.0 * circle.radius,
            }));
            let kind = ConstraintKind::Diameter { centre: circle.centre, size: self.round.shown(state) };
            steps.push(step(field, new_dimension(sketch, kind, input, mode)));
        }
        steps
    }

    /// The steps of the size of the circle: the dimension that holds it switched to the size the sign shows, its value
    /// set when typed, its "ref." switched; a dimension laid when none holds it and its size is asked for.
    fn round_steps(&self, state: &ToolState, read: &ToolRead<'_>, record: AnyId) -> Vec<BatchStep> {
        let (Some(circle), Some(sketch)) = (polygon_circle(read, record), read.doc.sketch_of(record)) else {
            return Vec::new();
        };
        let shown = self.round.shown(state);
        let field = self.round_field(state);
        let mode = self.radius.mode(state);
        let input = state.input(field).cloned();
        let mut steps = Vec::new();
        match held_round(read, record) {
            Some(held) => {
                if held.size != shown {
                    let to = DimSwitch::Round(shown);
                    let switch = SwitchDimension { sketch, constraint: held.constraint, to };
                    steps.push(step(field, OpRequest::Sketch(SketchOp::SwitchDimension(switch))));
                }
                if mode == DimMode::Driving
                    && touched(state, field)
                    && let Some(input) = &input
                {
                    let key = ValueKey::Dimension(DimensionValue { sketch, constraint: held.constraint });
                    steps.push(step(field, set_value(key, input)));
                }
                if held.mode != mode {
                    let switched = SetDimMode { sketch, constraint: held.constraint, mode };
                    steps.push(step(field, OpRequest::Sketch(SketchOp::SetDriven(switched))));
                }
            }
            None => {
                if (touched(state, field) || mode == DimMode::Driven)
                    && let Some(input) = input
                {
                    let kind = ConstraintKind::Diameter { centre: circle.centre, size: shown };
                    steps.push(step(field, new_dimension(sketch, kind, input, mode)));
                }
            }
        }
        steps
    }
}

impl FrameHooks for PolygonRule {
    /// The "ref." of the sides switched on locks them at the number they stand at.
    fn switched(&self, state: &ToolState, switch: &SwitchIs, read: &ToolRead<'_>) -> Option<ToolState> {
        lock_switched(&[&self.count], &self.spec, state, switch, read)
    }

    /// The way chosen on the bar of a polygon in its box shows the size that way reads: the length of a side by the
    /// side, the radius of its circle inscribed or circumscribed. Reported behaviour: the way switched, the box kept
    /// the field of the way it opened with.
    fn chose(&self, state: &ToolState, mode: &ModeIs, _read: &ToolRead<'_>) -> Option<ToolState> {
        if mode.group != self.fit {
            return None;
        }
        let mut next = state.clone();
        next.set_fact(&BY_SIDE, qymcad_tool::Found::from(self.fit(state) == PolygonFit::Edge));
        Some(next)
    }
}

impl ShapeRule for PolygonRule {
    fn frame(&self) -> Option<&dyn FrameHooks> {
        Some(self)
    }

    /// The field of the size the sign does not show, hidden on a polygon edited.
    fn derive(&self, state: &ToolState, _read: &ToolRead<'_>) -> Derived {
        let ways = Some(self.fit.clone());
        if state.editing.kind() == EditingKind::New {
            return Derived { ways, ..Derived::default() };
        }
        let hidden = match self.round.shown(state) {
            RoundSize::Radius => self.round.diameter.clone(),
            RoundSize::Diameter => self.radius.field.clone(),
        };
        Derived { hidden: vec![hidden], ways, ..Derived::default() }
    }

    fn spec(&self) -> &ToolSpec {
        &self.spec
    }

    fn kinds(&self) -> &DrawKinds {
        &self.kinds
    }

    /// A CORNER CLICKED WHERE THE CENTRE IS IS NO POLYGON: refused in the released words, the centre kept for the next
    /// click.
    fn hit(&self, state: &ToolState, pick: &Pick, read: &ToolRead<'_>) -> HitAnswer {
        let value = snap::sheet_value(pick, read, self.kinds.snapping(state));
        if let (Some(centre), Some(SlotValue::Sheet(corner)), true) =
            (place_in(state, &self.centre), &value, state.values(&self.rim).is_empty())
            && centre.distance(corner.at) < CORNER_ON_CENTRE
        {
            return HitAnswer::Refuse(said(Phrase::new(key!("sk-polygon-no-size"))));
        }
        snap::fill_point(&self.spec, state, value)
    }

    fn draft(&self, state: &ToolState, read: &ToolRead<'_>, sketch: Id<SketchRec>) -> Draft {
        let Some(first) = spot_in(state, &self.centre) else { return waiting_on_first(&self.spec) };
        let Some(second) = place_in(state, &self.rim) else { return waiting_on_first(&self.spec) };
        let Some(sides) = state.input(&self.sides).cloned() else { return waiting_on_first(&self.spec) };
        let by = PolygonBy { first, second, sides, fit: self.fit(state) };
        self.kinds.draw(sketch, Shape::Polygon(by), state, read)
    }

    fn opens(&self, _state: &ToolState, applied: &Made, read: &ToolRead<'_>) -> Option<AnyId> {
        made_where(applied, |id| polygon_circle(read, id).is_some())
    }

    /// A side, the circle, the dimension of the circle or the polygon itself opens the polygon.
    fn edits(&self, item: AnyId, read: &ToolRead<'_>) -> Option<AnyId> {
        polygon_circle(read, item)?;
        figure_at(read, item).map(|found| AnyId::Figure(found.figure.id))
    }

    /// Its radius, the length of a side and the turn of its first corner as they stand; its sides are a value it
    /// always keeps. Sized by its side when it was laid by its two ends or a dimension holds its first side.
    fn read_sizes(&self, record: AnyId, read: &ToolRead<'_>, state: &mut ToolState) {
        let Some(circle) = polygon_circle(read, record) else { return };
        // the way it stands on its circle shows on the bar: about its circle circumscribed, through it inscribed, held by
        // the length of its side by its side. Reported behaviour: a polygon built by its side reopened "inscribed"
        let by_side = usual::value_key(&OpField::SketchSize(SketchSize::PolygonSide), &state.editing, &read.doc);
        let stands = match (by_side, circle.on_circle) {
            (Some(_), _) => Some(&self.edge),
            (None, OnCircle::Sides) => Some(&self.circumscribed),
            (None, OnCircle::Corners) if self.fit(state) == PolygonFit::Edge => None,
            (None, OnCircle::Corners) => Some(&self.inscribed),
        };
        if let Some(choice) = stands {
            state.modes.insert(self.fit.clone(), choice.clone());
        }
        state.fields.insert(self.radius.field.clone(), reopened(circle.radius));
        state.fields.insert(self.round.diameter.clone(), reopened(2.0 * circle.radius));
        let sign = match held_round(read, record).map(|held| held.size) {
            Some(RoundSize::Diameter) => self.round.by_diameter.clone(),
            Some(RoundSize::Radius) | None => self.round.by_radius.clone(),
        };
        state.modes.insert(self.round.sign.clone(), sign);
        let side_held = usual::value_key(&OpField::SketchSize(SketchSize::PolygonSide), &state.editing, &read.doc);
        state.set_fact(&BY_SIDE, qymcad_tool::Found::from(self.fit(state) == PolygonFit::Edge || side_held.is_some()));
        let first_side = figure_at(read, record).and_then(|found| {
            let sketch = read.doc.sketch(found.sketch)?;
            found.figure.curves.iter().find_map(|curve| match &sketch.entities.get(*curve)?.kind {
                EntityKind::Line(line) => {
                    Some(FirstSide { start: sketch.points.get(line.start)?.at, end: sketch.points.get(line.end)?.at })
                }
                EntityKind::Arc(_)
                | EntityKind::Circle { .. }
                | EntityKind::Ellipse { .. }
                | EntityKind::Spline { .. } => None,
            })
        });
        if let Some(first) = first_side {
            state.fields.insert(self.side.field.clone(), reopened(first.start.distance(first.end)));
        }
        // the turn as the document measures it, the one measure a reference of it reads
        let turn =
            figure_at(read, record).and_then(|found| measure(read, record, SketchItem::PolygonTurn(found.figure.id)));
        if let Some(turn) = turn {
            state.fields.insert(self.turn.field.clone(), reopened(turn));
        }
        read_references(&self.spec, read, state, &[&self.radius, &self.side, &self.turn, &self.count]);
    }

    /// The sides, the radius or the side, and the turn changed, as one step: a radius no dimension keeps yet gets one;
    /// a side is held by the dimension of the first side, the dimension of the circle let go.
    fn resize(&self, state: &ToolState, read: &ToolRead<'_>, record: AnyId) -> Draft {
        let mut steps = Vec::new();
        // the way switched on the bar lays the polygon on its circle the other way, the circle and its radius kept
        let on_circle = match self.fit(state) {
            PolygonFit::Inscribed | PolygonFit::Edge => OnCircle::Corners,
            PolygonFit::Circumscribed => OnCircle::Sides,
        };
        if polygon_circle(read, record).is_some_and(|circle| circle.on_circle != on_circle)
            && let AnyId::Figure(figure) = record
            && let Some(sketch) = read.doc.sketch_of(record)
        {
            let size = FigureSize::PolygonWay { on_circle };
            let set = SetFigure { sketch, figure, size, references: Vec::new() };
            steps.push(step(&self.radius.field, OpRequest::Sketch(SketchOp::SetFigure(set))));
        }
        steps.extend(super::sizes::item_steps(&self.count, &self.spec, state, read));
        // the way switched to "by edge" holds the polygon by its side from then on, at the side the box shows; switched
        // back, by the radius of its circle. Reported behaviour: "by edge" chosen in the box and Apply changed nothing.
        let by_side = self.fit(state) == PolygonFit::Edge;
        let side_held = usual::value_key(&OpField::SketchSize(SketchSize::PolygonSide), &state.editing, &read.doc);
        if !by_side
            && let Some(ValueKey::Dimension(held)) = &side_held
            && held_round(read, record).is_none()
        {
            steps.extend(self.radius_again(state, read, record, held.constraint));
        }
        if (super::sizes::asked(&self.side, &self.spec, state, read) || (by_side && side_held.is_none()))
            && let Some(input) = state.input(&self.side.field)
            && let AnyId::Figure(figure) = record
            && let Some(sketch) = read.doc.sketch_of(record)
        {
            let size = FigureSize::PolygonSide { side: input.clone() };
            let references = references_of(state, &[SizeOf { size: SketchSize::PolygonSide, referable: &self.side }]);
            let set = SetFigure { sketch, figure, size, references };
            steps.push(step(&self.side.field, OpRequest::Sketch(SketchOp::SetFigure(set))));
        }
        // by its side the polygon has no radius to keep: the side lets go of the size of its circle
        if !by_side {
            steps.extend(self.round_steps(state, read, record));
        }
        steps.extend(super::sizes::item_steps(&self.turn, &self.spec, state, read));
        steps_draft(steps, &self.count.field)
    }
}

/// The slot tool.
pub(super) struct SlotRule {
    spec: ToolSpec,
    kinds: DrawKinds,
    first: SlotKey,
    second: SlotKey,
    across: SlotKey,
    width: Referable,
    length: Referable,
}

impl SlotRule {
    /// The tool, its names checked.
    pub(super) fn new(kinds: DrawKinds) -> Result<SlotRule, KitFault> {
        let first = named("first", SlotKey::new)?;
        let second = named("second", SlotKey::new)?;
        let across = named("across", SlotKey::new)?;
        let width = Referable::of("width").map_err(KitFault::from)?;
        let length = Referable::of("length").map_err(KitFault::from)?;
        let ask = key!("tb-slot-hint");
        // the width of a slot laid is given by its third click and can be typed over; the box shows it too
        let width_field = FieldSpec {
            shown: Shown::Always,
            ..size_field(width.field.clone(), key!("sk-width"), OpField::SketchSize(SketchSize::SlotWidth))
        };
        let parts = DrawParts {
            id: tool_id(SketchTool::Slot)?,
            head: head(SketchTool::Slot)?,
            drawing: Drawing { lays: Lays::EachShape, finish: Finish::LastClick },
            modes: Vec::new(),
            slots: vec![
                point_slot(first.clone(), ask, Shown::Always),
                point_slot(second.clone(), ask, Shown::Always),
                point_slot(across.clone(), ask, Shown::Always),
            ],
            fields: vec![
                width_field,
                size_field(length.field.clone(), key!("sk-length"), OpField::SketchSize(SketchSize::SlotLength)),
            ],
            after_apply: AfterApply::Continue,
            product: ProductKind::Operation(OpKind::Sketch),
            reopens: vec![Reopens::SketchItem(SketchReopen::Slot)],
        };
        // the length first, then the width, each the row of its dimension
        let mut spec = drawing_spec(parts, &kinds);
        spec.switches.extend([length.spec(), width.spec()]);
        spec.layout =
            BoxLayout { sections: vec![BoxSection::plain(vec![length.row(), width.row()])], foot: Vec::new() };
        Ok(SlotRule { spec, kinds, first, second, across, width, length })
    }
}

/// The three clicks of a slot: the two end centres and the click across.
#[derive(Clone, Copy)]
struct SlotClicks {
    first: Point2,
    second: Point2,
    across: Point2,
}

/// The width a third click across a slot gives: twice its distance from the line through the two end centres.
fn width_across(clicks: SlotClicks) -> f64 {
    let SlotClicks { first, second, across } = clicks;
    let axis = second - first;
    let length = axis.length();
    if length <= 0.0 {
        return 0.0;
    }
    2.0 * qymcad_curve2::Segment2 { from: first, to: second }.line_distance(across)
}

impl ShapeRule for SlotRule {
    fn spec(&self) -> &ToolSpec {
        &self.spec
    }

    fn kinds(&self) -> &DrawKinds {
        &self.kinds
    }

    fn draft(&self, state: &ToolState, read: &ToolRead<'_>, sketch: Id<SketchRec>) -> Draft {
        let Some(first) = spot_in(state, &self.first) else { return waiting_on_first(&self.spec) };
        let Some(second) = place_in(state, &self.second) else { return waiting_on_first(&self.spec) };
        let Some(width) = state.input(&self.width.field).cloned() else { return waiting_on_first(&self.spec) };
        self.kinds.draw(sketch, Shape::Slot(SlotBy { first, second, width }), state, read)
    }

    /// AFTER THE AXIS, THE ROUND ENDS: the axis and a whole circle about each of its ends follow the pointer wherever
    /// it goes, where the released slot drew them after its second click, about its two clicks. Their radius is half
    /// the width typed, else half the width the third click lays at the pointer as it snaps (its distance from the
    /// axis), or, with the pointer on the axis, its distance from the nearer end, so a circle shows wherever the
    /// pointer stands. Reported behaviour: after the axis of a slot a line followed the pointer instead of a circle.
    fn pending_lines(&self, state: &ToolState, at: &Pick, read: &ToolRead<'_>) -> Option<Vec<SheetLine>> {
        let first = place_in(state, &self.first)?;
        let second = place_in(state, &self.second)?;
        if place_in(state, &self.across).is_some() {
            return None;
        }
        let snapped = snap::sheet_value(at, read, self.kinds.snapping(state)).and_then(|value| match value {
            SlotValue::Sheet(point) => Some(point.at),
            SlotValue::Item(_) | SlotValue::Plane(_) | SlotValue::Axis(_) | SlotValue::Space(_) => None,
        });
        let pointer = snapped.or_else(|| pointer_on_sheet(at.at))?;
        let typed = state.input(&self.width.field).and_then(|width| read.number(width).ok());
        let across = typed.unwrap_or_else(|| width_across(SlotClicks { first, second, across: pointer })) / 2.0;
        let nearer = pointer.distance(first).min(pointer.distance(second));
        let radius = if across > tol::SAME_POINT.mm { across } else { nearer };
        if radius <= tol::SAME_POINT.mm {
            return None;
        }
        let ring = |centre: Point2| {
            SheetLine::of_curve(&Curve::Round(Arc2 { centre, radius, start: Angle::ZERO, sweep: Sweep::Whole }))
        };
        Some(vec![SheetLine { points: vec![first, second] }, ring(first), ring(second)])
    }

    /// The width the third click gives, until a width is typed.
    fn derive(&self, state: &ToolState, _read: &ToolRead<'_>) -> Derived {
        let mut derived = Derived::default();
        if let Some(first) = place_in(state, &self.first)
            && let Some(second) = place_in(state, &self.second)
            && let Some(across) = place_in(state, &self.across)
        {
            let input = ValueInput::Literal(width_across(SlotClicks { first, second, across }));
            derived.defaults.push(FieldSet { field: self.width.field.clone(), input });
        }
        derived
    }

    fn opens(&self, _state: &ToolState, applied: &Made, read: &ToolRead<'_>) -> Option<AnyId> {
        made_where(applied, |id| matches!(id, AnyId::Figure(_)) && self.edits(id, read).is_some())
    }

    fn edits(&self, item: AnyId, read: &ToolRead<'_>) -> Option<AnyId> {
        let found = figure_at(read, item)?;
        (found.figure.shape == FigureShape::Slot).then_some(AnyId::Figure(found.figure.id))
    }

    /// The distance between the centres of its ends and its width across, as they stand.
    fn read_sizes(&self, record: AnyId, read: &ToolRead<'_>, state: &mut ToolState) {
        let Some(found) = figure_at(read, record) else { return };
        let Some(sketch) = read.doc.sketch(found.sketch) else { return };
        let at = |id| sketch.point_at(id);
        let ends: Vec<_> = found
            .figure
            .curves
            .iter()
            .filter_map(|curve| match &sketch.entities.get(*curve)?.kind {
                EntityKind::Arc(arc) => Some(*arc),
                EntityKind::Line(_)
                | EntityKind::Circle { .. }
                | EntityKind::Ellipse { .. }
                | EntityKind::Spline { .. } => None,
            })
            .collect();
        let [one, other] = ends.as_slice() else { return };
        if let (Some(centre), Some(far), Some(rim)) = (at(one.centre), at(other.centre), at(one.start)) {
            state.fields.insert(self.length.field.clone(), reopened(centre.distance(far)));
            state.fields.insert(self.width.field.clone(), reopened(2.0 * centre.distance(rim)));
        }
        read_references(&self.spec, read, state, &[&self.length, &self.width]);
    }

    /// The length and the width each kept as its dimension once it is asked for - typed or switched to a reference -,
    /// the other left free.
    fn resize(&self, state: &ToolState, read: &ToolRead<'_>, record: AnyId) -> Draft {
        let waiting = Draft::Waiting(Wanted::Field(self.length.field.clone()));
        let given = |size: &Referable| {
            state.input(&size.field).filter(|_| super::sizes::asked(size, &self.spec, state, read)).cloned()
        };
        let (length, width) = (given(&self.length), given(&self.width));
        if length.is_none() && width.is_none() {
            return waiting;
        }
        let Some(found) = figure_at(read, record) else {
            return waiting;
        };
        let size = FigureSize::Slot { length, width };
        let sizes = [
            SizeOf { size: SketchSize::SlotLength, referable: &self.length },
            SizeOf { size: SketchSize::SlotWidth, referable: &self.width },
        ];
        let references = references_of(state, &sizes);
        let op = SetFigure { sketch: found.sketch, figure: found.figure.id, size, references };
        Draft::Ready(Product::Operation(Box::new(OpRequest::Sketch(SketchOp::SetFigure(op)))))
    }
}
