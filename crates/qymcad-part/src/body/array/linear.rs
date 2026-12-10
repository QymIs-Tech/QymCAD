//! The linear pattern of a body: copies along up to three directions, each along the X, Y or Z axis of the part or
//! along an edge of the body copied (the line of a straight edge, the axis of a round one, read at every rebuild so the
//! copies follow the edge), each with its count and its pitch at the geometry. The one job owned here: the linear
//! pattern tool, its spec, hooks and contract.

use std::sync::Arc;

use qymcad_doc::{
    ArrayDirection, ArrayRow, ArrayStep, Axis3, EdgeStep, FeatureCode, FeatureField, FeatureKind, ItemRef,
    LinearArrayFeature, Refusal, RefusalPlace, RowStep, Value, XyzValues,
};
use qymcad_math::Point3;
use qymcad_phrase::{Key, key};
use qymcad_pick::WantKind;
use qymcad_select::{Picked, SubRef};
use qymcad_tool::GroupPlace;
use qymcad_tool::{
    After, Aim, Back, BoxCell, BoxField, BoxKeyboard, BoxLayout, BoxOption, BoxRow, ChoiceKey, Condition,
    ContractPoint, Derived, Draft, FieldCase, FieldKey, Follow, HitAnswer, Lit, Made, ModeCase, ModeGroup, ModeIs,
    ModeKey, ModeOutcome, OpKind, Opens, Outcome, PatternDirection, Pick, PressAnswer, PressKey, ProductKind,
    RefusalKind, ReopenTarget, Reopens, Shown, Skip, SkipWhy, SlotFill, SlotKey, SlotSpec, SlotValue, SwitchCase,
    SwitchIs, SwitchKey, SwitchSpec, TakesBefore, Tool, ToolContract, ToolRead, ToolSpec, ToolStart, ToolState,
    Upstream, UpstreamChange, Wanted, WrongAim, pattern_directions, usual,
};

use super::super::{
    ARRAY_LINEAR, BUDGET, Built, Fixture, body_of, body_slot, body_value, command_spec, id, refused, start_with_body,
};
use super::{OpNumber, apart_of, apart_switch, copies, is_one, is_zero, keeps_of, pattern_field, pieces, row_body};
use crate::body::copied::{Copied, CopiedSlots, body_of_features, copied, feature_hit, feature_rows, features_slot};
use crate::common::BLOCK;
use crate::common::{
    Axes, NOWHERE_LOW, PartFault, SlotWords, builtin, element_of, follows_unchanged, part_of, picked_names, seen_ref,
    sketch_on, slot,
};

/// The choices of what a direction of a linear pattern goes along: an axis of the part, or an edge of the body.
#[derive(Clone, Debug)]
struct AxisChoices {
    along: Axes<ChoiceKey>,
    edge: ChoiceKey,
}

impl AxisChoices {
    /// The keys of [`qymcad_tool::kit::row_axis_choices`], the one list of the axis of a row.
    fn new() -> Result<AxisChoices, PartFault> {
        let key = |axis: Axis3| ChoiceKey::new(qymcad_tool::kit::axis_code(axis));
        let along = Axes { x: key(Axis3::X)?, y: key(Axis3::Y)?, z: key(Axis3::Z)? };
        Ok(AxisChoices { along, edge: ChoiceKey::of(qymcad_tool::kit::AXIS_ALONG_EDGE) })
    }

    /// The choice of an axis.
    fn of(&self, axis: Axis3) -> ChoiceKey {
        self.along.of(axis).clone()
    }
}

/// What one direction of a linear pattern is written with: its keys and its words.
#[derive(Clone, Debug)]
struct Direction {
    /// Which direction of the record.
    which: ArrayDirection,
    /// The mode of what it goes along.
    axis: ModeKey,
    /// The axis of a fresh take.
    default_axis: Axis3,
    /// Its count field.
    count: FieldKey,
    /// The caption of its count.
    count_caption: Key,
    /// The count of a fresh take.
    count_default: f64,
    /// Its step fields along the axes.
    steps: Axes<FieldKey>,
    /// The edge it goes along when it goes along an edge.
    edge: SlotKey,
    /// Its step along that edge.
    along: FieldKey,
    /// The caption of its step.
    step_caption: Key,
    /// When it is used: always for the first, by the switches for the others.
    used: Shown,
}

