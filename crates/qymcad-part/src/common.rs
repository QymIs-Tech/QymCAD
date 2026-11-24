//! What the tool groups of the Part and its declarations share: the workbench's code, the names built from codes, the
//! record a group hands over, the fault of the crate's own data, and the pieces every group builds its tools and
//! contracts with (the skeleton of a command's spec, its modes, its refusals, the request of a node, the body and the
//! plane a slot holds, the fixtures' block and the outcomes counted of it). The one job owned here: what more than one
//! group needs is written once, and a code that is no code is said, never panicked on.

use std::time::Duration;

use crate::declared::IN_CONTEXT;
use qymcad_curve2::thread::ThreadStandard;
use qymcad_doc::{
    AnyId, Axis3, AxisOnBody, BodyRef, ComponentRec, FeatureCode, FeatureKind, FeaturePlane, Id, ItemRef, NodePlace,
    Refusal, RefusalPlace, TopoKind, TopoQuery, TopoRef,
};
use qymcad_math::{Box3, Point3};
use qymcad_phrase::{Arg, Key, Phrase, Said, Tone, key};
use qymcad_pick::{PickScope, PlaneRef, WantKind, Wants};
use qymcad_select::{Picked, SubRef};
use qymcad_tool::ChoicesLook;
use qymcad_tool::kit::{self, KitFault};
pub(crate) use qymcad_tool::kit::{BLOCK, BlockSize, NOWHERE, WIDER, article, builtin, choice, fixture, head, tool_id};
use qymcad_tool::{
    AfterApply, Aim, BodyOutcome, BoxLayout, BoxPlace, Budget, ChoiceKey, CodeError, Condition, Draft, Ends, Flow,
    IconId, Lit, ModeChoice, ModeGroup, ModeIs, ModeKey, Need, Outcome, PreviewKind, Product, ProductKind,
    ProductSetFault, RefusalKind, Remember, Reset, RowKind, Shown, SlotKey, SlotSpec, SlotValue, SwitchKey, Takes,
    TakesBefore, ToolHead, ToolId, ToolRead, ToolSpec, WorkbenchId, WrongAim, usual,
};

/// The code of the Part: its id, the area of its keys, the code its settings and bar are stored under.
pub(crate) const BENCH: &str = "part";

/// The Part's id.
pub(crate) fn bench() -> Result<WorkbenchId, PartFault> {
    Ok(kit::bench_id(BENCH)?)
}

/// What a group of tools of the Part hands to the registration.
pub(crate) type ToolGroup = kit::ToolGroup<PartFault>;

/// A fault of the Part's own data: a literal the checked type refuses ([`KitFault`]), or a groove of a thread a
/// contract works its volume out from that is no closed profile. It never comes from the person; the registry lists it
/// and the program goes on without the Part.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PartFault {
    /// A literal of the crate that is no name.
    Kit {
        /// Which and why.
        fault: KitFault,
    },
    /// A groove of a thread a contract works its volume out from that is no closed profile.
    BadGroove {
        /// The standard of the thread.
        standard: ThreadStandard,
    },
}

impl From<KitFault> for PartFault {
    fn from(fault: KitFault) -> PartFault {
        PartFault::Kit { fault }
    }
}

impl From<CodeError> for PartFault {
    fn from(error: CodeError) -> PartFault {
        PartFault::Kit { fault: KitFault::from(error) }
    }
}

impl From<ProductSetFault> for PartFault {
    fn from(fault: ProductSetFault) -> PartFault {
        PartFault::Kit { fault: KitFault::from(fault) }
    }
}

impl Said for PartFault {
    fn phrase(&self) -> Phrase {
        match self {
            PartFault::Kit { fault } => fault.phrase(),
            PartFault::BadGroove { standard } => {
                Phrase::new(key!("part-bad-groove")).with("standard", Arg::Phrase(Box::new(standard.label())))
            }
        }
    }

    fn tone(&self) -> Tone {
        match self {
            PartFault::Kit { fault } => fault.tone(),
            PartFault::BadGroove { .. } => Tone::Error,
        }
    }
}

/// A change upstream of a node: the global parameter `name` set to `to`, for a contract whose first field reads it.
/// The name is made through the tool crate's own reading of a typed name ([`qymcad_tool::usual::Inputs::name`]) over
/// a spec with no input: a workbench sees no crate that makes a name itself. `None` when `name` is no name.
pub(crate) fn parameter_change(name: &str, to: f64) -> Option<qymcad_tool::UpstreamChange> {
    use qymcad_tool::{FieldEntry, FieldKey, FieldOrigin, NameEntry, ToolState, UpstreamChange};
    let field = FieldKey::new("parameter").ok()?;
    let spec = ToolSpec {
        box_place: BoxPlace::ViewCorner,
        preview: PreviewKind::InputsOnly,
        ..command_spec(
            tool_id(&bench().ok()?, "parameter").ok()?,
            head(key!("f-operation"), IconId::PartBox, "part/19-primitives").ok()?,
            ProductKind::Nothing,
        )
    };
    let entry = FieldEntry::typed("", FieldOrigin::Default, None).named(NameEntry::Typed { text: name.to_owned() });
    let mut state = ToolState::empty();
    state.fields.insert(field.clone(), entry);
    let named = usual::inputs(&spec, &state).ok()?.name(&field)?;
    Some(UpstreamChange::Parameter { name: named, to })
}

