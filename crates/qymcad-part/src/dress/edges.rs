//! The rounding of the edges of a body: the fillet (edges, the edges of faces, radii at vertices, corners set back),
//! and what it shares with the chamfer (`chamfer.rs`): the switch along tangent edges, the edges of a face picked, the
//! refusal of an edge of another part and the block the contracts click.

use qymcad_doc::{
    Cardinality, EdgeOwnRadius, EdgeReach, EdgeSlot, FeatureCode, FeatureField, FeatureKind, FilletBy, FilletCorner,
    FilletFeature, FilletSection, FilletTransition, Picked, PointRadius, PointSlot, Refusal, RefusalPlace, TopoKind,
    TopoQuery, TopoRef, ValueInput, VertexRadius, VertexSlot,
};
use qymcad_math::Point3;
use qymcad_phrase::{Arg, Phrase, key};
use qymcad_pick::{Hit, WantKind};
use qymcad_tool::{
    ChoiceKey, Condition, Derived, FieldDefault, FieldEntry, FieldKey, FieldOrigin, FieldSet, FieldValue, HitAnswer,
    IconId, ItemField, Lit, ModeIs, ModeKey, Need, OpField, PerItemField, Pick, PressAnswer, PressKey, Shown, SlotKey,
    SlotValue, SwitchIs, SwitchKey, ToolRead, ToolSpec, ToolState, Wanted, WorkbenchId, usual,
};

use super::FILLET;
use super::kit::{self, BLOCK, BlockSize, FieldDraft, MANY, Recipe, SlotDraft, SpecBase, WIDER};
use crate::common::{PartFault, tool_id};
use qymcad_tool::FrameHooks;
use qymcad_tool::kit::builtin;

mod contract;

pub(super) use contract::fillet;

/// The key of the fillet's radius: what a contract laying a fillet downstream types its radius into.
pub(super) const RADIUS: &str = "radius";
/// The radius a fillet opens with, and its typical value on the block.
const FILLET_RADIUS: f64 = 2.0;
/// The key of the chord of a rounding by a chord.
const CHORD: &str = "chord";
/// The chord a rounding by a chord opens with: on the right-angled edge of the block, the rounding of radius 3 / sqrt
/// 2.
const FILLET_CHORD: f64 = 3.0;
/// The key of the shoulder of a conic profile.
const RHO: &str = "rho";
/// The shoulder a conic profile opens with: the parabola, fuller than the arc (0.4142 at a right angle); the contract's
/// volume of it is [`PARABOLA_SHARE`].
const FILLET_RHO: f64 = 0.5;
/// A radius the kernel cannot lay on the block 10 high and 30 deep: wider than the faces beside the edge.
pub(super) const FILLET_TOO_WIDE: f64 = 12.0;
/// A radius at the left end of the top front edge the kernel cannot run to 2 at its right end: the released kernel
/// built the fillet running from 12 and from 20 to 2 (11481.6 and 10727.4 mm^3) and refused it from 30 and from 45
/// (`fillet_at_vertices`: "the kernel could not round these edges with the radii given at their vertices"; stand
/// `bench-old` `fillet_wide`).
const FILLET_VARIED_TOO_WIDE: f64 = 30.0;

/// The switch of a rounding and a bevel that takes the edges tangent to an edge picked along with it.
pub(super) const TANGENT: &str = "tangent";
/// The switch of a rounding whose picked edges each take a radius of their own.
const PER_EDGE: &str = "radius-per-edge";
/// The field of the radius of each picked edge.
const OWN: &str = "edge-radius";

/// The button that sets a point along the last edge picked.
const ADD_POINT: &str = "add-point";

/// The switch of a rounding whose corners stand back from their vertices.
const SETBACK_CORNERS: &str = "setback-corners";
/// The field of how far a corner stands back.
const SETBACK: &str = "setback";
/// How far a corner stands back as the switch is ticked: past the end of the ball of [`FILLET_RADIUS`], which the
/// kernel does not build nearer.
const CORNER_SETBACK: f64 = 3.0;

/// THE SWITCH "ALONG TANGENT EDGES", ticked as a fresh take opens: ticked, the chain of edges tangent to an edge
/// picked is blended; unticked, the edges picked only, the blend stopping where its neighbour is tangent and not
/// picked.
pub(super) fn along_tangent(key: &SwitchKey) -> qymcad_tool::SwitchSpec {
    let mut spec = kit::switch(key, key!("cmd-along-tangent"));
    spec.hint = Some(builtin(key!("cmd-along-tangent-hint")));
    spec.default = Lit::On;
    spec
}

