//! The dimension tool: a length on a line, a distance between two points, from a point to a line, between two
//! parallel lines or from a line to an axis, the size of a circle, an arc or an ellipse picked alone, the least
//! distance to a curve; and, by its mode, the length of an arc or the gap between the edges of two circles. A grey
//! edge of a body takes the same measures, projected in the same step, and two grey edges the distance between them,
//! both projected in that step ([`super::edge`]). A click on empty sheet puts
//! the label, and by where it is put a distance measures level, upright or along the line. The value offered is what
//! the sketch measures, so Enter with nothing typed lays the dimension as it stands; a dimension that repeats one held
//! is laid as a reference. A double click on any dimension reopens this tool on it, whatever tool laid it, and sets
//! its value. The arc length and the edge distance have rows of their own, which take this tool preset to their mode.

use qymcad_doc::{DimensionKind, EntityKind, Refusal};
use qymcad_math::{Point2, Point3, tol};
use qymcad_ops::EdgeRef;
use qymcad_phrase::{Key, Phrase, key};
use qymcad_pick::{EmptyPlace, Hit, SheetAxis, SketchHit, SketchKind, WantKind, Wants};
use qymcad_raster::OverlayList;
use qymcad_tool::ChoicesLook;
use qymcad_tool::{
    After, AfterApply, Aim, Back, BoxCell, BoxKeyboard, BoxLayout, BoxOption, BoxPlace, ChoiceKey, Condition, Derived,
    Draft, Editing, EditingKind, Ends, FactKey, FieldCase, FieldKey, FieldSpec, FixtureCase, Flow, Follow, HitAnswer,
    Lit, Made, ModeCase, ModeGroup, ModeIs, ModeKey, ModeOutcome, Moved, Need, Pick, PressAnswer, PressKey,
    PreviewKind, RefusalKind, Remember, ReopenTarget, Reopens, Reset, SheetPoint, Shown, SketchReopen, SlotKey,
    SlotPut, SlotSpec, SlotValue, SwitchCase, SwitchIs, SwitchKey, Takes, TakesBefore, Tool, ToolContract, ToolRead,
    ToolSpec, ToolStart, ToolState, Wanted, WrongAim, usual,
};

use super::edge::{self, OnEdge};
use super::gap::GapEdges;
use super::geometry;
use super::made::{self, MadePick, MadePoints, OnMadePoints};
use super::picked::{TwoPicks, alone, arc_length, between, edge_distance, edge_end};
use super::shared::{Held, Sheet, Straight, StraightOf, builtin, edge_of};
use super::sign::{RoundSign, held_round, reopened_dimension};
use super::steps::{self, Standing};
use super::value::{
    Laid, Measuring, ValueKeys, after_label, as_a_dimension, dimension_draft, edited, measured_default, new_only,
    offered, put_into, read_reference, reference_switch, value_field,
};
use crate::commands::head;
use crate::common::{
    BUDGET, Counted, EmptySheet, fixture, named, pick_not_taken, place_in, pointer_on_sheet, sheet_wants,
    sketch_or_value, start_in_sketch, tool_id,
};
use crate::names::{DIM_MODE, DimChoice, SketchTool};
use qymcad_tool::FrameHooks;
use qymcad_tool::kit::KitFault;
use qymcad_tool::kit::choice;

mod tool;
pub(super) use tool::dim;
use tool::{Suits, point_place};

/// The reach of a guide, an axis of the sheet, logical points of the screen (6 at the normal precision).
const ON_A_GUIDE: f64 = 6.0;

/// The names of the dimension tool's spec.
struct Names {
    first: SlotKey,
    second: SlotKey,
    place: SlotKey,
    /// The fact the click that put the label sets: the label stops following the pointer and the value shows.
    put: FactKey,
    value: FieldKey,
    reference: SwitchKey,
    measures: ModeKey,
    distance: ChoiceKey,
    arc_length: ChoiceKey,
    edge_distance: ChoiceKey,
}

