//! The pattern of components: copies of a part along one to three directions (pitch, copies) or about an axis (a
//! datum axis picked, a straight edge or a round edge or face of a part picked, or the X, Y or Z axis through the
//! origin of the assembly; count, angle), one node of the timeline, reopened from the tree. The one job owned here:
//! the pattern tool, its spec, hooks and contract.
//!
//! An axis picked on an edge or a face is written as that edge or face of the body it was picked on
//! ([`CompPatternAxis::Body`]), read on the body as built at every rebuild: the pattern follows a datum axis, an edge
//! and a face alike.

use qymcad_doc::{
    AnyId, ArrayDirection, Axis3, AxisOnBody, BodyAxis, CompPatternAxis, CompPatternField, CompPatternLayout,
    CompPatternRec, CompPatternValue, CompRow, CompRows, CopiesMade, FeatureCode, FeatureKind, Id, Refusal, TopoRef,
    Value, ValueKey, display_name,
};
use qymcad_math::{Point3, Unit3};
use qymcad_ops::{AssemblyOp, CompPatternSpec, OpRequest};
use qymcad_phrase::{Key, MessageKey, key};
use qymcad_pick::{AxisRef, WantKind};
use qymcad_select::SubRef;
use qymcad_tool::ChoicesLook;
use qymcad_tool::{
    After, AfterApply, Aim, BoxCell, BoxLayout, BoxOption, BoxPlace, BoxRow, ChoiceKey, Condition, Derived, Editing,
    Ends, FieldAnchor, FieldCase, FieldDefault, FieldKey, FieldSpec, FieldValue, Flow, HitAnswer, IconId, Lit, Made,
    ModeCase, ModeGroup, ModeIs, ModeKey, ModeOutcome, NameReach, Naming, Need, OpField, OpKind, Opens, Outcome,
    PatternDirection, Pick, PressAnswer, PressKey, PreviewKind, Product, ProductKind, Remember, ReopenTarget, Reopens,
    RowKind, Shown, SlotFill, SlotKey, SlotValue, SwitchCase, SwitchIs, SwitchKey, SwitchSpec, ToolRead, ToolSpec,
    ToolState, Wanted, pattern_directions, usual,
};

use super::kit::{
    Basis, Built, Counts, FIRST_TOP, Follows, Held, ONE, Recipe, SlotDraft, axis_line, choice, choices, chosen,
    component_of, contract, elsewhere, head, hidden_skipped, key_of, no_press, nothing_derived, one_tool, parts,
    put_down, refused, row_value, slot, values_only, when_on,
};
use crate::common::{KitFault, ToolGroup, bench, builtin, tool_id};

/// The pattern of components; the linear and circular rows take it with [`LAYOUT`] on [`LINEAR`] or [`CIRCULAR`].
pub(crate) const TOOL: &str = "comp-pattern";
/// The mode group of the layout of the copies.
pub(crate) const LAYOUT: &str = "layout";
/// The copies laid along directions.
pub(crate) const LINEAR: &str = "linear";
/// The copies laid about an axis.
pub(crate) const CIRCULAR: &str = "circular";

/// The pitch of a fresh take, mm, as the old command gave it.
const PITCH: f64 = 30.0;
/// The instances along the first direction of a fresh take, the source counted.
const COUNT: f64 = 3.0;
/// The instances along a second or third direction of a fresh take.
const MORE: f64 = 2.0;
/// The instances about the axis of a fresh take.
const ROUND: f64 = 6.0;
/// The angle the instances about the axis spread over on a fresh take, deg: the whole circle.
const SPREAD: f64 = 360.0;

/// The world axis a direction written by this tool runs along; another direction (written by a script) is read as X,
/// the first choice, so the reopened bar shows a choice.
fn axis_of(direction: Unit3) -> Axis3 {
    Axis3::ALL.into_iter().find(|axis| axis.unit() == direction).unwrap_or(Axis3::X)
}

/// One linear direction of the bar: its axis mode, its count and its pitch.
struct Direction {
    /// The mode of its axis.
    axis: ModeKey,
    /// The field of its count.
    count: FieldKey,
    /// The field of its pitch.
    pitch: FieldKey,
}

