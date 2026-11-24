//! What the dressing tools share: one [`Tool`] written over a [`Recipe`] (its spec, the node it builds from the
//! inputs, what it reads back on reopen, where a pick goes), the builders of their specs, the readers of what their
//! slots hold and the frame of their contracts; what every group of the Part shares comes from `crate::common`. The
//! one job owned here: the hooks every dressing tool answers the same way are written once, so a tool file says only
//! what is its own.

use std::f64::consts::PI;
use std::sync::Arc;
use std::time::Duration;

use qymcad_doc::{
    BodyRef, Cardinality, FeatureCode, FeatureField, FeatureKind, Picked as TopoPick, Refusal, RefusalPlace, TopoKind,
    TopoQuery, TopoRef, Value,
};
use qymcad_math::Point3;
use qymcad_phrase::{Key, key};
use qymcad_pick::{Hit, WantKind};
use qymcad_select::SubRef;
use qymcad_tool::{
    After, Aim, Back, BoxKeyboard, BoxPlace, ChoiceKey, Derived, Draft, DraftRefusal, FieldAnchor, FieldDefault,
    FieldKey, FieldSpec, FieldValue, Follow, HitAnswer, IconId, Lit, Made, Memo, ModeKey, NameReach, Naming, Need,
    OpField, OpKind, Outcome, Pick, PressAnswer, PressKey, PressSpec, PreviewKind, ProductKind, ReopenTarget, Reopens,
    Shown, SlotFill, SlotKey, SlotSpec, SlotValue, SwitchKey, SwitchSpec, Takes, Tool, ToolContract, ToolId, ToolRead,
    ToolSpec, ToolStart, ToolState, Upstream, UpstreamChange, Wanted, Within, usual,
};

pub(super) use crate::common::{
    BLOCK, BlockSize, Corners, Size, WIDER, body, body_of, captioned, choice, element_body, modes,
};
use crate::common::{
    BUDGET, PartFault, body_value, builtin, command_spec, element_of, empty_click, fixture, head, mode_is, put_query,
    refused, seen_pick,
};
use qymcad_tool::FrameHooks;

/// A dressing tool's own part: its spec, the node it builds, what it reads back from a node it made, and where a pick
/// goes. Everything else of the tool is [`Dressed`].
pub(super) trait Recipe: Send + Sync {
    /// The tool as data.
    fn spec(&self) -> &ToolSpec;

    /// The node the inputs build, or what is still wanted.
    ///
    /// # Errors
    ///
    /// The slot or field still wanted.
    fn build(&self, inputs: usual::Inputs<'_>, read: &ToolRead<'_>) -> Result<FeatureKind, Wanted>;

    /// The slots, modes and switches read back from the node reopened; the values are read by
    /// [`usual::reopen_from_values`] before.
    fn read_back(&self, kind: &FeatureKind, state: &mut ToolState);

    /// Where a pick goes; most recipes answer [`fill_on_one_body`]. A recipe that weighs the geometry under the click
    /// (the rim of a cylinder, the place on a face) reads it from `read`.
    fn hit(&self, state: &ToolState, pick: &Pick, read: &ToolRead<'_>) -> HitAnswer;

    /// What the recipe works out for drawing: the defaults the geometry picked gives, the words on the plate. Most
    /// recipes work out nothing.
    fn derive(&self, _state: &ToolState, _read: &ToolRead<'_>) -> Derived {
        Derived::default()
    }

    /// What a one-shot button of the bar does; most recipes have none.
    fn pressed(&self, _state: &ToolState, _press: &PressKey) -> PressAnswer {
        PressAnswer::Pass
    }

    /// The state a fresh take settles to once what was selected before is sorted into the slots: what a click would
    /// have set with the same pick (the side of a thread on a face taken from the selection). Most recipes keep it.
    fn started(&self, state: ToolState, _read: &ToolRead<'_>) -> ToolState {
        state
    }

    /// The refusal of inputs the recipe's own rule turns down before the operation is asked, in the released words;
    /// most recipes leave every judgement to the operation.
    fn check(&self, _inputs: usual::Inputs<'_>, _read: &ToolRead<'_>) -> Option<DraftRefusal> {
        None
    }

    /// The words the recipe is refused in when it is taken in a part with no body, `None` when it works on what a
    /// part with no body holds (the sheets of a stitch or a trim, a mesh to recognise; released `start_body_cmd` and
    /// its kin refused with `msg-no-body`, the stitch, the trim and the recognition opened).
    fn without_body(&self) -> Option<Key> {
        Some(key!("msg-no-body"))
    }

    /// The hooks the frame asks with an answer by default ([`FrameHooks`]); `None`, as most tools answer: every
    /// default.
    fn frame(&self) -> Option<&dyn FrameHooks> {
        None
    }
}

/// A dressing tool: the hooks every one of them answers the same way, over its recipe.
pub(super) struct Dressed<R> {
    recipe: R,
}

impl<R: Recipe + 'static> Dressed<R> {
    /// The tool of a recipe.
    pub(super) fn tool(recipe: R) -> Arc<dyn Tool> {
        Arc::new(Dressed { recipe })
    }
}

