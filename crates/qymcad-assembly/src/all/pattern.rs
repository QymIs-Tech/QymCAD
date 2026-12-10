//! The pattern of components: copies of a part along one to three directions (pitch, copies) or about an axis (a
//! datum axis picked, a straight edge or a round edge or face of a part picked, or the X, Y or Z axis through the
//! origin of the assembly; count, angle), one node of the timeline, reopened from the tree. The one job owned here:
//! the pattern tool, its spec, hooks and contract.
//!
//! An axis picked on an edge or a face is written as that edge or face of the body it was picked on
//! ([`CompPatternAxis::Body`]), read on the body as built at every rebuild: the pattern follows a datum axis, an edge
//! and a face alike.

use qymcad_doc::{
    AnyId, ArrayDirection, Axis3, CompPatternAxis, CompPatternField, CompPatternLayout, CompPatternRec,
    CompPatternValue, CompRow, CompRows, CopiesMade, FeatureCode, FeatureKind, Id, Refusal, Value, ValueKey,
    display_name,
};
use qymcad_math::{Point3, Unit3};
use qymcad_ops::{AssemblyOp, CompPatternSpec, OpRequest};
use qymcad_phrase::{Key, MessageKey, key};
use qymcad_pick::{AxisRef, WantKind};
use qymcad_tool::GroupPlace;
use qymcad_tool::{
    After, AfterApply, BoxCell, BoxLayout, BoxOption, BoxPlace, BoxRow, ChoiceKey, Condition, Derived, Editing, Ends,
    FieldAnchor, FieldDefault, FieldKey, FieldSpec, FieldValue, Flow, HitAnswer, IconId, Lit, Made, ModeGroup, ModeIs,
    ModeKey, NameReach, Naming, Need, OpField, OpKind, Opens, PatternDirection, Pick, PressAnswer, PressKey,
    PreviewKind, Product, ProductKind, Remember, ReopenTarget, Reopens, RowKind, Shown, SlotFill, SlotKey, SlotValue,
    SwitchIs, SwitchKey, SwitchSpec, ToolRead, ToolSpec, ToolState, Wanted, pattern_directions, usual,
};

use super::kit::{
    ONE, Recipe, SlotDraft, axis_line, choice, copied_component, head, key_of, no_press, nothing_derived, one_tool,
    put_down, refused, row_value, slot, when_on,
};
use crate::common::{KitFault, ToolGroup, bench, builtin, tool_id};

/// The pattern of components; the linear and circular rows take it with [`LAYOUT`] on [`LINEAR`] or [`CIRCULAR`].
mod built;
mod lines;

use lines::{LineSlot, kept_axis, line_slot, line_values, picked_axis, row_slot};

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

/// One linear direction of the bar: its axis mode, the line picked for it, its count and its pitch.
struct Direction {
    /// The mode of its axis: X, Y, Z or "Edge".
    axis: ModeKey,
    /// The line it runs along, picked under "Edge".
    line: SlotKey,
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
    /// The line picked for it.
    line: &'static str,
    /// Its count.
    count: &'static str,
    /// Its pitch.
    pitch: &'static str,
}