/// The codes of the tool.
struct Keys {
    /// The part copied.
    source: SlotKey,
    /// A datum axis the copies turn about.
    axis: SlotKey,
    /// The layout.
    layout: ModeKey,
    /// Along directions.
    linear: ChoiceKey,
    /// About an axis.
    circular: ChoiceKey,
    /// The world axis the copies turn about while no datum axis is picked.
    about: ModeKey,
    /// The first direction.
    first: Direction,
    /// The second direction.
    second: Direction,
    /// The third direction.
    third: Direction,
    /// "Create clones": the copies clones of the source, or parts of their own.
    clones: SwitchKey,
    /// The second direction on.
    two: SwitchKey,
    /// The third direction on.
    three: SwitchKey,
    /// The count about the axis.
    round: FieldKey,
    /// The angle about the axis.
    angle: FieldKey,
    /// Every number of the box with its "ref.", as the released box ticked each.
    numbers: Vec<usual::Referable>,
}

/// The codes of one direction.
struct DirectionCodes {
    /// Its axis mode.
    axis: &'static str,
    /// Its count.
    count: &'static str,
    /// Its pitch.
    pitch: &'static str,
}

impl Direction {
    fn new(codes: &DirectionCodes) -> Result<Direction, KitFault> {
        Ok(Direction {
            axis: ModeKey::new(codes.axis)?,
            count: FieldKey::new(codes.count)?,
            pitch: FieldKey::new(codes.pitch)?,
        })
    }
}

impl Keys {
    fn new() -> Result<Keys, KitFault> {
        Ok(Keys {
            source: SlotKey::new("source")?,
            axis: SlotKey::new("axis")?,
            layout: ModeKey::new(LAYOUT)?,
            linear: ChoiceKey::new(LINEAR)?,
            circular: ChoiceKey::new(CIRCULAR)?,
            about: ModeKey::new("about")?,
            first: Direction::new(&DirectionCodes { axis: "first-axis", count: "count", pitch: "pitch" })?,
            second: Direction::new(&DirectionCodes { axis: "second-axis", count: "count2", pitch: "pitch2" })?,
            third: Direction::new(&DirectionCodes { axis: "third-axis", count: "count3", pitch: "pitch3" })?,
            clones: SwitchKey::new("clones")?,
            two: SwitchKey::new("second")?,
            three: SwitchKey::new("third")?,
            round: FieldKey::new("round-count")?,
            angle: FieldKey::new("angle")?,
            numbers: ["count", "pitch", "count2", "pitch2", "count3", "pitch3", "round-count", "angle"]
                .into_iter()
                .map(usual::Referable::of)
                .collect::<Result<_, _>>()?,
        })
    }

    /// The row of the number `field` under `caption`, its "ref." beside its name.
    fn number_row(&self, caption: Option<MessageKey>, field: &FieldKey) -> BoxRow {
        let number = self.numbers.iter().find(|number| number.field == *field);
        BoxRow { caption, ..number.map_or_else(|| BoxRow::of(field), usual::Referable::row) }
    }

    /// The layout set to `choice`.
    fn is(&self, choice: &ChoiceKey) -> Condition {
        Condition::Mode(ModeIs { group: self.layout.clone(), choice: choice.clone() })
    }
}

/// When the numbers of the box are shown.
struct Shows<'a> {
    /// Along directions.
    linear: &'a Condition,
    /// About an axis.
    circular: &'a Condition,
    /// The second direction on.
    two: &'a Condition,
    /// The third direction on.
    three: &'a Condition,
}