impl<R: Recipe> Tool for Dressed<R> {
    fn spec(&self) -> &ToolSpec {
        self.recipe.spec()
    }

    // a command of the Part opens with the keyboard in its first field, once
    fn keyboard_at_box(&self) -> BoxKeyboard {
        BoxKeyboard::FirstFieldOnce
    }

    fn start(&self, start: &ToolStart, read: &ToolRead<'_>) -> Result<ToolState, Refusal> {
        if let Some(word) = self.recipe.without_body() {
            crate::common::needs_body(read, word)?;
        }
        Ok(self.recipe.started(usual::start_from_selection(self.recipe.spec(), start), read))
    }

    fn hit(&self, state: &ToolState, pick: &Pick, read: &ToolRead<'_>) -> HitAnswer {
        self.recipe.hit(state, pick, read)
    }

    fn pressed(&self, state: &ToolState, press: &PressKey, _read: &ToolRead<'_>) -> PressAnswer {
        self.recipe.pressed(state, press)
    }

    fn pointer(&self, _state: &ToolState, _at: &Pick, _read: &ToolRead<'_>) -> Follow {
        Follow::Nothing
    }

    fn derive(&self, state: &ToolState, read: &ToolRead<'_>) -> Derived {
        crate::common::command_words(self.recipe.spec(), state, self.recipe.derive(state, read))
    }

    fn request(&self, state: &ToolState, read: &ToolRead<'_>) -> Draft {
        let inputs = match usual::inputs(self.recipe.spec(), state) {
            Ok(inputs) => inputs,
            Err(wanted) => return Draft::Waiting(wanted),
        };
        let kind = match self.recipe.build(inputs, read) {
            Ok(kind) => kind,
            Err(wanted) => return Draft::Waiting(wanted),
        };
        if let Some(refused) = self.recipe.check(inputs, read) {
            return Draft::Refused(refused);
        }
        crate::common::node_draft(inputs, read, kind)
    }

    fn back(&self, state: &ToolState) -> Back {
        usual::release_every_pick(self.recipe.spec(), state)
    }

    fn after(&self, _state: &ToolState, _applied: &Made, _read: &ToolRead<'_>) -> After {
        After::PutDown
    }

    fn reopen(&self, target: &ReopenTarget, read: &ToolRead<'_>) -> Result<ToolState, Refusal> {
        let mut state = usual::reopen_from_values(self.recipe.spec(), target, &read.doc)?;
        if let ReopenTarget::Node(node) = target
            && let Some(node) = read.doc.node(*node)
        {
            self.recipe.read_back(&node.kind, &mut state);
            super::live::live_only(&mut state, read);
            described_named(&mut state, read);
        }
        Ok(state)
    }

    fn hooks(&self) -> Option<&dyn FrameHooks> {
        self.recipe.frame()
    }
}

/// A tool of the group and its contract, as the group hands them over.
pub(super) struct Dressing {
    /// The tool.
    pub(super) tool: Arc<dyn Tool>,
    /// Its contract.
    pub(super) contract: ToolContract,
}

/// A pick put where [`usual::fill_by_wants`] puts it, refused when it is a face, an edge or a vertex of another body
/// than the elements the tool already holds: a dressing works on one body, and a pick on a second one would be
/// dropped from the node without a word.
///
/// A click on what a slot of one value holds lets it go first, as the released Part let go a face, a plane or a
/// reference face clicked again ([`crate::common::again_lets_go`]: the face of a push or a thickening, the neutral face
/// of a draft, the reference face of a chamfer, the plane of a split).
pub(super) fn fill_on_one_body(spec: &ToolSpec, state: &ToolState, pick: &Pick) -> HitAnswer {
    let single = spec.slots.iter().filter(|slot| matches!(slot.takes, Takes::One));
    for slot in single {
        if let Some(off) = crate::common::again_lets_go(spec, state, pick, &slot.key) {
            return off;
        }
    }
    let answer = usual::fill_by_wants(spec, state, pick);
    let put = match &answer {
        HitAnswer::Fill(put) | HitAnswer::Toggle(put) => put,
        HitAnswer::Replace(_)
        | HitAnswer::Finish(_)
        | HitAnswer::Refuse(_)
        | HitAnswer::HandOver(_)
        | HitAnswer::Pass => return answer,
    };
    let Some(body) = element_body(&put.value) else { return answer };
    let held = spec.slots.iter().filter(|slot| takes_elements(slot)).flat_map(|slot| state.values(&slot.key));
    // a whole body counts as its body: the one a rule over the body was reopened on
    if held.filter_map(body_of).any(|other| other != body) {
        return HitAnswer::Refuse(refused(key!("part-pick-other-body"), RefusalPlace::Whole));
    }
    answer
}