impl Names {
    fn new() -> Result<Names, KitFault> {
        Ok(Names {
            first: named("first", SlotKey::new)?,
            second: named("second", SlotKey::new)?,
            place: named("place", SlotKey::new)?,
            put: named("label-put", FactKey::new)?,
            value: named("value", FieldKey::new)?,
            reference: named("reference", SwitchKey::new)?,
            measures: named(DIM_MODE, ModeKey::new)?,
            distance: named(DimChoice::Distance.code(), ChoiceKey::new)?,
            arc_length: named(DimChoice::ArcLength.code(), ChoiceKey::new)?,
            edge_distance: named(DimChoice::EdgeDistance.code(), ChoiceKey::new)?,
        })
    }
}

/// What the dimension tool measures, by its mode.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Measures {
    /// A length, a distance or a size, by the picks.
    Distance,
    /// The length of an arc.
    ArcLength,
    /// The gap between the edges of two circles, or from a point to an edge.
    EdgeDistance,
}

/// A pick of the dimension tool: something of the sketch, a quadrant of a circle or an arc or the middle of a line
/// where a point is made, or a grey edge of a body.
#[derive(Clone)]
enum DimPick {
    /// A point, a curve or an axis of the sketch.
    Sheet(Held),
    /// An edge of a body.
    Edge(EdgeRef),
    /// A quadrant of a circle or an arc, or the middle of a line: a point made there in the step that lays the
    /// dimension.
    Made(MadePick),
}

/// The middle of a line picked: the point the sketch holds there already ([`super::middles::middle_point`]), else a
/// point made there in the dimension's step.
fn middle_pick(sheet: Sheet<'_>, value: &SlotValue) -> Option<DimPick> {
    let line = made::middle_line(value)?;
    let EntityKind::Line(of) = sheet.rec().entities.get(line)?.kind else { return None };
    Some(match super::middles::middle_point(sheet, of)? {
        super::middles::MiddlePoint::Held(point) => DimPick::Sheet(Held::Point(point)),
        super::middles::MiddlePoint::Laid(laid) => DimPick::Made(MadePick::middle(&laid)),
    })
}

/// What a value of a slot is to the dimension tool. A quadrant of an ellipse is the ellipse: the released program
/// laid a point on the quadrants of circles and arcs only. The middle of a line is a point made there, as a quadrant
/// is: the dimension stands on the middle, not on the foot of the line; a line clicked at its middle alone is still
/// its length ([`DimPick::whole`]).
fn dim_pick(sheet: Sheet<'_>, value: &SlotValue) -> Option<DimPick> {
    if let Some(edge) = edge_of(value) {
        return Some(DimPick::Edge(edge));
    }
    if let Some(quadrant) = made::round_quadrant(sheet, value) {
        return Some(DimPick::Made(quadrant));
    }
    if let Some(middle) = middle_pick(sheet, value) {
        return Some(middle);
    }
    match made::quadrant_curve(value).or_else(|| made::middle_line(value)) {
        Some(curve) => sheet.curve(curve).map(DimPick::Sheet),
        None => sheet.held(value).map(DimPick::Sheet),
    }
}

impl DimPick {
    /// The pick with a point to be made taken as its curve: a quadrant as its circle or arc, a middle as its line.
    fn whole(self, sheet: Sheet<'_>) -> Option<DimPick> {
        match self {
            DimPick::Made(pick) => sheet.curve(pick.curve()).map(DimPick::Sheet),
            other @ (DimPick::Sheet(_) | DimPick::Edge(_)) => Some(other),
        }
    }

    /// Whether the pick is a drawn line.
    fn drawn_line(&self) -> bool {
        matches!(self, DimPick::Sheet(Held::Straight(Straight { of: StraightOf::Drawn, .. })))
    }
}