/// The box of a pattern of parts: at its top the count and the angle about an axis, each with its "ref."; then its
/// directions ([`pattern_directions`]) - the axis captioned on its row, the copies and the pitch with their "ref."; the
/// first open, every one after it folded and off until its title is pressed.
fn directions_layout(keys: &Keys) -> BoxLayout {
    let direction = |opens, d: &Direction| PatternDirection {
        opens,
        rows: vec![
            // the axis captioned on its row, as the released box laid "Axis  X Y Z"; the group's own caption is dropped
            // in a row
            BoxRow {
                caption: Some(builtin(key!("box-axis"))),
                cells: vec![BoxCell::Option(BoxOption::Mode(d.axis.clone()))],
            },
            keys.number_row(Some(builtin(key!("cmd-copies"))), &d.count),
            keys.number_row(Some(builtin(key!("f-pitch"))), &d.pitch),
        ],
    };
    let mut layout = pattern_directions(vec![
        direction(Opens::Open, &keys.first),
        direction(Opens::BySwitch(keys.two.clone()), &keys.second),
        direction(Opens::BySwitch(keys.three.clone()), &keys.third),
    ]);
    // the count and the angle about an axis, each with its "ref.", at the top of the box of a circular pattern
    layout.sections.insert(
        0,
        qymcad_tool::BoxSection {
            title: None,
            opens: Opens::Open,
            rows: vec![keys.number_row(None, &keys.round), keys.number_row(None, &keys.angle)],
        },
    );
    layout
}

/// The pattern tool.
struct Pattern {
    spec: ToolSpec,
    keys: Keys,
}

/// A mode group of the world axes.
fn axes(key: &ModeKey, default: Axis3, shown: Shown) -> Result<ModeGroup, KitFault> {
    Ok(ModeGroup {
        look: ChoicesLook::ByCount,
        key: key.clone(),
        caption: Some(builtin(key!("box-axis"))),
        choices: choices::<Axis3>()?,
        default: key_of(default)?,
        shown,
    })
}

/// A number of the pattern as the box shows it.
struct Number<'a> {
    /// The field.
    key: &'a FieldKey,
    /// Its caption.
    caption: Key,
    /// The number of the record it writes.
    field: CompPatternField,
    /// The number of a fresh take.
    default: f64,
    /// When it is shown.
    shown: &'a Condition,
}

/// A number of the pattern, judged by the record's own declaration, in the box, nameable.
fn number(number: &Number<'_>) -> FieldSpec {
    FieldSpec {
        key: number.key.clone(),
        caption: builtin(number.caption),
        value: FieldValue::Op(OpField::CompPattern(number.field)),
        default: FieldDefault::Number(number.default),
        anchor: FieldAnchor::InBox,
        naming: Naming::Nameable(NameReach::Number),
        shown: Shown::When(number.shown.clone()),
    }
}

/// The count of a direction.
fn count(direction: ArrayDirection) -> CompPatternField {
    CompPatternField::Count(direction)
}

/// The pitch of a direction.
fn step(direction: ArrayDirection) -> CompPatternField {
    CompPatternField::Step(direction)
}

