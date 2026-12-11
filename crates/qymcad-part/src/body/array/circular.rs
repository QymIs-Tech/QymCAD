//! The circular pattern of a body: copies filling an angle about an axis of the part (X, Y or Z), a datum axis, a
//! line of a sketch, or an axis taken off the body copied - a straight or round edge, a round face, two vertices
//! clicked one after the other - read at every rebuild so the copies follow it. The one job owned here: the circular
//! pattern tool, its spec, hooks and contract.

use std::sync::Arc;

use qymcad_doc::{
    ArrayAxis, ArrayDirection, Axis3, CircularArrayFeature, FeatureCode, FeatureField, FeatureKind, Refusal,
};
use qymcad_math::Point3;
use qymcad_phrase::{Phrase, key};
use qymcad_pick::{AxisRef, PickScope, WantKind};
use qymcad_tool::kit::RingAxis;
use qymcad_tool::{
    After, Aim, Back, BoxKeyboard, ChoiceKey, Derived, Draft, FieldCase, FieldKey, Follow, HitAnswer, Lit, Made,
    ModeKey, ModeOutcome, Need, OpKind, Pick, PressAnswer, PressKey, ProductKind, ReopenTarget, Reopens, RowKind,
    Shown, SlotFill, SlotKey, SlotSpec, SlotValue, SwitchCase, SwitchIs, SwitchKey, Takes, Tool, ToolContract,
    ToolRead, ToolSpec, ToolStart, ToolState, Upstream, UpstreamChange, Wanted, usual,
};

use super::super::{
    ARRAY_CIRCULAR, BUDGET, Built, Fixture, body_slot, body_value, command_spec, empty_click, id, start_with_body,
};
use super::{OpNumber, apart_of, apart_switch, copies, keeps_of, pattern_field, pieces};
use crate::body::copied::{Copied, CopiedSlots, body_of_features, copied, feature_hit, feature_rows, features_slot};
use crate::common::{PartFault, SlotWords, builtin, edited_kind, follows_unchanged, part_of, sketch_on, slot};

/// The keys of the circular pattern's spec.
#[derive(Clone, Debug)]
struct CircularKeys {
    body: SlotKey,
    features: SlotKey,
    axis: SlotKey,
    count: FieldKey,
    angle: FieldKey,
    apart: SwitchKey,
    /// The axis of the part the copies turn about while no axis is picked.
    about: ModeKey,
}

impl CircularKeys {
    /// The slots the pattern holds what it copies in.
    fn copied(&self) -> CopiedSlots<'_> {
        CopiedSlots { body: &self.body, features: &self.features }
    }
}

/// The copies of a fresh take: six, the old command's default.
const RING_COPIES: f64 = 6.0;

/// The angle of a fresh take: the whole turn.
const WHOLE_TURN: f64 = 360.0;

/// The circular pattern tool.
struct CircularTool {
    spec: ToolSpec,
    keys: CircularKeys,
}

impl CircularTool {
    fn new() -> Result<CircularTool, PartFault> {
        let keys = CircularKeys {
            body: SlotKey::new("body")?,
            features: SlotKey::new("features")?,
            axis: SlotKey::new("axis")?,
            count: FieldKey::new("copies")?,
            angle: FieldKey::new("angle")?,
            apart: SwitchKey::new("apart")?,
            about: ModeKey::new("about")?,
        };
        let mut spec = command_spec(
            id(ARRAY_CIRCULAR)?,
            crate::commands::head_of(ARRAY_CIRCULAR)?,
            ProductKind::Operation(OpKind::Feature(FeatureCode::CircularArray)),
        );
        let mut axis = SlotSpec {
            rows: vec![RowKind::Axis],
            takes: Takes::Many { max: Some(2) },
            need: Need::Optional,
            ..slot(
                keys.axis.clone(),
                SlotWords { ask: key!("cmd-array-axis-hint"), readout: key!("opt-selected-n") },
                vec![
                    WantKind::Axis,
                    WantKind::Edge,
                    WantKind::AnyVertex,
                    WantKind::Sketch(qymcad_pick::SketchKind::Curve),
                ],
            )
        };
        // an edge of another part is seen by the pick and judged by the hit: taken in context, else refused in words
        axis.wants.scope = PickScope::AnyVisible;
        let body = body_slot(keys.body.clone(), key!("part-pick-body"));
        spec.slots = vec![body, features_slot(keys.features.clone()), axis];
        let number = |field: FeatureField, default: f64| OpNumber {
            kind: FeatureCode::CircularArray,
            field,
            default,
            shown: Shown::Always,
        };
        spec.fields = vec![
            pattern_field(
                keys.count.clone(),
                key!("cmd-copies"),
                number(FeatureField::Count(ArrayDirection::First), RING_COPIES),
            ),
            pattern_field(keys.angle.clone(), key!("f-angle"), number(FeatureField::Angle, WHOLE_TURN)),
        ];
        spec.switches = vec![apart_switch(keys.apart.clone())];
        // the axis of the part turned about while none is picked: Z by default, X or Y chosen, or "Pick an axis" -
        // the tool then waits for a click on one; the same list as the circular pattern of components offers
        spec.modes = vec![qymcad_tool::ModeGroup {
            place: qymcad_tool::GroupPlace::Row,
            key: keys.about.clone(),
            caption: Some(builtin(key!("box-axis"))),
            choices: qymcad_tool::kit::ring_axis_choices()?,
            default: ChoiceKey::new(qymcad_tool::kit::axis_code(Axis3::Z))?,
            shown: Shown::When(qymcad_tool::Condition::Empty(keys.axis.clone())),
        }];
        spec.reopens = vec![Reopens::Node(FeatureCode::CircularArray)];
        Ok(CircularTool { spec, keys })
    }