/// How far a blend reaches, by the switch "Along tangent edges".
pub(super) fn reach_of(lit: Lit) -> EdgeReach {
    match lit {
        Lit::On => EdgeReach::TangentChain,
        Lit::Off => EdgeReach::PickedOnly,
    }
}

/// The switch "Set corners back" of a fillet reopened.
fn set_back(corner: &FilletCorner) -> Lit {
    match corner {
        FilletCorner::Setback { .. } => Lit::On,
        FilletCorner::Ball => Lit::Off,
    }
}

/// The switch "Along tangent edges" of a blend reopened.
pub(super) fn lit_of(reach: EdgeReach) -> Lit {
    match reach {
        EdgeReach::TangentChain => Lit::On,
        EdgeReach::PickedOnly => Lit::Off,
    }
}

/// A number given to each value of a slot of the fillet: its key, its caption, the field of the node the first value's
/// number is (the k-th value's is the same field with k), the slot, when it is shown and what it opens at.
struct PerItemDraft {
    key: FieldKey,
    caption: qymcad_phrase::Key,
    first: FeatureField,
    slot: SlotKey,
    shown: Condition,
    default: FieldDefault,
}

/// THE NUMBER OF EACH VALUE OF A SLOT: one number for every value, each value given its own when one is typed at it -
/// the radius of each vertex picked, the radius of each edge picked.
fn per_item_field(draft: PerItemDraft) -> qymcad_tool::FieldSpec {
    let mut field = kit::field(FieldDraft {
        key: draft.key,
        caption: draft.caption,
        kind: FeatureCode::Fillet,
        field: draft.first,
        default: FILLET_RADIUS,
        at: draft.slot.clone(),
        shown: Shown::When(draft.shown),
    });
    field.default = draft.default;
    field.value = FieldValue::PerItem(PerItemField {
        slot: draft.slot,
        value: OpField::Feature { kind: FeatureCode::Fillet, field: draft.first },
    });
    field
}

/// The slots of the fillet: the edges (or faces, every edge of which is rounded), the vertices given radii of their
/// own and the edges given a radius at a point along them, offered once an edge is picked and while the fillet goes by
/// the radius (`radius_mode`).
/// The keys the slots of the fillet are laid by: its two slots and the switch that gives its edges radii of their own.
struct SlotKeys<'a> {
    edges: &'a SlotKey,
    vertices: &'a SlotKey,
    points: &'a SlotKey,
    per_edge: &'a SwitchKey,
}

fn fillet_slots(keys: &SlotKeys<'_>, radius_mode: &Condition) -> Vec<qymcad_tool::SlotSpec> {
    let SlotKeys { edges, vertices, points, per_edge } = *keys;
    let by_edge = Condition::Switch(SwitchIs { key: per_edge.clone(), is: Lit::On });
    let varied =
        Condition::All(vec![Condition::Filled(edges.clone()), radius_mode.clone(), Condition::Not(Box::new(by_edge))]);
    let edge_slot = kit::slot(SlotDraft {
        key: edges.clone(),
        ask: key!("hint-body-edges"),
        readout: key!("cmd-taken-edges"),
        kinds: vec![WantKind::SharpEdge, WantKind::Face],
        takes: MANY,
        need: Need::Required,
        shown: Shown::Always,
    });
    // a point along an edge is set by the button "Add a point" on the last edge picked, never by a click: a click on
    // an edge picks it or lets it go; the bar empties the points
    let mut point_slot = kit::slot(SlotDraft {
        key: points.clone(),
        ask: key!("hint-fillet-point"),
        readout: key!("opt-selected-n"),
        kinds: vec![WantKind::SharpEdge],
        takes: MANY,
        need: Need::Optional,
        shown: Shown::When(varied.clone()),
    });
    point_slot.picks = Shown::When(Condition::Any(Vec::new()));
    point_slot.reset = qymcad_tool::Reset::Offered;
    vec![
        edge_slot,
        kit::slot(SlotDraft {
            key: vertices.clone(),
            ask: key!("msg-click-vertex"),
            readout: key!("opt-selected-n"),
            kinds: vec![WantKind::AnyVertex],
            takes: MANY,
            need: Need::Optional,
            // a corner is offered only once an edge is picked: a variable radius is set on the set being rounded,
            // so a corner clicked with no edge picked takes the edge there
            shown: Shown::When(varied),
        }),
        // the points along the edges, each at the share of its edge its field holds and at the radius its field holds
        point_slot,
    ]
}