impl Pattern {
    fn new() -> Result<Pattern, KitFault> {
        let keys = Keys::new()?;
        let bench = bench()?;
        let linear = keys.is(&keys.linear);
        let circular = keys.is(&keys.circular);
        let two = Condition::All(vec![linear.clone(), when_on(&keys.two)]);
        let three = Condition::All(vec![two.clone(), when_on(&keys.three)]);
        let about = Condition::All(vec![circular.clone(), Condition::Empty(keys.axis.clone())]);
        let when = |c: &Condition| Shown::When(c.clone());
        // the numbers stand once the part is taken: the released pattern waiting for its part showed none, and ended
        // with Close (`Ends::ByBox` below)
        let held = |c: &Condition| Condition::All(vec![c.clone(), Condition::Filled(keys.source.clone())]);
        let shows =
            Shows { linear: &held(&linear), circular: &held(&circular), two: &held(&two), three: &held(&three) };
        let fields = Pattern::fields(&keys, &shows);
        let spec = ToolSpec {
            id: tool_id(&bench, TOOL)?,
            head: head(key!("f-comp-array"), IconId::AssemblyArrayLinear, "assembly/04-arrays")?,
            flow: Flow::Command,
            modes: vec![
                ModeGroup {
                    look: ChoicesLook::ByCount,
                    key: keys.layout.clone(),
                    caption: None,
                    choices: vec![
                        choice(&keys.linear, builtin(key!("cmdname-comp-pattern-linear"))),
                        choice(&keys.circular, builtin(key!("cmdname-comp-pattern-circular"))),
                    ],
                    default: keys.linear.clone(),
                    shown: Shown::Always,
                },
                axes(&keys.first.axis, Axis3::X, when(&linear))?,
                axes(&keys.second.axis, Axis3::Y, when(&two))?,
                axes(&keys.third.axis, Axis3::Z, when(&three))?,
                axes(&keys.about, Axis3::Z, when(&about))?,
            ],
            switches: vec![
                // on, the copies are clones the pattern builds from the source; off, parts of their own with the
                // source's sketches and features copied, an edit of one reaching no other
                SwitchSpec {
                    look: qymcad_tool::SwitchLook::Tick,
                    key: keys.clones.clone(),
                    word: builtin(key!("comp-create-clones")),
                    default: Lit::On,
                    shown: Shown::Always,
                    hint: Some(builtin(key!("comp-create-clones-hint"))),
                },
                SwitchSpec {
                    look: qymcad_tool::SwitchLook::Tick,
                    key: keys.two.clone(),
                    word: builtin(key!("comp-second-direction")),
                    default: Lit::Off,
                    shown: when(&linear),
                    hint: None,
                },
                SwitchSpec {
                    look: qymcad_tool::SwitchLook::Tick,
                    key: keys.three.clone(),
                    word: builtin(key!("comp-third-direction")),
                    default: Lit::Off,
                    shown: when(&two),
                    hint: None,
                },
            ]
            .into_iter()
            // the "ref." of every number, on a fresh pattern too, as the released box showed it
            .chain(keys.numbers.iter().map(|number| SwitchSpec { shown: Shown::Always, ..number.spec() }))
            .collect(),
            presses: Vec::new(),
            slots: vec![
                slot(SlotDraft {
                    key: keys.source.clone(),
                    ask: key!("msg-pick-part-first"),
                    kinds: vec![WantKind::Body],
                    rows: vec![RowKind::Component],
                    takes: ONE,
                    need: Need::Required,
                    shown: Shown::Always,
                }),
                slot(SlotDraft {
                    key: keys.axis.clone(),
                    ask: key!("cmd-pick-axis-hint"),
                    kinds: vec![WantKind::Axis],
                    rows: vec![RowKind::Axis],
                    takes: ONE,
                    need: Need::Optional,
                    shown: when(&circular),
                }),
            ],
            fields,
            handles: Vec::new(),
            ends: Ends::ByBox,
            after_apply: AfterApply::PutDown,
            product: ProductKind::Operation(OpKind::Assembly),
            reopens: vec![Reopens::CompPattern, Reopens::Node(FeatureCode::CompPattern)],
            remembers: Remember::Nothing,
            box_place: BoxPlace::BySlot(keys.source.clone()),
            // laid in the document while in hand, its copies built and shown before Enter, as the released copy
            // was shown before Enter made it; Enter finishes the gesture, one step
            preview: PreviewKind::Gesture,
            layout: directions_layout(&keys),
        };
        Ok(Pattern { spec, keys })
    }

    /// The numbers of the box, each shown with its layout and direction.
    fn fields(keys: &Keys, shows: &Shows<'_>) -> Vec<FieldSpec> {
        vec![
            number(&Number {
                key: &keys.first.count,
                caption: key!("cmd-copies"),
                field: count(ArrayDirection::First),
                default: COUNT,
                shown: shows.linear,
            }),
            number(&Number {
                key: &keys.first.pitch,
                caption: key!("f-pitch"),
                field: step(ArrayDirection::First),
                default: PITCH,
                shown: shows.linear,
            }),
            number(&Number {
                key: &keys.second.count,
                caption: key!("cmd-copies"),
                field: count(ArrayDirection::Second),
                default: MORE,
                shown: shows.two,
            }),
            number(&Number {
                key: &keys.second.pitch,
                caption: key!("f-pitch2"),
                field: step(ArrayDirection::Second),
                default: PITCH,
                shown: shows.two,
            }),
            number(&Number {
                key: &keys.third.count,
                caption: key!("cmd-copies"),
                field: count(ArrayDirection::Third),
                default: MORE,
                shown: shows.three,
            }),
            number(&Number {
                key: &keys.third.pitch,
                caption: key!("f-pitch3"),
                field: step(ArrayDirection::Third),
                default: PITCH,
                shown: shows.three,
            }),
            number(&Number {
                key: &keys.round,
                caption: key!("cmd-copies"),
                field: count(ArrayDirection::First),
                default: ROUND,
                shown: shows.circular,
            }),
            number(&Number {
                key: &keys.angle,
                caption: key!("f-angle"),
                field: CompPatternField::Angle,
                default: SPREAD,
                shown: shows.circular,
            }),
        ]
    }