/// Whether a slot takes faces, edges or vertices of a body.
fn takes_elements(slot: &SlotSpec) -> bool {
    [WantKind::Face, WantKind::Edge, WantKind::Corner, WantKind::AnyVertex]
        .into_iter()
        .any(|kind| slot.wants.takes(kind))
}

/// The elements of one kind a slot holds, on the body of the first of them.
pub(super) struct OnBody {
    /// The body.
    pub(super) source: BodyRef,
    /// The elements, by topological name, in the order picked.
    pub(super) picks: Vec<TopoPick>,
}

/// The elements of `kind` the slot `slot` holds, on the body of its first element, each with the place it stood at
/// ([`seen_pick`]).
///
/// # Errors
///
/// [`Wanted::Slot`] when the slot holds no element of that kind.
pub(super) fn on_body(
    inputs: usual::Inputs<'_>,
    slot: &SlotKey,
    kind: TopoKind,
    read: &ToolRead<'_>,
) -> Result<OnBody, Wanted> {
    let values = inputs.items(slot);
    let source = values.iter().find_map(element_body).ok_or_else(|| Wanted::Slot(slot.clone()))?;
    let picks = picks_of(values, kind, source, read);
    if picks.is_empty() {
        return Err(Wanted::Slot(slot.clone()));
    }
    Ok(OnBody { source, picks })
}

/// The edges a slot of edges and faces names, on the body of its first element: the edges picked, every edge of the
/// faces picked (which keeps up as a face gains or loses edges), or both. A click on a face of a rounding, a chamfer or
/// a patch is "every edge of this face", so the node reopens with the face, not with the list its edges made.
pub(super) struct EdgesOrFaces {
    /// The body.
    pub(super) source: BodyRef,
    /// The query of the edges.
    pub(super) query: TopoQuery,
}

/// The edges the slot `slot` names, edges and faces alike ([`EdgesOrFaces`]).
///
/// # Errors
///
/// [`Wanted::Slot`] when the slot holds neither an edge nor a face of the body: an empty list of edges is every edge
/// to the kernel, so nothing picked is never taken as a pick.
pub(super) fn edges_or_faces(
    inputs: usual::Inputs<'_>,
    slot: &SlotKey,
    read: &ToolRead<'_>,
) -> Result<EdgesOrFaces, Wanted> {
    let held = inputs.items(slot);
    // the values the menu of a pick found stand for their description: the operation records it, and follows the part;
    // reopened, the slot holds the body the description is of
    if let Some(query) = inputs.described(slot) {
        let source = held.iter().find_map(body_of).ok_or_else(|| Wanted::Slot(slot.clone()))?;
        // a description of faces (every face of an operation, the faces looking one way) stands for their edges
        let query =
            if names_faces(query) { TopoQuery::Adjacent { faces: Box::new(query.clone()) } } else { query.clone() };
        return Ok(EdgesOrFaces { source, query });
    }
    let source = held.iter().find_map(element_body).ok_or_else(|| Wanted::Slot(slot.clone()))?;
    let edges = picks_of(held, TopoKind::Edge, source, read);
    let faces = picks_of(held, TopoKind::Face, source, read);
    let of_faces = |faces: Vec<TopoPick>| TopoQuery::Adjacent { faces: Box::new(TopoQuery::Picks(faces)) };
    let query = match (edges.is_empty(), faces.is_empty()) {
        (true, true) => return Err(Wanted::Slot(slot.clone())),
        (false, true) => TopoRef::picks(edges).query,
        (true, false) => of_faces(faces),
        (false, false) => {
            TopoQuery::Union { first: Box::new(TopoRef::picks(edges).query), second: Box::new(of_faces(faces)) }
        }
    };
    Ok(EdgesOrFaces { source, query })
}

/// Whether `query` names faces, not edges: what a blend takes of it is the edges of those faces.
fn names_faces(query: &TopoQuery) -> bool {
    match query {
        TopoQuery::OfNode { .. }
        | TopoQuery::FromSource { .. }
        | TopoQuery::Oriented { .. }
        | TopoQuery::Extreme { .. }
        | TopoQuery::Largest
        | TopoQuery::Whole => true,
        TopoQuery::Union { first, second } | TopoQuery::Minus { from: first, take: second } => {
            names_faces(first) && names_faces(second)
        }
        TopoQuery::Filter { from, keep: _ } => names_faces(from),
        TopoQuery::Pick(_)
        | TopoQuery::Picks(_)
        | TopoQuery::Leaning { .. }
        | TopoQuery::Adjacent { .. }
        | TopoQuery::TangentChain { .. }
        | TopoQuery::Between { .. } => false,
    }
}