/// The pitch of a fresh take: 25 mm, the old command's default.
const PITCH: f64 = 25.0;

/// The volume of the 40 x 30 x 10 block of the contract, mm^3.
const BLOCK_VOLUME: f64 = 12000.0;

/// The keys of the linear pattern's spec.
#[derive(Clone, Debug)]
struct LinearKeys {
    body: SlotKey,
    features: SlotKey,
    apart: SwitchKey,
    second: SwitchKey,
    third: SwitchKey,
    choices: AxisChoices,
    directions: Vec<Direction>,
}

/// What one direction is written with besides its record: its prefix, its axis of a fresh take, its captions, its
/// count of a fresh take, when it is used.
struct DirectionDecl {
    which: ArrayDirection,
    suffix: &'static str,
    default_axis: Axis3,
    count_caption: Key,
    count_default: f64,
    step_caption: Key,
    used: Shown,
}

impl LinearKeys {
    /// The slots the pattern holds what it copies in.
    fn copied(&self) -> CopiedSlots<'_> {
        CopiedSlots { body: &self.body, features: &self.features }
    }
}

impl Direction {
    fn new(decl: DirectionDecl) -> Result<Direction, PartFault> {
        let named = |stem: &str| format!("{stem}{}", decl.suffix);
        Ok(Direction {
            which: decl.which,
            axis: ModeKey::new(&named("axis"))?,
            default_axis: decl.default_axis,
            count: FieldKey::new(&named("copies"))?,
            count_caption: decl.count_caption,
            count_default: decl.count_default,
            steps: Axes::coded(|axis| FieldKey::new(&format!("{}-{axis}", named("step"))))?,
            edge: SlotKey::new(&named("edge"))?,
            along: FieldKey::new(&named("along"))?,
            step_caption: decl.step_caption,
            used: decl.used,
        })
    }
}

impl LinearKeys {
    fn new() -> Result<LinearKeys, PartFault> {
        let second = SwitchKey::new("second")?;
        let third = SwitchKey::new("third")?;
        let on = |key: &SwitchKey| Condition::Switch(SwitchIs { key: key.clone(), is: Lit::On });
        let directions = vec![
            Direction::new(DirectionDecl {
                which: ArrayDirection::First,
                suffix: "",
                default_axis: Axis3::X,
                count_caption: key!("cmd-copies"),
                count_default: 3.0,
                step_caption: key!("f-pitch"),
                used: Shown::Always,
            })?,
            Direction::new(DirectionDecl {
                which: ArrayDirection::Second,
                suffix: "-2",
                default_axis: Axis3::Y,
                count_caption: key!("f-copies2"),
                count_default: 2.0,
                step_caption: key!("f-pitch2"),
                used: Shown::When(on(&second)),
            })?,
            Direction::new(DirectionDecl {
                which: ArrayDirection::Third,
                suffix: "-3",
                default_axis: Axis3::Z,
                count_caption: key!("f-copies3"),
                count_default: 2.0,
                step_caption: key!("f-pitch3"),
                used: Shown::When(Condition::All(vec![on(&second), on(&third)])),
            })?,
        ];
        Ok(LinearKeys {
            body: SlotKey::new("body")?,
            features: SlotKey::new("features")?,
            apart: SwitchKey::new("apart")?,
            second,
            third,
            choices: AxisChoices::new()?,
            directions,
        })
    }
}

/// The directions of the pattern in its box ([`pattern_directions`]): its axis, its copies, its pitch; the first open,
/// every one after it folded and off until its title is pressed.
fn directions_layout(keys: &LinearKeys) -> BoxLayout {
    let switches = [None, Some(&keys.second), Some(&keys.third)];
    let directions = keys
        .directions
        .iter()
        .zip(switches)
        .map(|(direction, switch)| {
            let pitch = Axis3::ALL.into_iter().map(|axis| direction.steps.of(axis)).chain([&direction.along]);
            PatternDirection {
                opens: switch.map_or(Opens::Open, |key| Opens::BySwitch(key.clone())),
                rows: vec![
                    BoxRow::captioned(builtin(key!("box-axis"))).option(BoxOption::Mode(direction.axis.clone())),
                    BoxRow { caption: Some(builtin(key!("cmd-copies"))), ..BoxRow::of(&direction.count) },
                    BoxRow {
                        caption: Some(builtin(key!("f-pitch"))),
                        cells: pitch
                            .map(|key| BoxCell::Field(BoxField { key: key.clone(), tag: None, reference: None }))
                            .collect(),
                    },
                ],
            }
        })
        .collect();
    pattern_directions(directions)
}

