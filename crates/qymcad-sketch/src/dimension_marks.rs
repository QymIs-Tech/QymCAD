//! The dimensions of the open sketch, laid once on its sheet and both drawn and hit from that one value. The one job
//! owned here: which dimension stands where on the sheet (by the pick's layouts of a linear, a radial, an angle and an
//! arc length dimension), what its caption says, and in what colour it is drawn by what the person does with it; the
//! drawing paints exactly what the layouts lay, so a dimension is taken where it is seen.
//!
//! The "show dimensions" switch of the sketch hides a dimension as the "show constraints" switch hides a badge: off,
//! only one selected, under the pointer, in a conflict or of the geometry worked on stands. The dimension the tool in
//! hand would lay is laid too, where it will stand, as a draft the pick does not hit; a dimension
//! whose label a drag is leading stands where the drag leaves it.

use qymcad_curve2::Segment2;
use qymcad_doc::{
    AnyId, ConstraintKind, ConstraintRec, DimLabel, DimMode, DimensionKind, DimensionValue, EdgeEnd, EntityKind,
    Evaluation, Id, ItemRef, LabelStand, LinePoints, Names, RoundSize, SketchPointRec, SketchRec, ValueInput, ValueKey,
};
use qymcad_math::Length;
use qymcad_ops::{OpRequest, SketchOp, curve_distance_places};
use qymcad_phrase::{Arg, Phrase, key};
use qymcad_pick::{
    AngleDimension, AngleLines, AngleRays, AngleSides, ArcLengthDimension, ArrowHead, BadgeStanding, CaptionSize,
    CurveDistanceDimension, DimensionOf, EdgeDistanceDimension, EdgeEndAt, Hit, HitLayout, LabelBox, LayoutElement,
    LayoutId, LinearDimension, PointLineDimension, RadialDimension, ScreenSegment, ShowConstraints, Showing, SketchHit,
};
use qymcad_raster::{Anchor, Dash, DrawLayout, OverDepth, Overlay, OverlayRole, Stroke};
use qymcad_settings::Switched;
use qymcad_value::{NumberStyle, Quantity, format_value};
use qymcad_view::{ScreenPoint, ScreenVec, Sheet};

use crate::SketchPrefs;
use crate::constraint_badges::{Marked, Standings};

/// The number of the layout of the dimensions of the sketch among the layouts drawn over the view: the tool's handles
/// are 1, the badges of the constraints 2.
pub const DIMENSIONS: LayoutId = LayoutId { number: 3 };

/// The width of one character of a caption, as a share of the size of its font: 0.56, the mean advance of the digits
/// and letters of a caption measured in the interface's font at 13 px.
const CHARACTER_SHARE: f64 = 0.56;
/// The height of a caption, as a share of the size of its font: one line with its spacing.
const LINE_SHARE: f64 = 1.2;

/// Half the height a caption of `points` is lettered in, points: what a caption standing over a line is lifted by.
pub(crate) fn caption_half_height(points: f64) -> f64 {
    0.5 * LINE_SHARE * points
}

/// The width of an extension line, of a leader and of the shelf of a radius, in logical points.
const THIN: f64 = 0.7;
/// The width of the line of a linear dimension and of the arc of an arc length, in logical points.
const LINE: f64 = 1.2;
/// The width of the arc of an angle, in logical points.
const ANGLE_ARC: f64 = 1.1;
/// The width of the strokes of an arrow, of the line of a radius, of the shelf of a linear dimension and of the mark
/// of an arc length, in logical points.
const STROKE: f64 = 1.0;

/// The arrow of a linear dimension and of an arc length: its strokes run 6 points back from the tip, 2.5 to each side.
const LINEAR_ARROW: ArrowShape = ArrowShape { back: 6.0, side: 2.5 };
/// The arrow of an angle: its strokes run 5 points back along the arc and 5 along the radius, to either side.
const ANGLE_ARROW: ArrowShape = ArrowShape { back: 5.0, side: 5.0 };

/// How far the strokes of an arrow run back from its tip and out to each side, in logical points.
#[derive(Clone, Copy)]
struct ArrowShape {
    back: f64,
    side: f64,
}