/// A DESCRIPTION REOPENED ON ITS BODY STANDS FOR WHAT IT NAMES: each slot that holds a description and its body alone
/// holds, of a rule kept to features, one face of each feature as it stands now and no description - the rule keeps to
/// them as on a click, so a change of the rule or a switch takes; of any other description, the edges it names now
/// beside it, as the menu of a pick put them - so an edge clicked after lets the description go and keeps the seam's
/// edges by their names, as on the first take.
fn described_named(state: &mut ToolState, read: &ToolRead<'_>) {
    for fill in state.slots.values_mut() {
        let Some(query) = fill.query().cloned() else { continue };
        let Some(body) = fill.values().iter().find_map(body_of) else { continue };
        if let Some(scope) = super::rule::features_scope(&query) {
            let faces: Vec<SlotValue> = super::rule::feature_nodes(scope)
                .into_iter()
                .filter_map(|node| one_face_of(body, node, read))
                .collect();
            if !faces.is_empty() {
                *fill = SlotFill::of(faces);
            }
            continue;
        }
        let edges: Vec<SlotValue> =
            super::taken::named_now(body, query.clone(), read).into_iter().map(SlotValue::Item).collect();
        if !edges.is_empty() {
            *fill = SlotFill::described(edges, query);
        }
    }
}

/// One face of `body` the node `node` made, as it stands now, as a pick of it.
fn one_face_of(body: BodyRef, node: qymcad_doc::Id<qymcad_doc::Node>, read: &ToolRead<'_>) -> Option<SlotValue> {
    let every = TopoRef {
        query: TopoQuery::OfNode { node, roles: qymcad_doc::RoleFilter::Every },
        expect: Cardinality::AtLeastOne,
    };
    let face = read.facts.names_now(body, &every)?.into_iter().next()?;
    Some(SlotValue::Item(qymcad_select::Picked::element(SubRef::face(body, face))))
}

/// The edges and faces a query of [`edges_or_faces`] names put back into its slot: the faces as faces, the edges as
/// edges.
pub(super) fn put_edges_or_faces(state: &mut ToolState, slot: &SlotKey, body: BodyRef, query: &TopoQuery) {
    // a description the menu of a pick gave (the seam of two faces) is kept as it stands: the body in the slot, the
    // description beside it, so the operation records it again and its set follows the part
    if matches!(query, TopoQuery::Between { .. }) {
        let _was = state.slots.insert(slot.clone(), SlotFill::described(vec![body_value(body)], query.clone()));
        return;
    }
    let parts = match query {
        TopoQuery::Union { first, second } => vec![&**first, &**second],
        TopoQuery::Pick(_)
        | TopoQuery::Picks(_)
        | TopoQuery::OfNode { .. }
        | TopoQuery::FromSource { .. }
        | TopoQuery::Oriented { .. }
        | TopoQuery::Extreme { .. }
        | TopoQuery::Largest
        | TopoQuery::Whole
        | TopoQuery::Leaning { .. }
        | TopoQuery::Adjacent { .. }
        | TopoQuery::TangentChain { .. }
        | TopoQuery::Between { .. }
        | TopoQuery::Minus { .. }
        | TopoQuery::Filter { .. } => vec![query],
    };
    for part in parts {
        match part {
            TopoQuery::Adjacent { faces } => put_query(state, slot, body, faces, TopoKind::Face),
            TopoQuery::Pick(_)
            | TopoQuery::Picks(_)
            | TopoQuery::OfNode { .. }
            | TopoQuery::FromSource { .. }
            | TopoQuery::Oriented { .. }
            | TopoQuery::Extreme { .. }
            | TopoQuery::Largest
            | TopoQuery::Whole
            | TopoQuery::Leaning { .. }
            | TopoQuery::TangentChain { .. }
            | TopoQuery::Between { .. }
            | TopoQuery::Union { .. }
            | TopoQuery::Minus { .. }
            | TopoQuery::Filter { .. } => put_query(state, slot, body, part, TopoKind::Edge),
        }
    }
}

/// THE EDGES A SLOT HOLDS NOW ON `source`: the edges picked, then every edge of the faces picked as the body stands now
/// (the asymmetric chamfer of the released program laid the edges a face click gave), each once - the edges of the
/// moment a blend tool lays and lights.
pub(super) fn edges_now(held: &[SlotValue], source: BodyRef, read: &ToolRead<'_>) -> Vec<TopoPick> {
    let mut edges = picks_of(held, TopoKind::Edge, source, read);
    let faces = picks_of(held, TopoKind::Face, source, read);
    if faces.is_empty() {
        return edges;
    }
    let of_faces = TopoRef {
        query: TopoQuery::Adjacent { faces: Box::new(TopoQuery::Picks(faces)) },
        expect: Cardinality::AtLeastOne,
    };
    for name in read.facts.names_now(source, &of_faces).unwrap_or_default() {
        if !edges.iter().any(|edge| edge.name == name) {
            edges.push(qymcad_ops::seen_pick(read.doc, read.facts, source, name));
        }
    }
    edges
}