/// THE PICKS AS THE RELEASED TOOL READ THEM: a quadrant is a point made there only for a distance of the sketch's own
/// geometry (`resolve_dim_ref`, the quadrant before the curve); for the arc length, the edge distance, with a body edge,
/// and as the second pick of a line - which the released tool switched only on a point, an axis or a curve
/// (`dim_click_inner`) - it is the circle or the arc itself.
fn settled(sheet: Sheet<'_>, measures: Measures, picks: [Option<DimPick>; 2]) -> [Option<DimPick>; 2] {
    let [first, second] = picks;
    let edge = matches!(first, Some(DimPick::Edge(_))) || matches!(second, Some(DimPick::Edge(_)));
    let after_line = first.as_ref().is_some_and(DimPick::drawn_line);
    // a line picked at its middle alone is its length: the point at its middle is made for a distance from it only
    let middle_alone = second.is_none() && matches!(&first, Some(DimPick::Made(pick)) if pick.is_middle());
    let whole_first = measures != Measures::Distance || edge || middle_alone;
    let whole_second = whole_first || after_line;
    [
        first.and_then(|pick| if whole_first { pick.whole(sheet) } else { Some(pick) }),
        second.and_then(|pick| if whole_second { pick.whole(sheet) } else { Some(pick) }),
    ]
}

/// What a pick of the sketch is to the dimension: a quadrant or a middle the point made there, read by its stand-in in
/// `made`;
/// `None` for an edge.
fn held_in(made: &mut MadePoints, pick: &DimPick) -> Option<Held> {
    match pick {
        DimPick::Sheet(held) => Some(*held),
        DimPick::Made(pick) => Some(made.point(*pick)),
        DimPick::Edge(_) => None,
    }
}

/// A dimension the picks make: on the sketch's own geometry, on points made for it at quadrants and middles, or on a
/// body edge.
enum Laying {
    /// On the sketch's own geometry.
    Sheet(Laid),
    /// On points the same step makes at quadrants of circles or arcs and middles of lines, and the sketch's own geometry.
    Made(OnMadePoints),
    /// On a body edge.
    Edge(OnEdge),
}

/// The dimension tool.
pub(super) struct DimTool {
    spec: ToolSpec,
    names: Names,
    sign: RoundSign,
    gap: GapEdges,
}

/// What a pick slot of the dimension tool takes: a point, a curve or an axis of the sketch, or an edge of a body.
fn pick_wants() -> Wants {
    // the middle of a line wanted, so a click there names its line ([`made::middle_line`]): unwanted, the snap to it
    // gave a bare place of the sheet, and the label of the first line was put there
    let kinds = [SketchKind::Point, SketchKind::Quadrant, SketchKind::Curve, SketchKind::Midpoint, SketchKind::Axis];
    let mut wants = sheet_wants(&kinds, EmptySheet::Refused);
    wants.kinds.push(WantKind::Edge);
    wants
}

/// The box of a dimension with the switch of the edges of a gap after its value, in the row of the value, as the
/// released row laid "edge <->" after the unit.
fn with_edges(mut layout: BoxLayout, edges: &SwitchKey) -> BoxLayout {
    if let Some(row) = layout.sections.first_mut().and_then(|section| section.rows.first_mut()) {
        row.cells.push(BoxCell::Option(BoxOption::Switch(edges.clone())));
    }
    layout
}