/// What the dimensions of the open sketch are laid from.
#[derive(Clone, Copy)]
pub struct DimsAsk<'a> {
    /// The sketch open, its points where the last solve left them.
    pub sketch: &'a SketchRec,
    /// The numbers of every value: what a caption says.
    pub evaluation: &'a Evaluation,
    /// What the solve judged of the constraints: a dimension that argues with the others is drawn red.
    pub standings: &'a Standings,
    /// What the person does with them.
    pub marked: Marked<'a>,
    /// What the tool in hand would apply now: a dimension it lays is drawn where it will stand, a label it leads where
    /// it leads it.
    pub drafted: Option<&'a OpRequest>,
    /// How the person reads numbers: the digits a caption shows and the room it takes.
    pub numbers: NumberStyle,
    /// The names given to values: the name a caption leads with.
    pub names: &'a Names,
    /// The settings of the sketch: whether a caption leads with the name and the formula of its value.
    pub prefs: &'a SketchPrefs,
    /// Whether every dimension stands, or only those the person works on and those in a conflict
    /// ([`shown_dimensions`]).
    pub shown: ShowConstraints,
}

/// THE SWITCH OF THE DIMENSIONS SHOWN, read from the switches of the path bar as the person set it: on, every
/// dimension stands; off, only a dimension selected, under the pointer, in a conflict, or of the geometry the person
/// works on - as the switch of the badges does for constraints. Reported behaviour: the badges of the constraints could
/// be hidden from the sketch's properties, the dimensions not.
#[must_use]
pub(crate) fn shown_dimensions(switches: &qymcad_tool::PathSwitches) -> ShowConstraints {
    let lit = crate::common::path_switch(crate::common::SHOW_DIMENSIONS).ok().and_then(|switch| switches.lit(&switch));
    match lit {
        Some(qymcad_tool::Lit::Off) => ShowConstraints::ConflictsOnly,
        Some(qymcad_tool::Lit::On) | None => ShowConstraints::All,
    }
}

/// THE DIMENSIONS of the open sketch, laid on its sheet: the value the pick hits ([`HitLayout`]) and the painters
/// draw ([`DrawLayout`]).
#[derive(Clone, Debug, PartialEq)]
pub struct SketchDims {
    elements: Vec<LayoutElement>,
    marks: Vec<Overlay>,
}

impl SketchDims {
    /// Every dimension of `ask.sketch` laid on `sheet`, in the order the sketch holds them, then the draft of the tool
    /// in hand. A dimension whose points are gone, or whose curves the solver finds no places on, is not laid.
    #[must_use]
    pub fn lay(ask: &DimsAsk<'_>, sheet: &Sheet) -> SketchDims {
        let mut laid = SketchDims { elements: Vec::new(), marks: Vec::new() };
        let led = led_label(ask);
        let near = match ask.shown {
            ShowConstraints::All => std::collections::BTreeSet::new(),
            ShowConstraints::ConflictsOnly => crate::constraint_badges::near_marked(ask.sketch, &ask.marked),
        };
        for constraint in ask.sketch.constraints.iter() {
            let Some(dimension) = constraint.dimension() else { continue };
            let role = role_of(ask, constraint.id, dimension.mode);
            let plain = matches!(role, OverlayRole::Dimension | OverlayRole::DimensionDriven);
            if ask.shown == ShowConstraints::ConflictsOnly && plain && !near.contains(&constraint.id) {
                continue;
            }
            let label = led.filter(|led| led.constraint == constraint.id).map_or(dimension.label, |led| led.label);
            let key = ValueKey::Dimension(DimensionValue { sketch: ask.sketch.id, constraint: constraint.id });
            let value =
                ask.evaluation.number(&key).ok().or_else(|| dimension.value.input().number(ask.evaluation).ok());
            let leads = lead_of(ask, &key, dimension.value.input());
            let one = OneDim {
                of: DimensionOf::Record(constraint.id),
                kind: &constraint.kind,
                label,
                caption: caption(&constraint.kind, value, dimension.mode, &leads, caption_look(ask)),
                role,
            };
            laid.add(ask, sheet, &one);
        }
        if let Some(OpRequest::Sketch(SketchOp::Dimension(add))) = ask.drafted.map(OpRequest::unnamed)
            && add.sketch == ask.sketch.id
        {
            let one = OneDim {
                of: DimensionOf::Draft,
                kind: &add.kind,
                label: add.label,
                caption: caption(&add.kind, add.value.number(ask.evaluation).ok(), add.mode, &[], caption_look(ask)),
                role: plain_role(add.mode),
            };
            laid.add(ask, sheet, &one);
        }
        laid
    }