impl Direction {
    fn new(codes: &DirectionCodes) -> Result<Direction, KitFault> {
        Ok(Direction {
            axis: ModeKey::new(codes.axis)?,
            line: SlotKey::new(codes.line)?,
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
            first: Direction::new(&DirectionCodes {
                axis: "first-axis",
                line: "first-line",
                count: "count",
                pitch: "pitch",
            })?,
            second: Direction::new(&DirectionCodes {
                axis: "second-axis",
                line: "second-line",
                count: "count2",
                pitch: "pitch2",
            })?,
            third: Direction::new(&DirectionCodes {
                axis: "third-axis",
                line: "third-line",
                count: "count3",
                pitch: "pitch3",
            })?,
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

/// When the mode groups of the axes are shown.
struct Modes<'a> {
    /// Along directions.
    linear: &'a Condition,
    /// The second direction on.
    two: &'a Condition,
    /// The third direction on.
    three: &'a Condition,
    /// About an axis, none picked.
    about: &'a Condition,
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

/// The mode group of the axis of a direction: X, Y, Z and "Edge" ([`qymcad_tool::kit::row_axis_choices`]), the list
/// the linear pattern of bodies offers, so a row runs along a world axis or along a line picked in the view.
fn axes(key: &ModeKey, default: Axis3, shown: Shown) -> Result<ModeGroup, KitFault> {
    let list = qymcad_tool::kit::row_axis_choices()?;
    Ok(ModeGroup {
        place: GroupPlace::Row,
        key: key.clone(),
        caption: Some(builtin(key!("box-axis"))),
        choices: list,
        default: key_of(default)?,
        shown,
    })
}

/// A direction of a linear layout and the reading of the view its line is picked in.
#[derive(Clone, Copy)]
struct Laid<'a, 'r> {
    direction: &'a Direction,
    read: &'a ToolRead<'r>,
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
    /// The refusal of an edge or a round face put into an axis slot whose line the last rebuild did not build
    /// (`cmd-array-axis-hint`): the one rule of the click and of the start.
    fn line_refused(value: &SlotValue, read: &ToolRead<'_>) -> Option<Refusal> {
        let SlotValue::Axis(AxisRef::Edge(_) | AxisRef::FaceAxis(_)) = value else { return None };
        axis_line(value, read).is_none().then(|| refused(key!("cmd-array-axis-hint")))
    }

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
            modes: Pattern::modes(&keys, &Modes { linear: &linear, two: &two, three: &three, about: &about })?,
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
                line_slot(LineSlot {
                    key: keys.axis.clone(),
                    ask: key!("cmd-array-axis-hint"),
                    shown: circular.clone(),
                }),
                row_slot(&keys.first, &linear),
                row_slot(&keys.second, &two),
                row_slot(&keys.third, &three),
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

    /// The mode groups of the bar: the kind of the pattern, set by its command alone; the axis of each direction of a
    /// linear one; the axis turned about, the same list as the circular pattern of bodies offers.
    fn modes(keys: &Keys, shown: &Modes<'_>) -> Result<Vec<ModeGroup>, KitFault> {
        let when = |c: &Condition| Shown::When(c.clone());
        Ok(vec![
            ModeGroup {
                place: GroupPlace::Row,
                key: keys.layout.clone(),
                caption: None,
                choices: vec![
                    choice(&keys.linear, builtin(key!("cmdname-comp-pattern-linear"))),
                    choice(&keys.circular, builtin(key!("cmdname-comp-pattern-circular"))),
                ],
                default: keys.linear.clone(),
                // the two commands, the linear and the circular pattern of components, name the kind themselves
                shown: Shown::ByCommand,
            },
            axes(&keys.first.axis, Axis3::X, when(shown.linear))?,
            axes(&keys.second.axis, Axis3::Y, when(shown.two))?,
            axes(&keys.third.axis, Axis3::Z, when(shown.three))?,
            ModeGroup {
                place: GroupPlace::Row,
                key: keys.about.clone(),
                caption: Some(builtin(key!("box-axis"))),
                choices: qymcad_tool::kit::ring_axis_choices()?,
                default: key_of(Axis3::Z)?,
                shown: when(shown.about),
            },
        ])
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

    /// One row of a linear layout: its axis or the line picked for it, pitch and count when the direction is on; a row
    /// of one instance (no copies along it) when it is off, with the first pitch, so no zero pitch is written for the
    /// operation to refuse. "Edge" with nothing picked waits for the pick.
    fn row(&self, inputs: usual::Inputs<'_>, laid: Laid<'_, '_>, on: Lit) -> Result<CompRow, Wanted> {
        let Laid { direction, read: tool_read } = laid;
        let read = |field: &FieldKey| inputs.value(field).ok_or_else(|| Wanted::Field(field.clone()));
        Ok(match on {
            Lit::On => {
                let step = read(&direction.pitch)?;
                let count = read(&direction.count)?;
                match qymcad_tool::kit::row_axis_chosen(inputs.choice(&direction.axis), Axis3::X) {
                    qymcad_tool::kit::RowAxis::Edge => {
                        let line = picked_axis(inputs, &direction.line, tool_read)?
                            .ok_or_else(|| Wanted::Slot(direction.line.clone()))?;
                        // the line's own direction is read at every rebuild; X stands for it in the record
                        CompRow { direction: Axis3::X.unit(), step, count, along: Some(line) }
                    }
                    qymcad_tool::kit::RowAxis::World(axis) => {
                        CompRow { direction: axis.unit(), step, count, along: None }
                    }
                }
            }
            Lit::Off => CompRow {
                direction: Axis3::X.unit(),
                step: read(&self.keys.first.pitch)?,
                count: Value::literal(1.0),
                along: None,
            },
        })
    }

    /// The axis of a circular layout: a datum axis picked; a line of a sketch picked; an edge or a round face picked,
    /// on the body it was picked on; the line a reopened pattern holds while the world axis it was read back as is
    /// kept; the world axis chosen otherwise. "Pick an axis" chosen with nothing picked waits for the pick.
    fn axis(&self, inputs: usual::Inputs<'_>, read: &ToolRead<'_>) -> Result<CompPatternAxis, Wanted> {
        let keys = &self.keys;
        let about = match qymcad_tool::kit::ring_axis_chosen(inputs.choice(&keys.about), Axis3::Z) {
            qymcad_tool::kit::RingAxis::World(about) => about,
            qymcad_tool::kit::RingAxis::Picked => {
                return picked_axis(inputs, &keys.axis, read)?.ok_or_else(|| Wanted::Slot(keys.axis.clone()));
            }
        };
        let world = CompPatternAxis::Fixed { origin: Point3::ORIGIN, direction: about.unit() };
        Ok(match picked_axis(inputs, &keys.axis, read)? {
            Some(axis) => axis,
            None => match kept_axis(inputs, read) {
                Some(CompPatternAxis::Fixed { origin, direction }) if axis_of(direction) == about => {
                    CompPatternAxis::Fixed { origin, direction }
                }
                Some(
                    CompPatternAxis::Fixed { .. }
                    | CompPatternAxis::Datum(_)
                    | CompPatternAxis::Body(_)
                    | CompPatternAxis::Line(_),
                )
                | None => world,
            },
        })
    }

    /// The layout of the inputs.
    fn layout(&self, inputs: usual::Inputs<'_>, read: &ToolRead<'_>) -> Result<CompPatternLayout, Wanted> {
        let keys = &self.keys;
        if inputs.choice(&keys.layout) == Some(&keys.circular) {
            let axis = self.axis(inputs, read)?;
            let read = |field: &FieldKey| inputs.value(field).ok_or_else(|| Wanted::Field(field.clone()));
            return Ok(CompPatternLayout::Circular { axis, angle: read(&keys.angle)?, count: read(&keys.round)? });
        }
        let two = inputs.lit(&keys.two);
        let three = if two == Lit::On { inputs.lit(&keys.three) } else { Lit::Off };
        Ok(CompPatternLayout::Linear(Box::new(CompRows {
            first: self.row(inputs, Laid { direction: &keys.first, read }, Lit::On)?,
            second: self.row(inputs, Laid { direction: &keys.second, read }, two)?,
            third: self.row(inputs, Laid { direction: &keys.third, read }, three)?,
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
        let mut axis = |direction: &Direction, row: &CompRow| match &row.along {
            Some(line) => {
                state.modes.insert(direction.axis.clone(), ChoiceKey::of(qymcad_tool::kit::AXIS_ALONG_EDGE));
                state.slots.insert(direction.line.clone(), SlotFill::of(line_values(line, read.doc)));
            }
            None => {
                if let Ok(choice) = key_of(axis_of(row.direction)) {
                    state.modes.insert(direction.axis.clone(), choice);
                }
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

    /// What was selected before the tool, each of its axis slots - the axis of a ring and the line of each row - let go
    /// where a click on it would be refused ([`usual::axis_start`], [`Pattern::line_refused`]): an arc of a sketch is
    /// no axis, nor an edge whose line the last rebuild did not build.
    fn start(&self, start: &qymcad_tool::ToolStart, read: &ToolRead<'_>) -> Result<ToolState, Refusal> {
        let keys = &self.keys;
        let state = usual::start_from_selection(&self.spec, start);
        Ok([&keys.axis, &keys.first.line, &keys.second.line, &keys.third.line]
            .into_iter()
            .fold(state, |state, slot| {
                usual::axis_start(state, slot, read, &|value| Pattern::line_refused(value, read))
            }))
    }

    fn frame(&self) -> Option<&dyn qymcad_tool::FrameHooks> {
        Some(self)
    }

    /// A datum axis is taken, and so is an edge or a round face whose line the last rebuild built; one it did not is
    /// refused in words. The axis of a circular pattern and the line of each direction of a linear one are axis slots
    /// alike ([`usual::axis_hit`]): a curve of a sketch only as a line, two vertices one after the other.
    fn hit(&self, state: &ToolState, pick: &Pick, read: &ToolRead<'_>) -> HitAnswer {
        let answer = usual::fill_by_wants(&self.spec, state, pick);
        if let HitAnswer::Fill(put) | HitAnswer::Toggle(put) = &answer
            && let Some(refusal) = Pattern::line_refused(&put.value, read)
        {
            return HitAnswer::Refuse(refusal);
        }
        let keys = &self.keys;
        [&keys.axis, &keys.first.line, &keys.second.line, &keys.third.line]
            .into_iter()
            .fold(answer, |answer, slot| usual::axis_hit(state, slot, answer, read))
    }

    fn pressed(&self, _state: &ToolState, _press: &PressKey, _read: &ToolRead<'_>) -> PressAnswer {
        no_press()
    }

    /// The source named on the bar by its component, as the released bar said "Source: name" (`cmd-source`), a face
    /// of a part picked naming its part.
    fn derive(&self, state: &ToolState, read: &ToolRead<'_>) -> Derived {
        let source = state.values(&self.keys.source).first().and_then(|value| copied_component(value, read));
        let name = source.map(|component| display_name(&read.doc, AnyId::Component(component)).into());
        let naming = usual::SlotNaming { slot: self.keys.source.clone(), words: key!("cmd-source"), arg: "name" };
        // the axis picked named on the bar as the circular pattern of bodies names it ("Axis: name")
        let axis_naming = usual::SlotNaming { slot: self.keys.axis.clone(), words: key!("cmd-axis-is"), arg: "what" };
        let axis = usual::named_readout(&read.doc, state, &axis_naming);
        let words = usual::slot_readout(state, &naming, name).into_iter().chain(axis).collect();
        Derived { words, ..nothing_derived() }
    }

    fn build(&self, inputs: usual::Inputs<'_>, read: &ToolRead<'_>) -> Result<Product, Wanted> {
        let source = inputs
            .items(&self.keys.source)
            .first()
            .and_then(|value| copied_component(value, read))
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
        let mut state = usual::reopen_from_values(&self.spec, target, read)?;
        // each "ref." set as its number stands in the record: named and held as a plain number, a reference
        for number in &self.keys.numbers {
            let _mode = number.read_item(&self.spec, read, &mut state);
        }
        let ReopenTarget::CompPattern(id) = *target else { return Ok(state) };
        let Some(record) = read.doc.comp_pattern(id) else { return Ok(state) };
        let keys = &self.keys;
        state.slots.insert(keys.source.clone(), SlotFill::of(vec![row_value(AnyId::Component(record.source))]));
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
            CompPatternLayout::Circular { axis: CompPatternAxis::Fixed { origin: _, direction }, .. } => {
                state.modes.insert(keys.layout.clone(), keys.circular.clone());
                if let Ok(choice) = key_of(axis_of(*direction)) {
                    state.modes.insert(keys.about.clone(), choice);
                }
            }
            CompPatternLayout::Circular {
                axis: axis @ (CompPatternAxis::Datum(_) | CompPatternAxis::Body(_) | CompPatternAxis::Line(_)),
                ..
            } => {
                state.modes.insert(keys.layout.clone(), keys.circular.clone());
                state.slots.insert(keys.axis.clone(), SlotFill::of(line_values(axis, read.doc)));
            }
        }
        Ok(state)
    }

    fn after(&self, _state: &ToolState, _made: &Made, _read: &ToolRead<'_>) -> After {
        put_down()
    }
}

/// The tools of the group and their contracts.
pub(crate) fn group() -> ToolGroup {
    one_tool(built::built())
}