/// The elements of `kind` of `body` among `values`, by topological name and the place each stood at when picked
/// ([`seen_pick`]): what a reference that no longer resolves is found again by.
pub(super) fn picks_of(values: &[SlotValue], kind: TopoKind, body: BodyRef, read: &ToolRead<'_>) -> Vec<TopoPick> {
    values
        .iter()
        .filter_map(element_of)
        .filter(|element| element.sub.kind() == kind && element.sub.body() == body)
        .map(|element| seen_pick(read, element))
        .collect()
}

/// The body a slot holds, picked whole or by an element of it.
///
/// # Errors
///
/// [`Wanted::Slot`] when the slot names no body.
pub(super) fn body_in(inputs: usual::Inputs<'_>, slot: &SlotKey) -> Result<BodyRef, Wanted> {
    inputs.items(slot).iter().find_map(body_of).ok_or_else(|| Wanted::Slot(slot.clone()))
}

/// The value of a field.
///
/// # Errors
///
/// [`Wanted::Field`] when the field does not read.
pub(super) fn value(inputs: usual::Inputs<'_>, field: &FieldKey) -> Result<Value, Wanted> {
    inputs.value(field).ok_or_else(|| Wanted::Field(field.clone()))
}

/// Whether a mode group is set to a choice.
pub(super) fn chosen(inputs: usual::Inputs<'_>, mode: &ModeKey, choice: &ChoiceKey) -> bool {
    inputs.choice(mode) == Some(choice)
}

/// A mode group of a reopened state set to a choice.
pub(super) fn set_mode(state: &mut ToolState, mode: &ModeKey, choice: &ChoiceKey) {
    state.modes.insert(mode.clone(), choice.clone());
}

/// A switch of a reopened state set.
pub(super) fn set_switch(state: &mut ToolState, switch: &SwitchKey, is: Lit) {
    state.switches.insert(switch.clone(), is);
}

/// The skeleton of a dressing tool's spec: a command applied by Enter, put down after Apply, previewing what the
/// operation makes, reopening the node it makes; the recipe fills its modes, switches, slots and fields.
pub(super) struct SpecBase {
    /// The tool.
    pub(super) id: ToolId,
    /// Its name.
    pub(super) name: Key,
    /// Its icon.
    pub(super) icon: IconId,
    /// Its help article.
    pub(super) help: &'static str,
    /// The node it makes.
    pub(super) node: FeatureCode,
    /// The slot its box stands by.
    pub(super) by: SlotKey,
}

/// The spec of a dressing tool with no modes, switches, slots or fields yet.
///
/// # Errors
///
/// A help path that is no article path.
pub(super) fn spec(base: SpecBase) -> Result<ToolSpec, PartFault> {
    let product = ProductKind::Operation(OpKind::Feature(base.node));
    Ok(ToolSpec {
        reopens: vec![Reopens::Node(base.node)],
        box_place: BoxPlace::BySlot(base.by),
        preview: preview_of(base.node),
        ..command_spec(base.id, head(base.name, base.icon, base.help)?, product)
    })
}

/// The dressings whose values the body bounds and a trial build answers: a fillet past the thickness, a shell as
/// thick as the part, a hole wider than its face, a plane that misses the body, a curved face moved in past its radius.
/// Enter waits for their answer as the released Part waited. A thread is judged by the checks before the kernel: a
/// trial of a good thread sweeps its turns, 3 s and more a frame in a debug build.
const TRIED: [FeatureCode; 9] = [
    FeatureCode::Fillet,
    FeatureCode::Chamfer,
    FeatureCode::Shell,
    FeatureCode::Hole,
    FeatureCode::Draft,
    FeatureCode::SplitBody,
    FeatureCode::Thicken,
    FeatureCode::SplitFace,
    FeatureCode::OffsetSurface,
];

/// What the preview of a dressing making `node` is: a trial build for the [`TRIED`] nodes, light for the rest.
fn preview_of(node: FeatureCode) -> PreviewKind {
    if TRIED.contains(&node) { PreviewKind::Trial } else { PreviewKind::OfOperation }
}

/// A pick slot as a dressing tool declares it.
pub(super) struct SlotDraft {
    /// Which slot.
    pub(super) key: SlotKey,
    /// What the tool asks while it waits.
    pub(super) ask: Key,
    /// Its readout on the bar.
    pub(super) readout: Key,
    /// The kinds it takes.
    pub(super) kinds: Vec<WantKind>,
    /// How many.
    pub(super) takes: Takes,
    /// Whether it must be filled.
    pub(super) need: Need,
    /// When it is shown.
    pub(super) shown: Shown,
}