/// The derived data of a tool of the Part with the words a command says: "Editing a feature" once when it reopens a
/// node (`msg-edit-feature`, said at the end of the released reopen); "Done: {name}" by the name of the node its step
/// made, "Done" when it made none, as the released command said after Apply (`f-done-what`, `f-done`); "Cancelled"
/// when Esc or Cancel puts it down holding a draft (`msg-cancelled`). A tool's own words stand,
/// and a tool that is no command (the sketch tool) says none. The tools of a body that are no frame of the Part's call
/// it in their own derive (the patterns, the mirror, the boolean, which keeps its own words while one is being made);
/// the measure says its own words, the gizmo none, as released.
pub(crate) fn command_words(
    spec: &ToolSpec,
    state: &qymcad_tool::ToolState,
    mut derived: qymcad_tool::Derived,
) -> qymcad_tool::Derived {
    if spec.flow != Flow::Command {
        return derived;
    }
    let info = |said| qymcad_notice::Notice { tone: Tone::Info, phrase: Phrase::new(said) };
    // a node reopened says so once, as the released reopen said at its end (`msg-edit-feature`)
    if state.editing.kind() == qymcad_tool::EditingKind::Existing {
        derived.said_once = derived.said_once.or_else(|| Some(info(key!("msg-edit-feature"))));
    }
    derived.said_cancelled = derived.said_cancelled.or_else(|| Some(info(key!("msg-cancelled"))));
    derived.said_done = derived.said_done.or_else(|| Some(info(key!("f-done"))));
    derived.said_made = derived.said_made.or(Some(key!("f-done-what")));
    // every command borrows the view while it is in hand, the space in front unless it shows a sheet to pick on, and
    // gives it back whole when it ends; a
    // command that opens a sketch borrows none, so giving the view back does not take the opened sketch's sheet away
    let opens_sketch = spec.product == ProductKind::Operation(qymcad_tool::OpKind::Sketch);
    if derived.borrows == qymcad_tool::Borrows::Nothing && !opens_sketch {
        derived.borrows = qymcad_tool::Borrows::View(qymcad_tool::ViewRequest::Space);
    }
    derived
}

/// The spec of a command tool with nothing on its bar yet: Enter applies, Apply and Cancel end it, it is put down after
/// Apply with nothing left selected, its box stands by its picks and its preview is what the operation would make. A
/// tool fills in the rest with
/// the struct update syntax.
pub(crate) fn command_spec(id: ToolId, head: ToolHead, product: ProductKind) -> ToolSpec {
    ToolSpec {
        id,
        head,
        flow: Flow::Command,
        modes: Vec::new(),
        switches: Vec::new(),
        presses: Vec::new(),
        slots: Vec::new(),
        fields: Vec::new(),
        handles: Vec::new(),
        ends: Ends::ApplyCancel,
        after_apply: AfterApply::PutDownEmpty,
        product,
        reopens: Vec::new(),
        remembers: Remember::Nothing,
        box_place: BoxPlace::ByPicks,
        preview: PreviewKind::OfOperation,
        layout: BoxLayout::default(),
    }
}

/// What a slot says: what it asks while it waits, and its readout on the bar.
#[derive(Clone, Copy, Debug)]
pub(crate) struct SlotWords {
    /// What it asks.
    pub(crate) ask: Key,
    /// Its readout.
    pub(crate) readout: Key,
}

/// A slot of a plane: a base plane, a datum plane (in the view or as its tree row) or a flat face; the Part's one slot
/// ([`slot`]) of a plane, its rows the planes of the tree.
pub(crate) fn plane_slot(key: SlotKey, ask: Key, before: TakesBefore) -> SlotSpec {
    let words = SlotWords { ask, readout: key!("opt-selected-n") };
    SlotSpec { rows: vec![RowKind::Plane], before, ..slot(key, words, vec![WantKind::Plane, WantKind::Face]) }
}