    /// The axis the axis slot holds ([`usual::picked_axis`]): a datum axis, a line of a sketch, an axis taken off the
    /// body, one vertex waiting for the second, or nothing.
    fn axis_held(&self, state: &ToolState, read: &ToolRead<'_>) -> Result<Option<ArrayAxis>, Wanted> {
        Ok(match usual::picked_axis(state.values(&self.keys.axis), read) {
            usual::PickedAxis::Datum(axis) => Some(ArrayAxis::Datum(axis)),
            usual::PickedAxis::Line(line) => Some(ArrayAxis::Line(line)),
            usual::PickedAxis::Body(on) => Some(ArrayAxis::Body(on)),
            usual::PickedAxis::Waits => return Err(Wanted::Slot(self.keys.axis.clone())),
            usual::PickedAxis::Nothing => None,
        })
    }
}

/// The axis of the part chosen on the bar; Z for "Pick an axis", which the request asks a pick for before it reads
/// this.
fn part_axis(choice: Option<&ChoiceKey>) -> ArrayAxis {
    ArrayAxis::Part(qymcad_tool::kit::axis_chosen(choice, Axis3::Z))
}

/// The axis stored by the pattern reopened, when it is one taken off its body: kept when the slot could not be given it
/// back, so Enter unchanged does not turn the copies about the part's Z axis.
fn stored_body_axis(state: &ToolState, read: &ToolRead<'_>) -> Option<ArrayAxis> {
    match edited_kind(state, read) {
        Some(FeatureKind::CircularArray(CircularArrayFeature { axis: axis @ ArrayAxis::Body(_), .. })) => {
            Some(axis.clone())
        }
        Some(_) | None => None,
    }
}

impl Tool for CircularTool {
    fn spec(&self) -> &ToolSpec {
        &self.spec
    }

    // a command of the Part opens with the keyboard in its first field, once
    fn keyboard_at_box(&self) -> BoxKeyboard {
        BoxKeyboard::FirstFieldOnce
    }

    fn start(&self, start: &ToolStart, read: &ToolRead<'_>) -> Result<ToolState, Refusal> {
        let state = body_of_features(start_with_body(&self.spec, start, read)?, self.keys.copied(), read);
        let home = state.values(&self.keys.body).first().and_then(SlotValue::body).and_then(|body| part_of(read, body));
        Ok(crate::common::kept_axis_picks(state, &self.keys.axis, read, home))
    }

    /// An edge, a round face or a vertex picked for the axis is of a body of the part copied, the body copied or
    /// another one: the node reads its axis on the body it was picked on; an edge of another part is taken while the
    /// person designs in context ([`crate::common::foreign_axis_pick`]), anything else of another part is refused in
    /// words.
    /// Two vertices one after the other make the axis through them. The body clicked again (a face of it) is let go.
    fn hit(&self, state: &ToolState, pick: &Pick, read: &ToolRead<'_>) -> HitAnswer {
        let answer = usual::fill_by_wants(&self.spec, state, pick);
        if let Some(feature) = feature_hit(&answer, state, self.keys.copied(), read) {
            return feature;
        }
        // a click the axis takes - an edge or a vertex of the body copied - is the axis, never the body clicked again
        let to_axis = matches!(&answer, HitAnswer::Fill(put) | HitAnswer::Toggle(put) if put.slot == self.keys.axis);
        if !to_axis && let Some(off) = crate::common::again_lets_go(&self.spec, state, pick, &self.keys.body) {
            return off;
        }
        let (HitAnswer::Fill(put) | HitAnswer::Toggle(put)) = &answer else { return answer };
        if put.slot != self.keys.axis {
            return answer;
        }
        if let Some(source) = state.values(&self.keys.body).first().and_then(SlotValue::body)
            && let Some(refusal) = crate::common::foreign_axis_pick(&put.value, read, part_of(read, source))
        {
            return HitAnswer::Refuse(refusal);
        }
        usual::axis_hit(state, &self.keys.axis, answer, read)
    }