/// A slot of a dressing: the Part's one slot ([`crate::common::slot`]) taking as many values as the draft says,
/// required or not, shown when the draft says.
pub(super) fn slot(draft: SlotDraft) -> SlotSpec {
    let words = crate::common::SlotWords { ask: draft.ask, readout: draft.readout };
    SlotSpec {
        takes: draft.takes,
        need: draft.need,
        shown: draft.shown,
        ..crate::common::slot(draft.key, words, draft.kinds)
    }
}

/// Any number of values.
pub(super) const MANY: Takes = Takes::Many { max: None };

/// A value field as a dressing tool declares it: a number of its node, at the geometry its slot holds.
pub(super) struct FieldDraft {
    /// Which field.
    pub(super) key: FieldKey,
    /// Its caption.
    pub(super) caption: Key,
    /// The node kind whose declaration holds its range.
    pub(super) kind: FeatureCode,
    /// The field of the node.
    pub(super) field: FeatureField,
    /// The number of a fresh take.
    pub(super) default: f64,
    /// The slot it stands at.
    pub(super) at: SlotKey,
    /// When it is shown.
    pub(super) shown: Shown,
}

/// A field the operation's declaration judges, nameable, at the geometry of its slot.
pub(super) fn field(draft: FieldDraft) -> FieldSpec {
    FieldSpec {
        key: draft.key,
        caption: builtin(draft.caption),
        value: FieldValue::Op(OpField::Feature { kind: draft.kind, field: draft.field }),
        default: FieldDefault::Number(draft.default),
        anchor: FieldAnchor::AtSlot(draft.at),
        naming: Naming::Nameable(NameReach::Number),
        shown: draft.shown,
    }
}

/// A DRESSING TOOL THAT KEEPS ITS LAST SIZES: the fields `keys` open at the numbers of its last apply - their fresh
/// numbers at the first - and the bar at its last modes and switches, as a person who rounds edge after edge at one
/// radius expects.
pub(super) fn keeping(spec: &mut ToolSpec, keys: &[&FieldKey]) {
    spec.remembers = qymcad_tool::Remember::ModesAndFields;
    for field in &mut spec.fields {
        if let FieldDefault::Number(first) = field.default
            && keys.contains(&&field.key)
        {
            field.default = FieldDefault::Kept { first };
        }
    }
}

/// A switch, off on a fresh take, shown always.
pub(super) fn switch(key: &SwitchKey, word: Key) -> SwitchSpec {
    SwitchSpec {
        look: qymcad_tool::SwitchLook::Tick,
        key: key.clone(),
        word: builtin(word),
        default: Lit::Off,
        shown: Shown::Always,
        hint: None,
    }
}

/// A one-shot button of the bar, shown always.
pub(super) fn press(key: &PressKey, word: Key) -> PressSpec {
    PressSpec { key: key.clone(), word: builtin(word), icon: None, shown: Shown::Always, hint: None }
}

/// While the switch `switch` is ticked.
pub(super) fn when_on(switch: &SwitchKey) -> qymcad_tool::Condition {
    qymcad_tool::Condition::Switch(qymcad_tool::SwitchIs { key: switch.clone(), is: Lit::On })
}

/// Shown while a mode group is set to a choice.
pub(super) fn when_mode(mode: &ModeKey, choice: &ChoiceKey) -> Shown {
    Shown::When(mode_is(mode, choice))
}

/// One body inside the box of a block of `size`, standing on XY at the origin.
pub(super) fn in_block(counted: Size, size: BlockSize) -> Outcome {
    body(counted, Corners { low: Point3::ORIGIN, high: Point3 { x: size.width, y: size.depth, z: size.height } })
}

/// The plain block of `size`: six faces, twelve edges.
pub(super) fn plain(size: BlockSize) -> Outcome {
    in_block(Size { volume: size.width * size.depth * size.height, faces: 6, edges: 12 }, size)
}

/// What a contract of a dressing tool starts from.
pub(super) struct Basis {
    /// The tool.
    pub(super) tool: ToolId,
    /// The fixture's code.
    pub(super) fixture: &'static str,
    /// The ordinary clicks.
    pub(super) picks: Vec<Aim>,
    /// What the ordinary clicks and values make.
    pub(super) result: Outcome,
    /// What the node makes after the fixture's sketch is made wider ([`WIDER`]).
    pub(super) wider: Outcome,
    /// What the fillet downstream makes once the node is changed ([`followed`] of the changed node's outcome).
    pub(super) followed: Outcome,
    /// The node it makes.
    pub(super) node: FeatureCode,
    /// The name of its undo step.
    pub(super) undo: Key,
}