/// THE ONE BUILDER OF A SLOT OF THE PART: a slot that takes one of `kinds` inside the component worked in, one value,
/// must be filled, takes what was selected before the tool, offers its reset and is always shown. Every tool of the
/// Part builds its slots from it and changes what differs with the struct update syntax (a profile's slots offer no
/// reset, a dressing's take many), so a default of a slot is written once.
pub(crate) fn slot(key: SlotKey, words: SlotWords, kinds: Vec<WantKind>) -> SlotSpec {
    SlotSpec {
        key,
        ask: builtin(words.ask),
        readout: builtin(words.readout),
        wants: Wants { kinds, scope: PickScope::InContext },
        rows: Vec::new(),
        takes: Takes::One,
        need: Need::Required,
        before: TakesBefore::FromSelection,
        reset: Reset::Offered,
        shown: Shown::Always,
        picks: Shown::Always,
    }
}

/// A mode group with no caption, always shown, starting on `default`.
pub(crate) fn modes(key: &ModeKey, default: &ChoiceKey, choices: Vec<ModeChoice>) -> ModeGroup {
    ModeGroup {
        look: ChoicesLook::ByCount,
        key: key.clone(),
        caption: None,
        choices,
        default: default.clone(),
        shown: Shown::Always,
    }
}

/// A mode group with its caption before the choices ("Placement", "Kind").
pub(crate) fn captioned(caption: Key, group: ModeGroup) -> ModeGroup {
    ModeGroup { caption: Some(builtin(caption)), ..group }
}

/// A mode group with its caption, its choices shown as a list: a group whose buttons would wrap the bar to a second
/// row (the rule of the edges, what the size of a fillet is, its profile).
pub(crate) fn listed(caption: Key, group: ModeGroup) -> ModeGroup {
    ModeGroup { look: ChoicesLook::List, ..captioned(caption, group) }
}

/// The condition that a mode group stands on a choice.
pub(crate) fn mode_is(group: &ModeKey, choice: &ChoiceKey) -> Condition {
    Condition::Mode(ModeIs { group: group.clone(), choice: choice.clone() })
}

/// A refusal of a tool, said as a phrase with the tone of a refusal.
pub(crate) fn refused(cause: Key, at: RefusalPlace) -> Refusal {
    Refusal::said(Phrase::new(cause), at)
}

/// A tool that works a body of the part refuses to be taken in a part with no body, in the words `word`: there is
/// nothing to pick, and the box of its values, which stands by the body, has nowhere to stand.
///
/// # Errors
///
/// `word` when the part worked in holds no node that makes a body.
pub(crate) fn needs_body(read: &ToolRead<'_>, word: Key) -> Result<(), Refusal> {
    let part = part_worked(read);
    if read.doc.timeline().builds_body(part) { Ok(()) } else { Err(refused(word, RefusalPlace::Whole)) }
}

/// The part a tool works in: the part of the context, else the component worked in.
pub(crate) fn part_worked(read: &ToolRead<'_>) -> Id<ComponentRec> {
    read.part().unwrap_or_else(|| read.component())
}

/// The request a tool applies for the node its inputs build: the node made at the bar of the part worked in, or the
/// node reopened changed to it.
pub(crate) fn node_draft(inputs: usual::Inputs<'_>, read: &ToolRead<'_>, kind: FeatureKind) -> Draft {
    let at = usual::NewAt { part: part_worked(read), place: NodePlace::AtBar };
    Draft::Ready(Product::Operation(Box::new(usual::feature_request(&inputs.editing(), &at, kind))))
}

/// The body of a face, an edge or a vertex a slot holds.
pub(crate) fn element_body(value: &SlotValue) -> Option<BodyRef> {
    match value {
        SlotValue::Item(Picked { item: _, sub: Some(sub) }) => Some(sub.body()),
        SlotValue::Space(point) => point.on.and_then(|on| on.sub).map(|sub| sub.body()),
        SlotValue::Item(Picked { item: _, sub: None })
        | SlotValue::Plane(_)
        | SlotValue::Axis(_)
        | SlotValue::Sheet(_) => None,
    }
}

/// The body a slot value names: a body picked whole, or the body of a face, an edge or a vertex picked.
pub(crate) fn body_of(value: &SlotValue) -> Option<BodyRef> {
    match value {
        SlotValue::Item(Picked { item: ItemRef::Body(body), sub: _ }) => Some(*body),
        SlotValue::Item(_) | SlotValue::Plane(_) | SlotValue::Axis(_) | SlotValue::Sheet(_) | SlotValue::Space(_) => {
            element_body(value)
        }
    }
}

/// The slot value of a whole body.
pub(crate) fn body_value(body: BodyRef) -> SlotValue {
    SlotValue::Item(Picked::whole(ItemRef::Body(body)))
}