    /// One dimension laid and drawn after the others, its elements numbered on from theirs.
    fn add(&mut self, ask: &DimsAsk<'_>, sheet: &Sheet, one: &OneDim<'_>) {
        let Some(shape) = laid_shape(ask, sheet, one) else { return };
        let pen = Pen { role: one.role };
        let mut marks = Vec::new();
        let elements = match &shape {
            Laid::Linear { layout, heads } => {
                pen.line(&mut marks, layout.first_extension(), THIN);
                pen.line(&mut marks, layout.second_extension(), THIN);
                pen.line(&mut marks, layout.line(), LINE);
                for head in layout.heads() {
                    pen.arrow(&mut marks, heads.turned(head), LINEAR_ARROW);
                }
                if let Some(shelf) = layout.shelf() {
                    pen.line(&mut marks, shelf, STROKE);
                }
                pen.words(&mut marks, layout.caption(), &one.caption);
                layout.elements()
            }
            Laid::Radial(layout) => {
                pen.line(&mut marks, layout.line(), STROKE);
                if let (Some(leader), Some(shelf)) = (layout.leader(), layout.shelf()) {
                    pen.line(&mut marks, leader, THIN);
                    pen.line(&mut marks, shelf, THIN);
                }
                pen.words(&mut marks, layout.caption(), &one.caption);
                layout.elements()
            }
            Laid::Angle(layout) => {
                pen.run(&mut marks, layout.arc().to_vec(), ANGLE_ARC);
                for extension in layout.extensions() {
                    pen.line(&mut marks, *extension, THIN);
                }
                for head in layout.heads() {
                    pen.arrow(&mut marks, *head, ANGLE_ARROW);
                }
                pen.words(&mut marks, layout.caption(), &one.caption);
                layout.elements()
            }
            Laid::ArcLength(layout) => {
                for extension in layout.extensions() {
                    pen.line(&mut marks, *extension, THIN);
                }
                pen.run(&mut marks, layout.arc().to_vec(), LINE);
                for head in layout.heads() {
                    pen.arrow(&mut marks, *head, LINEAR_ARROW);
                }
                pen.run(&mut marks, layout.mark().to_vec(), STROKE);
                pen.words(&mut marks, layout.caption(), &one.caption);
                layout.elements()
            }
        };
        let from = qymcad_value::count32(self.elements.len());
        self.elements.extend(elements.iter().enumerate().map(|(index, element)| {
            let number = from.saturating_add(qymcad_value::count32(index));
            LayoutElement { id: qymcad_pick::ElementId { number }, ..element.clone() }
        }));
        self.marks.extend(marks);
    }
}

impl HitLayout for SketchDims {
    fn id(&self) -> LayoutId {
        DIMENSIONS
    }

    fn elements(&self) -> &[LayoutElement] {
        &self.elements
    }
}

impl DrawLayout for SketchDims {
    /// Every dimension as its layout lays it: its lines, arcs and arrows, then its caption over them.
    fn marks(&self) -> Vec<Overlay> {
        self.marks.clone()
    }
}

/// One dimension to lay: whose it is, what it measures, where its label stands, what its caption says and its colour.
struct OneDim<'a> {
    of: DimensionOf,
    kind: &'a ConstraintKind,
    label: DimLabel,
    caption: Caption,
    role: OverlayRole,
}

/// What a caption says, the size of its letters and the room it takes.
struct Caption {
    phrase: Phrase,
    /// The size of its letters, points.
    points: f64,
    size: CaptionSize,
}

/// A dimension laid out, by the shape of its layout.
enum Laid {
    /// A distance: between two points, from a point to a line, between edges of circles, to a curve.
    Linear {
        /// The layout.
        layout: qymcad_pick::DimensionLayout,
        /// Which way its arrows point.
        heads: Heads,
    },
    /// A radius or a diameter.
    Radial(qymcad_pick::RadialLayout),
    /// An angle.
    Angle(qymcad_pick::AngleLayout),
    /// The length of an arc.
    ArcLength(qymcad_pick::ArcLengthLayout),
}