impl DimTool {
    /// The tool and its contract.
    pub(super) fn new() -> Result<DimTool, KitFault> {
        let names = Names::new()?;
        let sign = RoundSign::new()?;
        let gap = GapEdges::new()?;
        let not_arc = Condition::Not(Box::new(Condition::Mode(ModeIs {
            group: names.measures.clone(),
            choice: names.arc_length.clone(),
        })));
        let spec = ToolSpec {
            id: tool_id(SketchTool::Dim)?,
            head: head(SketchTool::Dim)?,
            flow: Flow::Command,
            modes: vec![
                ModeGroup {
                    look: ChoicesLook::ByCount,
                    key: names.measures.clone(),
                    caption: None,
                    choices: vec![
                        choice(&names.distance, builtin(key!("tool-dim"))),
                        choice(&names.arc_length, builtin(key!("sk-arc-length-dim"))),
                        choice(&names.edge_distance, builtin(key!("sk-tangent-dim"))),
                    ],
                    default: names.distance.clone(),
                    shown: new_only(),
                },
                sign.group(Shown::When(Condition::Fact(sign.round().clone()))),
            ],
            switches: vec![reference_switch(names.reference.clone()), gap.spec()],
            presses: Vec::new(),
            slots: vec![
                SlotSpec {
                    key: names.first.clone(),
                    ask: builtin(key!("sk-dim-pick-hint")),
                    readout: builtin(key!("opt-selected-n")),
                    wants: pick_wants(),
                    rows: Vec::new(),
                    takes: Takes::One,
                    need: Need::Required,
                    before: TakesBefore::FromSelection,
                    reset: Reset::Never,
                    shown: new_only(),
                    picks: Shown::Always,
                },
                SlotSpec {
                    key: names.second.clone(),
                    ask: builtin(key!("sk-need-second")),
                    readout: builtin(key!("opt-selected-n")),
                    wants: pick_wants(),
                    rows: Vec::new(),
                    takes: Takes::One,
                    need: Need::Optional,
                    before: TakesBefore::FromSelection,
                    reset: Reset::Never,
                    shown: Shown::When(Condition::All(vec![
                        Condition::Editing(EditingKind::New),
                        Condition::Filled(names.first.clone()),
                        not_arc,
                    ])),
                    picks: Shown::Always,
                },
                SlotSpec {
                    key: names.place.clone(),
                    ask: builtin(key!("sk-dim-placed")),
                    readout: builtin(key!("opt-selected-n")),
                    wants: sheet_wants(&[], EmptySheet::Taken),
                    rows: Vec::new(),
                    takes: Takes::One,
                    need: Need::Optional,
                    before: TakesBefore::Never,
                    reset: Reset::Never,
                    shown: Shown::When(Condition::All(vec![
                        Condition::Editing(EditingKind::New),
                        Condition::Filled(names.first.clone()),
                    ])),
                    picks: Shown::Always,
                },
            ],
            fields: vec![FieldSpec {
                shown: after_label(&names.put),
                ..value_field(names.value.clone(), DimensionKind::Distance, names.place.clone())
            }],
            handles: Vec::new(),
            ends: Ends::ByBox,
            after_apply: AfterApply::Fresh,
            product: sketch_or_value()?,
            reopens: vec![Reopens::SketchItem(SketchReopen::Dimension)],
            remembers: Remember::Nothing,
            // beside the label put; a dimension reopened stands it by the label's own place on the sheet
            box_place: BoxPlace::BySlot(names.place.clone()),
            // the dimension laid in the pending revision while its value is typed, the geometry following it, the
            // head kept until Enter
            preview: PreviewKind::Gesture,
            // the value led by the sign of a round dimension reopened, by its caption otherwise
            layout: with_edges(sign.layout(&names.value, &names.reference), gap.switch()),
        };
        Ok(DimTool { spec, names, sign, gap })
    }

    /// THE AXIS OF THE SHEET AS THE SECOND PICK: a click within the reach of a guide (6 px) of an axis, the first pick
    /// taken and the second still wanted, is that axis, though the view gave the place of the sheet the click snapped
    /// to (a place is wanted for the label, and the snap to an axis gives a bare place). The released tool took the
    /// axis within 6 px as the second element of a distance - a point or a line from the axis.
    fn axis_pick(&self, state: &ToolState, pick: &Pick, read: &ToolRead<'_>) -> Pick {
        let wants_second = self.spec.slot(&self.names.second).is_some_and(|slot| slot.shown.holds(state))
            && state.values(&self.names.second).is_empty()
            && !state.facts.contains(&self.names.put);
        let (Hit::Place { place: EmptyPlace::Sheet { sketch, at: _ } }, Some(here), true) =
            (pick.on, pointer_on_sheet(pick.at), wants_second)
        else {
            return *pick;
        };
        if read.sketch != Some(sketch) {
            return *pick;
        }
        let within = pick.grab.on_screen(ON_A_GUIDE);
        let off_x = here.y.abs();
        let off_y = here.x.abs();
        let axis = match (off_x <= within, off_y <= within) {
            (true, true) if off_y < off_x => SheetAxis::Y,
            (true, _) => SheetAxis::X,
            (false, true) => SheetAxis::Y,
            (false, false) => return *pick,
        };
        Pick { on: Hit::Sketch { sketch, hit: SketchHit::Axis(axis) }, ..*pick }
    }