/// The plane of a node a slot value names: a base plane, a datum plane (in the view or as its tree row), or a face held
/// by its name.
pub(crate) fn plane_of(value: &SlotValue) -> Option<FeaturePlane> {
    match value {
        SlotValue::Plane(PlaneRef::Base(base)) => Some(FeaturePlane::World(*base)),
        SlotValue::Plane(PlaneRef::Datum(plane))
        | SlotValue::Item(Picked { item: ItemRef::Record(AnyId::Plane(plane)), sub: _ }) => {
            Some(FeaturePlane::Datum(*plane))
        }
        SlotValue::Item(Picked { item: _, sub: Some(sub) }) if sub.kind() == TopoKind::Face => {
            Some(FeaturePlane::Face(bare(sub.name())))
        }
        SlotValue::Item(_) | SlotValue::Axis(_) | SlotValue::Space(_) | SlotValue::Sheet(_) => None,
    }
}

/// The slot value of the plane of a node, read back on reopen. A face is held by its name alone, so it is given back as
/// a face of `body`, the body the node works on, asked only for a face (a base or datum plane needs none: an extrusion
/// up to one in a part with no body yet keeps it); a face described other than by one pick gives nothing back.
pub(crate) fn plane_value(plane: &FeaturePlane, body: impl FnOnce() -> Option<BodyRef>) -> Option<SlotValue> {
    match plane {
        FeaturePlane::World(base) => Some(SlotValue::Plane(PlaneRef::Base(*base))),
        FeaturePlane::Datum(plane) => Some(SlotValue::Plane(PlaneRef::Datum(*plane))),
        FeaturePlane::Face(TopoRef { query: TopoQuery::Pick(picked), expect: _ }) => {
            let body = body()?;
            Some(SlotValue::Item(Picked { item: ItemRef::Body(body), sub: Some(SubRef::face(body, picked.name)) }))
        }
        FeaturePlane::Face(_) => None,
    }
}

/// The time Apply and one frame may take for a tool of the part: half a minute and two seconds, as the old contracts
/// measured them.
pub(crate) const BUDGET: Budget = Budget { apply: Duration::from_secs(30), frame: Duration::from_millis(2000) };

/// A point of empty space below the plane XY beside the fixtures, low in the view: a click there hits nothing, and it
/// lands below the box a tool opens at the top of the view before anything is picked (the box of a linear pattern,
/// three rows and a second direction, covers the point [`NOWHERE`] lands on at 1280 x 800: (557, 240) inside the box
/// from y 115 to 283).
pub(crate) const NOWHERE_LOW: Point3 = Point3 { x: -30.0, y: -30.0, z: -40.0 };

/// The click on nothing of a contract: empty space far from the fixture, a miss - no refusal of a pick is said and
/// nothing changes ([`RefusalKind::Missed`]).
pub(crate) fn empty_click() -> WrongAim {
    WrongAim { aim: Aim::Space(NOWHERE), refused: RefusalKind::Missed }
}

/// The extent of a body as a contract states it: its lowest and highest corners.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Corners {
    /// The lowest corner.
    pub(crate) low: Point3,
    /// The highest corner.
    pub(crate) high: Point3,
}

/// The size of a body as a contract states it: its volume, mm^3, and how many faces and edges it has.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Size {
    /// The volume, mm^3.
    pub(crate) volume: f64,
    /// The faces.
    pub(crate) faces: u32,
    /// The edges.
    pub(crate) edges: u32,
}

/// One body of this size within these corners.
pub(crate) fn body(size: Size, corners: Corners) -> Outcome {
    Outcome::Body(BodyOutcome {
        volume: size.volume,
        faces: Some(size.faces),
        edges: Some(size.edges),
        bounds: Box3::of_points([corners.low, corners.high]),
    })
}

/// A face, an edge or a vertex of a body a slot holds, with the point it was clicked at when the slot kept one (a
/// vertex is held as the point where it stands).
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Element {
    /// The element.
    pub(crate) sub: SubRef,
    /// Where it was clicked, when the slot kept it.
    pub(crate) at: Option<Point3>,
}

/// The element of a body a slot value names: a face, an edge or a vertex picked, an edge or a round face picked as an
/// axis, a point of space that lay on one.
pub(crate) fn element_of(value: &SlotValue) -> Option<Element> {
    match value {
        SlotValue::Item(Picked { item: _, sub: Some(sub) })
        | SlotValue::Axis(qymcad_pick::AxisRef::Edge(sub) | qymcad_pick::AxisRef::FaceAxis(sub)) => {
            Some(Element { sub: *sub, at: None })
        }
        SlotValue::Space(point) => point.on.and_then(|on| on.sub).map(|sub| Element { sub, at: Some(point.at) }),
        SlotValue::Item(Picked { item: _, sub: None })
        | SlotValue::Axis(qymcad_pick::AxisRef::Datum(_))
        | SlotValue::Plane(_)
        | SlotValue::Sheet(_) => None,
    }
}