/// Which way the arrows of a linear dimension point, as each kind drew them.
#[derive(Clone, Copy)]
enum Heads {
    /// The tips on the ends, the strokes running back past them: `>---<`.
    Inward,
    /// The tips on the ends, the strokes running back along the line: `<--->`, the distance from a point to a line.
    Outward,
}

impl Heads {
    /// The head as this way points it.
    fn turned(self, head: ArrowHead) -> ArrowHead {
        match self {
            Heads::Inward => head,
            Heads::Outward => ArrowHead { tip: head.tip, way: ScreenVec { x: -head.way.x, y: -head.way.y } },
        }
    }
}

/// The layout of one dimension on `sheet`, by what it measures; `None` where a point it stands on is gone, or for a
/// constraint that measures nothing.
fn laid_shape(ask: &DimsAsk<'_>, sheet: &Sheet, one: &OneDim<'_>) -> Option<Laid> {
    match one.kind {
        ConstraintKind::Distance { .. }
        | ConstraintKind::DistancePL { .. }
        | ConstraintKind::EdgeDistance { .. }
        | ConstraintKind::CurveDistance { .. } => linear_shape(ask, sheet, one),
        ConstraintKind::Angle { .. }
        | ConstraintKind::AngleLines { .. }
        | ConstraintKind::Diameter { .. }
        | ConstraintKind::ArcLength { .. } => round_shape(ask, sheet, one),
        ConstraintKind::Fixed { .. }
        | ConstraintKind::FixedRadius { .. }
        | ConstraintKind::Horizontal { .. }
        | ConstraintKind::Vertical { .. }
        | ConstraintKind::Orientation { .. }
        | ConstraintKind::Coincident { .. }
        | ConstraintKind::Parallel { .. }
        | ConstraintKind::Perpendicular { .. }
        | ConstraintKind::Equal { .. }
        | ConstraintKind::Collinear { .. }
        | ConstraintKind::Midpoint { .. }
        | ConstraintKind::MidpointOnArc { .. }
        | ConstraintKind::Tangent { .. }
        | ConstraintKind::CircleTangent { .. }
        | ConstraintKind::Symmetric { .. }
        | ConstraintKind::PointOnLine { .. }
        | ConstraintKind::EqualRadius { .. }
        | ConstraintKind::PointOnCircle { .. }
        | ConstraintKind::PointOnEllipse { .. }
        | ConstraintKind::PointOnCurve { .. }
        | ConstraintKind::TangentCurves { .. }
        | ConstraintKind::Concentric { .. } => None,
    }
}

/// The layout of a distance on `sheet`: between two points, from a point to a line, between edges of circles, to a
/// curve.
fn linear_shape(ask: &DimsAsk<'_>, sheet: &Sheet, one: &OneDim<'_>) -> Option<Laid> {
    let sketch = ask.sketch;
    let at = |id: Id<SketchPointRec>| sketch.point_at(id);
    let segment = |line: LinePoints| Some(Segment2 { from: at(line.start)?, to: at(line.end)? });
    let size = one.caption.size;
    let shown = Showing::Shown;
    let linear = |layout, heads| Some(Laid::Linear { layout, heads });
    if let ConstraintKind::Distance { first, second, axis } = one.kind {
        let between = Segment2 { from: at(*first)?, to: at(*second)? };
        let dimension = LinearDimension {
            layout: DIMENSIONS,
            of: one.of,
            between,
            axis: *axis,
            label: one.label,
            caption: size,
            turn: ask.prefs.dim_text,
            shown,
        };
        linear(dimension.lay(sheet), Heads::Inward)
    } else if let ConstraintKind::DistancePL { point, line, .. } = one.kind {
        let dimension = PointLineDimension {
            layout: DIMENSIONS,
            of: one.of,
            point: at(*point)?,
            line: segment(*line)?,
            label: one.label,
            caption: size,
            turn: ask.prefs.dim_text,
            shown,
        };
        linear(dimension.lay(sheet), Heads::Outward)
    } else if let ConstraintKind::EdgeDistance { first, second } = one.kind {
        let end = |end: &EdgeEnd| {
            Some(EdgeEndAt {
                centre: at(end.centre)?,
                radius: sketch.radius_about(end.centre).unwrap_or(Length::mm(0.0)),
                side: end.side,
            })
        };
        let dimension = EdgeDistanceDimension {
            layout: DIMENSIONS,
            of: one.of,
            first: end(first)?,
            second: end(second)?,
            label: one.label,
            caption: size,
            turn: ask.prefs.dim_text,
            shown,
        };
        linear(dimension.lay(sheet), Heads::Inward)
    } else if let ConstraintKind::CurveDistance { .. } = one.kind {
        let dimension = CurveDistanceDimension {
            layout: DIMENSIONS,
            of: one.of,
            places: curve_distance_places(sketch, ask.evaluation, one.kind)?,
            label: one.label,
            caption: size,
            turn: ask.prefs.dim_text,
            shown,
        };
        linear(dimension.lay(sheet), Heads::Inward)
    } else {
        None
    }
}