/// The bottom right edge of the block, where the fillet downstream of a dressing is laid: no dressing of the contracts
/// touches it, and the view of the fixtures shows it - they look from +X, -Y, +Z, so the top, the front and the right
/// side are seen. The bottom back edge, used before, stands behind the top face there: its click took the top face, as
/// the released window took it (`edge_or_corner_under` drops an edge a face hides), and the fillet rounded the four
/// edges of the top (faces 14 for 11 after a split of faces).
pub(super) const RIGHT_BOTTOM: Point3 = Point3 { x: 40.0, y: 15.0, z: 0.0 };

/// The fillet a contract lays downstream of a dressing: the fillet tool on the bottom right edge of the block
/// ([`RIGHT_BOTTOM`]), its radius typed as [`FOLLOW_RADIUS`].
///
/// # Errors
///
/// A code of the Part's own data that is no code.
pub(super) fn fillet_after() -> Result<crate::common::Downstream, PartFault> {
    let how = qymcad_tool::Downstream {
        tool: crate::common::tool_id(&crate::common::bench()?, super::FILLET)?,
        picks: vec![Aim::Edge(RIGHT_BOTTOM)],
        values: vec![qymcad_tool::TypedNumber { field: FieldKey::new(super::edges::RADIUS)?, value: FOLLOW_RADIUS }],
    };
    Ok(crate::common::Downstream { follows: FeatureCode::Fillet, how })
}

/// The contract of a dressing tool: the ordinary clicks, a click on empty space refused, the change upstream, a fillet
/// downstream following the node ([`fillet_after`], [`followed`]); typical values, reopened values, modes, switches,
/// other fixtures and the kernel's refusal are the recipe's to add.
///
/// # Errors
///
/// A fixture code that is no code.
pub(super) fn contract(basis: Basis) -> Result<ToolContract, PartFault> {
    Ok(ToolContract {
        taken: qymcad_tool::TakenBy::Command,
        fixtures: Vec::new(),
        items: Vec::new(),
        sequences: Vec::new(),
        reopened: Vec::new(),
        switches: Vec::new(),
        tool: basis.tool,
        fixture: fixture(basis.fixture)?,
        picks: basis.picks,
        wrong: vec![empty_click()],
        typical: Vec::new(),
        words: Vec::new(),
        modes: Vec::new(),
        result: basis.result,
        node: Some(basis.node),
        undo: Some(builtin(basis.undo)),
        undo_steps: 1,
        kernel_refusal: None,
        upstream: Some(Upstream { change: UpstreamChange::SketchDimension { to: WIDER }, outcome: basis.wider }),
        dependency: Some(fillet_after()?.making(basis.followed)),
        contexts: Vec::new(),
        curves: Vec::new(),
        budget: BUDGET,
        skips: Vec::new(),
    })
}

/// The radius of the fillet laid downstream of a dressing in its contract: a fillet's fresh take.
pub(super) const FOLLOW_RADIUS: f64 = 2.0;

/// What the fillet downstream of a dressing makes of the body the dressing leaves: the fillet of [`FOLLOW_RADIUS`] on
/// the bottom right edge of the block ([`RIGHT_BOTTOM`]), which no dressing of the contracts touches - they work the
/// top, the front and the middle - is laid after the node, the node is then reopened and changed to the first of its
/// reopened cases (or left as it is when it has none), and the fillet follows it. A straight edge of the block's depth
/// rounded to r takes the quarter of the square of r less the quarter disc along it, depth x r^2 x (1 - pi/4) =
/// 25.75 mm^3 for r = 2 on 30, and gives one face and three edges more (the edge becomes a face, two lines and two
/// arcs). Several bodies: the rounding is taken off the largest, the block that holds the edge. A sheet keeps its area;
/// anything else is as it was.
pub(super) fn followed(changed: &Outcome) -> Outcome {
    let taken = BLOCK.depth * FOLLOW_RADIUS * FOLLOW_RADIUS * (1.0 - PI / 4.0);
    match changed {
        Outcome::Body(body) => Outcome::Body(qymcad_tool::BodyOutcome {
            volume: body.volume - taken,
            faces: body.faces.map(|faces| faces + 1),
            edges: body.edges.map(|edges| edges + 3),
            bounds: body.bounds,
        }),
        Outcome::Bodies(bodies) => Outcome::Bodies(qymcad_tool::BodiesOutcome {
            count: bodies.count,
            volume: bodies.volume - taken,
            largest: bodies.largest - taken,
        }),
        Outcome::Pieces(pieces) => {
            Outcome::Pieces(qymcad_tool::PiecesOutcome { pieces: pieces.pieces, volume: pieces.volume - taken })
        }
        Outcome::Within(within) => {
            Outcome::Within(Box::new(Within { outcome: followed(&within.outcome), within: within.within }))
        }
        Outcome::Sheet(_) | Outcome::Parts(_) | Outcome::Sketch(_) | Outcome::Unchanged => changed.clone(),
    }
}