/// An element picked, as a reference of the document holds it: its name and where it stood when picked, in the frame
/// of its body - the centre and normal of a face, the middle and direction of an edge, the point of a vertex - by the
/// one door of a kept pick ([`qymcad_ops::seen_pick`]), so a pick reopened and applied unchanged keeps where the
/// person picked it.
pub(crate) fn seen_pick(read: &ToolRead<'_>, element: Element) -> qymcad_doc::Picked {
    let sub = element.sub;
    qymcad_ops::seen_pick(read.doc, read.facts, sub.body(), sub.name())
}

/// Whether a slot value is a face of a body.
pub(crate) fn is_face(value: &SlotValue) -> bool {
    element_of(value).is_some_and(|element| element.sub.kind() == TopoKind::Face)
}

/// The face of a body `element` picks, with the place it stood at ([`seen_ref`]).
pub(crate) fn face_ref(read: &ToolRead<'_>, element: Element) -> qymcad_ops::FaceRef {
    qymcad_ops::FaceRef { body: element.sub.body(), face: seen_ref(read, element) }
}

/// The reference of one element picked, with the place it stood at ([`seen_pick`]).
pub(crate) fn seen_ref(read: &ToolRead<'_>, element: Element) -> TopoRef {
    qymcad_ops::seen_face(read.doc, read.facts, element.sub.body(), element.sub.name())
}

/// The plane of a node a slot value names, a face held with the place it stood at ([`seen_pick`]): what [`plane_of`]
/// gives, for a tool that reads the derived facts.
pub(crate) fn plane_seen(value: &SlotValue, read: &ToolRead<'_>) -> Option<FeaturePlane> {
    match (plane_of(value)?, element_of(value)) {
        (FeaturePlane::Face(_), Some(element)) => Some(FeaturePlane::Face(seen_ref(read, element))),
        (plane, _) => Some(plane),
    }
}

/// The names a reference of picked elements holds; none for a reference by description.
pub(crate) fn picked_names(reference: &TopoRef) -> Vec<qymcad_doc::NameId> {
    if let TopoQuery::Pick(pick) = &reference.query {
        return vec![pick.name];
    }
    if let TopoQuery::Picks(picks) = &reference.query {
        return picks.iter().map(|pick| pick.name).collect();
    }
    Vec::new()
}

/// What the picks of an axis slot read as an axis taken off a body: along an edge, along a round face, or through two
/// vertices from the first to the second; with one vertex held the axis waits for the second.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum AxisRead {
    /// An axis of a body, with the body it was picked on.
    Body(AxisOnBody),
    /// One vertex held: the second is wanted.
    Waits,
    /// The slot holds nothing of a body.
    Nothing,
}

/// The axis the values of an axis slot give off a body ([`AxisRead`]).
pub(crate) fn body_axis(values: &[SlotValue], read: &ToolRead<'_>) -> AxisRead {
    let elements: Vec<Element> = values.iter().filter_map(element_of).collect();
    let Some(first) = elements.first() else { return AxisRead::Nothing };
    let body = first.sub.body();
    let axis = match first.sub.kind() {
        TopoKind::Edge => qymcad_doc::BodyAxis::Edge(seen_ref(read, *first)),
        TopoKind::Face => qymcad_doc::BodyAxis::Face(seen_ref(read, *first)),
        TopoKind::Vertex => match elements.get(1) {
            Some(second) => qymcad_doc::BodyAxis::Vertices(qymcad_doc::VertexPair {
                from: seen_ref(read, *first),
                to: seen_ref(read, *second),
            }),
            None => return AxisRead::Waits,
        },
    };
    AxisRead::Body(AxisOnBody { body, axis })
}

/// A pick put into an axis slot that takes an axis off a body: a second vertex picked after one joins it, so two
/// vertices make the axis through them, and the same vertex twice is refused (`msg-points-coincide`); any other pick
/// stands alone in the slot. `answer` is the usual answer to the pick ([`usual::fill_by_wants`]); an answer into
/// another slot is given back as it is.
pub(crate) fn axis_hit(
    state: &qymcad_tool::ToolState,
    slot: &SlotKey,
    answer: qymcad_tool::HitAnswer,
) -> qymcad_tool::HitAnswer {
    use qymcad_tool::{HitAnswer, SlotFill};
    let (HitAnswer::Fill(put) | HitAnswer::Toggle(put)) = &answer else { return answer };
    if put.slot != *slot {
        return answer;
    }
    let vertex = |value: &SlotValue| element_of(value).filter(|e| e.sub.kind() == TopoKind::Vertex).map(|e| e.sub);
    let values = match state.values(slot) {
        [one] if vertex(one).is_some() && vertex(&put.value).is_some() => {
            if vertex(one) == vertex(&put.value) {
                return HitAnswer::Refuse(refused(key!("msg-points-coincide"), RefusalPlace::Whole));
            }
            vec![*one, put.value]
        }
        _ => vec![put.value],
    };
    let mut next = state.clone();
    next.slots.insert(slot.clone(), SlotFill::of(values));
    HitAnswer::Replace(Box::new(next))
}