/// The layout of an angle, a radius or a diameter, or the length of an arc on `sheet`.
fn round_shape(ask: &DimsAsk<'_>, sheet: &Sheet, one: &OneDim<'_>) -> Option<Laid> {
    let sketch = ask.sketch;
    let at = |id: Id<SketchPointRec>| sketch.point_at(id);
    let segment = |line: LinePoints| Some(Segment2 { from: at(line.start)?, to: at(line.end)? });
    let size = one.caption.size;
    let shown = Showing::Shown;
    if let ConstraintKind::Angle { from, vertex, to } = one.kind {
        let sides = AngleSides::at_vertex(AngleRays { from: at(*from)?, vertex: at(*vertex)?, to: at(*to)? });
        let dimension =
            AngleDimension { layout: DIMENSIONS, of: one.of, sides, label: one.label, caption: size, shown };
        Some(Laid::Angle(dimension.lay(sheet)))
    } else if let ConstraintKind::AngleLines { first, second } = one.kind {
        let sides = AngleSides::of_lines(AngleLines { first: segment(*first)?, second: segment(*second)? })?;
        let dimension =
            AngleDimension { layout: DIMENSIONS, of: one.of, sides, label: one.label, caption: size, shown };
        Some(Laid::Angle(dimension.lay(sheet)))
    } else if let ConstraintKind::Diameter { centre, size: round } = one.kind {
        let dimension = RadialDimension {
            layout: DIMENSIONS,
            of: one.of,
            centre: at(*centre)?,
            radius: sketch.radius_about(*centre).unwrap_or(Length::mm(0.0)),
            size: *round,
            label: led_through_the_arc(sketch, *centre, one.label),
            caption: size,
            shown,
        };
        Some(Laid::Radial(dimension.lay(sheet)))
    } else if let ConstraintKind::ArcLength { arc } = one.kind {
        let dimension = ArcLengthDimension {
            layout: DIMENSIONS,
            of: one.of,
            centre: at(arc.centre)?,
            start: at(arc.start)?,
            end: at(arc.end)?,
            turning: arc.turning,
            label: one.label,
            caption: size,
            shown,
        };
        Some(Laid::ArcLength(dimension.lay(sheet)))
    } else {
        None
    }
}

/// THE LEADER OF A RADIUS WHOSE LABEL THE VIEW PLACES, on an arc, through the middle of the arc as it runs: left to
/// the view's own way, to the right of the centre, the leader of an arc lying below its centre ran past the arc.
/// Reported behaviour: the size on an arc is not put on the part of the arc that is seen. The curve is the one the
/// radius is read from (`SketchRec::radius_about`: the first circle or arc on the centre); a label put by hand, and the
/// radius of a whole circle, are left as they are.
fn led_through_the_arc(sketch: &SketchRec, centre: Id<SketchPointRec>, label: DimLabel) -> DimLabel {
    if label.stand != LabelStand::Default {
        return label;
    }
    let round = sketch.rounds_about(centre).next();
    let middle = round.filter(|e| matches!(e.kind, EntityKind::Arc(_))).and_then(|arc| {
        let about = sketch.points.get(centre)?.at;
        let way = sketch.curve(arc)?.half_way().point - about;
        Some(way.heading())
    });
    middle.map_or(label, |turn| DimLabel { stand: LabelStand::Toward(turn), along: label.along })
}

/// The label a drag of the tool in hand leads, and whose it is.
#[derive(Clone, Copy)]
struct LedLabel {
    constraint: Id<ConstraintRec>,
    label: DimLabel,
}