    /// The world axis a mode is set to.
    fn along(inputs: usual::Inputs<'_>, mode: &ModeKey) -> Axis3 {
        chosen(inputs.choice(mode), Axis3::X)
    }

    /// One row of a linear layout: its axis, pitch and count when the direction is on; a row of one instance (no
    /// copies along it) when it is off, with the first pitch, so no zero pitch is written for the operation to refuse.
    fn row(&self, inputs: usual::Inputs<'_>, direction: &Direction, on: Lit) -> Result<CompRow, Wanted> {
        let read = |field: &FieldKey| inputs.value(field).ok_or_else(|| Wanted::Field(field.clone()));
        let axis = Pattern::along(inputs, &direction.axis).unit();
        Ok(match on {
            Lit::On => CompRow { direction: axis, step: read(&direction.pitch)?, count: read(&direction.count)? },
            Lit::Off => CompRow { direction: axis, step: read(&self.keys.first.pitch)?, count: Value::literal(1.0) },
        })
    }

    /// The axis of a circular layout: a datum axis picked; an edge or a round face picked, on the body it was picked
    /// on; the line a reopened pattern holds while the world axis it was read back as is kept; the world axis chosen
    /// otherwise.
    fn axis(&self, inputs: usual::Inputs<'_>, read: &ToolRead<'_>) -> CompPatternAxis {
        let keys = &self.keys;
        let about = Pattern::along(inputs, &keys.about);
        let world = CompPatternAxis::Fixed { origin: Point3::ORIGIN, direction: about.unit() };
        match inputs.items(&keys.axis).first() {
            Some(SlotValue::Axis(AxisRef::Datum(axis))) => CompPatternAxis::Datum(*axis),
            Some(value) => body_axis_of(value, read).unwrap_or(world),
            None => match kept_axis(inputs, read) {
                Some(CompPatternAxis::Fixed { origin, direction }) if axis_of(direction) == about => {
                    CompPatternAxis::Fixed { origin, direction }
                }
                Some(CompPatternAxis::Fixed { .. } | CompPatternAxis::Datum(_) | CompPatternAxis::Body(_)) | None => {
                    world
                }
            },
        }
    }

    /// The layout of the inputs.
    fn layout(&self, inputs: usual::Inputs<'_>, read: &ToolRead<'_>) -> Result<CompPatternLayout, Wanted> {
        let keys = &self.keys;
        if inputs.choice(&keys.layout) == Some(&keys.circular) {
            let axis = self.axis(inputs, read);
            let read = |field: &FieldKey| inputs.value(field).ok_or_else(|| Wanted::Field(field.clone()));
            return Ok(CompPatternLayout::Circular { axis, angle: read(&keys.angle)?, count: read(&keys.round)? });
        }
        let two = inputs.lit(&keys.two);
        let three = if two == Lit::On { inputs.lit(&keys.three) } else { Lit::Off };
        Ok(CompPatternLayout::Linear(Box::new(CompRows {
            first: self.row(inputs, &keys.first, Lit::On)?,
            second: self.row(inputs, &keys.second, two)?,
            third: self.row(inputs, &keys.third, three)?,
        })))
    }

