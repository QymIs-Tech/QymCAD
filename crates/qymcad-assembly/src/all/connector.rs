//! A connector made on its own, ahead of the joints that will stand on it: one anchor picked (a face, an edge, a
//! vertex, the origin of a component by its row), where on the anchor it stands, its normal kept or flipped, its
//! secondary axis derived from the anchor or laid along a second pick, its turn and its offsets typed at once;
//! reopened from its row, each of these changed in one step. Where on the anchor it stands is offered only for an
//! anchor with a length along its axis (a face, an edge), the secondary axis derived again only for a connector whose
//! axis was picked. The one job owned here: the connector tool, its spec,
//! hooks and contract; the panel of joints takes it by its button. The choice of where on the anchor a connector
//! stands is shared with the joint, whose new connectors are made the same way.

use qymcad_doc::{
    AnyId, AttachPoint, Axis3, ConnectorFacing, ConnectorField, ConnectorLife, ConnectorRec, ConnectorValue, Id,
    Refusal, SecondaryAxis, Value, ValueInput, ValueKey,
};
use qymcad_ops::{
    AssemblyOp, ChangeConnector, ConnectorChange, MadeNumber, NamedValue, NewConnector, OpRequest, SetValue,
    ValueField, ValueOp,
};
use qymcad_phrase::{Key, MessageKey, key};
use qymcad_pick::WantKind;
use qymcad_tool::GroupPlace;
use qymcad_tool::{
    After, AfterApply, Aim, BoxLayout, BoxOption, BoxPlace, BoxRow, BoxSection, Condition, Derived, Editing, Ends,
    FactKey, FieldCase, FieldEntry, FieldKey, FieldOrigin, Flow, HitAnswer, IconId, Lit, Made, ModeGroup, ModeKey,
    ModeOutcome, Need, OpField, Pick, PressAnswer, PressKey, PressSpec, PreviewKind, Product, Remember, ReopenTarget,
    Reopens, RowKind, Shown, SlotFill, SlotKey, SlotValue, SwitchCase, SwitchIs, SwitchKey, SwitchSpec, Tag, ToolRead,
    ToolSpec, ToolStart, ToolState, Wanted, usual,
};

use super::kit::{
    Asked, BLOCK, Basis, Built, Chosen, Counts, Done, FIRST_CORNER, FIRST_EDGE, FIRST_TOP, Follows, Held, MadeAt, ONE,
    Recipe, Records, SlotDraft, Steps, Typed, anchor_of, assembly_and_values, box_number, choices, chosen,
    connector_of, contract, counted, editing, elsewhere, fact, has_extent, head, key_of, level_of, missed_said,
    name_kept, nothing_derived, one_tool, put_down, refused, row_value, said_asked, said_done, slot, when_fact,
    when_on,
};
use crate::common::{KitFault, ToolGroup, bench, builtin, tool_id};
use qymcad_tool::Found;
use qymcad_tool::FrameHooks;

/// The connector made on its own.
pub(crate) const TOOL: &str = "connector";

/// A quarter turn, deg: the turn the bar's button adds, the common case of the turn of a secondary axis.
const QUARTER: f64 = 90.0;
/// A whole turn, deg: the turn after a quarter is added is kept within one.
const WHOLE: f64 = 360.0;

/// Where on its anchor a connector stands, as the bar offers it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Point {
    /// The middle.
    Middle,
    /// The start face.
    Start,
    /// The end face.
    End,
}

impl Chosen for Point {
    const ALL: &'static [Point] = &[Point::Middle, Point::Start, Point::End];

    fn code(self) -> &'static str {
        match self {
            Point::Middle => "middle",
            Point::Start => "start",
            Point::End => "end",
        }
    }

    fn word(self) -> MessageKey {
        builtin(match self {
            Point::Middle => key!("conn-middle"),
            Point::Start => key!("conn-start"),
            Point::End => key!("conn-end"),
        })
    }
}