    /// What the released tool said of the picks it held, in place of the hint of its take (`dim_click_inner`): the
    /// dimension placed once its label is put, the label to put once two picks make it, else what the first pick is.
    fn step_words(&self, state: &ToolState, read: &ToolRead<'_>, standing: Standing) -> Option<Key> {
        if state.editing != Editing::New {
            return None;
        }
        if self.spec.field(&self.names.value).is_some_and(|field| field.shown.holds(state)) {
            return Some(key!("sk-dim-placed"));
        }
        if !state.values(&self.names.second).is_empty() {
            return Some(steps::between(standing));
        }
        match dim_pick(Sheet::open(read)?, state.values(&self.names.first).first()?)? {
            DimPick::Sheet(held) => Some(held.first_pick_words()),
            DimPick::Edge(_) | DimPick::Made(_) => None,
        }
    }

    /// The released words of a dimension that argued (`dim_click_inner`): a line's length, one between two things.
    fn conflict_words(&self, state: &ToolState, read: &ToolRead<'_>) -> Option<Key> {
        let two = !state.values(&self.names.second).is_empty();
        let first = dim_pick(Sheet::open(read)?, state.values(&self.names.first).first()?)?;
        let line = matches!(first, DimPick::Sheet(Held::Straight(Straight { line: _, of: StraightOf::Drawn })));
        (two || line).then(|| if two { key!("sk-dim-conflict") } else { key!("sk-length-conflict") })
    }

    /// The label put at the pointer as it stands, unsnapped: the place of a dimension whose first pick is taken and
    /// which is laid new; `None` before the first pick, off the sheet, or while a dimension is edited.
    fn placed(&self, state: &ToolState, at: &Pick, read: &ToolRead<'_>) -> Option<SlotPut> {
        let shown = self.spec.slot(&self.names.place).is_some_and(|slot| slot.shown.holds(state));
        let sketch = read.sketch.filter(|_| shown)?;
        let at = pointer_on_sheet(at.at)?;
        let value = SlotValue::Sheet(SheetPoint { sketch, at, on: None });
        Some(SlotPut { slot: self.names.place.clone(), value })
    }

    /// What the tool's mode says it measures.
    fn measures(&self, state: &ToolState) -> Measures {
        let choice = state.choice(&self.names.measures);
        if choice == Some(&self.names.arc_length) {
            Measures::ArcLength
        } else if choice == Some(&self.names.edge_distance) {
            Measures::EdgeDistance
        } else {
            Measures::Distance
        }
    }