/// Whether the person designs in context: the Part's switch of the path bar is on.
pub(crate) fn in_context(read: &ToolRead<'_>) -> bool {
    let key = SwitchKey::new(IN_CONTEXT);
    match (bench(), key) {
        (Ok(bench), Ok(key)) => read.switch(&bench, &key) == Some(Lit::On),
        (Err(_), _) | (_, Err(_)) => false,
    }
}

/// The state of a fresh take with what was selected before it and its axis slot `axis` cannot take let go: an element
/// of another part the click on it would refuse ([`foreign_axis_pick`]), so a selection does not take in what a click
/// refuses (an edge of another part with "In context" off). `home` is the part the axis is read for.
pub(crate) fn kept_axis_picks(
    mut state: qymcad_tool::ToolState,
    axis: &SlotKey,
    read: &ToolRead<'_>,
    home: Option<Id<ComponentRec>>,
) -> qymcad_tool::ToolState {
    let kept: Vec<SlotValue> =
        state.values(axis).iter().copied().filter(|value| foreign_axis_pick(value, read, home).is_none()).collect();
    state.slots.insert(axis.clone(), qymcad_tool::SlotFill::of(kept));
    state
}

/// THE ANSWER TO AN ELEMENT OF ANOTHER PART PICKED FOR AN AXIS (of a revolution, of a circular pattern) whose own
/// part is `home`: an edge is taken while the person designs in context, the axis then read along it through an
/// external reference, as the released axis pick offered the straight edges of every visible body; outside it the
/// pick is refused in words that say to turn "In context" on, and a face or a vertex of another part is refused as
/// read on its own part only. `None` for an element of `home`, or a value that is no element.
pub(crate) fn foreign_axis_pick(
    value: &SlotValue,
    read: &ToolRead<'_>,
    home: Option<Id<ComponentRec>>,
) -> Option<Refusal> {
    let element = element_of(value)?;
    if part_of(read, element.sub.body()) == home {
        return None;
    }
    if element.sub.kind() != TopoKind::Edge {
        return Some(refused(key!("part-element-other-part"), RefusalPlace::Whole));
    }
    (!in_context(read)).then(|| refused(key!("part-axis-needs-in-context"), RefusalPlace::Whole))
}

/// THE ANSWER TO A FACE OF ANOTHER PART PICKED for a profile (of an extrusion, a sweep, a loft) or for the face an
/// extrusion runs up to: taken while the person designs in context, read then through an external reference as a
/// sketch on such a face is; outside it refused in words that say to turn "In context" on. `None` for an element of
/// the part worked in, or a value that is no element.
pub(crate) fn foreign_face_pick(value: &SlotValue, read: &ToolRead<'_>) -> Option<Refusal> {
    let element = element_of(value)?;
    if part_of(read, element.sub.body()) == Some(part_worked(read)) {
        return None;
    }
    (!in_context(read)).then(|| refused(key!("part-face-needs-in-context"), RefusalPlace::Whole))
}

/// The answer to a pick that fills a slot of a profile with what another part holds: a face of it outside context
/// ([`foreign_face_pick`]), or a sketch or a contour of a sketch of it at any time - a region is extruded on the plane of
/// its own sketch, which another part's frame would put elsewhere. `None` for a pick of the part worked in, and for any
/// other answer.
pub(crate) fn foreign_face_refused(
    answer: &qymcad_tool::HitAnswer,
    read: &ToolRead<'_>,
) -> Option<qymcad_tool::HitAnswer> {
    let (qymcad_tool::HitAnswer::Fill(put) | qymcad_tool::HitAnswer::Toggle(put)) = answer else { return None };
    let sketch = put.value.sketch().or_else(|| {
        let SlotValue::Item(Picked { item: ItemRef::Record(id), sub: None }) = put.value else { return None };
        read.doc.sketch_of(id)
    });
    let holder = sketch.and_then(|sketch| qymcad_doc::node_holding(read.doc, AnyId::Sketch(sketch))).map(|n| n.part);
    if holder.is_some_and(|part| part != part_worked(read)) {
        return Some(qymcad_tool::HitAnswer::Refuse(refused(key!("part-element-other-part"), RefusalPlace::Whole)));
    }
    foreign_face_pick(&put.value, read).map(qymcad_tool::HitAnswer::Refuse)
}

/// The part a body belongs to: the part of the node that makes it.
pub(crate) fn part_of(read: &ToolRead<'_>, body: BodyRef) -> Option<Id<ComponentRec>> {
    qymcad_doc::part_of_body(read.doc, body)
}

