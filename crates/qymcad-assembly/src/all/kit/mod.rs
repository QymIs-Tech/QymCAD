//! What the tools of the Assembly share: one [`Tool`] written over a [`Recipe`] (its spec, where a pick goes, what a
//! button of the bar does, what it works out for drawing, the product its inputs build, what a reopen reads back,
//! what follows an Apply), the readers of what a slot holds (the component a pick stands on, lifted to the level of
//! the assembly worked in; the anchor a face, an edge or a vertex gives a connector; the plane, the axis and the
//! facing a pick stands for, read from the derived geometry), the builder of a request of several steps, the builders
//! of slots. The one job owned here: the hooks every assembly tool answers the same way are written once, so a tool
//! file says only what is its own.
//!
//! - `plate`: the words a tool says on its plate.
//! - `terms`: the terms of a contract: its basis, the counts of an assembly, the places of the fixtures.

use qymcad_doc::{Axis3, Nest};
use std::sync::Arc;

use qymcad_doc::{
    AnchorEnd, AnyId, BodyRef, ComponentRec, ConnectorAnchor, ConnectorRec, DocView, Id, InputSlot, ItemRef, JointRec,
    NameId, Picked as TopoPick, Refusal, RefusalPlace, TopoKind, TopoRef, Value, ValueInput, ValueKey, VertexEnd,
};
use qymcad_math::{AxisLine, Frame3, Point3, Unit3, tol};
use qymcad_notice::Notice;
use qymcad_ops::{
    AssemblyOp, Batch, BatchStep, ChangeMate, LevelAsk, MadeIndex, MadeValue, MateSpec, NamedRequest, NamedValue,
    NewMate, OpRequest, SetValue, StepDoes, StepIndex, ValueField, ValueName, ValueOp, level_in,
};
use qymcad_phrase::{Key, MessageKey, Phrase, Tone, key};
use qymcad_pick::{AxisRef, PickScope, PlaneRef, WantKind, Wants};
use qymcad_raster::{Cover, Overlay, OverlayRole};
use qymcad_select::{Picked, SubRef};
use qymcad_tool::{
    After, Back, BodyGrab, ChoiceKey, Code, Condition, Derived, Draft, DraftRefusal, Editing, EditingKind, FactKey,
    FieldAnchor, FieldDefault, FieldKey, FieldSpec, FieldValue, Follow, GrabBy, GrabHands, HitAnswer, Lit, Made,
    ModeChoice, Naming, Need, OpField, OpKind, Pick, PressAnswer, PressKey, Product, ProductKind, ProductSet,
    ReopenTarget, Reset, RowKind, Shown, SlotKey, SlotSpec, SlotValue, SwitchIs, SwitchKey, Takes, TakesBefore, Tool,
    ToolContract, ToolRead, ToolRun, ToolSpec, ToolStart, ToolState, Wanted, usual,
};

use crate::common::{KitFault, ToolGroup, assembly_worked_in, bench, builtin, tool_id};
use qymcad_tool::FrameHooks;

mod plate;
mod terms;

pub(crate) use plate::*;
pub(crate) use qymcad_tool::kit::{choice, fixture, head};
pub(crate) use terms::*;

/// What a pick on a part outside the assembly worked in comes to for a tool.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Outside {
    /// Refused in these words.
    Refused(Key),
    /// Taken as any other pick.
    Taken,
}

/// An assembly tool's own part: its spec, where a pick goes, what a one-shot button does, what it works out for
/// drawing, the product its inputs build, what it reads back on a reopen and what follows an Apply. Everything else
/// of the tool is [`Held`].
pub(crate) trait Recipe: Send + Sync {
    /// The tool as data.
    fn spec(&self) -> &ToolSpec;