/// The field of how far a corner stands back, shown while the switch "Set corners back" is ticked.
fn setback_field(setback: &FieldKey, edges: &SlotKey, corners: &SwitchKey) -> qymcad_tool::FieldSpec {
    kit::field(FieldDraft {
        key: setback.clone(),
        caption: key!("f-corner-setback"),
        kind: FeatureCode::Fillet,
        field: FeatureField::Distance,
        default: CORNER_SETBACK,
        at: edges.clone(),
        shown: Shown::When(Condition::Switch(SwitchIs { key: corners.clone(), is: Lit::On })),
    })
}

/// The switches of the fillet's bar: along tangent edges, corners set back, and - while it goes by the radius - a
/// radius per edge.
struct BarKeys<'a> {
    tangent: &'a SwitchKey,
    corners: &'a SwitchKey,
    per_edge: &'a SwitchKey,
}

fn bar_switches(keys: &BarKeys<'_>, radius_mode: Condition) -> Vec<qymcad_tool::SwitchSpec> {
    let mut standing = kit::switch(keys.corners, key!("cmd-corner-setback"));
    standing.hint = Some(builtin(key!("cmd-corner-setback-hint")));
    let mut each = kit::switch(keys.per_edge, key!("cmd-radius-per-edge"));
    each.hint = Some(builtin(key!("cmd-radius-per-edge-hint")));
    each.shown = Shown::When(radius_mode);
    vec![along_tangent(keys.tangent), standing, each]
}

/// THE MODE "BY RADIUS / BY CHORD" of the fillet, by the radius as a fresh take opens.
fn by_mode(by: &By) -> qymcad_tool::ModeGroup {
    kit::captioned(
        key!("cmd-mode"),
        kit::modes(
            &by.group,
            &by.radius,
            vec![
                kit::choice(&by.radius, builtin(key!("cmd-by-radius"))),
                kit::choice(&by.chord, builtin(key!("cmd-by-chord"))),
            ],
        ),
    )
}

/// THE MODE "PROFILE" of the fillet - the curve across it: circular as a fresh take opens, conic, or curvature
/// continuous.
fn profile_mode(profile: &Profile) -> qymcad_tool::ModeGroup {
    kit::captioned(
        key!("cmd-profile"),
        kit::modes(
            &profile.group,
            &profile.circular,
            vec![
                kit::choice(&profile.circular, builtin(key!("cmd-profile-circular"))),
                kit::choice(&profile.conic, builtin(key!("cmd-profile-conic"))),
                kit::choice(&profile.curvature, builtin(key!("cmd-profile-curvature"))),
            ],
        ),
    )
}

/// The mode group of the curve across a fillet, and its three choices.
struct Profile {
    group: ModeKey,
    circular: ChoiceKey,
    conic: ChoiceKey,
    curvature: ChoiceKey,
}

impl Profile {
    fn new() -> Result<Profile, PartFault> {
        Ok(Profile {
            group: ModeKey::new("profile")?,
            circular: ChoiceKey::new("circular")?,
            conic: ChoiceKey::new("conic")?,
            curvature: ChoiceKey::new("curvature")?,
        })
    }

    /// The curve across the fillet the choice of `inputs` names, the shoulder of a conic read from `rho`.
    fn section(&self, inputs: usual::Inputs<'_>, rho: &FieldKey) -> Result<FilletSection, Wanted> {
        Ok(if kit::chosen(inputs, &self.group, &self.conic) {
            FilletSection::Conic { rho: kit::value(inputs, rho)? }
        } else if kit::chosen(inputs, &self.group, &self.curvature) {
            FilletSection::CurvatureContinuous
        } else {
            FilletSection::Circular
        })
    }
}

/// The mode group of what the size of a fillet is, and its two choices.
struct By {
    group: ModeKey,
    radius: ChoiceKey,
    chord: ChoiceKey,
}

/// The fillet: edges picked (or faces, every edge of which is rounded and keeps up as the face gains edges), one
/// radius; each vertex picked gets a radius of its own, the field's number until one is typed at that vertex.
struct Fillet {
    spec: ToolSpec,
    edges: SlotKey,
    vertices: SlotKey,
    by: By,
    profile: Profile,
    radius: FieldKey,
    chord: FieldKey,
    rho: FieldKey,
    at_vertex: FieldKey,
    tangent: SwitchKey,
    corners: SwitchKey,
    setback: FieldKey,
    per_edge: SwitchKey,
    own: FieldKey,
    points: SlotKey,
    add_point: PressKey,
    at_point: AtPoint,
    transition: Transition,
}