pub(super) mod cylinder;

/// The fixture of the block ([`BLOCK`]).
///
/// # Errors
///
/// A fixture code that is no code.
pub(super) fn block_fixture() -> Result<qymcad_tool::FixtureRef, PartFault> {
    Ok(fixture("block")?)
}

/// THE TANGENT CHAIN A BLEND LIGHTS BEFORE ENTER: on the block with its front uprights rounded R3, the top front line
/// clicked, the blend along tangent edges lights the four edges the chain runs on to beyond it - the top arcs of both
/// roundings and the top side lines they go on into - as the kernel lays the chain.
///
/// # Errors
///
/// A fixture code that is no code.
pub(super) fn chain_sequence() -> Result<qymcad_tool::SequenceCase, PartFault> {
    Ok(qymcad_tool::SequenceCase {
        fixture: Some(fixture("block-with-posts")?),
        mode: None,
        clicks: vec![Aim::Edge(super::edges::TOP_FRONT)],
        outcome: qymcad_tool::SequenceOutcome::Takes { count: CHAIN_BEYOND_THE_LINE },
    })
}

/// How many edges the chain of the top front line of the block with its posts rounded runs on to beyond it.
const CHAIN_BEYOND_THE_LINE: u32 = 4;

/// The fixture of the cylinder ([`cylinder`]).
///
/// # Errors
///
/// A fixture code that is no code.
pub(super) fn cylinder_fixture() -> Result<qymcad_tool::FixtureRef, PartFault> {
    Ok(fixture("cylinder-body")?)
}

/// The face under a pick: the body shown, the face and the point of it under the pointer.
pub(super) struct FaceClick {
    /// The item shown.
    pub(super) item: qymcad_doc::ItemRef,
    /// The face.
    pub(super) face: SubRef,
    /// The point of the face under the pointer, in the world.
    pub(super) at: Point3,
}

/// The face a pick is on, when it is on one.
pub(super) fn face_click(pick: &Pick) -> Option<FaceClick> {
    match pick.on {
        Hit::Face { item, face, at } => Some(FaceClick { item, face, at }),
        Hit::Edge { .. }
        | Hit::Corner { .. }
        | Hit::Body { .. }
        | Hit::Plane { .. }
        | Hit::Axis { .. }
        | Hit::DatumPoint { .. }
        | Hit::Sketch { .. }
        | Hit::Contour { .. }
        | Hit::Glyph { .. }
        | Hit::Handle { .. }
        | Hit::Row { .. }
        | Hit::Place { .. } => None,
    }
}

/// A state with a slot emptied: a pick let go by a second click on it.
pub(super) fn let_go(state: &ToolState, slot: &SlotKey) -> HitAnswer {
    let mut next = state.clone();
    next.slots.remove(slot);
    HitAnswer::Replace(Box::new(next))
}

/// The time an Apply of a thread or of a recognition may take: a minute, as the old contracts gave it.
pub(super) const LONG_APPLY: Duration = Duration::from_secs(60);

/// The body under a pick: the body of a face, an edge or a vertex hit, or a body hit whole.
pub(super) fn pick_body(pick: &Pick) -> Option<BodyRef> {
    match pick.on {
        Hit::Face { item: _, face: sub, at: _ }
        | Hit::Edge { item: _, edge: sub, at: _ }
        | Hit::Corner { item: _, vertex: sub, at: _ } => Some(sub.body()),
        Hit::Body { item: qymcad_doc::ItemRef::Body(body) } => Some(body),
        Hit::Body { item: qymcad_doc::ItemRef::Record(_) }
        | Hit::Plane { .. }
        | Hit::Axis { .. }
        | Hit::DatumPoint { .. }
        | Hit::Sketch { .. }
        | Hit::Contour { .. }
        | Hit::Glyph { .. }
        | Hit::Handle { .. }
        | Hit::Row { .. }
        | Hit::Place { .. } => None,
    }
}

/// A button of a dressing tool that arms its memo with one byte and a second press clears.
#[derive(Clone, Copy)]
pub(super) struct Toggle<'b> {
    /// The button.
    pub(super) button: &'b PressKey,
    /// The byte the memo is armed with.
    pub(super) armed: u8,
}

/// The answer to `press`: the memo of the tool armed by the button of `toggle`, or cleared when it already holds it;
/// any other key passes.
pub(super) fn toggled_on_press(state: &ToolState, press: &PressKey, toggle: Toggle<'_>) -> PressAnswer {
    if press != toggle.button {
        return PressAnswer::Pass;
    }
    let mut next = state.clone();
    let armed = toggle.armed;
    next.memo = if state.memo.bytes() == [armed] { Memo::empty() } else { Memo::of(vec![armed]) };
    PressAnswer::Replace(Box::new(next))
}