    /// Where a pick goes; most recipes answer [`usual::fill_by_wants`]. A pick on a part outside the assembly worked in
    /// never reaches it ([`Recipe::outside`]).
    fn hit(&self, state: &ToolState, pick: &Pick, read: &ToolRead<'_>) -> HitAnswer;

    /// What a pick on a part outside the assembly worked in comes to: refused in these words, as a part of an assembly
    /// above, shown beside the context while "In context" is on, is no part of the work of a subassembly and the
    /// released picks said so (`j-outside-assembly`); or taken, by a tool that copies a part from anywhere.
    fn outside(&self) -> Outside {
        Outside::Refused(key!("j-outside-assembly"))
    }

    /// What a one-shot button of the bar does; a recipe with no button answers [`no_press`].
    fn pressed(&self, state: &ToolState, press: &PressKey, read: &ToolRead<'_>) -> PressAnswer;

    /// What the recipe works out for drawing: fields hidden beyond the spec's conditions, words on the plate.
    fn derive(&self, state: &ToolState, read: &ToolRead<'_>) -> Derived;

    /// The product the inputs build, or what is still wanted.
    ///
    /// # Errors
    ///
    /// The slot or field still wanted.
    fn build(&self, inputs: usual::Inputs<'_>, read: &ToolRead<'_>) -> Result<Product, Wanted>;

    /// The refusal of inputs the recipe's own rule turns down before the operation is asked, in the released words;
    /// most recipes leave every judgement to the operation.
    fn check(&self, _inputs: usual::Inputs<'_>, _read: &ToolRead<'_>) -> Option<DraftRefusal> {
        None
    }

    /// The state of a reopen.
    ///
    /// # Errors
    ///
    /// The record is gone.
    fn reopen(&self, target: &ReopenTarget, read: &ToolRead<'_>) -> Result<ToolState, Refusal>;

    /// What follows an Apply that made `made`, for a recipe whose spec continues.
    fn after(&self, state: &ToolState, made: &Made, read: &ToolRead<'_>) -> After;

    /// The state the recipe is taken with; most take what was selected before by their slots' wishes.
    ///
    /// # Errors
    ///
    /// Why the tool cannot be taken here.
    fn start(&self, start: &ToolStart, _read: &ToolRead<'_>) -> Result<ToolState, Refusal> {
        Ok(usual::start_from_selection(self.spec(), start))
    }

    /// What follows the pointer; most recipes leave the state as it is and draw nothing.
    fn pointer(&self, _state: &ToolState, _at: &Pick, _read: &ToolRead<'_>) -> Follow {
        Follow::Nothing
    }

    /// What Esc steps back; most recipes release the last pick.
    fn back(&self, state: &ToolState) -> Back {
        usual::release_every_pick(self.spec(), state)
    }

    /// The hooks the frame asks with an answer by default ([`FrameHooks`]); `None`, as most tools answer: every
    /// default.
    fn frame(&self) -> Option<&dyn FrameHooks> {
        None
    }

    /// The words said once when the tool in `state` is put down by Esc, Cancel or Close;
    /// none for a tool that says nothing of it.
    fn cancelled(&self, _state: &ToolState) -> Option<Key> {
        None
    }
}

/// An assembly tool: the hooks every one of them answers the same way, over its recipe.
pub(crate) struct Held<R> {
    recipe: R,
}

impl<R: Recipe + 'static> Held<R> {
    /// The tool of a recipe.
    pub(crate) fn tool(recipe: R) -> Arc<dyn Tool> {
        Arc::new(Held { recipe })
    }
}

impl<R: Recipe> Tool for Held<R> {
    fn spec(&self) -> &ToolSpec {
        self.recipe.spec()
    }

    /// What was selected before the take on a part outside the assembly worked in is taken by no slot: it stands
    /// among what the slots left, which the plate says, as a click on it is refused.
    fn start(&self, start: &ToolStart, read: &ToolRead<'_>) -> Result<ToolState, Refusal> {
        let Outside::Refused(_) = self.recipe.outside() else { return self.recipe.start(start, read) };
        let mut kept = start.clone();
        for fill in kept.picks.values_mut() {
            kept.left.extend(fill.values().iter().filter(|value| outside_worked_in(value, read)).filter_map(|value| {
                match value {
                    SlotValue::Item(picked) => Some(*picked),
                    SlotValue::Plane(_) | SlotValue::Axis(_) | SlotValue::Space(_) | SlotValue::Sheet(_) => None,
                }
            }));
            fill.retain(|value| !outside_worked_in(value, read));
        }
        self.recipe.start(&kept, read)
    }

    fn hit(&self, state: &ToolState, pick: &Pick, read: &ToolRead<'_>) -> HitAnswer {
        if let Outside::Refused(words) = self.recipe.outside()
            && pick.on.picked().is_some_and(|picked| outside_worked_in(&SlotValue::Item(picked), read))
        {
            return HitAnswer::Refuse(refused(words));
        }
        self.recipe.hit(state, pick, read)
    }

    fn pressed(&self, state: &ToolState, press: &PressKey, read: &ToolRead<'_>) -> PressAnswer {
        self.recipe.pressed(state, press, read)
    }

    fn pointer(&self, state: &ToolState, at: &Pick, read: &ToolRead<'_>) -> Follow {
        self.recipe.pointer(state, at, read)
    }

    fn derive(&self, state: &ToolState, read: &ToolRead<'_>) -> Derived {
        let said_cancelled =
            self.recipe.cancelled(state).map(|key| Notice { tone: Tone::Info, phrase: Phrase::new(key) });
        Derived { said_cancelled, ..self.recipe.derive(state, read) }
    }

    fn request(&self, state: &ToolState, read: &ToolRead<'_>) -> Draft {
        let inputs = match usual::inputs(self.recipe.spec(), state) {
            Ok(inputs) => inputs,
            Err(wanted) => return Draft::Waiting(wanted),
        };
        let product = match self.recipe.build(inputs, read) {
            Ok(product) => product,
            Err(wanted) => return Draft::Waiting(wanted),
        };
        match self.recipe.check(inputs, read) {
            Some(refused) => Draft::Refused(refused),
            None => Draft::Ready(product),
        }
    }

    fn back(&self, state: &ToolState) -> Back {
        self.recipe.back(state)
    }

    fn after(&self, state: &ToolState, applied: &Made, read: &ToolRead<'_>) -> After {
        self.recipe.after(state, applied, read)
    }

    fn reopen(&self, target: &ReopenTarget, read: &ToolRead<'_>) -> Result<ToolState, Refusal> {
        self.recipe.reopen(target, read)
    }

    fn hooks(&self) -> Option<&dyn FrameHooks> {
        self.recipe.frame()
    }
}

/// A tool built and its contract, as a group hands them over.
pub(crate) struct Built {
    /// The tool.
    pub(crate) tool: Arc<dyn Tool>,
    /// Its contract.
    pub(crate) contract: ToolContract,
}

/// The group of one tool: the tool and its contract, or the fault met building them.
pub(crate) fn one_tool(built: Result<Built, KitFault>) -> ToolGroup {
    let mut group = ToolGroup::default();
    match built {
        Ok(built) => {
            group.tools.push(built.tool);
            group.contracts.push(built.contract);
        }
        Err(fault) => group.faults.push(fault),
    }
    group
}

/// What a tool a press of the view on a part takes wants: a body of any part the person sees in the assembly worked in.
pub(crate) fn any_body() -> Wants {
    Wants { kinds: vec![WantKind::Body], scope: PickScope::AnyVisible }
}

/// The group of a tool no command takes, a press of the view on a part does (`by`): the tool and its contract, and the
/// press that takes the tool named `tool` with the body pressed on as its first pick.
pub(crate) fn grabbed_tool(built: Result<Built, KitFault>, by: GrabBy, tool: &str) -> ToolGroup {
    let mut group = one_tool(built);
    let grab = bench().and_then(|bench| tool_id(&bench, tool)).map(|tool| BodyGrab {
        by,
        wants: any_body(),
        tool: ToolRun { tool, preset: None },
        hands: GrabHands::Nothing,
    });
    match grab {
        Ok(grab) => group.grabs.push(grab),
        Err(fault) => group.faults.push(fault),
    }
    group
}

/// What a tool makes that makes a record of the assembly and changes it, a joint, a connector or a relation: a
/// request of the assembly, or a request of values, which a reopened record changed by its numbers alone is (the first
/// step of its change sets a value, and a request is of the kind of its first step).
///
/// # Errors
///
/// The two kinds are no set (a fault of this crate's own data).
pub(crate) fn assembly_and_values() -> Result<ProductKind, KitFault> {
    let kinds = vec![ProductKind::Operation(OpKind::Assembly), ProductKind::Operation(OpKind::Value)];
    Ok(ProductKind::Several(ProductSet::of(kinds)?))
}

/// The request of a mate as the bar holds it: a new mate, or the mate the tool reopened changed to it (the group, the
/// width and the tangent alike).
pub(crate) fn mate_request(editing: Editing, kind: MateSpec) -> OpRequest {
    let request = match editing {
        Editing::Mate(mate) => AssemblyOp::ChangeMate(Box::new(ChangeMate { mate, kind })),
        Editing::New
        | Editing::Node(_)
        | Editing::Joint(_)
        | Editing::Relation(_)
        | Editing::SketchItem(_)
        | Editing::CompPattern(_)
        | Editing::Connector(_)
        | Editing::Param(_)
        | Editing::AddOn(_) => AssemblyOp::AddMate(NewMate { kind }),
    };
    OpRequest::Assembly(request)
}

/// A refusal of a pick, said in words.
pub(crate) fn refused(words: Key) -> Refusal {
    Refusal::said(Phrase::new(words), RefusalPlace::Whole)
}

/// A pick slot as an assembly tool declares it.
pub(crate) struct SlotDraft {
    /// Which slot.
    pub(crate) key: SlotKey,
    /// What the tool asks while it waits.
    pub(crate) ask: Key,
    /// The kinds of the view it takes.
    pub(crate) kinds: Vec<WantKind>,
    /// The kinds of tree rows it takes.
    pub(crate) rows: Vec<RowKind>,
    /// How many.
    pub(crate) takes: Takes,
    /// Whether it must be filled.
    pub(crate) need: Need,
    /// When it is shown.
    pub(crate) shown: Shown,
}

/// A slot that takes what was selected before the tool, looks at anything shown (a joint, a mate and a pattern join
/// components the person sees, wherever they stand in the assembly worked in), reads out the count it holds and
/// offers its reset.
pub(crate) fn slot(draft: SlotDraft) -> SlotSpec {
    SlotSpec {
        key: draft.key,
        ask: builtin(draft.ask),
        readout: builtin(key!("opt-selected-n")),
        wants: Wants { kinds: draft.kinds, scope: PickScope::AnyVisible },
        rows: draft.rows,
        takes: draft.takes,
        need: draft.need,
        before: TakesBefore::FromSelection,
        reset: Reset::Offered,
        shown: draft.shown,
        picks: Shown::Always,
    }
}

/// A number of the box: in the box at the geometry, zero on a fresh take, plain (a limit of a joint, a turn or an
/// offset of a connector).
pub(crate) fn box_number(key: &FieldKey, caption: Key, value: OpField, shown: Shown) -> FieldSpec {
    FieldSpec {
        key: key.clone(),
        caption: builtin(caption),
        value: FieldValue::Op(value),
        default: FieldDefault::Number(0.0),
        anchor: FieldAnchor::InBox,
        // no driver and name beside it, as the released box named only the values a formula reads
        // (`item_field_name`: the freedoms of a joint, the ratio of a relation): the shift of a connector stands X Y
        // Z on one line
        naming: Naming::Plain,
        shown,
    }
}

/// One value, required, shown always.
pub(crate) const ONE: Takes = Takes::One;

/// A value of a tool's own read from a mode group of its bar: a joint's kind, a relation's kind, a world axis, the
/// place of a connector on its anchor. The bar's choices, the choice a record is reopened with and the value a choice
/// reads as are all worked out from this one table, so a choice cannot be offered and then read as another value.
pub(crate) trait Chosen: Copy + PartialEq + 'static {
    /// Every value, in the order of the bar.
    const ALL: &'static [Self];

    /// The code of its choice.
    fn code(self) -> &'static str;

    /// The word of its choice: a key of the catalogue, or the words a module's one door gives the value (the name of a
    /// kind of joint).
    fn word(self) -> MessageKey;
}

/// A world axis as a choice of a bar, X, Y and Z in that order, each said by its letter: a direction of a pattern, the
/// axis of the first connector a slider travels along.
impl Chosen for Axis3 {
    const ALL: &'static [Axis3] = &Axis3::ALL;

    fn code(self) -> &'static str {
        qymcad_tool::kit::axis_code(self)
    }

    fn word(self) -> MessageKey {
        builtin(Axis3::word(self))
    }
}

/// The choices of a mode group, one per value, in the order of the bar.
///
/// # Errors
///
/// A code of the table that is no code.
pub(crate) fn choices<C: Chosen>() -> Result<Vec<ModeChoice>, KitFault> {
    C::ALL.iter().map(|one| Ok(choice(&key_of(*one)?, one.word()))).collect()
}

/// The key of a value's choice.
///
/// # Errors
///
/// A code of the table that is no code.
pub(crate) fn key_of<C: Chosen>(one: C) -> Result<ChoiceKey, KitFault> {
    Ok(ChoiceKey::new(one.code())?)
}

/// The value a choice of the bar reads as; `fallback` for no choice or a choice of no value of the table (the
/// default of the group, which the host sets before any hook reads it).
pub(crate) fn chosen<C: Chosen>(choice: Option<&ChoiceKey>, fallback: C) -> C {
    let code = choice.map(ChoiceKey::as_str);
    C::ALL.iter().copied().find(|one| Some(one.code()) == code).unwrap_or(fallback)
}

/// Shown while a switch is on.
pub(crate) fn when_on(switch: &SwitchKey) -> Condition {
    Condition::Switch(SwitchIs { key: switch.clone(), is: Lit::On })
}

/// Shown while the tool edits a record it made.
pub(crate) fn editing() -> Condition {
    Condition::Editing(EditingKind::Existing)
}

/// Shown while the tool makes something new.
pub(crate) fn making() -> Condition {
    Condition::Editing(EditingKind::New)
}

/// The record a slot value names, when it is a tree row (or a thing of the view standing for a record).
pub(crate) fn record_of(value: &SlotValue) -> Option<AnyId> {
    match value {
        SlotValue::Item(Picked { item: ItemRef::Record(id), sub: None }) => Some(*id),
        SlotValue::Item(_) | SlotValue::Plane(_) | SlotValue::Axis(_) | SlotValue::Space(_) | SlotValue::Sheet(_) => {
            None
        }
    }
}

/// The connector a slot value names.
pub(crate) fn connector_of(value: &SlotValue) -> Option<Id<ConnectorRec>> {
    let AnyId::Connector(id) = record_of(value)? else { return None };
    Some(id)
}

/// The joint a slot value names.
pub(crate) fn joint_of(value: &SlotValue) -> Option<Id<JointRec>> {
    let AnyId::Joint(id) = record_of(value)? else { return None };
    Some(id)
}

/// The component a slot value stands on: a component row picked, or the part whose timeline made the body picked
/// whole or by a face, an edge or a vertex of it.
pub(crate) fn component_of(value: &SlotValue, doc: DocView<'_>) -> Option<Id<ComponentRec>> {
    let body = match value {
        SlotValue::Item(Picked { item: ItemRef::Record(AnyId::Component(id)), sub: _ }) => return Some(*id),
        SlotValue::Item(Picked { item: ItemRef::Body(body), sub: _ }) => *body,
        SlotValue::Item(_) | SlotValue::Plane(_) | SlotValue::Axis(_) | SlotValue::Space(_) | SlotValue::Sheet(_) => {
            return None;
        }
    };
    qymcad_doc::part_of_body(doc, body)
}

/// THE COMPONENT A PATTERN OR A MIRROR COPIES: a component's row, or a component a record holds reopened, as itself;
/// a body clicked in the view as the component at the level of the assembly worked in ([`level_of`]), so a click on a
/// part inside a sub-assembly takes the sub-assembly. Reported behaviour: a sub-assembly could be patterned or
/// mirrored only from its row in the tree.
pub(crate) fn copied_component(value: &SlotValue, read: &ToolRead<'_>) -> Option<Id<ComponentRec>> {
    match value {
        SlotValue::Item(Picked { item: ItemRef::Record(AnyId::Component(component)), .. }) => Some(*component),
        SlotValue::Item(_) | SlotValue::Plane(_) | SlotValue::Axis(_) | SlotValue::Space(_) | SlotValue::Sheet(_) => {
            level_of(value, read)
        }
    }
}

/// The component a slot value stands on, at the level of the assembly worked in ([`level_in`]): a joint, a mate and
/// a grounding join what reads as a part of the assembly worked in, not a leaf body inside one of its subassemblies.
pub(crate) fn level_of(value: &SlotValue, read: &ToolRead<'_>) -> Option<Id<ComponentRec>> {
    let owner = component_of(value, read.doc)?;
    Some(match assembly_worked_in(read.doc, read.path) {
        Some(home) => level_in(read.doc, LevelAsk { home, owner }),
        None => owner,
    })
}

/// Whether a slot value stands on a component outside the assembly worked in: a part of an assembly above it, shown
/// beside the context while "In context" is on, which a joint of this assembly does not take.
pub(crate) fn outside_worked_in(value: &SlotValue, read: &ToolRead<'_>) -> bool {
    let Some(owner) = component_of(value, read.doc) else { return false };
    let Some(home) = assembly_worked_in(read.doc, read.path) else { return false };
    !read.doc.components().within(Nest { inner: owner, outer: home })
}

/// The reference of one face, edge or vertex by its name, as a record holds it.
pub(crate) fn topo(name: NameId) -> TopoRef {
    TopoRef::one(TopoPick { name, seen: None })
}

/// The anchor a slot value gives a connector: the centre of a face, the middle of an edge, an end of an edge for a
/// vertex, the origin of a component row.
pub(crate) fn anchor_of(value: &SlotValue, read: &ToolRead<'_>) -> Option<ConnectorAnchor> {
    match value {
        SlotValue::Item(Picked { item: _, sub: Some(sub) }) => sub_anchor(sub, read),
        SlotValue::Item(Picked { item: ItemRef::Record(AnyId::Component(_)), sub: None }) => {
            Some(ConnectorAnchor::Origin)
        }
        SlotValue::Item(_) | SlotValue::Plane(_) | SlotValue::Axis(_) | SlotValue::Space(_) | SlotValue::Sheet(_) => {
            None
        }
    }
}

/// The anchor of a face, an edge or a vertex of a body.
fn sub_anchor(sub: &SubRef, read: &ToolRead<'_>) -> Option<ConnectorAnchor> {
    let body = sub.body()?;
    match sub.kind() {
        TopoKind::Face => Some(ConnectorAnchor::FaceCentre { body, face: topo(sub.name()) }),
        TopoKind::Edge => Some(ConnectorAnchor::EdgeMiddle { body, edge: topo(sub.name()) }),
        TopoKind::Vertex => vertex_anchor(body, sub.name(), read),
    }
}

/// The anchor of a vertex: the record names a vertex by an edge it ends and which end, so the vertex's name (the
/// edges that meet there, as the last rebuild filed it) gives the edge, and the end of it shared with a second edge
/// meeting there gives the end. A vertex of one edge alone is named by the end of it that stands there; a closed edge
/// (a seam) starts and finishes at its one vertex, so its start is the vertex. `None` while the body's names or edges
/// are not built.
fn vertex_anchor(body: BodyRef, vertex: NameId, read: &ToolRead<'_>) -> Option<ConnectorAnchor> {
    let name = read.facts.names().vertex_name(vertex)?;
    let edges = name.edges();
    let first = *edges.first()?;
    let edge = read.facts.edge_facts(body, &topo(first))?.edge;
    let near = |a: Point3, b: Point3| (a - b).length() <= tol::SHARED_VERTEX.mm;
    let end = match edges.get(1).and_then(|other| read.facts.edge_facts(body, &topo(*other))).map(|other| other.edge) {
        Some(other) if near(edge.end, other.start) || near(edge.end, other.end) => AnchorEnd::Finish,
        None if name.end() == VertexEnd::Finish => AnchorEnd::Finish,
        Some(_) | None => AnchorEnd::Start,
    };
    Some(ConnectorAnchor::Vertex { body, edge: topo(first), end })
}

/// The slot values an anchor stands for, as a reopen puts it back into the slot it was picked into: a face or an edge
/// of a body by each name the anchor holds, a base plane as itself. An end of an edge and the origin of a component are
/// held by no thing of the view that a pick gives back (the end is named by the edge, the origin by the row of the
/// component its record names elsewhere), so they give nothing and the slot waits for a pick.
pub(crate) fn anchor_values(anchor: &ConnectorAnchor) -> Vec<SlotValue> {
    let names = |reference: &TopoRef| -> Vec<NameId> { reference.query.picked().iter().map(|p| p.name).collect() };
    let on = |body: BodyRef, sub: SubRef| SlotValue::Item(Picked { item: ItemRef::Body(body), sub: Some(sub) });
    match anchor {
        ConnectorAnchor::FaceCentre { body, face } => {
            names(face).into_iter().map(|name| on(*body, SubRef::face(*body, name))).collect()
        }
        ConnectorAnchor::EdgeMiddle { body, edge } => {
            names(edge).into_iter().map(|name| on(*body, SubRef::edge(*body, name))).collect()
        }
        ConnectorAnchor::BasePlane(base) => vec![SlotValue::Plane(PlaneRef::Base(*base))],
        ConnectorAnchor::Vertex { .. } | ConnectorAnchor::Origin => Vec::new(),
    }
}

/// THE ANCHORS OF A JOINT LIT: the faces its two ends stand on, A in the green of what is added and B in the blue of a
/// preview, as the released view kept both anchors lit while a joint was edited (`pickers.rs`) and while a relation
/// held it; none for an end on no face.
pub(crate) fn joint_anchors(joint: &JointRec, read: &ToolRead<'_>) -> Vec<Overlay> {
    let mut lit = anchor_faces(joint.first, OverlayRole::Add, read);
    lit.extend(anchor_faces(joint.second, OverlayRole::Preview, read));
    lit
}

/// The faces the connector `end` stands on, lit in `role`; none for an anchor on no face.
fn anchor_faces(end: Id<ConnectorRec>, role: OverlayRole, read: &ToolRead<'_>) -> Vec<Overlay> {
    let Some(connector) = read.doc.connector(end) else { return Vec::new() };
    anchor_values(&connector.anchor)
        .into_iter()
        .filter_map(|value| match value {
            SlotValue::Item(Picked { item, sub: Some(sub) }) if sub.kind() == TopoKind::Face => {
                Some(Overlay::Faces { item, faces: vec![sub.name()], role, cover: Cover::Tinted })
            }
            SlotValue::Item(_)
            | SlotValue::Plane(_)
            | SlotValue::Axis(_)
            | SlotValue::Space(_)
            | SlotValue::Sheet(_) => None,
        })
        .collect()
}

/// Whether a connector standing on `anchor` has a length along its main axis, so where on the anchor it stands (its
/// start, middle or end) means something: a face and an edge do, a vertex, a base plane and the origin do not.
pub(crate) fn has_extent(anchor: &ConnectorAnchor) -> bool {
    match anchor {
        ConnectorAnchor::FaceCentre { .. } | ConnectorAnchor::EdgeMiddle { .. } => true,
        ConnectorAnchor::Origin | ConnectorAnchor::BasePlane(_) | ConnectorAnchor::Vertex { .. } => false,
    }
}

/// A fact of the record a tool edits, as its spec's conditions read it.
pub(crate) fn fact(code: &str) -> Result<FactKey, KitFault> {
    Ok(FactKey::new(code)?)
}

/// Shown while the tool found this fact of what it edits.
pub(crate) fn when_fact(fact: &FactKey) -> Condition {
    Condition::Fact(fact.clone())
}

/// A pick of a plane refused in words when the plane it stands for is not known: a face that is not planar, a datum
/// the rebuild has not placed.
pub(crate) fn planes_known(answer: HitAnswer, read: &ToolRead<'_>) -> HitAnswer {
    if let HitAnswer::Fill(put) | HitAnswer::Toggle(put) = &answer
        && qymcad_tool::slot_plane(&put.value, read).is_none()
    {
        return HitAnswer::Refuse(refused(key!("asm-plane-not-flat")));
    }
    answer
}

/// The line an axis pick stands for, in the world: a straight edge's line or a round edge's axis, a round face's axis
/// as the kernel read it. `None` for a datum axis (a record held by its id), or geometry not built.
pub(crate) fn axis_line(value: &SlotValue, read: &ToolRead<'_>) -> Option<AxisLine> {
    match value {
        // the line of an axis on a body as the copies of a pattern read it too ([`qymcad_ops::seen_body_axis`])
        SlotValue::Axis(AxisRef::Edge(sub)) => qymcad_ops::seen_body_axis(
            read.facts,
            &qymcad_doc::AxisOnBody { body: sub.body()?, axis: qymcad_doc::BodyAxis::Edge(topo(sub.name())) },
        ),
        SlotValue::Axis(AxisRef::FaceAxis(sub)) => qymcad_ops::seen_body_axis(
            read.facts,
            &qymcad_doc::AxisOnBody { body: sub.body()?, axis: qymcad_doc::BodyAxis::Face(topo(sub.name())) },
        ),
        SlotValue::Axis(AxisRef::Datum(_))
        | SlotValue::Item(_)
        | SlotValue::Plane(_)
        | SlotValue::Space(_)
        | SlotValue::Sheet(_) => None,
    }
}

/// The normal a slot value faces along, in the world: a planar face's outward normal, a connector's main axis.
pub(crate) fn facing_of(value: &SlotValue, read: &ToolRead<'_>) -> Option<Unit3> {
    if let Some(connector) = connector_of(value) {
        return read.facts.connector_frame(connector).map(Frame3::normal);
    }
    match value {
        SlotValue::Item(Picked { item: _, sub: Some(sub) }) if sub.kind() == TopoKind::Face => {
            Some(read.facts.face_place(sub.body()?, &topo(sub.name()))?.normal)
        }
        SlotValue::Item(_) | SlotValue::Plane(_) | SlotValue::Axis(_) | SlotValue::Space(_) | SlotValue::Sheet(_) => {
            None
        }
    }
}

/// A slot value naming a record, as a reopen puts it back into its slot.
pub(crate) fn row_value(id: AnyId) -> SlotValue {
    SlotValue::Item(Picked::whole(ItemRef::Record(id)))
}

/// The input of a tool a step of a request was made for: a refusal of the step is placed there.
pub(crate) fn input_at(code: &Code) -> InputSlot {
    InputSlot { code: code.clone() }
}

/// The steps of a request a tool builds at once (a joint and its drives, a connector and its offsets, a change of a
/// joint with its values and limits), with the names typed for the values they write. One Enter, one undo step.
#[derive(Default)]
pub(crate) struct Steps {
    /// The steps, in order.
    steps: Vec<BatchStep>,
    /// The names given with the values.
    names: Vec<ValueName>,
}

/// Which record an earlier step made a number is set on: the step, and the record's place among the records it made
/// that hold such a number.
#[derive(Clone, Copy)]
pub(crate) struct MadeAt {
    /// The step.
    pub(crate) step: StepIndex,
    /// The record among those it made.
    pub(crate) among: MadeIndex,
}

impl MadeAt {
    /// The first record the step makes that holds the number: the only one, for most steps.
    pub(crate) fn first(step: StepIndex) -> MadeAt {
        MadeAt { step, among: MadeIndex::FIRST }
    }
}

/// A stored value a step sets, as a field of the tool holds it.
pub(crate) struct Typed<'a> {
    /// The input of the tool it was typed at.
    pub(crate) at: &'a Code,
    /// The key of the value.
    pub(crate) key: ValueKey,
    /// What the record stores now; `None` for a place that stands empty.
    pub(crate) stored: Option<&'a Value>,
    /// What the field reads as.
    pub(crate) input: Option<&'a ValueInput>,
}

impl Steps {
    /// A step of a request, refused at `at` when it is refused as a whole.
    pub(crate) fn push(&mut self, at: Option<&Code>, request: OpRequest) {
        self.steps.push(BatchStep { at: at.map(input_at), does: StepDoes::Request(request) });
    }