/// The two numbers of a point along an edge of a fillet: where it stands and its radius.
struct AtPoint {
    share: FieldKey,
    radius: FieldKey,
}

/// The keys of the mode "Transition" of a variable radius: smooth or straight.
struct Transition {
    group: ModeKey,
    smooth: ChoiceKey,
    straight: ChoiceKey,
}

/// Where a point along an edge opens: the middle of the edge.
const POINT_SHARE: f64 = 0.5;

/// THE MODE "TRANSITION" of a variable radius - how it goes from one radius given to the next: smooth as a fresh take
/// opens, or straight; offered while `given` holds - a vertex or a point along an edge given a radius.
fn transition_mode(t: &Transition, given: Condition) -> qymcad_tool::ModeGroup {
    let group = kit::captioned(
        key!("cmd-transition"),
        kit::modes(
            &t.group,
            &t.smooth,
            vec![
                kit::choice(&t.smooth, builtin(key!("cmd-transition-smooth"))),
                kit::choice(&t.straight, builtin(key!("cmd-transition-straight"))),
            ],
        ),
    );
    qymcad_tool::ModeGroup { shown: Shown::When(given), ..group }
}

/// The two fields of each point along an edge - where it stands, opening in the middle, and its radius, opening at the
/// fillet's - shown while a point is set and the fillet goes by the radius.
fn point_fields(at_point: &AtPoint, points: &SlotKey, radius_mode: &Condition) -> PointFields {
    let pointed = Condition::All(vec![Condition::Filled(points.clone()), radius_mode.clone()]);
    let share = per_item_field(PerItemDraft {
        key: at_point.share.clone(),
        caption: key!("f-share-at-point"),
        first: FeatureField::PointShare(PointSlot { index: 0 }),
        slot: points.clone(),
        shown: pointed.clone(),
        default: FieldDefault::Number(POINT_SHARE),
    });
    let radius = per_item_field(PerItemDraft {
        key: at_point.radius.clone(),
        caption: key!("f-radius-at-point"),
        first: FeatureField::PointRadius(PointSlot { index: 0 }),
        slot: points.clone(),
        shown: pointed,
        // the radius of a point opens at the fillet's, as it stands (`derive`)
        default: FieldDefault::Derived,
    });
    PointFields { share, radius }
}

/// The two fields of each point along an edge.
struct PointFields {
    share: qymcad_tool::FieldSpec,
    radius: qymcad_tool::FieldSpec,
}

/// How a radius that varies goes, by the mode "Transition".
fn transition_of(inputs: usual::Inputs<'_>, t: &Transition) -> FilletTransition {
    if kit::chosen(inputs, &t.group, &t.straight) { FilletTransition::Straight } else { FilletTransition::Smooth }
}

/// THE BUTTON "ADD A POINT": each press sets a point in the middle of the last edge picked; offered while `shown`
/// holds - the fillet going by the radius and its edges taking no radius of their own.
fn point_press(add: &PressKey, shown: Condition) -> qymcad_tool::PressSpec {
    let mut press = kit::press(add, key!("cmd-add-point"));
    press.hint = Some(builtin(key!("cmd-add-point-hint")));
    press.shown = Shown::When(shown);
    press
}

impl Fillet {
    /// The state with a point set on the last edge picked, or the refusal where only faces are picked.
    fn with_point(&self, state: &ToolState) -> PressAnswer {
        let edge = state.values(&self.edges).iter().rev().copied().find(
        |value| matches!(value, SlotValue::Item(picked) if picked.sub.is_some_and(|sub| sub.kind() == TopoKind::Edge)),
    );
        let Some(edge) = edge else {
            return PressAnswer::Refuse(crate::common::refused(key!("msg-add-point-edge"), RefusalPlace::Whole));
        };
        let mut next = state.clone();
        next.slots.entry(self.points.clone()).or_default().values.push(edge);
        PressAnswer::Replace(Box::new(next))
    }
}

/// The keys the fields of the size of a fillet are laid by.
struct SizeKeys<'a> {
    radius: &'a FieldKey,
    chord: &'a FieldKey,
    rho: &'a FieldKey,
    edges: &'a SlotKey,
    by: &'a By,
    profile: &'a Profile,
}