impl Point {
    /// Where on the anchor it puts a connector.
    fn attach(self) -> AttachPoint {
        match self {
            Point::Middle => AttachPoint::Middle,
            Point::Start => AttachPoint::Start,
            Point::End => AttachPoint::End,
        }
    }

    /// The choice that stands for where a connector stands.
    pub(crate) fn of(point: AttachPoint) -> Point {
        match point {
            AttachPoint::Middle => Point::Middle,
            AttachPoint::Start => Point::Start,
            AttachPoint::End => Point::End,
        }
    }
}

/// The mode group of where on its anchor a connector stands, the middle first.
pub(crate) fn points(key: &ModeKey, caption: Key, shown: Shown) -> Result<ModeGroup, KitFault> {
    Ok(ModeGroup {
        place: GroupPlace::Row,
        key: key.clone(),
        caption: Some(builtin(caption)),
        choices: choices::<Point>()?,
        default: key_of(Point::Middle)?,
        shown,
    })
}

/// Where on the anchor the mode `key` puts a connector.
pub(crate) fn attach(inputs: usual::Inputs<'_>, key: &ModeKey) -> AttachPoint {
    chosen(inputs.choice(key), Point::Middle).attach()
}

/// The new connector a pick gives: on the component of the assembly worked in the pick stands on, at the anchor the
/// pick names, where the mode puts it, its normal as the anchor's, its secondary axis derived from the anchor.
pub(crate) fn new_connector(
    value: &SlotValue,
    point: AttachPoint,
    life: ConnectorLife,
    read: &ToolRead<'_>,
) -> Option<NewConnector> {
    Some(NewConnector {
        owner: level_of(value, read)?,
        anchor: anchor_of(value, read)?,
        point,
        facing: ConnectorFacing::AsAnchor,
        secondary: SecondaryAxis::Derived,
        life,
    })
}

/// The number a field holds with a quarter turn added: a plain number kept within a whole turn, a formula given the
/// quarter on top of what it reads, an empty field the quarter alone. A formula the quarter would nest past the depth
/// a formula may have is written as typed with the quarter on top, so the field says why it is refused instead of the
/// press doing nothing.
pub(crate) fn quarter_more(state: &ToolState, field: &FieldKey) -> FieldEntry {
    quarter_of(state.input(field))
}

/// The entry of a field holding `input` with a quarter turn added ([`quarter_more`]).
fn quarter_of(input: Option<&ValueInput>) -> FieldEntry {
    match input {
        Some(ValueInput::Literal(turn)) => {
            FieldEntry::of_input(&ValueInput::Literal((turn + QUARTER).rem_euclid(WHOLE)), FieldOrigin::Typed)
        }
        Some(input @ ValueInput::Formula(formula)) => match input.plus(QUARTER) {
            Some(more) => FieldEntry::of_input(&more, FieldOrigin::Typed),
            None => FieldEntry::typed(&format!("({}) + {QUARTER}", formula.text()), FieldOrigin::Typed, None),
        },
        None => FieldEntry::of_input(&ValueInput::Literal(QUARTER), FieldOrigin::Typed),
    }
}

/// The value a connector stores under one of its numbers.
pub(crate) fn stored(record: &ConnectorRec, field: ConnectorField) -> &Value {
    match field {
        ConnectorField::Turn => &record.turn,
        ConnectorField::Offset(Axis3::X) => &record.offset.x,
        ConnectorField::Offset(Axis3::Y) => &record.offset.y,
        ConnectorField::Offset(Axis3::Z) => &record.offset.z,
    }
}

/// A field of a number of the connector and the number it writes.
struct Number {
    /// The field.
    key: FieldKey,
    /// The number of the connector.
    field: ConnectorField,
}

/// The fact of a connector whose anchor has a length along its axis, so where on it it stands means something.
const EXTENT: &str = "extent";
/// The fact of a connector whose secondary axis was picked, so it may be derived from the anchor again.
const ALONG: &str = "along";

/// The connector tool.
struct Connector {
    spec: ToolSpec,
    extent: FactKey,
    along: FactKey,
    anchor: SlotKey,
    axis: SlotKey,
    point: ModeKey,
    flip: SwitchKey,
    auto: SwitchKey,
    roll: PressKey,
    numbers: Vec<Number>,
}