    /// The axes and the directions on of a linear layout of the record `id`, put back into the modes and switches. A
    /// direction is on where its count comes to more than one, judged by the number the evaluation gives it (a formula
    /// coming to 1 is a direction off), the third only with the second, as the released reopen judged them
    /// (`two = count2 > 1`, `three = two && count3 > 1`); the count and the pitch of a direction off stand at their
    /// defaults, so switched on again it lays two copies, not one.
    fn read_rows(&self, rows: &CompRows, id: Id<CompPatternRec>, read: &ToolRead<'_>, state: &mut ToolState) {
        let keys = &self.keys;
        let many = |direction: ArrayDirection| {
            let key =
                ValueKey::CompPattern(CompPatternValue { pattern: id, field: CompPatternField::Count(direction) });
            // a count whose formula comes to no number stands on, its formula kept as typed
            read.stored(&key).map_or(true, |count| count > 1.0)
        };
        let two = many(ArrayDirection::Second);
        let three = two && many(ArrayDirection::Third);
        let at_defaults = |state: &mut ToolState, direction: &Direction| {
            state.fields.remove(&direction.count);
            state.fields.remove(&direction.pitch);
        };
        if !two {
            at_defaults(state, &keys.second);
        }
        if !three {
            at_defaults(state, &keys.third);
        }
        let mut axis = |direction: &Direction, row: &CompRow| {
            if let Ok(choice) = key_of(axis_of(row.direction)) {
                state.modes.insert(direction.axis.clone(), choice);
            }
        };
        axis(&keys.first, &rows.first);
        axis(&keys.second, &rows.second);
        axis(&keys.third, &rows.third);
        let lit = |on: bool| if on { Lit::On } else { Lit::Off };
        state.switches.insert(keys.two.clone(), lit(two));
        state.switches.insert(keys.three.clone(), lit(three));
    }
}

impl qymcad_tool::FrameHooks for Pattern {
    /// A "ref." switched on locks its number at the number it stands at.
    fn switched(&self, state: &ToolState, switch: &SwitchIs, read: &ToolRead<'_>) -> Option<ToolState> {
        let numbers: Vec<&usual::Referable> = self.keys.numbers.iter().collect();
        usual::lock_switched(&numbers, &self.spec, state, switch, read)
    }
}

impl Recipe for Pattern {
    fn cancelled(&self, _state: &ToolState) -> Option<Key> {
        Some(key!("msg-comp-array-cancelled"))
    }

    fn spec(&self) -> &ToolSpec {
        &self.spec
    }

    fn frame(&self) -> Option<&dyn qymcad_tool::FrameHooks> {
        Some(self)
    }

    /// A datum axis is taken, and so is an edge or a round face whose line the last rebuild built; one it did not is
    /// refused in words.
    fn hit(&self, state: &ToolState, pick: &Pick, read: &ToolRead<'_>) -> HitAnswer {
        let answer = usual::fill_by_wants(&self.spec, state, pick);
        if let HitAnswer::Fill(put) | HitAnswer::Toggle(put) = &answer
            && let SlotValue::Axis(AxisRef::Edge(_) | AxisRef::FaceAxis(_)) = put.value
            && axis_line(&put.value, read).is_none()
        {
            return HitAnswer::Refuse(refused(key!("cmd-pick-axis-hint")));
        }
        answer
    }

    fn pressed(&self, _state: &ToolState, _press: &PressKey, _read: &ToolRead<'_>) -> PressAnswer {
        no_press()
    }

    /// The source named on the bar by its component, as the released bar said "Source: name" (`cmd-source`), a face
    /// of a part picked naming its part.
    fn derive(&self, state: &ToolState, read: &ToolRead<'_>) -> Derived {
        let source = state.values(&self.keys.source).first().and_then(|value| component_of(value, read.doc));
        let name = source.map(|component| display_name(&read.doc, AnyId::Component(component)).into());
        let naming = usual::SlotNaming { slot: self.keys.source.clone(), words: key!("cmd-source"), arg: "name" };
        Derived { words: usual::slot_readout(state, &naming, name).into_iter().collect(), ..nothing_derived() }
    }