/// The fields of the size of a fillet at its edges: the radius by the radius, the chord by a chord, the shoulder of a
/// conic profile.
fn size_fields(keys: &SizeKeys<'_>) -> Vec<qymcad_tool::FieldSpec> {
    let SizeKeys { radius, chord, rho, edges, by, profile } = *keys;
    vec![
        kit::field(FieldDraft {
            key: radius.clone(),
            caption: key!("f-radius"),
            kind: FeatureCode::Fillet,
            field: FeatureField::Radius,
            default: FILLET_RADIUS,
            at: edges.clone(),
            shown: kit::when_mode(&by.group, &by.radius),
        }),
        kit::field(FieldDraft {
            key: chord.clone(),
            caption: key!("f-chord"),
            kind: FeatureCode::Fillet,
            field: FeatureField::Radius,
            default: FILLET_CHORD,
            at: edges.clone(),
            shown: kit::when_mode(&by.group, &by.chord),
        }),
        kit::field(FieldDraft {
            key: rho.clone(),
            caption: key!("f-rho"),
            kind: FeatureCode::Fillet,
            field: FeatureField::Rho,
            default: FILLET_RHO,
            at: edges.clone(),
            shown: kit::when_mode(&profile.group, &profile.conic),
        }),
    ]
}

impl Fillet {
    fn new(bench: &WorkbenchId) -> Result<Fillet, PartFault> {
        let edges = SlotKey::new("edges")?;
        let vertices = SlotKey::new("vertices")?;
        let radius = FieldKey::new(RADIUS)?;
        let chord = FieldKey::new(CHORD)?;
        let at_vertex = FieldKey::new("vertex-radius")?;
        let by =
            By { group: ModeKey::new("by")?, radius: ChoiceKey::new("by-radius")?, chord: ChoiceKey::new("by-chord")? };
        let profile = Profile::new()?;
        let rho = FieldKey::new(RHO)?;
        let mut spec = kit::spec(SpecBase {
            id: tool_id(bench, FILLET)?,
            name: key!("cmd-fillet"),
            icon: IconId::PartFillet,
            help: "part/05-fillet",
            node: FeatureCode::Fillet,
            by: edges.clone(),
        })?;
        spec.modes = vec![by_mode(&by), profile_mode(&profile)];
        // radii at vertices are a law of the radius: a rounding by a chord makes its own
        let radius_mode = Condition::Mode(ModeIs { group: by.group.clone(), choice: by.radius.clone() });
        let per_edge = SwitchKey::new(PER_EDGE)?;
        let points = SlotKey::new("points")?;
        let transition = Transition {
            group: ModeKey::new("transition")?,
            smooth: ChoiceKey::new("transition-smooth")?,
            straight: ChoiceKey::new("transition-straight")?,
        };
        let given = Condition::Any(vec![Condition::Filled(vertices.clone()), Condition::Filled(points.clone())]);
        spec.modes.push(transition_mode(&transition, given));
        let keys = SlotKeys { edges: &edges, vertices: &vertices, points: &points, per_edge: &per_edge };
        spec.slots = fillet_slots(&keys, &radius_mode);
        let at_point = AtPoint { share: FieldKey::new("point-share")?, radius: FieldKey::new("point-radius")? };
        let point = point_fields(&at_point, &points, &radius_mode);
        let per_vertex = per_item_field(PerItemDraft {
            key: at_vertex.clone(),
            caption: key!("f-radius-at-vertex"),
            first: FeatureField::VertexRadius(VertexSlot { index: 0 }),
            slot: vertices.clone(),
            shown: Condition::All(vec![Condition::Filled(vertices.clone()), radius_mode]),
            default: FieldDefault::Number(FILLET_RADIUS),
        });
        let sizes = SizeKeys { radius: &radius, chord: &chord, rho: &rho, edges: &edges, by: &by, profile: &profile };
        spec.fields = size_fields(&sizes);
        spec.fields.extend([per_vertex, point.share, point.radius]);
        let tangent = SwitchKey::new(TANGENT)?;
        let corners = SwitchKey::new(SETBACK_CORNERS)?;
        let setback = FieldKey::new(SETBACK)?;
        spec.fields.push(setback_field(&setback, &edges, &corners));
        let own = FieldKey::new(OWN)?;
        let per_edge_shown = Condition::All(vec![
            Condition::Switch(SwitchIs { key: per_edge.clone(), is: Lit::On }),
            Condition::Mode(ModeIs { group: by.group.clone(), choice: by.radius.clone() }),
        ]);
        // the radius of each edge opens at the fillet's, as it stands (`derive`)
        spec.fields.push(per_item_field(PerItemDraft {
            key: own.clone(),
            caption: key!("f-radius-of-edge"),
            first: FeatureField::OwnRadius(EdgeSlot { index: 0 }),
            slot: edges.clone(),
            shown: per_edge_shown,
            default: FieldDefault::Derived,
        }));
        let radius_mode = Condition::Mode(ModeIs { group: by.group.clone(), choice: by.radius.clone() });
        let own_off = Condition::Not(Box::new(Condition::Switch(SwitchIs { key: per_edge.clone(), is: Lit::On })));
        let add_point = PressKey::new(ADD_POINT)?;
        spec.presses.push(point_press(
            &add_point,
            // shown before an edge is picked too: a button that came with the first edge moved the bar under the
            // pointer; pressed with no edge it says so
            Condition::All(vec![radius_mode.clone(), own_off]),
        ));
        spec.switches =
            bar_switches(&BarKeys { tangent: &tangent, corners: &corners, per_edge: &per_edge }, radius_mode);
        Ok(Fillet {
            spec,
            edges,
            vertices,
            by,
            profile,
            radius,
            chord,
            rho,
            at_vertex,
            tangent,
            corners,
            setback,
            per_edge,
            own,
            points,
            add_point,
            at_point,
            transition,
        })
    }
}