impl Connector {
    fn new() -> Result<Connector, KitFault> {
        let bench = bench()?;
        let anchor = SlotKey::new("anchor")?;
        let axis = SlotKey::new("axis")?;
        let point = ModeKey::new("point")?;
        let flip = SwitchKey::new("flip")?;
        let auto = SwitchKey::new("auto")?;
        let roll = PressKey::new("roll")?;
        let extent = fact(EXTENT)?;
        let along = fact(ALONG)?;
        let [turn, x, y, z] = ["turn", "x", "y", "z"].map(FieldKey::new);
        let [turn, x, y, z] = [turn?, x?, y?, z?];
        let numbers = vec![
            Number { key: turn.clone(), field: ConnectorField::Turn },
            Number { key: x.clone(), field: ConnectorField::Offset(Axis3::X) },
            Number { key: y.clone(), field: ConnectorField::Offset(Axis3::Y) },
            Number { key: z.clone(), field: ConnectorField::Offset(Axis3::Z) },
        ];
        let captions = |field: ConnectorField| match field {
            ConnectorField::Turn => key!("box-turn"),
            ConnectorField::Offset(Axis3::X) => key!("j-offset-x"),
            ConnectorField::Offset(Axis3::Y) => key!("j-offset-y"),
            ConnectorField::Offset(Axis3::Z) => key!("j-offset-z"),
        };
        let rows = EndRows {
            point: &point,
            before_roll: Vec::new(),
            roll: &roll,
            after_roll: vec![&flip, &auto],
            turn: &turn,
            shift: [&x, &y, &z],
        };
        let spec = ToolSpec {
            id: tool_id(&bench, TOOL)?,
            head: head(key!("j-conn-made"), IconId::AssemblyJoint, "assembly/02-joints")?,
            flow: Flow::Command,
            modes: vec![points(&point, key!("j-anchor"), Shown::When(when_fact(&extent)))?],
            switches: vec![
                SwitchSpec {
                    look: qymcad_tool::SwitchLook::Tick,
                    key: flip.clone(),
                    word: builtin(key!("jt-flip-axis")),
                    default: Lit::Off,
                    shown: Shown::Always,
                    hint: None,
                },
                SwitchSpec {
                    look: qymcad_tool::SwitchLook::Tick,
                    key: auto.clone(),
                    word: builtin(key!("j-axis-auto")),
                    default: Lit::Off,
                    shown: Shown::When(Condition::All(vec![editing(), when_fact(&along)])),
                    hint: None,
                },
            ],
            // a quarter turn said short, as the box of a joint says it for each of its ends
            presses: vec![roll_press(&roll, Shown::Always)],
            slots: vec![
                slot(SlotDraft {
                    key: anchor.clone(),
                    ask: key!("j-conn-pick"),
                    kinds: vec![WantKind::Face, WantKind::Edge, WantKind::Corner],
                    rows: vec![RowKind::Component],
                    takes: ONE,
                    need: Need::Required,
                    shown: Shown::Always,
                }),
                slot(SlotDraft {
                    key: axis.clone(),
                    ask: key!("j-axis-pick"),
                    kinds: vec![WantKind::Face, WantKind::Edge],
                    rows: Vec::new(),
                    takes: ONE,
                    need: Need::Optional,
                    shown: Shown::When(Condition::Not(Box::new(when_on(&auto)))),
                }),
            ],
            // the numbers stand in a box at the anchor once it is picked: the released pick of a connector had no
            // values before its click, and a box standing over the empty view took the click meant for the model
            fields: numbers
                .iter()
                .map(|one| {
                    let shown = Shown::When(Condition::Filled(anchor.clone()));
                    box_number(&one.key, captions(one.field), OpField::Connector(one.field), shown)
                })
                .collect(),
            handles: Vec::new(),
            ends: Ends::ApplyCancel,
            after_apply: AfterApply::PutDown,
            product: assembly_and_values()?,
            reopens: vec![Reopens::Connector],
            remembers: Remember::Nothing,
            box_place: BoxPlace::BySlot(anchor.clone()),
            // laid in the document while in hand, the assembly solved in each frame, as the released window settled
            // the mechanism in the frame; Enter finishes the gesture, one step
            preview: PreviewKind::Gesture,
            layout: BoxLayout { sections: vec![BoxSection::plain(end_rows(&rows))], foot: Vec::new() },
        };
        Ok(Connector { spec, extent, along, anchor, axis, point, flip, auto, roll, numbers })
    }