/// The linear pattern tool.
struct LinearTool {
    spec: ToolSpec,
    keys: LinearKeys,
}

impl LinearTool {
    fn new() -> Result<LinearTool, PartFault> {
        let keys = LinearKeys::new()?;
        let mut spec = command_spec(
            id(ARRAY_LINEAR)?,
            crate::commands::head_of(ARRAY_LINEAR)?,
            ProductKind::Operation(OpKind::Feature(FeatureCode::LinearArray)),
        );
        spec.switches = vec![
            apart_switch(keys.apart.clone()),
            SwitchSpec {
                look: qymcad_tool::SwitchLook::Tick,
                key: keys.second.clone(),
                word: builtin(key!("part-array-second")),
                default: Lit::Off,
                shown: Shown::Always,
                hint: None,
            },
            SwitchSpec {
                look: qymcad_tool::SwitchLook::Tick,
                key: keys.third.clone(),
                word: builtin(key!("part-array-third")),
                default: Lit::Off,
                shown: Shown::When(Condition::Switch(SwitchIs { key: keys.second.clone(), is: Lit::On })),
                hint: None,
            },
        ];
        let body = body_slot(keys.body.clone(), key!("part-pick-body"));
        spec.slots = vec![body, features_slot(keys.features.clone())];
        for direction in &keys.directions {
            // the axis written short: X, Y, Z, and "Edge"
            let choices = qymcad_tool::kit::row_axis_choices()?;
            spec.modes.push(ModeGroup {
                place: GroupPlace::Row,
                key: direction.axis.clone(),
                // the row of the box that holds the group is captioned "Axis"
                caption: None,
                choices,
                default: keys.choices.of(direction.default_axis),
                shown: direction.used.clone(),
            });
            spec.fields.push(pattern_field(
                direction.count.clone(),
                direction.count_caption,
                OpNumber {
                    kind: FeatureCode::LinearArray,
                    field: FeatureField::Count(direction.which),
                    default: direction.count_default,
                    shown: direction.used.clone(),
                },
            ));
            for axis in Axis3::ALL {
                let chosen = Condition::Mode(ModeIs { group: direction.axis.clone(), choice: keys.choices.of(axis) });
                spec.fields.push(pattern_field(
                    direction.steps.of(axis).clone(),
                    direction.step_caption,
                    OpNumber {
                        kind: FeatureCode::LinearArray,
                        field: FeatureField::Step(ArrayStep { direction: direction.which, axis }),
                        default: PITCH,
                        shown: direction.used.clone().and(chosen),
                    },
                ));
            }
            let by_edge = direction
                .used
                .clone()
                .and(Condition::Mode(ModeIs { group: direction.axis.clone(), choice: keys.choices.edge.clone() }));
            spec.fields.push(pattern_field(
                direction.along.clone(),
                direction.step_caption,
                OpNumber {
                    kind: FeatureCode::LinearArray,
                    field: FeatureField::StepAlong(direction.which),
                    default: PITCH,
                    shown: by_edge.clone(),
                },
            ));
            // An edge alone: a step along an edge is held by the edge's name, so a datum axis or a round face (an
            // axis the picker also offers) has no place in it.
            let words = SlotWords { ask: key!("part-array-pick-edge"), readout: key!("opt-selected-n") };
            spec.slots.push(SlotSpec {
                before: TakesBefore::Never,
                shown: by_edge,
                ..slot(direction.edge.clone(), words, vec![WantKind::Edge])
            });
        }
        spec.reopens = vec![Reopens::Node(FeatureCode::LinearArray)];
        spec.layout = directions_layout(&keys);
        Ok(LinearTool { spec, keys })
    }