/// Where the numbers of the values of a slot are read: the slot, its per-item field and the kind of element taken.
struct ItemRead<'a> {
    slot: &'a SlotKey,
    field: &'a FieldKey,
    kind: TopoKind,
}

/// A value of a slot taken as an element and the number it holds.
struct ItemValue {
    pick: Picked,
    value: qymcad_doc::Value,
}

/// The values of the slot of `at` that are elements of its kind on `source`, in the order of the slot, each with the
/// number its per-item field holds for it (its own, or the field's).
fn item_values(
    inputs: usual::Inputs<'_>,
    read: &ToolRead<'_>,
    source: qymcad_doc::BodyRef,
    at: &ItemRead<'_>,
) -> Result<Vec<ItemValue>, Wanted> {
    let mut out = Vec::new();
    for (item, value) in (0u32..).zip(inputs.items(at.slot)) {
        let Some(pick) = kit::picks_of(std::slice::from_ref(value), at.kind, source, read).first().copied() else {
            continue;
        };
        let value = inputs.item_value(at.field, item).ok_or_else(|| Wanted::Field(at.field.clone()))?;
        out.push(ItemValue { pick, value });
    }
    Ok(out)
}

/// The numbers of the values of a slot given back to its per-item field `field` on a reopen: the first is the field's
/// own, read with its name; every other value is given its own, so a value typed apart stays apart.
fn put_item_values<'v>(state: &mut ToolState, field: &FieldKey, values: impl Iterator<Item = &'v qymcad_doc::Value>) {
    for (item, value) in (0u32..).zip(values) {
        if item > 0 {
            let entry = FieldEntry::of_input(value.input(), FieldOrigin::Reopened);
            state.per_item.insert(ItemField { field: field.clone(), item }, entry);
        }
    }
}

impl Fillet {
    /// The edges picked with the radius each holds, where the switch "Radius per edge" is ticked: one entry an edge, in
    /// the order they were picked; a face picked takes the fillet's radius.
    fn own_radii(
        &self,
        inputs: usual::Inputs<'_>,
        read: &ToolRead<'_>,
        source: qymcad_doc::BodyRef,
    ) -> Result<Vec<EdgeOwnRadius>, Wanted> {
        if inputs.lit(&self.per_edge) == Lit::Off {
            return Ok(Vec::new());
        }
        // the edges first, then the faces - every edge of which takes the face's number - the order the reopen puts
        // them back in (`kit::put_edges_or_faces`), so the k-th of them holds the k-th radius
        let at = |kind| ItemRead { slot: &self.edges, field: &self.own, kind };
        let edges = item_values(inputs, read, source, &at(TopoKind::Edge))?;
        let faces = item_values(inputs, read, source, &at(TopoKind::Face))?;
        let of_face = |face: Picked| TopoRef {
            query: TopoQuery::Adjacent { faces: Box::new(TopoQuery::Pick(face)) },
            expect: Cardinality::AtLeastOne,
        };
        Ok(edges
            .into_iter()
            .map(|one| EdgeOwnRadius { edge: TopoRef::one(one.pick), radius: one.value })
            .chain(faces.into_iter().map(|one| EdgeOwnRadius { edge: of_face(one.pick), radius: one.value }))
            .collect())
    }
}