    /// The facts of a state: what its anchor stands on (the connector reopened, or the geometry picked) has a length
    /// along its axis; its secondary axis is picked (on the record, or in the slot of the axis).
    fn with_facts(&self, mut state: ToolState, read: &ToolRead<'_>) -> ToolState {
        let held = state.values(&self.anchor).first();
        let record = held.and_then(connector_of).and_then(|id| read.doc.connector(id));
        let extent = match record {
            Some(record) => has_extent(&record.anchor),
            None => held.and_then(|value| anchor_of(value, read)).is_some_and(|anchor| has_extent(&anchor)),
        };
        let along = !state.values(&self.axis).is_empty()
            || record.is_some_and(|record| matches!(record.secondary, SecondaryAxis::Along(_)));
        state.set_fact(&self.extent, Found::from(extent));
        state.set_fact(&self.along, Found::from(along));
        state
    }

    /// Whether the normal is flipped.
    fn facing(&self, inputs: usual::Inputs<'_>) -> ConnectorFacing {
        match inputs.lit(&self.flip) {
            Lit::On => ConnectorFacing::Reversed,
            Lit::Off => ConnectorFacing::AsAnchor,
        }
    }

    /// The secondary axis along the second pick, when one is held.
    fn along(&self, inputs: usual::Inputs<'_>, read: &ToolRead<'_>) -> Option<SecondaryAxis> {
        inputs.items(&self.axis).first().and_then(|value| anchor_of(value, read)).map(SecondaryAxis::Along)
    }

    /// A new connector with its numbers: the connector, then each number typed other than zero, set on it.
    fn made(&self, inputs: usual::Inputs<'_>, read: &ToolRead<'_>) -> Result<OpRequest, Wanted> {
        let point = attach(inputs, &self.point);
        let mut new = inputs
            .items(&self.anchor)
            .first()
            .and_then(|value| new_connector(value, point, ConnectorLife::Standalone, read))
            .ok_or_else(|| Wanted::Slot(self.anchor.clone()))?;
        new.facing = self.facing(inputs);
        if let Some(along) = self.along(inputs, read) {
            new.secondary = along;
        }
        let mut steps = Steps::default();
        let made = steps.next();
        steps.push(None, OpRequest::Assembly(AssemblyOp::AddConnector(new)));
        for one in &self.numbers {
            let Some(input) = inputs.input(&one.key) else { continue };
            let field = ValueField::Connector(one.field);
            if *input != ValueInput::Literal(0.0) {
                steps.made(one.key.code(), MadeAt::first(made), field, input);
            }
            steps.name(one.key.code(), NamedValue::Made(MadeNumber::first(field)), inputs, &one.key);
        }
        steps.request().ok_or_else(|| Wanted::Slot(self.anchor.clone()))
    }