    fn pressed(&self, _state: &ToolState, _press: &PressKey, _read: &ToolRead<'_>) -> PressAnswer {
        PressAnswer::Pass
    }

    fn pointer(&self, _state: &ToolState, _at: &Pick, _read: &ToolRead<'_>) -> Follow {
        Follow::Nothing
    }

    /// "Cancelled" said when Esc or Cancel puts it down, as the released command said; a datum axis taken named on the
    /// bar, as the released bar named the axis picked ("Axis: name"); an edge or two points taken stay counted. The body
    /// taken named on the bar, as the released bar said.
    fn derive(&self, state: &ToolState, read: &ToolRead<'_>) -> Derived {
        let naming = usual::SlotNaming { slot: self.keys.axis.clone(), words: key!("cmd-axis-is"), arg: "what" };
        let axis = usual::named_readout(&read.doc, state, &naming);
        // with no axis picked the copies turn about world Z, and the bar says so, as the released bar did
        // (`NoAxisPicked::WorldZ`), what a pick would take under the pointer
        // (a pattern reopened about an axis of its body it keeps says nothing so)
        let world_z = usual::slot_asks(state, &self.keys.axis, Phrase::new(key!("cmd-axis-world-z")))
            .filter(|_| stored_body_axis(state, read).is_none())
            .filter(|_| {
                let about = state.modes.get(&self.keys.about);
                qymcad_tool::kit::ring_axis_chosen(about, Axis3::Z) == RingAxis::World(Axis3::Z)
            });
        let words = crate::body::body_readout(read, state, &self.keys.body, key!("cmd-taken-body"))
            .into_iter()
            .chain(axis)
            .chain(world_z)
            .collect();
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
        let about = inputs.choice(&self.keys.about);
        let axis = match self.axis_held(state, read) {
            Ok(Some(axis)) => axis,
            Ok(None) => match stored_body_axis(state, read) {
                Some(stored) => stored,
                None => match qymcad_tool::kit::ring_axis_chosen(about, Axis3::Z) {
                    RingAxis::World(_) => part_axis(about),
                    RingAxis::Picked => return Draft::Waiting(Wanted::Slot(self.keys.axis.clone())),
                },
            },
            Err(wanted) => return Draft::Waiting(wanted),
        };
        let Some(count) = inputs.value(&self.keys.count) else {
            return Draft::Waiting(Wanted::Field(self.keys.count.clone()));
        };
        let Some(angle) = inputs.value(&self.keys.angle) else {
            return Draft::Waiting(Wanted::Field(self.keys.angle.clone()));
        };
        let keeps = keeps_of(inputs.lit(&self.keys.apart));
        let kind = FeatureKind::CircularArray(CircularArrayFeature { features, source, keeps, count, angle, axis });
        crate::common::node_draft(inputs, read, kind)
    }

    fn back(&self, state: &ToolState) -> Back {
        usual::release_every_pick(&self.spec, state)
    }

    fn after(&self, _state: &ToolState, _applied: &Made, _read: &ToolRead<'_>) -> After {
        After::PutDown
    }

    /// The values read back, the body into its slot and the axis it turns about: a datum axis, or the edge, the face or
    /// the vertices of the body it was taken off.
    fn reopen(&self, target: &ReopenTarget, read: &ToolRead<'_>) -> Result<ToolState, Refusal> {
        let mut state = usual::reopen_from_values(&self.spec, target, read)?;
        if let ReopenTarget::Node(node) = target
            && let Some(node) = read.doc.node(*node)
            && let FeatureKind::CircularArray(array) = &node.kind
        {
            state.slots.insert(self.keys.body.clone(), SlotFill::of(vec![body_value(array.source)]));
            state.slots.insert(self.keys.features.clone(), SlotFill::of(feature_rows(&array.features)));
            let axis = match &array.axis {
                ArrayAxis::Part(along) => {
                    if let Ok(choice) = ChoiceKey::new(qymcad_tool::kit::axis_code(*along)) {
                        state.modes.insert(self.keys.about.clone(), choice);
                    }
                    Vec::new()
                }
                ArrayAxis::Datum(axis) => vec![SlotValue::Axis(AxisRef::Datum(*axis))],
                ArrayAxis::Line(line) => usual::line_value(read.doc, *line),
                ArrayAxis::Body(on) => usual::axis_values(on),
            };
            state.slots.insert(self.keys.axis.clone(), SlotFill::of(axis));
            state.switches.insert(self.keys.apart.clone(), apart_of(array.keeps));
        }
        Ok(state)
    }
}