    /// The row of one direction as the state holds it: unused, one instance and no step; along an edge, the edge
    /// picked with the step typed for it; along an axis, the step of that axis.
    fn row(direction: &Direction, state: &ToolState, read: &ToolRead<'_>) -> Result<ArrayRow, Wanted> {
        let zero = || Value::literal(0.0);
        if !direction.used.holds(state) {
            return Ok(ArrayRow {
                count: Value::literal(1.0),
                step: RowStep::Vector(XyzValues { x: zero(), y: zero(), z: zero() }),
            });
        }
        let value = |field: &FieldKey| state.input(field).map_or_else(zero, |input| Value::typed(input.clone()));
        let axis = match qymcad_tool::kit::row_axis_chosen(state.choice(&direction.axis), direction.default_axis) {
            qymcad_tool::kit::RowAxis::World(axis) => axis,
            qymcad_tool::kit::RowAxis::Edge => {
                let element = state
                    .values(&direction.edge)
                    .iter()
                    .find_map(element_of)
                    .ok_or_else(|| Wanted::Slot(direction.edge.clone()))?;
                let edge = EdgeStep {
                    body: element.sub.body(),
                    edge: seen_ref(read, element),
                    length: value(&direction.along),
                };
                return Ok(ArrayRow { count: value(&direction.count), step: RowStep::AlongEdge(edge) });
            }
        };
        let step = |each: Axis3| if axis == each { value(direction.steps.of(each)) } else { zero() };
        Ok(ArrayRow {
            count: value(&direction.count),
            step: RowStep::Vector(XyzValues { x: step(Axis3::X), y: step(Axis3::Y), z: step(Axis3::Z) }),
        })
    }

    /// Whether a slot is the edge of a direction.
    fn is_edge_slot(&self, slot: &SlotKey) -> bool {
        self.keys.directions.iter().any(|direction| direction.edge == *slot)
    }
}

impl Tool for LinearTool {
    fn spec(&self) -> &ToolSpec {
        &self.spec
    }

    // a command of the Part opens with the keyboard in its first field, once
    fn keyboard_at_box(&self) -> BoxKeyboard {
        BoxKeyboard::FirstFieldOnce
    }

    fn start(&self, start: &ToolStart, read: &ToolRead<'_>) -> Result<ToolState, Refusal> {
        Ok(body_of_features(start_with_body(&self.spec, start, read)?, self.keys.copied(), read))
    }

    /// An edge a direction goes along is an edge of a body of the part copied, the body copied or another one: the
    /// node reads it on the body it was picked on, so an edge of another part is refused in words.
    fn hit(&self, state: &ToolState, pick: &Pick, read: &ToolRead<'_>) -> HitAnswer {
        if let Some(off) = crate::common::again_lets_go(&self.spec, state, pick, &self.keys.body) {
            return off;
        }
        let answer = usual::fill_by_wants(&self.spec, state, pick);
        if let Some(feature) = feature_hit(&answer, state, self.keys.copied(), read) {
            return feature;
        }
        let (HitAnswer::Fill(put) | HitAnswer::Toggle(put)) = &answer else { return answer };
        if self.is_edge_slot(&put.slot)
            && let Some(source) = state.values(&self.keys.body).first().and_then(body_of)
            && let Some(element) = element_of(&put.value)
            && part_of(read, element.sub.body()) != part_of(read, source)
        {
            return HitAnswer::Refuse(refused(key!("part-element-other-part"), RefusalPlace::Whole));
        }
        answer
    }

    fn pressed(&self, _state: &ToolState, _press: &PressKey, _read: &ToolRead<'_>) -> PressAnswer {
        PressAnswer::Pass
    }

    fn pointer(&self, _state: &ToolState, _at: &Pick, _read: &ToolRead<'_>) -> Follow {
        Follow::Nothing
    }

    /// "Cancelled" said when Esc or Cancel puts it down; the body taken named on the bar, as the released bar said.
    fn derive(&self, state: &ToolState, read: &ToolRead<'_>) -> Derived {
        let words =
            crate::body::body_readout(read, state, &self.keys.body, key!("cmd-taken-body")).into_iter().collect();
        crate::common::command_words(self.spec(), state, Derived { words, ..Derived::default() })
    }