    /// The changes the bar makes to a connector: what it stands on, where on it, its facing, its secondary axis, its
    /// numbers, in one step; nothing changed reads as its turn written as it stands, a step that leaves it as it is (a
    /// change of where it stands would take the side of every joint on it again from where the bodies stand).
    fn changed(&self, inputs: usual::Inputs<'_>, record: &ConnectorRec, read: &ToolRead<'_>) -> OpRequest {
        let connector = record.id;
        let change = |change| OpRequest::Assembly(AssemblyOp::ChangeConnector(ChangeConnector { connector, change }));
        let mut steps = Steps::default();
        if let Some(value) = inputs.items(&self.anchor).first()
            && connector_of(value) != Some(connector)
            && let Some(anchor) = anchor_of(value, read)
        {
            steps.push(Some(self.anchor.code()), change(ConnectorChange::Anchor(anchor)));
        }
        let point = attach(inputs, &self.point);
        if point != record.point {
            steps.push(Some(self.point.code()), change(ConnectorChange::Point(point)));
        }
        let facing = self.facing(inputs);
        if facing != record.facing {
            steps.push(Some(self.flip.code()), change(ConnectorChange::Facing(facing)));
        }
        if let Some(along) = self.along(inputs, read).filter(|along| *along != record.secondary) {
            steps.push(Some(self.axis.code()), change(ConnectorChange::Secondary(along)));
        } else if inputs.lit(&self.auto) == Lit::On && record.secondary != SecondaryAxis::Derived {
            steps.push(Some(self.auto.code()), change(ConnectorChange::Secondary(SecondaryAxis::Derived)));
        }
        for one in &self.numbers {
            let key = ValueKey::Connector(ConnectorValue { connector, field: one.field });
            let stored = stored(record, one.field);
            steps.set(Typed {
                at: one.key.code(),
                key: key.clone(),
                stored: Some(stored),
                input: inputs.input(&one.key),
            });
            if !name_kept(read, &key, inputs, &one.key) {
                steps.name(one.key.code(), NamedValue::Stored(key), inputs, &one.key);
            }
        }
        let kept = || {
            let key = ValueKey::Connector(ConnectorValue { connector, field: ConnectorField::Turn });
            OpRequest::Value(ValueOp::SetValue(SetValue { key, input: record.turn.input().clone() }))
        };
        steps.request().unwrap_or_else(kept)
    }

    /// The state of a connector reopened: its numbers read back, the connector itself in the anchor slot (a pick
    /// there re-anchors it), where it stands into the mode, its facing into the flip.
    fn reopened(&self, id: Id<ConnectorRec>, read: &ToolRead<'_>) -> Result<ToolState, Refusal> {
        let mut state = usual::reopen_from_values(&self.spec, &ReopenTarget::Connector(id), read)?;
        let Some(record) = read.doc.connector(id) else { return Ok(state) };
        state.slots.insert(self.anchor.clone(), SlotFill::of(vec![row_value(AnyId::Connector(id))]));
        if let Ok(point) = key_of(Point::of(record.point)) {
            state.modes.insert(self.point.clone(), point);
        }
        let flipped = if record.facing == ConnectorFacing::Reversed { Lit::On } else { Lit::Off };
        state.switches.insert(self.flip.clone(), flipped);
        Ok(self.with_facts(state, read))
    }
}

impl Recipe for Connector {
    fn cancelled(&self, _state: &ToolState) -> Option<Key> {
        Some(key!("j-conn-off"))
    }

    fn spec(&self) -> &ToolSpec {
        &self.spec
    }

    fn start(&self, start: &ToolStart, read: &ToolRead<'_>) -> Result<ToolState, Refusal> {
        Ok(self.with_facts(usual::start_from_selection(&self.spec, start), read))
    }

    /// A pick whose anchor the last rebuild cannot tell yet (a vertex of a body not built) takes nothing and says
    /// nothing, as the released click of a connector returned silently on geometry not ready
    /// (`joint_pick_anchor_click`); a pick taken tells what the connector stands on and whether its axis is picked.
    fn hit(&self, state: &ToolState, pick: &Pick, read: &ToolRead<'_>) -> HitAnswer {
        let answer = usual::fill_by_wants(&self.spec, state, pick);
        let HitAnswer::Fill(put) = &answer else { return answer };
        if anchor_of(&put.value, read).is_none() {
            return HitAnswer::Pass;
        }
        let mut next = state.clone();
        next.slots.insert(put.slot.clone(), SlotFill::of(vec![put.value]));
        HitAnswer::Replace(Box::new(self.with_facts(next, read)))
    }