/// The reference of the one element of this name, held by its name alone: what a question of the derived facts about
/// a picked element is asked with.
pub(crate) fn bare(name: qymcad_doc::NameId) -> TopoRef {
    TopoRef::one(qymcad_doc::Picked { name, seen: None })
}

/// What a plane a slot value names is offset from, as the derived data places it: a base plane, a datum plane where
/// the rebuild placed it, a flat face where it stood when last built. The one reading of a plane slot the handles of
/// a datum plane and the section of the view are laid from ([`qymcad_ops::offset_plane`]). `None` while a datum or a
/// face has no built place, or for a value that names no plane.
pub(crate) fn offset_from(value: &SlotValue, read: &ToolRead<'_>) -> Option<qymcad_ops::OffsetFrom> {
    use qymcad_ops::{DatumAt, OffsetFrom};
    let datum = |plane| match read.facts.datum_at(AnyId::Plane(plane))? {
        DatumAt::Plane(frame) => Some(OffsetFrom::Frame(frame)),
        DatumAt::Axis(_) | DatumAt::Point(_) => None,
    };
    match value {
        // a base plane of the part worked in, where the part stands: the faces and the datums are read where they
        // stand in the world, and a part moved in its assembly had its base planes read where the world's stand
        SlotValue::Plane(PlaneRef::Base(base)) => {
            Some(OffsetFrom::Seated { plane: *base, placed: read.worked_world() })
        }
        SlotValue::Plane(PlaneRef::Datum(plane))
        | SlotValue::Item(Picked { item: ItemRef::Record(AnyId::Plane(plane)), sub: _ }) => datum(*plane),
        SlotValue::Item(_) | SlotValue::Axis(_) | SlotValue::Space(_) | SlotValue::Sheet(_) => {
            let element = element_of(value).filter(|e| e.sub.kind() == TopoKind::Face)?;
            read.facts.face_place(element.sub.body(), &bare(element.sub.name())).map(|p| OffsetFrom::Frame(p.frame))
        }
    }
}

/// A click on what the slot `slot` holds lets it go ([`usual::let_go_again`]), as the released Part let go a pick
/// clicked again: the plane of a split or a section, the body of a pattern, the plane of a mirror.
pub(crate) fn again_lets_go(
    spec: &ToolSpec,
    state: &qymcad_tool::ToolState,
    pick: &qymcad_tool::Pick,
    slot: &SlotKey,
) -> Option<qymcad_tool::HitAnswer> {
    usual::let_go_again(spec, state, pick, slot)
}

/// A pick put into a slot of a plane, refused when it is a face that is not flat: a plane is laid on it, and the
/// door the check of a datum plane asks ([`qymcad_ops::datum_base_refusal`]) judges it at the pick, so the click
/// says why rather than leaving the tool waiting. Any other answer is given back as it is.
pub(crate) fn flat_plane_hit(
    answer: qymcad_tool::HitAnswer,
    slot: &SlotKey,
    read: &ToolRead<'_>,
) -> qymcad_tool::HitAnswer {
    use qymcad_ops::{DatumBase, DatumOn, datum_base_refusal};
    use qymcad_tool::HitAnswer;
    let (HitAnswer::Fill(put) | HitAnswer::Toggle(put)) = &answer else { return answer };
    if put.slot != *slot {
        return answer;
    }
    let Some(face) = element_of(&put.value).filter(|e| e.sub.kind() == TopoKind::Face) else { return answer };
    let geometry = bare(face.sub.name());
    let base = DatumBase { on: DatumOn::PlaneFace, body: face.sub.body(), geometry: &geometry };
    datum_base_refusal(read.facts, base).map_or(answer, HitAnswer::Refuse)
}

/// The kind of the node a tool edits, when it edits one.
pub(crate) fn edited_kind<'a>(state: &qymcad_tool::ToolState, read: &ToolRead<'a>) -> Option<&'a FeatureKind> {
    let qymcad_tool::Editing::Node(node) = state.editing else { return None };
    read.doc.node(node).map(|node| &node.kind)
}

/// A node downstream that changes no body - a sketch laid on what the node made - following a
/// change of the node. The contracts of the Part follow one rule: the node downstream is laid after the node as `laid`
/// says, the node is then changed to the first of its reopened cases (left as it is with none), and the part shows what
/// the changed node makes, as the node downstream adds nothing to it. A dressing lays a fillet downstream instead,
/// which takes its own share off the changed body (`dress::kit::followed`).
pub(crate) fn follows_unchanged(
    laid: Downstream,
    reopened: &[qymcad_tool::FieldCase],
    result: &Outcome,
) -> qymcad_tool::Dependency {
    let outcome = reopened.first().map_or_else(|| result.clone(), |case| case.outcome.clone());
    qymcad_tool::Dependency { follows: laid.follows, laid: Some(laid.how), outcome }
}