    fn request(&self, state: &ToolState, read: &ToolRead<'_>) -> Draft {
        let inputs = match usual::inputs(&self.spec, state) {
            Ok(inputs) => inputs,
            Err(wanted) => return Draft::Waiting(wanted),
        };
        let Some(Copied { source, features }) = copied(state, self.keys.copied()) else {
            return Draft::Waiting(Wanted::Slot(self.keys.body.clone()));
        };
        let rows: Result<Vec<ArrayRow>, Wanted> =
            self.keys.directions.iter().map(|direction| Self::row(direction, state, read)).collect();
        let mut rows = match rows {
            Ok(rows) => rows.into_iter(),
            Err(wanted) => return Draft::Waiting(wanted),
        };
        let zero = || Value::literal(0.0);
        let unused = || ArrayRow {
            count: Value::literal(1.0),
            step: RowStep::Vector(XyzValues { x: zero(), y: zero(), z: zero() }),
        };
        let first = rows.next().unwrap_or_else(unused);
        let second = rows.next().unwrap_or_else(unused);
        let third = rows.next().unwrap_or_else(unused);
        let keeps = keeps_of(inputs.lit(&self.keys.apart));
        let kind = FeatureKind::LinearArray(LinearArrayFeature { features, source, keeps, first, second, third });
        crate::common::node_draft(inputs, read, kind)
    }

    fn back(&self, state: &ToolState) -> Back {
        usual::release_every_pick(&self.spec, state)
    }

    fn after(&self, _state: &ToolState, _applied: &Made, _read: &ToolRead<'_>) -> After {
        After::PutDown
    }

    /// The values read back, the body into its slot, each direction's axis from the step it holds or its edge from
    /// the edge it goes along, the second and the third switched on when their rows are used.
    fn reopen(&self, target: &ReopenTarget, read: &ToolRead<'_>) -> Result<ToolState, Refusal> {
        let mut state = usual::reopen_from_values(&self.spec, target, read)?;
        let ReopenTarget::Node(node) = target else { return Ok(state) };
        let Some(FeatureKind::LinearArray(array)) = read.doc.node(*node).map(|node| &node.kind) else {
            return Ok(state);
        };
        state.slots.insert(self.keys.body.clone(), SlotFill::of(vec![body_value(array.source)]));
        state.slots.insert(self.keys.features.clone(), SlotFill::of(feature_rows(&array.features)));
        state.switches.insert(self.keys.apart.clone(), apart_of(array.keeps));
        let rows = [&array.first, &array.second, &array.third];
        for (direction, row) in self.keys.directions.iter().zip(rows) {
            let choice = match &row.step {
                RowStep::Vector(step) => self.keys.choices.of(Axis3::ALL
                    .into_iter()
                    .find(|axis| !is_zero(step.along(*axis)))
                    .unwrap_or(direction.default_axis)),
                RowStep::AlongEdge(along) => {
                    let body = along.body;
                    let values = picked_names(&along.edge)
                        .into_iter()
                        .map(|name| {
                            SlotValue::Item(Picked { item: ItemRef::Body(body), sub: Some(SubRef::edge(body, name)) })
                        })
                        .collect();
                    state.slots.insert(direction.edge.clone(), SlotFill::of(values));
                    self.keys.choices.edge.clone()
                }
            };
            state.modes.insert(direction.axis.clone(), choice);
        }
        let used = |row: &ArrayRow| if is_one(&row.count) { Lit::Off } else { Lit::On };
        let second = used(&array.second);
        state.switches.insert(self.keys.second.clone(), second);
        let third = if second == Lit::On { used(&array.third) } else { Lit::Off };
        state.switches.insert(self.keys.third.clone(), third);
        Ok(state)
    }
}