    /// The quarter turn adds 90 deg to the turn.
    fn pressed(&self, state: &ToolState, press: &PressKey, _read: &ToolRead<'_>) -> PressAnswer {
        let Some(turn) = self.numbers.iter().find(|one| one.field == ConnectorField::Turn) else {
            return PressAnswer::Pass;
        };
        if *press != self.roll {
            return PressAnswer::Pass;
        }
        let mut next = state.clone();
        next.fields.insert(turn.key.clone(), quarter_more(state, &turn.key));
        PressAnswer::Replace(Box::new(next))
    }

    /// A new connector says it is made once it is applied, as the released click said (`j-conn-made-ok`).
    /// A new connector says once what to click while it holds no anchor, then that it is made once applied, in the
    /// released words (`start_conn_pick_armed`, `joint_pick_anchor_click`).
    /// The sort of anchor is inferred under the cursor, and the bar says so, as the released bar did ("Anchor:
    /// inferred under the cursor").
    fn derive(&self, state: &ToolState, _read: &ToolRead<'_>) -> Derived {
        let derived = Derived { bar_says: vec![super::kit::anchor_inferred()], ..nothing_derived() };
        let derived = said_done(derived, state, &Done::Connector);
        said_asked(derived, state, state.values(&self.anchor).is_empty().then_some(Asked::Connector))
    }

    /// A connector that stays when the joints standing on it go, with its numbers; a reopened one, changed.
    fn build(&self, inputs: usual::Inputs<'_>, read: &ToolRead<'_>) -> Result<Product, Wanted> {
        let request = match inputs.editing() {
            Editing::Connector(id) => match read.doc.connector(id) {
                Some(record) => self.changed(inputs, record, read),
                None => return Err(Wanted::Slot(self.anchor.clone())),
            },
            Editing::New
            | Editing::Node(_)
            | Editing::Joint(_)
            | Editing::Relation(_)
            | Editing::SketchItem(_)
            | Editing::CompPattern(_)
            | Editing::Param(_)
            | Editing::Mate(_)
            | Editing::AddOn(_) => self.made(inputs, read)?,
        };
        Ok(Product::Operation(Box::new(request)))
    }

    fn reopen(&self, target: &ReopenTarget, read: &ToolRead<'_>) -> Result<ToolState, Refusal> {
        match *target {
            ReopenTarget::Connector(id) => self.reopened(id, read),
            ReopenTarget::Node(_)
            | ReopenTarget::Joint(_)
            | ReopenTarget::Relation(_)
            | ReopenTarget::SketchItem(_)
            | ReopenTarget::CompPattern(_)
            | ReopenTarget::Mate(_)
            | ReopenTarget::AddOn(_) => usual::reopen_from_values(&self.spec, target, read),
        }
    }

    fn after(&self, _state: &ToolState, _made: &Made, _read: &ToolRead<'_>) -> After {
        put_down()
    }

    fn frame(&self) -> Option<&dyn FrameHooks> {
        Some(self)
    }
}

impl FrameHooks for Connector {
    /// A click on nothing is refused as the joint's ([`super::joint`]): the released pick of a connector's anchor was
    /// the joint's (`joint_pick_inferred_click`).
    fn missed(&self, _state: &ToolState) -> Option<Refusal> {
        Some(refused(key!("vp-miss-face-cancel")))
    }
}