/// The label of a dimension of the open sketch the tool in hand would move now, where it would leave it.
fn led_label(ask: &DimsAsk<'_>) -> Option<LedLabel> {
    match ask.drafted.map(OpRequest::unnamed) {
        Some(OpRequest::Sketch(SketchOp::MoveLabel(moved))) if moved.sketch == ask.sketch.id => {
            Some(LedLabel { constraint: moved.constraint, label: moved.label })
        }
        Some(_) | None => None,
    }
}

/// What a caption leads its value with, as the settings ask: the name of the value, then the formula it was typed as,
/// or the mark of one ([`FORMULA_MARK`]) while the formula is not shown; a bare number typed says nothing the value
/// does not, so it leads with none (`dim_caption`).
fn lead_of(ask: &DimsAsk<'_>, key: &ValueKey, input: &ValueInput) -> Vec<String> {
    let mut lead = Vec::new();
    if ask.prefs.dim_name == Switched::On
        && let Some(name) = ask.names.name_of(key)
    {
        lead.push(name.as_str().to_owned());
    }
    if let ValueInput::Formula(formula) = input
        && !input.is_plain_number()
    {
        match ask.prefs.dim_formula {
            Switched::On => lead.push(formula.text().trim().to_owned()),
            // the formula not shown, its mark is: a dimension a formula or a driver sets reads apart from one typed
            Switched::Off => lead.push(FORMULA_MARK.to_owned()),
        }
    }
    lead
}

/// The mark a caption leads with where a formula sets the value and the formula is not shown (`fx = 30`): ASCII, as a
/// sign of the interface must be. Reported behaviour: a
/// dimension a driver set looked no different from one typed.
const FORMULA_MARK: &str = "fx";

/// THE CAPTION OF A DIMENSION: its value as the sheet shows it, through the one display of a number (a length in the
/// millimetres, an angle with the degree sign, both with the person's decimals), a radius led by R and a diameter by
/// the diameter sign, a gap between edges by T; led by each of `lead` and an equals sign (`w = 2*15 = 30`); a reference
/// in brackets. The words are the catalogue's; the room is measured from the count of the characters the caption has,
/// at the size of its letters (the size the settings give the labels), a constant per character as the released drawing
/// measured it.
fn caption(kind: &ConstraintKind, value: Option<f64>, mode: DimMode, lead: &[String], look: CaptionLook) -> Caption {
    let CaptionLook { numbers, points } = look;
    let shown = value.unwrap_or(0.0).abs();
    let says = |said, quantity, signs| Says { said, quantity, signs };
    let Says { said, quantity, signs } = if let ConstraintKind::Diameter { size, .. } = kind {
        match size {
            RoundSize::Radius => says(key!("sk-dim-caption-radius"), Quantity::Length, 1),
            RoundSize::Diameter => says(key!("sk-dim-caption-diameter"), Quantity::Length, 1),
        }
    } else {
        match kind.dimension_kind() {
            Some(DimensionKind::Angle | DimensionKind::AngleLines) => {
                says(key!("sk-dim-caption-angle"), Quantity::Angle, 1)
            }
            Some(DimensionKind::EdgeDistance) => says(key!("sk-dim-caption-edge"), Quantity::Length, 2),
            Some(
                DimensionKind::Distance
                | DimensionKind::Diameter
                | DimensionKind::DistancePL
                | DimensionKind::CurveDistance
                | DimensionKind::ArcLength,
            )
            | None => says(key!("sk-dim-caption-length"), Quantity::Length, 0),
        }
    };
    let digits = format_value(&numbers, quantity, shown).map_or(0, |number| number.digits.chars().count());
    let number = match quantity {
        Quantity::Angle => Arg::Angle(shown),
        Quantity::Length
        | Quantity::Count
        | Quantity::Ratio
        | Quantity::Share
        | Quantity::Scale
        | Quantity::Feed
        | Quantity::Turns
        | Quantity::Time
        | Quantity::Plain => Arg::length_digits(shown),
    };
    let mut value = Phrase::new(said).with("value", number);
    let mut characters = digits + signs;
    for led in lead.iter().rev() {
        characters += led.chars().count() + EQUALS;
        value = Phrase::new(key!("sk-dim-caption-led"))
            .with("lead", Arg::Text(led.clone()))
            .with("caption", Arg::Phrase(Box::new(value)));
    }
    let phrase = match mode {
        DimMode::Driving => value,
        DimMode::Driven => {
            characters += BRACKETS;
            Phrase::new(key!("sk-dim-caption-reference")).with("caption", Arg::Phrase(Box::new(value)))
        }
    };
    let width = qymcad_value::real(characters) * CHARACTER_SHARE * points;
    Caption { phrase, points, size: CaptionSize { width, height: LINE_SHARE * points } }
}