impl Fillet {
    /// The points along the edges picked for them, each with where it stands and its radius, in the order picked.
    fn along(
        &self,
        inputs: usual::Inputs<'_>,
        read: &ToolRead<'_>,
        source: qymcad_doc::BodyRef,
    ) -> Result<Vec<PointRadius>, Wanted> {
        let at = |field| ItemRead { slot: &self.points, field, kind: TopoKind::Edge };
        let shares = item_values(inputs, read, source, &at(&self.at_point.share))?;
        let radii = item_values(inputs, read, source, &at(&self.at_point.radius))?;
        // the two fields read over one slot: the k-th share and the k-th radius are of the k-th point
        let mut radii = radii.into_iter();
        let mut out = Vec::with_capacity(shares.len());
        for share in shares {
            let Some(radius) = radii.next() else { break };
            out.push(PointRadius { edge: TopoRef::one(share.pick), share: share.value, radius: radius.value });
        }
        Ok(out)
    }
}

impl Recipe for Fillet {
    fn spec(&self) -> &ToolSpec {
        &self.spec
    }

    fn derive(&self, state: &ToolState, read: &ToolRead<'_>) -> Derived {
        let radius = state.input(&self.radius).cloned().unwrap_or(ValueInput::Literal(FILLET_RADIUS));
        Derived {
            words: edges_said(state, &self.edges).into_iter().collect(),
            defaults: vec![
                FieldSet { field: self.own.clone(), input: radius.clone() },
                FieldSet { field: self.at_point.radius.clone(), input: radius },
            ],
            taken: super::taken::chain_taken(state, &self.edges, &self.tangent, read),
            ..Derived::default()
        }
    }

    fn build(&self, inputs: usual::Inputs<'_>, read: &ToolRead<'_>) -> Result<FeatureKind, Wanted> {
        let edges = kit::edges_or_faces(inputs, &self.edges, read)?;
        let source = edges.source;
        let chorded = kit::chosen(inputs, &self.by.group, &self.by.chord);
        let at_vertices = if chorded {
            Vec::new()
        } else {
            let at = ItemRead { slot: &self.vertices, field: &self.at_vertex, kind: TopoKind::Vertex };
            item_values(inputs, read, source, &at)?
                .into_iter()
                .map(|one| VertexRadius { vertex: TopoRef::one(one.pick), radius: one.value })
                .collect()
        };
        Ok(FeatureKind::Fillet(FilletFeature {
            source,
            edges: TopoRef { query: edges.query, expect: Cardinality::AtLeastOne },
            radius: kit::value(inputs, if chorded { &self.chord } else { &self.radius })?,
            edge_radii: if chorded { Vec::new() } else { self.own_radii(inputs, read, source)? },
            // a radius per edge is a law of its own: the points are offered and kept only without it
            along: if chorded || inputs.lit(&self.per_edge) == Lit::On {
                Vec::new()
            } else {
                self.along(inputs, read, source)?
            },
            transition: transition_of(inputs, &self.transition),
            at_vertices,
            reach: reach_of(inputs.lit(&self.tangent)),
            corner: match inputs.lit(&self.corners) {
                Lit::On => FilletCorner::Setback { distance: kit::value(inputs, &self.setback)? },
                Lit::Off => FilletCorner::Ball,
            },
            by: if chorded { FilletBy::Chord } else { FilletBy::Radius },
            section: self.profile.section(inputs, &self.rho)?,
        }))
    }

    fn read_back(&self, kind: &FeatureKind, state: &mut ToolState) {
        let FeatureKind::Fillet(fillet) = kind else { return };
        kit::put_edges_or_faces(state, &self.edges, fillet.source, &fillet.edges.query);
        kit::set_switch(state, &self.tangent, lit_of(fillet.reach));
        kit::set_switch(state, &self.corners, set_back(&fillet.corner));
        let by = match fillet.by {
            FilletBy::Radius => &self.by.radius,
            FilletBy::Chord => &self.by.chord,
        };
        kit::set_mode(state, &self.by.group, by);
        let profile = match fillet.section {
            FilletSection::Circular => &self.profile.circular,
            FilletSection::Conic { .. } => &self.profile.conic,
            FilletSection::CurvatureContinuous => &self.profile.curvature,
        };
        kit::set_mode(state, &self.profile.group, profile);
        // the edges are put back first, in the order they were picked: the k-th of them holds the k-th radius of its
        // own, the first read with its name by the reopen
        kit::set_switch(state, &self.per_edge, if fillet.edge_radii.is_empty() { Lit::Off } else { Lit::On });
        put_item_values(state, &self.own, fillet.edge_radii.iter().map(|own| &own.radius));
        // The field holds the first vertex's radius (read with its name by the reopen); every other vertex is given
        // its own number back, so a vertex typed apart stays apart.
        for vertex in &fillet.at_vertices {
            crate::common::put_ref(state, &self.vertices, fillet.source, &vertex.vertex, TopoKind::Vertex);
        }
        put_item_values(state, &self.at_vertex, fillet.at_vertices.iter().map(|vertex| &vertex.radius));
        for point in &fillet.along {
            crate::common::put_ref(state, &self.points, fillet.source, &point.edge, TopoKind::Edge);
        }
        put_item_values(state, &self.at_point.share, fillet.along.iter().map(|point| &point.share));
        put_item_values(state, &self.at_point.radius, fillet.along.iter().map(|point| &point.radius));
        let transition = match fillet.transition {
            FilletTransition::Smooth => &self.transition.smooth,
            FilletTransition::Straight => &self.transition.straight,
        };
        kit::set_mode(state, &self.transition.group, transition);
    }