    fn build(&self, inputs: usual::Inputs<'_>, read: &ToolRead<'_>) -> Result<Product, Wanted> {
        let source = inputs
            .items(&self.keys.source)
            .first()
            .and_then(|value| component_of(value, read.doc))
            .ok_or_else(|| Wanted::Slot(self.keys.source.clone()))?;
        let pattern = if let Editing::CompPattern(pattern) = inputs.editing() { Some(pattern) } else { None };
        let layout = self.layout(inputs, read)?;
        let made = match inputs.lit(&self.keys.clones) {
            Lit::On => CopiesMade::Clones,
            Lit::Off => CopiesMade::Parts,
        };
        let request = OpRequest::Assembly(AssemblyOp::Pattern(CompPatternSpec { pattern, source, layout, made }));
        Ok(Product::Operation(Box::new(request)))
    }

    /// The numbers read back by their keys; the source into its slot; the layout, the axes and the directions on
    /// into the modes and switches; a datum axis into its slot. The node of the timeline that stands for the pattern
    /// reopens the pattern it names, so the tree's double click and the pattern's own row edit one record.
    fn reopen(&self, target: &ReopenTarget, read: &ToolRead<'_>) -> Result<ToolState, Refusal> {
        if let ReopenTarget::Node(node) = *target
            && let Some(FeatureKind::CompPattern(pattern)) = read.doc.node(node).map(|n| &n.kind)
        {
            return self.reopen(&ReopenTarget::CompPattern(*pattern), read);
        }
        let mut state = values_only(&self.spec, target, read)?;
        // each "ref." set as its number stands in the record: named and held as a plain number, a reference
        for number in &self.keys.numbers {
            let _mode = number.read_item(&self.spec, read, &mut state);
        }
        let ReopenTarget::CompPattern(id) = *target else { return Ok(state) };
        let Some(record) = read.doc.comp_pattern(id) else { return Ok(state) };
        let keys = &self.keys;
        state.slots.insert(keys.source.clone(), SlotFill { values: vec![row_value(AnyId::Component(record.source))] });
        let clones = match record.made {
            CopiesMade::Clones => Lit::On,
            CopiesMade::Parts => Lit::Off,
        };
        state.switches.insert(keys.clones.clone(), clones);
        match &record.layout {
            CompPatternLayout::Linear(rows) => {
                state.modes.insert(keys.layout.clone(), keys.linear.clone());
                self.read_rows(rows, id, read, &mut state);
            }
            CompPatternLayout::Circular { axis: CompPatternAxis::Datum(axis), .. } => {
                state.modes.insert(keys.layout.clone(), keys.circular.clone());
                state
                    .slots
                    .insert(keys.axis.clone(), SlotFill { values: vec![SlotValue::Axis(AxisRef::Datum(*axis))] });
            }
            CompPatternLayout::Circular { axis: CompPatternAxis::Fixed { origin: _, direction }, .. } => {
                state.modes.insert(keys.layout.clone(), keys.circular.clone());
                if let Ok(choice) = key_of(axis_of(*direction)) {
                    state.modes.insert(keys.about.clone(), choice);
                }
            }
            CompPatternLayout::Circular { axis: CompPatternAxis::Body(on), .. } => {
                state.modes.insert(keys.layout.clone(), keys.circular.clone());
                state.slots.insert(keys.axis.clone(), SlotFill { values: usual::axis_values(on) });
            }
        }
        Ok(state)
    }

    fn after(&self, _state: &ToolState, _made: &Made, _read: &ToolRead<'_>) -> After {
        put_down()
    }
}

/// The reference of an edge or a face picked on a body, with where it stands on the body as a reference keeps it
/// ([`qymcad_ops::seen_face`]).
fn seen_ref(sub: SubRef, read: &ToolRead<'_>) -> TopoRef {
    qymcad_ops::seen_face(read.doc, read.facts, sub.body(), sub.name())
}