    /// The place the next step takes.
    pub(crate) fn next(&self) -> StepIndex {
        StepIndex { index: self.steps.len() }
    }

    /// A number of a record the step `made.step` makes, set as typed: of the record at `made.among` among the records
    /// that step made holding such a number (the second connector of a new joint is the second among them).
    pub(crate) fn made(&mut self, at: &Code, made: MadeAt, field: ValueField, input: &ValueInput) {
        let value = MadeValue { step: made.step, among: made.among, field, input: input.clone() };
        self.steps.push(BatchStep { at: Some(input_at(at)), does: StepDoes::MadeValue(value) });
    }

    /// A stored value set where the field differs from what the record stores: a field that reads as the stored
    /// formula or number changes nothing.
    pub(crate) fn set(&mut self, typed: Typed<'_>) {
        let Some(input) = typed.input else { return };
        if typed.stored.map(Value::input) == Some(input) {
            return;
        }
        let request = OpRequest::Value(ValueOp::SetValue(SetValue { key: typed.key, input: input.clone() }));
        self.push(Some(typed.at), request);
    }

    /// A stored value cleared, when the record stores one: a drive let go, a limit taken off.
    pub(crate) fn clear(&mut self, at: &Code, key: ValueKey, stored: Option<&Value>) {
        if stored.is_some() {
            self.push(Some(at), OpRequest::Value(ValueOp::ClearValue(key)));
        }
    }