    fn hit(&self, state: &ToolState, pick: &Pick, _read: &ToolRead<'_>) -> HitAnswer {
        kit::fill_on_one_body(&self.spec, state, pick)
    }

    fn pressed(&self, state: &ToolState, press: &PressKey) -> PressAnswer {
        if *press == self.add_point { self.with_point(state) } else { PressAnswer::Pass }
    }

    fn frame(&self) -> Option<&dyn FrameHooks> {
        Some(self)
    }
}

impl FrameHooks for Fillet {
    fn beside(&self, _state: &ToolState, hit: &Hit) -> Option<Refusal> {
        edge_of_another_part(hit)
    }
}

/// The top front edge of the block, where the contracts click.
pub(super) const TOP_FRONT: Point3 = Point3 { x: 20.0, y: 0.0, z: 10.0 };
/// The block made wider by the change upstream.
pub(super) const WIDE: BlockSize = BlockSize { width: WIDER, depth: BLOCK.depth, height: BLOCK.height };

/// The edges the slot `slot` names, every face held turned into the edges it has now
/// ([`qymcad_ops::DerivedFacts::names_now`]): a list of edges that does not follow a face gaining or losing edges, as
/// the released asymmetric chamfer was laid on the edges a face click gave (`apply_edge_cmd`: `add_chamfer_ex` with the
/// list). A face whose edges cannot be read yet stays a face.
///
/// # Errors
///
/// As [`kit::edges_or_faces`].
pub(super) fn edges_of_the_moment(
    inputs: usual::Inputs<'_>,
    slot: &SlotKey,
    read: &ToolRead<'_>,
) -> Result<kit::EdgesOrFaces, Wanted> {
    let named = kit::edges_or_faces(inputs, slot, read)?;
    let held = inputs.items(slot);
    if kit::picks_of(held, TopoKind::Face, named.source, read).is_empty() {
        return Ok(named);
    }
    let edges = kit::edges_now(held, named.source, read);
    Ok(kit::EdgesOrFaces { source: named.source, query: TopoRef::picks(edges).query })
}

/// An edge of a part beside the one worked in, clicked with the fillet or the chamfer in hand, refused as the released
/// command refused it: "The edge belongs to another part - step into its context" (`apply_edge_cmd`:
/// `msg-edge-other-part`). The released refusal came at Apply; here the click is refused, nothing taken.
pub(super) fn edge_of_another_part(hit: &Hit) -> Option<Refusal> {
    matches!(hit, Hit::Edge { .. }).then(|| crate::common::refused(key!("msg-edge-other-part"), RefusalPlace::Whole))
}

/// THE EDGES OF A ROUNDING READ AS RECORDED: a face picked takes every edge of it, the set following the part, and the
/// slot says so in words, as the released readout did ("All edges of this face - the set follows the part",
/// `expand-described`), not a count that is a snapshot of today; edges picked one by one are counted.
pub(super) fn edges_said(state: &ToolState, slot: &SlotKey) -> Option<qymcad_tool::OptionWords> {
    let face = state.values(slot).iter().any(
        |value| matches!(value, SlotValue::Item(picked) if picked.sub.is_some_and(|sub| sub.kind() == TopoKind::Face)),
    );
    let what = Arg::Phrase(Box::new(Phrase::new(key!("expand-face-edges"))));
    face.then(|| usual::slot_said(state, slot, Phrase::new(key!("expand-described")).with("what", what))).flatten()
}