    /// The keys a draft is made by: the size the sign of a round dimension reopened shows among them.
    fn keys(&self, state: &ToolState) -> ValueKeys<'_> {
        let round = self.sign.size(state);
        ValueKeys {
            spec: &self.spec,
            value: &self.names.value,
            reference: &self.names.reference,
            round,
            gap: Some(&self.gap),
        }
    }

    /// The dimension the picks make, or what it still waits for.
    fn laid(&self, state: &ToolState, read: &ToolRead<'_>) -> Result<Laying, Wanted> {
        let waits_first = || Wanted::Slot(self.names.first.clone());
        let waits_second = || Wanted::Slot(self.names.second.clone());
        let sheet = Sheet::open(read).ok_or_else(waits_first)?;
        let pick = |slot: &SlotKey| state.values(slot).first().and_then(|v| dim_pick(sheet, v));
        let measures = self.measures(state);
        let [first, second] = settled(sheet, measures, [pick(&self.names.first), pick(&self.names.second)]);
        let first = first.ok_or_else(waits_first)?;
        let place = place_in(state, &self.names.place);
        let on_edge = |edge: EdgeRef, measure: Option<_>| {
            measure.map(|measure| Laying::Edge(OnEdge { edge, measure, place })).ok_or_else(waits_second)
        };
        let curve = |edge: &EdgeRef| edge::laid_curve(read, sheet, edge);
        match (first, second) {
            (DimPick::Edge(edge), None) => {
                let measure = edge::alone(curve(&edge).as_ref(), measures, place);
                on_edge(edge, measure)
            }
            (DimPick::Edge(edge), Some(DimPick::Sheet(other))) | (DimPick::Sheet(other), Some(DimPick::Edge(edge))) => {
                let measure = edge::with(other, curve(&edge).as_ref(), measures);
                on_edge(edge, measure)
            }
            (DimPick::Edge(edge), Some(DimPick::Edge(second))) => {
                let measure = edge::between_edges(edge::TwoEdges { first: &edge, second: &second }, measures);
                on_edge(edge, measure)
            }
            // a point made with an edge is its curve ([`settled`])
            (DimPick::Edge(_), Some(DimPick::Made(_))) | (DimPick::Made(_), Some(DimPick::Edge(_))) => {
                Err(waits_second())
            }
            (first @ (DimPick::Sheet(_) | DimPick::Made(_)), second) => {
                let mut made = MadePoints::default();
                let first = held_in(&mut made, &first).ok_or_else(waits_first)?;
                let second = second.and_then(|pick| held_in(&mut made, &pick));
                let sheet = made.on(sheet);
                let kind = match measures {
                    Measures::ArcLength => arc_length(first).ok_or_else(waits_first)?,
                    Measures::EdgeDistance => {
                        edge_distance(TwoPicks { first, second: second.ok_or_else(waits_second)? })
                            .ok_or_else(waits_second)?
                    }
                    Measures::Distance => match second {
                        Some(second) => between(sheet, TwoPicks { first, second }, place).ok_or_else(waits_second)?,
                        None => alone(sheet, first, place).ok_or_else(waits_second)?,
                    },
                };
                let laid = Laid { kind, place };
                Ok(if made.is_empty() { Laying::Sheet(laid) } else { Laying::Made(OnMadePoints { laid, made }) })
            }
        }
    }

    /// Whether a pick for a slot of the picks can make a dimension of the mode, with the other pick held.
    fn suits(&self, state: &ToolState, read: &ToolRead<'_>, answer: &HitAnswer) -> Suits {
        let Some(sheet) = Sheet::open(read) else { return Suits::Yes };
        let measures = self.measures(state);
        if let Some(value) = put_into(answer, &self.names.first) {
            return first_suits(read, sheet, measures, value);
        }
        let Some(value) = put_into(answer, &self.names.second) else { return Suits::Yes };
        let first = state.values(&self.names.first).first();
        // the curve the dimension measures, picked again while it is placed, is no second pick: it is where the label
        // goes, and so is a quadrant of it (the released tool switched a circle's size to a distance of nought to the
        // point it made on its own quadrant)
        if picks_its_curve(first, value) {
            return Suits::Ignored;
        }
        let held_first = first.and_then(|v| dim_pick(sheet, v));
        // ONE POINT GIVEN TWICE IS NO PAIR: a point clicked again, or a point standing where the first stands, is no
        // second thing to measure from - laid, it was a dimension of nought. Reported behaviour: two clicks on one
        // point laid a reference dimension of 0, and the sketch misbehaved after it.
        if same_point(sheet, held_first.as_ref(), value) {
            return Suits::Nothing;
        }
        let Some(held_first) = held_first else { return Suits::Yes };
        pair_suits(read, sheet, measures, held_first, value)
    }
}