/// How a caption is lettered: the digits its number is shown with, and the size of its letters, points.
#[derive(Clone, Copy)]
struct CaptionLook {
    numbers: NumberStyle,
    points: f64,
}

/// How the captions of `ask` are lettered: the person's digits and the size the settings give the labels.
fn caption_look(ask: &DimsAsk<'_>) -> CaptionLook {
    CaptionLook { numbers: ask.numbers, points: ask.prefs.dim_font }
}

/// The two brackets a reference is said in, counted as characters of its caption.
const BRACKETS: usize = 2;

/// The equals sign and the two spaces about it a lead of a caption stands before its value with.
const EQUALS: usize = 3;

/// The words a caption is said by, the digits its number is shown with and how many signs stand beside the number.
struct Says {
    said: qymcad_phrase::Key,
    quantity: Quantity,
    signs: usize,
}

/// The colour of a dimension of the sketch: selected, else under the pointer, else grey for a reference, else red
/// where it argues with the others, else the colour of a dimension.
fn role_of(ask: &DimsAsk<'_>, constraint: Id<ConstraintRec>, mode: DimMode) -> OverlayRole {
    let item = ItemRef::Record(AnyId::Constraint(constraint));
    let under = matches!(
        ask.marked.hover.hit,
        Some(Hit::Sketch { sketch, hit: SketchHit::Dimension(id) }) if sketch == ask.sketch.id && id == constraint
    ) || ask.marked.listed(constraint);
    if ask.marked.picked.iter().any(|p| p.item == item && p.sub.is_none()) {
        OverlayRole::Selected
    } else if under {
        OverlayRole::DimensionUnderPointer
    } else if mode == DimMode::Driven {
        OverlayRole::DimensionDriven
    } else if ask.standings.standing(constraint) == BadgeStanding::Conflict {
        OverlayRole::DimensionArguing
    } else {
        OverlayRole::Dimension
    }
}

/// The colour of a dimension nothing is done with: grey for a reference, the colour of a dimension else.
fn plain_role(mode: DimMode) -> OverlayRole {
    match mode {
        DimMode::Driving => OverlayRole::Dimension,
        DimMode::Driven => OverlayRole::DimensionDriven,
    }
}

/// What the marks of one dimension are drawn in.
#[derive(Clone, Copy)]
struct Pen {
    role: OverlayRole,
}

impl Pen {
    /// A run of straight pieces through `points`, `width` points wide.
    fn run(self, marks: &mut Vec<Overlay>, points: Vec<ScreenPoint>, width: f64) {
        let stroke = Stroke { width, dash: Dash::Solid, depth: OverDepth::OnTop };
        marks.push(Overlay::ScreenLines { points, role: self.role, stroke });
    }

    /// A straight piece.
    fn line(self, marks: &mut Vec<Overlay>, piece: ScreenSegment, width: f64) {
        self.run(marks, vec![piece.from, piece.to], width);
    }

    /// The two strokes of an arrow, back from its tip against the way it points and out to either side.
    fn arrow(self, marks: &mut Vec<Overlay>, head: ArrowHead, shape: ArrowShape) {
        let ArrowHead { tip, way } = head;
        let side = ScreenVec { x: -way.y, y: way.x };
        for out in [shape.side, -shape.side] {
            let end =
                tip.moved(ScreenVec { x: side.x * out - way.x * shape.back, y: side.y * out - way.y * shape.back });
            self.line(marks, ScreenSegment { from: tip, to: end }, STROKE);
        }
    }

    /// The caption, centred in its box and turned as the box is.
    fn words(self, marks: &mut Vec<Overlay>, place: LabelBox, caption: &Caption) {
        marks.push(Overlay::Text {
            at: Anchor::Screen(place.centre),
            phrase: caption.phrase.clone(),
            role: self.role,
            turn: place.turn,
            lettered: qymcad_raster::Lettered::Caption { points: caption.points },
        });
    }
}

#[cfg(test)]
mod tests;