/// The contract of the linear pattern on the 40 x 30 x 10 block. By default every copy is a body of its own: three
/// copies along any axis are three bodies of 12000 however near they stand; a second direction of two makes six, a
/// third of two twelve; the third is shown only with the second on. With "As new bodies" off the copies unite: three
/// along X at the pitch of 25, nearer than the block is long, overlap into one block 90 long; along Y into one 80 wide;
/// along Z, 25 apart over a height of 10, they stand apart as three pieces of one body. Along an edge with no edge
/// clicked the tool waits for one. Four copies typed on the pattern reopened make four bodies, and a sketch laid on the
/// first block after it follows them. A first dimension of 50 makes each body 15000.
fn linear_contract(tool: &LinearTool) -> Result<ToolContract, PartFault> {
    let row = copies(3, BLOCK_VOLUME);
    let grid = copies(6, BLOCK_VOLUME);
    let layers = copies(12, BLOCK_VOLUME);
    let keys = &tool.keys;
    let case = |field: &FieldKey, outcome: Outcome| FieldCase { field: field.clone(), typical: PITCH, outcome };
    let mut typical = Vec::new();
    let counts = [row.clone(), grid.clone(), layers];
    let mut modes = Vec::new();
    let mut united = Vec::new();
    for (direction, count) in keys.directions.iter().zip(counts) {
        typical.push(FieldCase {
            field: direction.count.clone(),
            typical: direction.count_default,
            outcome: count.clone(),
        });
        for axis in Axis3::ALL {
            typical.push(case(direction.steps.of(axis), count.clone()));
        }
        if direction.which == ArrayDirection::First {
            modes.push(ModeCase {
                mode: ModeIs { group: direction.axis.clone(), choice: keys.choices.edge.clone() },
                outcome: ModeOutcome::Refuses(RefusalKind::Said(builtin(key!("part-array-pick-edge")))),
            });
            // apart, the three copies along Y or Z are three bodies wherever they stand
            for choice in [&keys.choices.along.y, &keys.choices.along.z] {
                modes.push(ModeCase {
                    mode: ModeIs { group: direction.axis.clone(), choice: choice.clone() },
                    outcome: ModeOutcome::Builds(row.clone()),
                });
            }
            // united, the three copies at the pitch of 25 overlap into one block 90 long along X and 80 wide along Y;
            // along Z, 25 apart over a height of 10, they stand apart as three pieces of one body
            let along = |choice: &ChoiceKey, outcome: Outcome| SwitchCase {
                mode: Some(ModeIs { group: direction.axis.clone(), choice: choice.clone() }),
                switch: SwitchIs { key: keys.apart.clone(), is: Lit::Off },
                outcome: ModeOutcome::Builds(outcome),
            };
            united.push(along(&keys.choices.along.x, row_body(27000.0, Point3 { x: 90.0, y: 30.0, z: 10.0 })));
            united.push(along(&keys.choices.along.y, row_body(32000.0, Point3 { x: 40.0, y: 80.0, z: 10.0 })));
            united.push(along(&keys.choices.along.z, pieces(3, 36000.0)));
        }
    }
    let first_count = keys.directions.first().map(|direction| direction.count.clone());
    let reopened: Vec<FieldCase> = first_count
        .map(|field| FieldCase { field, typical: 4.0, outcome: copies(4, BLOCK_VOLUME) })
        .into_iter()
        .collect();
    let mut switches = vec![SwitchCase {
        mode: None,
        switch: SwitchIs { key: keys.second.clone(), is: Lit::On },
        outcome: ModeOutcome::Builds(grid),
    }];
    // the third direction is shown only with the second on, so a person never ticks it alone: no case of its own
    switches.extend(united);
    Ok(ToolContract {
        taken: qymcad_tool::TakenBy::Command,
        fixtures: Vec::new(),
        items: Vec::new(),
        sequences: Vec::new(),
        dependency: Some(follows_unchanged(sketch_on(BLOCK.top())?, &reopened, &row)),
        reopened,
        switches,
        tool: tool.spec.id.clone(),
        fixture: Fixture::Block.of()?,
        picks: vec![Aim::Face(BLOCK.top())],
        // the box of the pattern stands over the point an empty click usually lands on: the click goes below it
        wrong: vec![WrongAim { aim: Aim::Space(NOWHERE_LOW), refused: RefusalKind::Missed }],
        typical,
        words: Vec::new(),
        modes,
        result: row.clone(),
        node: Some(FeatureCode::LinearArray),
        undo: Some(builtin(key!("f-operation"))),
        undo_steps: 1,
        kernel_refusal: None,
        upstream: Some(Upstream { change: UpstreamChange::SketchDimension { to: 50.0 }, outcome: copies(3, 15000.0) }),
        contexts: Vec::new(),
        curves: Vec::new(),
        budget: BUDGET,
        skips: vec![Skip { point: ContractPoint::ValidValues, why: SkipWhy::HiddenByDefault }],
    })
}

/// The linear pattern tool and its contract.
pub(in crate::body) fn linear() -> Result<Built, PartFault> {
    let tool = LinearTool::new()?;
    let contract = linear_contract(&tool)?;
    Ok(Built { tool: Arc::new(tool), contract })
}