/// The axis an edge or a round face picked gives, held on the body it was picked on, so the pattern turns about it as
/// the body is built at every rebuild and follows it.
fn body_axis_of(value: &SlotValue, read: &ToolRead<'_>) -> Option<CompPatternAxis> {
    let on = |sub: &SubRef, axis| CompPatternAxis::Body(Box::new(AxisOnBody { body: sub.body(), axis }));
    match value {
        SlotValue::Axis(AxisRef::Edge(sub)) => Some(on(sub, BodyAxis::Edge(seen_ref(*sub, read)))),
        SlotValue::Axis(AxisRef::FaceAxis(sub)) => Some(on(sub, BodyAxis::Face(seen_ref(*sub, read)))),
        SlotValue::Axis(AxisRef::Datum(_))
        | SlotValue::Item(_)
        | SlotValue::Plane(_)
        | SlotValue::Space(_)
        | SlotValue::Sheet(_) => None,
    }
}

/// The axis of the circular pattern the tool edits.
fn kept_axis(inputs: usual::Inputs<'_>, read: &ToolRead<'_>) -> Option<CompPatternAxis> {
    let Editing::CompPattern(pattern) = inputs.editing() else { return None };
    match &read.doc.comp_pattern(pattern)?.layout {
        CompPatternLayout::Circular { axis, .. } => Some(axis.clone()),
        CompPatternLayout::Linear(_) => None,
    }
}

/// The parts of the assembly after a pattern of `instances`.
fn instances(instances: u32) -> Outcome {
    parts(&Counts { parts: instances, grounded: 0, joints: 0, assemblies: 0 })
}

/// The contract of the pattern: the block of the fixture picked before the tool; three instances 30 mm apart along X;
/// the circular layout makes six about Z; a second direction of two makes a grid of six. The numbers of the second and
/// third directions and of the circular layout are hidden on a fresh take: their switch and mode cases check them. On
/// the block with nothing picked before, a click on it takes the part to copy and makes the same three.
fn built() -> Result<Built, KitFault> {
    let tool = Pattern::new()?;
    let keys = &tool.keys;
    let case = |field: &FieldKey, typical: f64, made: u32| FieldCase {
        field: field.clone(),
        typical,
        outcome: instances(made),
    };
    let contract = contract(Basis {
        tool: tool.spec.id.clone(),
        fixture: "block-in-assembly",
        picks: vec![Aim::Face(FIRST_TOP)],
        wrong: Vec::new(),
        typical: vec![case(&keys.first.count, COUNT, 3), case(&keys.first.pitch, PITCH, 3)],
        reopened: Vec::new(),
        modes: vec![
            ModeCase {
                mode: ModeIs { group: keys.layout.clone(), choice: keys.circular.clone() },
                outcome: ModeOutcome::Builds(instances(6)),
            },
            // the three copies along Y or along Z instead of X: three copies still
            ModeCase {
                mode: ModeIs { group: keys.first.axis.clone(), choice: key_of(Axis3::Y)? },
                outcome: ModeOutcome::Builds(instances(3)),
            },
            ModeCase {
                mode: ModeIs { group: keys.first.axis.clone(), choice: key_of(Axis3::Z)? },
                outcome: ModeOutcome::Builds(instances(3)),
            },
        ],
        switches: vec![
            SwitchCase {
                switch: SwitchIs { key: keys.two.clone(), is: Lit::On },
                outcome: ModeOutcome::Builds(instances(6)),
            },
            // the copies parts of their own: three parts still
            SwitchCase {
                switch: SwitchIs { key: keys.clones.clone(), is: Lit::Off },
                outcome: ModeOutcome::Builds(instances(3)),
            },
        ],
        skips: hidden_skipped(),
        result: instances(3),
        node: Some(FeatureCode::CompPattern),
        undo: Some(key!("f-comp-array")),
        // the part selected before the command is taken at once: no click, three copies
        fixtures: vec![elsewhere("block-in-assembly-picked", Vec::new(), instances(3))?],
        sequences: Vec::new(),
        follows: Follows::default(),
    })?;
    Ok(Built { tool: Held::tool(tool), contract })
}

/// The tools of the group and their contracts.
pub(crate) fn group() -> ToolGroup {
    one_tool(built())
}