/// The contract of the circular pattern on the block off the axis: "Pick an axis" chosen, the body and then its top
/// edge along X clicked make six copies about that edge; six copies of the 40 x 20 x 10 block turned the
/// whole way about the vertical axis, each a body of its own; with "As new bodies" off, six pieces of one body. Four
/// copies typed on the pattern reopened make four bodies, and a sketch laid on the first after it follows them; a
/// first dimension of 50 makes each 10000 mm^3.
fn circular_contract(tool: &CircularTool) -> Result<ToolContract, PartFault> {
    let ring = copies(6, 8000.0);
    let case = |field: &FieldKey, typical: f64| FieldCase { field: field.clone(), typical, outcome: ring.clone() };
    let reopened = vec![FieldCase { field: tool.keys.count.clone(), typical: 4.0, outcome: copies(4, 8000.0) }];
    let united = SwitchCase {
        mode: None,
        switch: SwitchIs { key: tool.keys.apart.clone(), is: Lit::Off },
        outcome: ModeOutcome::Builds(pieces(6, 48000.0)),
    };
    let about = |along: Axis3| -> Result<qymcad_tool::ModeIs, PartFault> {
        Ok(qymcad_tool::ModeIs {
            group: tool.keys.about.clone(),
            choice: ChoiceKey::new(qymcad_tool::kit::axis_code(along))?,
        })
    };
    // about Y the block 200 to 240 off the axis turns clear of itself as about Z; about X its section, 20 across Y
    // and 10 up from the axis, turns over itself: six copies united are one body of 40 x 507.18 mm^2 (the union of the
    // six sections turned by 60 deg, measured by a polygon union)
    let modes = vec![
        qymcad_tool::ModeCase { mode: about(Axis3::X)?, outcome: ModeOutcome::Builds(ring.clone()) },
        qymcad_tool::ModeCase { mode: about(Axis3::Y)?, outcome: ModeOutcome::Builds(ring.clone()) },
    ];
    let united_about_x = SwitchCase {
        mode: Some(about(Axis3::X)?),
        switch: SwitchIs { key: tool.keys.apart.clone(), is: Lit::Off },
        outcome: ModeOutcome::Builds(pieces(1, 20_287.187)),
    };
    // on a sketch of one curve and no body, a curve clicked is the axis and the body is still asked for
    let curves = qymcad_tool::CurveKind::ALL
        .into_iter()
        .map(|curve| qymcad_tool::CurveCase {
            curve,
            picks: vec![Aim::OnCurve(qymcad_math::Point2 { x: 10.0, y: 0.0 })],
            outcome: ModeOutcome::Refuses(qymcad_tool::RefusalKind::Said(builtin(key!("part-pick-body")))),
        })
        .collect();
    Ok(ToolContract {
        taken: qymcad_tool::TakenBy::Command,
        fixtures: Vec::new(),
        items: Vec::new(),
        sequences: vec![qymcad_tool::SequenceCase {
            fixture: None,
            mode: Some(qymcad_tool::ModeIs {
                group: tool.keys.about.clone(),
                choice: ChoiceKey::new(qymcad_tool::kit::AXIS_PICK)?,
            }),
            switch: None,
            clicks: vec![
                Aim::Face(Point3 { x: 220.0, y: 0.0, z: 10.0 }),
                Aim::Edge(Point3 { x: 220.0, y: -10.0, z: 10.0 }),
            ],
            outcome: qymcad_tool::SequenceOutcome::Builds(ring.clone()),
        }],
        dependency: Some(follows_unchanged(sketch_on(Point3 { x: 220.0, y: 0.0, z: 10.0 })?, &reopened, &ring)),
        reopened,
        switches: vec![united, united_about_x],
        tool: tool.spec.id.clone(),
        fixture: Fixture::BlockOffAxis.of()?,
        picks: vec![Aim::Face(Point3 { x: 220.0, y: 0.0, z: 10.0 })],
        wrong: vec![empty_click()],
        typical: vec![case(&tool.keys.count, RING_COPIES), case(&tool.keys.angle, WHOLE_TURN)],
        words: Vec::new(),
        modes,
        result: ring.clone(),
        node: Some(FeatureCode::CircularArray),
        undo: Some(builtin(key!("f-operation"))),
        undo_steps: 1,
        kernel_refusal: None,
        upstream: Some(Upstream { change: UpstreamChange::SketchDimension { to: 50.0 }, outcome: copies(6, 10000.0) }),
        contexts: Vec::new(),
        curves,
        budget: BUDGET,
        skips: Vec::new(),
    })
}

/// The circular pattern tool and its contract.
pub(in crate::body) fn circular() -> Result<Built, PartFault> {
    let tool = CircularTool::new()?;
    let contract = circular_contract(&tool)?;
    Ok(Built { tool: Arc::new(tool), contract })
}