/// The contract of the connector: one on the top face of the block, with a turn and an offset typed at once; flipped,
/// one too; reopened, its turn changed; the parts are as they were. On an edge of the block, on a corner of it and on
/// the row of the block (its origin), one connector each.
fn built() -> Result<Built, KitFault> {
    let tool = Connector::new()?;
    let records = Records { mates: Some(0), connectors: Some(1), relations: Some(0) };
    let made = counted(&Counts { parts: 1, grounded: 0, joints: 0, assemblies: 0 }, records);
    let on = |aim: Aim| elsewhere("block-in-assembly", vec![aim], made.clone());
    let fixtures = vec![on(Aim::Edge(FIRST_EDGE))?, on(Aim::Vertex(FIRST_CORNER))?, on(Aim::Named(BLOCK.to_owned()))?];
    let case = |one: &Number, typical: f64| FieldCase { field: one.key.clone(), typical, outcome: made.clone() };
    let typical: Vec<FieldCase> =
        tool.numbers.iter().map(|one| case(one, if one.field == ConnectorField::Turn { 30.0 } else { 5.0 })).collect();
    let mut contract = contract(Basis {
        tool: tool.spec.id.clone(),
        fixture: "block-in-assembly",
        picks: vec![Aim::Face(FIRST_TOP)],
        wrong: Vec::new(),
        reopened: typical.clone(),
        typical,
        modes: Vec::new(),
        switches: vec![SwitchCase {
            mode: None,
            switch: SwitchIs { key: tool.flip.clone(), is: Lit::On },
            outcome: ModeOutcome::Builds(made.clone()),
        }],
        skips: Vec::new(),
        result: made,
        node: None,
        undo: Some(key!("j-conn-made")),
        fixtures,
        sequences: Vec::new(),
        follows: Follows::default(),
    })?;
    missed_said(&mut contract, key!("vp-miss-face-cancel"));
    // no command takes it: the button of the panel of joints does, as released ("j-conn-new")
    contract.taken = qymcad_tool::TakenBy::Panel(builtin(key!("j-conn-new")));
    Ok(Built { tool: Held::tool(tool), contract })
}

/// The tools of the group and their contracts.
pub(crate) fn group() -> ToolGroup {
    one_tool(built())
}

#[cfg(test)]
mod tests;

/// THE QUARTER TURN OF THE SECONDARY AXIS of a connector, said short with its glyph, "⟳ 90°", as the released box of a
/// connector and of each end of a joint wrote it.
pub(crate) fn roll_press(key: &PressKey, shown: Shown) -> PressSpec {
    PressSpec {
        key: key.clone(),
        word: builtin(key!("j-roll-90")),
        face: qymcad_tool::PressFace::IconWords(qymcad_tool::IconRef::Glyph(qymcad_tool::ItemGlyph::Turn)),
        shown,
        hint: Some(builtin(key!("j-roll-hint"))),
    }
}

/// The keys of the rows of a connector in a box: of a connector of its own, or of an end of a joint.
pub(crate) struct EndRows<'a> {
    /// Where it stands on its anchor.
    pub(crate) point: &'a ModeKey,
    /// The switches of the row of its axis before the quarter turn ("Pick axis" of an end of a joint).
    pub(crate) before_roll: Vec<&'a SwitchKey>,
    /// The quarter turn.
    pub(crate) roll: &'a PressKey,
    /// The switches of the row of its axis after the quarter turn (the flip, the axis taken from the anchor).
    pub(crate) after_roll: Vec<&'a SwitchKey>,
    /// Its turn.
    pub(crate) turn: &'a FieldKey,
    /// Its shift along X, Y and Z.
    pub(crate) shift: [&'a FieldKey; 3],
}

/// THE ROWS OF A CONNECTOR IN A BOX, as the released box laid them for a connector and for each end of a joint: where
/// it stands on its anchor, its axis, its turn, and its shift along X, Y and Z on one row, as the one shift it is.
pub(crate) fn end_rows(keys: &EndRows<'_>) -> Vec<BoxRow> {
    let mut axis = BoxRow::captioned(builtin(key!("box-axis")));
    for switch in &keys.before_roll {
        axis = axis.option(BoxOption::Switch((*switch).clone()));
    }
    axis = axis.option(BoxOption::Press(keys.roll.clone()));
    for switch in &keys.after_roll {
        axis = axis.option(BoxOption::Switch((*switch).clone()));
    }
    let mut shift = BoxRow::captioned(builtin(key!("box-offset")));
    for (axis_of, key) in Axis3::ALL.into_iter().zip(keys.shift) {
        shift = shift.tagged(Tag::Word(builtin(axis_of.word())), key);
    }
    vec![
        BoxRow::captioned(builtin(key!("box-point"))).option(BoxOption::Mode(keys.point.clone())),
        axis,
        BoxRow { caption: Some(builtin(key!("box-turn"))), ..BoxRow::of(keys.turn) },
        shift,
    ]
}