    /// The name typed with a field given to `value`.
    pub(crate) fn name(&mut self, at: &Code, value: NamedValue, inputs: usual::Inputs<'_>, field: &FieldKey) {
        let Some(name) = inputs.name(field) else { return };
        self.names.push(ValueName { at: input_at(at), value, name });
    }

    /// The request of the steps: one step of a request alone is that request, anything more is one batch; the names
    /// given travel with it. `None` when no step is asked.
    pub(crate) fn request(mut self) -> Option<OpRequest> {
        let request = match (self.steps.pop(), self.steps.is_empty()) {
            (None, _) => return None,
            (Some(BatchStep { at: _, does: StepDoes::Request(request) }), true) => request,
            (Some(last), _) => {
                self.steps.push(last);
                OpRequest::Batch(Batch { steps: self.steps })
            }
        };
        Some(if self.names.is_empty() {
            request
        } else {
            OpRequest::Named(NamedRequest { request: Box::new(request), names: self.names, taken: Vec::new() })
        })
    }
}

/// Whether the name a field holds is the name its stored value holds already: a name given again is no change.
pub(crate) fn name_kept(read: &ToolRead<'_>, key: &ValueKey, inputs: usual::Inputs<'_>, field: &FieldKey) -> bool {
    inputs.name(field).as_ref() == read.doc.names().name_of(key)
}

/// What a recipe with no one-shot button answers to a press.
pub(crate) fn no_press() -> PressAnswer {
    PressAnswer::Pass
}

/// What a recipe that never continues answers after an Apply.
pub(crate) fn put_down() -> After {
    After::PutDown
}

/// Whether a slot holds a value already: the second pick of a tool that joins two components waits for another one.
pub(crate) fn held<'a>(state: &'a ToolState, slot: &SlotKey) -> Option<&'a SlotValue> {
    state.values(slot).first()
}