/// Whether the first pick can make a dimension of the mode alone.
fn first_suits(read: &ToolRead<'_>, sheet: Sheet<'_>, measures: Measures, value: &SlotValue) -> Suits {
    let [first, _] = settled(sheet, measures, [dim_pick(sheet, value), None]);
    let fits = match first {
        Some(DimPick::Edge(edge)) => match measures {
            Measures::Distance => true,
            Measures::ArcLength => edge::alone(edge::laid_curve(read, sheet, &edge).as_ref(), measures, None).is_some(),
            Measures::EdgeDistance => edge::laid_curve(read, sheet, &edge).as_ref().is_none_or(geometry::edge_round),
        },
        Some(DimPick::Sheet(first)) => match measures {
            Measures::ArcLength => arc_length(first).is_some(),
            Measures::EdgeDistance => edge_end(first).is_some(),
            Measures::Distance => true,
        },
        Some(DimPick::Made(_)) => true,
        None => false,
    };
    if fits { Suits::Yes } else { Suits::No }
}

/// Whether the second pick is the curve the first picked, or a quadrant of it.
fn picks_its_curve(first: Option<&SlotValue>, value: &SlotValue) -> bool {
    let first_curve = first.and_then(made::curve_of_pick);
    first_curve.is_some() && made::curve_of_pick(value).or_else(|| made::quadrant_curve(value)) == first_curve
}

/// Whether the second pick is a point standing where the first point stands.
fn same_point(sheet: Sheet<'_>, first: Option<&DimPick>, value: &SlotValue) -> bool {
    let Some(first) = first.and_then(|first| point_place(sheet, first)) else { return false };
    let Some(second) = dim_pick(sheet, value).and_then(|second| point_place(sheet, &second)) else { return false };
    first.distance(second) <= tol::SKETCH_RESIDUAL.mm
}

/// Whether the second pick makes a dimension of the mode with the first.
fn pair_suits(read: &ToolRead<'_>, sheet: Sheet<'_>, measures: Measures, first: DimPick, value: &SlotValue) -> Suits {
    let [Some(first), Some(second)] = settled(sheet, measures, [Some(first), dim_pick(sheet, value)]) else {
        return Suits::No;
    };
    match (first, second) {
        // two edges are measured between, both projected in the one step; the same edge twice is not
        (DimPick::Edge(first), DimPick::Edge(second)) => {
            let two = edge::TwoEdges { first: &first, second: &second };
            if edge::between_edges(two, measures).is_some() { Suits::Yes } else { Suits::No }
        }
        (DimPick::Edge(edge), DimPick::Sheet(other)) | (DimPick::Sheet(other), DimPick::Edge(edge)) => {
            if edge::with(other, edge::laid_curve(read, sheet, &edge).as_ref(), measures).is_some() {
                Suits::Yes
            } else {
                Suits::No
            }
        }
        // a point made with an edge is its curve ([`settled`])
        (DimPick::Edge(_), DimPick::Made(_)) | (DimPick::Made(_), DimPick::Edge(_)) => Suits::No,
        (first @ (DimPick::Sheet(_) | DimPick::Made(_)), second @ (DimPick::Sheet(_) | DimPick::Made(_))) => {
            let mut made = MadePoints::default();
            let (Some(first), Some(second)) = (held_in(&mut made, &first), held_in(&mut made, &second)) else {
                return Suits::No;
            };
            let sheet = made.on(sheet);
            match measures {
                Measures::EdgeDistance if edge_distance(TwoPicks { first, second }).is_none() => Suits::No,
                // a second line that is not parallel to the first does not turn the length into a distance:
                // the click is taken for nothing, as placing the label near the edge of a shape must not
                // switch it
                Measures::Distance if between(sheet, TwoPicks { first, second }, None).is_none() => Suits::Ignored,
                Measures::Distance | Measures::EdgeDistance | Measures::ArcLength => Suits::Yes,
            }
        }
    }
}