/// A node downstream as a contract lays it: the kind of node it is and the tool, clicks and values that lay it.
pub(crate) struct Downstream {
    /// The kind of node.
    pub(crate) follows: FeatureCode,
    /// How it is laid.
    pub(crate) how: qymcad_tool::Downstream,
}

impl Downstream {
    /// The dependency it is, with what the part makes after the change of the node.
    pub(crate) fn making(self, outcome: Outcome) -> qymcad_tool::Dependency {
        qymcad_tool::Dependency { follows: self.follows, laid: Some(self.how), outcome }
    }
}

/// A new sketch laid on the face of what the node made seen through `on`: the new-sketch tool, that face clicked. A
/// sketch adds nothing to a body, so what follows a change of the node is the changed node's body.
///
/// # Errors
///
/// A code of the Part's own data that is no code.
pub(crate) fn sketch_on(on: Point3) -> Result<Downstream, PartFault> {
    let how = qymcad_tool::Downstream {
        tool: tool_id(&bench()?, crate::profile::SKETCH)?,
        picks: vec![Aim::Face(on)],
        values: Vec::new(),
    };
    Ok(Downstream { follows: FeatureCode::Sketch, how })
}

/// THREE THINGS OF ONE KIND, ONE ALONG EACH AXIS OF THE WORLD: the one shape of every group the Part keeps by axis (the
/// fields of a point or a direction, their arrows and rings, their captions, the choices and steps of a pattern), so
/// the thing along an axis is found by [`Axes::of`] and not by a match written for each group.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Axes<T> {
    /// Along X.
    pub(crate) x: T,
    /// Along Y.
    pub(crate) y: T,
    /// Along Z.
    pub(crate) z: T,
}

impl<T> Axes<T> {
    /// The three made by `make` from the code of each axis, `x`, `y` and `z`: the last word of the keys a group names.
    pub(crate) fn coded<E>(mut make: impl FnMut(&str) -> Result<T, E>) -> Result<Axes<T>, E> {
        Ok(Axes { x: make("x")?, y: make("y")?, z: make("z")? })
    }

    /// The one along `axis`.
    pub(crate) fn of(&self, axis: Axis3) -> &T {
        match axis {
            Axis3::X => &self.x,
            Axis3::Y => &self.y,
            Axis3::Z => &self.z,
        }
    }
}

/// A value put into a slot of a reopened state.
pub(crate) fn put(state: &mut qymcad_tool::ToolState, slot: &SlotKey, value: SlotValue) {
    state.slots.entry(slot.clone()).or_default().values_mut().push(value);
}

/// The elements a reference holds put back into a slot: each picked element as it was picked. A described set
/// ("every edge of this face") is read back by the recipe that described it.
pub(crate) fn put_ref(
    state: &mut qymcad_tool::ToolState,
    slot: &SlotKey,
    body: BodyRef,
    reference: &TopoRef,
    kind: TopoKind,
) {
    put_query(state, slot, body, &reference.query, kind);
}

/// The elements a query picks put back into a slot.
pub(crate) fn put_query(
    state: &mut qymcad_tool::ToolState,
    slot: &SlotKey,
    body: BodyRef,
    query: &TopoQuery,
    kind: TopoKind,
) {
    let picks: Vec<qymcad_doc::Picked> = match query {
        TopoQuery::Pick(one) => vec![*one],
        TopoQuery::Picks(many) => many.clone(),
        TopoQuery::OfNode { .. }
        | TopoQuery::FromSource { .. }
        | TopoQuery::Oriented { .. }
        | TopoQuery::Extreme { .. }
        | TopoQuery::Largest
        | TopoQuery::Whole
        | TopoQuery::Leaning { .. }
        | TopoQuery::Adjacent { .. }
        | TopoQuery::TangentChain { .. }
        | TopoQuery::Between { .. }
        | TopoQuery::Union { .. }
        | TopoQuery::Minus { .. }
        | TopoQuery::Filter { .. } => Vec::new(),
    };
    for pick in picks {
        put(state, slot, element_value(body, kind, pick.name));
    }
}

/// The value of a slot naming the element `name` of `kind` on `body`, as a click on it puts it.
pub(crate) fn element_value(body: BodyRef, kind: TopoKind, name: qymcad_doc::NameId) -> SlotValue {
    let sub = match kind {
        TopoKind::Face => SubRef::face(body, name),
        TopoKind::Edge => SubRef::edge(body, name),
        TopoKind::Vertex => SubRef::vertex(body, name),
    };
    SlotValue::Item(Picked::element(sub))
}

/// A body put back into a slot, whole.
pub(crate) fn put_body(state: &mut qymcad_tool::ToolState, slot: &SlotKey, body: BodyRef) {
    put(state, slot, body_value(body));
}
