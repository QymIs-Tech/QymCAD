//! The rounding of the edges of a body: the fillet (edges, the edges of faces, radii at vertices, corners set back),
//! and what it shares with the chamfer (`chamfer.rs`): the switch along tangent edges, the edges of a face picked, the
//! refusal of an edge of another part and the block the contracts click.

use std::f64::consts::PI;

use qymcad_doc::{
    Cardinality, EdgeOwnRadius, EdgeReach, EdgeSlot, FeatureCode, FeatureField, FeatureKind, FilletBy, FilletCorner,
    FilletFeature, FilletSection, Picked, Refusal, RefusalPlace, TopoKind, TopoQuery, TopoRef, ValueInput,
    VertexRadius, VertexSlot,
};
use qymcad_math::Point3;
use qymcad_phrase::{Arg, Phrase, key};
use qymcad_pick::{Hit, WantKind};
use qymcad_tool::{
    Aim, ChoiceKey, Condition, Derived, FieldCase, FieldDefault, FieldEntry, FieldKey, FieldOrigin, FieldSet,
    FieldValue, FixtureCase, HitAnswer, IconId, ItemCase, ItemField, Lit, ModeCase, ModeIs, ModeKey, ModeOutcome, Need,
    OpField, Outcome, PerItemField, Pick, RefusalCase, RefusalKind, Shown, SlotKey, SlotValue, SwitchCase, SwitchIs,
    SwitchKey, ToolRead, ToolSpec, ToolState, Wanted, Within, WorkbenchId, usual,
};

use super::FILLET;
use super::kit::{
    self, BLOCK, Basis, BlockSize, Dressed, Dressing, FieldDraft, MANY, Recipe, Size, SlotDraft, SpecBase, WIDER,
    cylinder,
};
use crate::common::{PartFault, tool_id};
use qymcad_tool::FrameHooks;
use qymcad_tool::kit::builtin;

/// The key of the fillet's radius: what a contract laying a fillet downstream types its radius into.
pub(super) const RADIUS: &str = "radius";
/// The radius a fillet opens with, and its typical value on the block.
const FILLET_RADIUS: f64 = 2.0;
/// The key of the chord of a rounding by a chord.
const CHORD: &str = "chord";
/// The chord a rounding by a chord opens with: on the right-angled edge of the block, the rounding of radius 3 / sqrt 2.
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

/// The slots of the fillet: the edges (or faces, every edge of which is rounded) and the vertices given radii of their
/// own, offered once an edge is picked and while the fillet goes by the radius (`radius_mode`).
/// The keys the slots of the fillet are laid by: its two slots and the switch that gives its edges radii of their own.
struct SlotKeys<'a> {
    edges: &'a SlotKey,
    vertices: &'a SlotKey,
    per_edge: &'a SwitchKey,
}

fn fillet_slots(keys: &SlotKeys<'_>, radius_mode: &Condition) -> Vec<qymcad_tool::SlotSpec> {
    let SlotKeys { edges, vertices, per_edge } = *keys;
    // the radii of the edges and the radii at vertices are two laws of the radius, never both: the corners are offered
    // while the edges are not given radii of their own
    let by_edge = Condition::Switch(SwitchIs { key: per_edge.clone(), is: Lit::On });
    vec![
        kit::slot(SlotDraft {
            key: edges.clone(),
            ask: key!("hint-body-edges"),
            readout: key!("cmd-taken-edges"),
            kinds: vec![WantKind::SharpEdge, WantKind::Face],
            takes: MANY,
            need: Need::Required,
            shown: Shown::Always,
        }),
        kit::slot(SlotDraft {
            key: vertices.clone(),
            ask: key!("msg-click-vertex"),
            readout: key!("opt-selected-n"),
            kinds: vec![WantKind::AnyVertex],
            takes: MANY,
            need: Need::Optional,
            // a corner is offered only once an edge is picked: a variable radius is set on the set being rounded,
            // so a corner clicked with no edge picked takes the edge there
            shown: Shown::When(Condition::All(vec![
                Condition::Filled(edges.clone()),
                radius_mode.clone(),
                Condition::Not(Box::new(by_edge)),
            ])),
        }),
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
        spec.slots = fillet_slots(&SlotKeys { edges: &edges, vertices: &vertices, per_edge: &per_edge }, &radius_mode);
        let per_vertex = per_item_field(PerItemDraft {
            key: at_vertex.clone(),
            caption: key!("f-radius-at-vertex"),
            first: FeatureField::VertexRadius(VertexSlot { index: 0 }),
            slot: vertices.clone(),
            shown: Condition::All(vec![Condition::Filled(vertices.clone()), radius_mode]),
            default: FieldDefault::Number(FILLET_RADIUS),
        });
        spec.fields = vec![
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
            per_vertex,
        ];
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

impl Recipe for Fillet {
    fn spec(&self) -> &ToolSpec {
        &self.spec
    }

    fn derive(&self, state: &ToolState, read: &ToolRead<'_>) -> Derived {
        let radius = state.input(&self.radius).cloned().unwrap_or(ValueInput::Literal(FILLET_RADIUS));
        Derived {
            words: edges_said(state, &self.edges).into_iter().collect(),
            defaults: vec![FieldSet { field: self.own.clone(), input: radius }],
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
    }

    fn hit(&self, state: &ToolState, pick: &Pick, _read: &ToolRead<'_>) -> HitAnswer {
        kit::fill_on_one_body(&self.spec, state, pick)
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
/// The right end of the top front edge: the vertex the fillet's contract gives a radius of its own.
const FRONT_RIGHT: Point3 = Point3 { x: 40.0, y: 0.0, z: 10.0 };
/// The radius the fillet's contract gives the vertex at [`FRONT_RIGHT`] apart.
const AT_VERTEX: f64 = 3.0;
/// How far the volume of a fillet whose radius runs from one end of its edge to the other may be from the sum of its
/// sections, mm^3: the kernel carries the radius along the edge by an S-shaped law, flat at both ends, and rolls a ball
/// of that radius, whose section across the edge leans by the slope of the law (1 in 40 here, 0.06 % of the rounding's
/// 54 mm^3), and the rest is the kernel's own approximation of the blend.
const VARIED_WITHIN: f64 = 1.0;
/// The share of the square of a radius a rounding of a right-angled edge takes across it: r^2 - pi r^2 / 4.
const ROUNDING_SHARE: f64 = 1.0 - PI / 4.0;
/// Where the area a rounding of a right-angled edge takes stands from the corner along each face, per radius: the
/// centroid of the square less its quarter disc, (10 - 3 pi) / (3 (4 - pi)).
const ROUNDING_CENTROID: f64 = (10.0 - 3.0 * PI) / (3.0 * (4.0 - PI));

/// The block with its top front edge rounded to `r`: the quarter of a square of the edge's length taken off, less the
/// quarter disc; one face more, three edges more.
fn filleted(size: BlockSize, r: f64) -> Outcome {
    let volume = size.width * size.depth * size.height - size.width * r * r * ROUNDING_SHARE;
    kit::in_block(Size { volume, faces: 7, edges: 15 }, size)
}

/// The share of the square of a radius a rounding of a right-angled edge takes across it with the conic the shoulder
/// field opens with, [`FILLET_RHO`]: the parabola, the triangle of its legs (a half) less its segment (two thirds of
/// the triangle) - a sixth.
const PARABOLA_SHARE: f64 = 1.0 / 6.0;

/// The share of the square of a radius a rounding of a right-angled edge takes across it with the curve continuous in
/// curvature the kernel lays: the area between the corner and its rational quartic of unit legs, measured on the
/// section of a rounding of R2 (0.854829 mm^2 across) and by the integral of the quartic itself (0.2137073).
const CURVATURE_SHARE: f64 = 0.213_707_3;

/// The block with its top front edge rounded to the radius a fillet opens with, [`FILLET_RADIUS`], with a curve across
/// it that takes the share `share` of the square of the radius: as [`filleted`], that share in place of the arc's.
fn sectioned(share: f64) -> Outcome {
    let volume = BLOCK.volume() - BLOCK.width * FILLET_RADIUS * FILLET_RADIUS * share;
    kit::in_block(Size { volume, faces: 7, edges: 15 }, BLOCK)
}

/// The block with its top front edge rounded by the chord `c`: the faces of the edge meet at a right angle, so the
/// rounding is the one of radius c / sqrt 2.
fn chorded(c: f64) -> Outcome {
    filleted(BLOCK, c / std::f64::consts::SQRT_2)
}

/// The radii at the two ends of the rounded edge, the left end first.
#[derive(Clone, Copy, Debug)]
struct Ends {
    left: f64,
    right: f64,
}

/// The block with its top front edge rounded from `ends.left` at its left end to `ends.right` at its right, the radius
/// running along it by the kernel's S-shaped law a + (b - a) (3 t^2 - 2 t^3): the share of the square taken across
/// the edge integrated along it, width (1 - pi/4) (a^2 + a (b - a) + 13/35 (b - a)^2) (measured 81.4259 mm^3 against
/// 81.4261 of a block 40 long rounded 2 to 4); the faces and edges of a constant rounding, within [`VARIED_WITHIN`].
fn varied(ends: Ends) -> Outcome {
    let Ends { left: a, right: b } = ends;
    let taken = BLOCK.width * ROUNDING_SHARE * (a * a + a * (b - a) + 13.0 / 35.0 * (b - a) * (b - a));
    let volume = BLOCK.volume() - taken;
    let body = kit::in_block(Size { volume, faces: 7, edges: 15 }, BLOCK);
    Outcome::Within(Box::new(Within { outcome: body, within: VARIED_WITHIN }))
}

/// The cylinder of the fixture with the rim of its top rounded to `r`: the area the rounding takes across the rim
/// swept round the axis at the radius of its centroid (Pappus), 2 pi (R - c r) (1 - pi/4) r^2.
fn rim_filleted(r: f64) -> Outcome {
    let swept = 2.0 * PI * (cylinder::RADIUS - ROUNDING_CENTROID * r);
    cylinder::at_height(cylinder::volume() - swept * ROUNDING_SHARE * r * r)
}

/// The block made wider by the change upstream.
pub(super) const WIDE: BlockSize = BlockSize { width: WIDER, depth: BLOCK.depth, height: BLOCK.height };

/// The radius the contracts type into a fillet reopened.
const FILLET_REOPENED: f64 = 3.0;

/// The fillet and its contract: the top front edge of the block and the vertex at its right end clicked. The radius
/// runs from the field's number at the left end, which no vertex was clicked at, to the vertex's own number at the
/// right; both 2 on a fresh take, so the edge is rounded to 2 along. The vertex given 3 apart makes a rounding running
/// from 2 to 3, and the field reopened at 3 one running from 3 to 2. On the cylinder the rim of its top is rounded.
pub(super) fn fillet(bench: &WorkbenchId) -> Result<Dressing, PartFault> {
    let recipe = Fillet::new(bench)?;
    let changed = varied(Ends { left: FILLET_REOPENED, right: FILLET_RADIUS });
    let mut contract = kit::contract(Basis {
        tool: recipe.spec.id.clone(),
        fixture: "block",
        picks: vec![Aim::Edge(TOP_FRONT), Aim::Vertex(FRONT_RIGHT)],
        result: filleted(BLOCK, FILLET_RADIUS),
        wider: filleted(WIDE, FILLET_RADIUS),
        followed: kit::followed(&changed),
        node: FeatureCode::Fillet,
        undo: key!("f-fillet"),
    })?;
    contract.reopened = vec![FieldCase { field: recipe.radius.clone(), typical: FILLET_REOPENED, outcome: changed }];
    contract.typical = vec![
        FieldCase { field: recipe.radius.clone(), typical: FILLET_RADIUS, outcome: filleted(BLOCK, FILLET_RADIUS) },
        FieldCase { field: recipe.at_vertex.clone(), typical: FILLET_RADIUS, outcome: filleted(BLOCK, FILLET_RADIUS) },
        // one edge has no corner of three: a setback typed rounds it alike
        FieldCase { field: recipe.setback.clone(), typical: CORNER_SETBACK, outcome: filleted(BLOCK, FILLET_RADIUS) },
        FieldCase { field: recipe.chord.clone(), typical: FILLET_CHORD, outcome: chorded(FILLET_CHORD) },
        FieldCase { field: recipe.rho.clone(), typical: FILLET_RHO, outcome: sectioned(PARABOLA_SHARE) },
        // the edge picked given a radius of its own, the switch "Radius per edge" ticked
        FieldCase { field: recipe.own.clone(), typical: FILLET_REOPENED, outcome: filleted(BLOCK, FILLET_REOPENED) },
    ];
    // by the radius the edge rounds to the field's radius; by a chord, across the right angle of the block, to the
    // radius c / sqrt 2 - the vertex clicked holds no radius of its own there
    contract.modes = vec![
        ModeCase {
            mode: ModeIs { group: recipe.by.group.clone(), choice: recipe.by.radius.clone() },
            outcome: ModeOutcome::Builds(filleted(BLOCK, FILLET_RADIUS)),
        },
        ModeCase {
            mode: ModeIs { group: recipe.by.group.clone(), choice: recipe.by.chord.clone() },
            outcome: ModeOutcome::Builds(chorded(FILLET_CHORD)),
        },
        // the profile is the curve across the rounding between the same lines: circular the arc, conic of the shoulder
        // the field opens with (the parabola, a sixth of the square of the radius), curvature continuous the quartic
        ModeCase {
            mode: ModeIs { group: recipe.profile.group.clone(), choice: recipe.profile.circular.clone() },
            outcome: ModeOutcome::Builds(filleted(BLOCK, FILLET_RADIUS)),
        },
        ModeCase {
            mode: ModeIs { group: recipe.profile.group.clone(), choice: recipe.profile.conic.clone() },
            outcome: ModeOutcome::Builds(sectioned(PARABOLA_SHARE)),
        },
        ModeCase {
            mode: ModeIs { group: recipe.profile.group.clone(), choice: recipe.profile.curvature.clone() },
            outcome: ModeOutcome::Builds(sectioned(CURVATURE_SHARE)),
        },
    ];
    // the edge picked given a radius of its own, the switch "Radius per edge" ticked: rounded at it, not at the
    // fillet's
    contract.items = vec![
        ItemCase {
            at: ItemField { field: recipe.at_vertex.clone(), item: 0 },
            typical: AT_VERTEX,
            outcome: varied(Ends { left: FILLET_RADIUS, right: AT_VERTEX }),
        },
        ItemCase {
            at: ItemField { field: recipe.own.clone(), item: 0 },
            typical: FILLET_REOPENED,
            outcome: filleted(BLOCK, FILLET_REOPENED),
        },
    ];
    contract.fixtures = vec![FixtureCase {
        fixture: kit::cylinder_fixture()?,
        picks: vec![Aim::Edge(cylinder::TOP_RIM)],
        outcome: ModeOutcome::Builds(rim_filleted(FILLET_RADIUS)),
        mode: None,
    }];
    // the top front edge of the block has no tangent edge running on from it: the edges picked only round it alike;
    // nor a corner of three roundings, so its corners set back round it alike - the switch is tried here, the corner
    // set back is checked by the kernel's probe `a_corner_set_back_stops_each_rounding_at_its_distance`
    contract.switches = vec![
        SwitchCase {
            switch: SwitchIs { key: recipe.tangent.clone(), is: Lit::Off },
            outcome: ModeOutcome::Builds(filleted(BLOCK, FILLET_RADIUS)),
        },
        SwitchCase {
            switch: SwitchIs { key: recipe.corners.clone(), is: Lit::On },
            outcome: ModeOutcome::Builds(filleted(BLOCK, FILLET_RADIUS)),
        },
        // the edge picked takes the radius of its own field, which opens at the fillet's
        SwitchCase {
            switch: SwitchIs { key: recipe.per_edge.clone(), is: Lit::On },
            outcome: ModeOutcome::Builds(filleted(BLOCK, FILLET_RADIUS)),
        },
    ];
    // the vertex at the right end is clicked and holds 2: the radius typed runs to it
    contract.kernel_refusal =
        Some(RefusalCase { field: recipe.radius.clone(), value: FILLET_VARIED_TOO_WIDE, refused: RefusalKind::Kernel });
    Ok(Dressing { tool: Dressed::tool(recipe), contract })
}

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
    let faces = kit::picks_of(held, TopoKind::Face, named.source, read);
    if faces.is_empty() {
        return Ok(named);
    }
    let of_faces = TopoRef {
        query: TopoQuery::Adjacent { faces: Box::new(TopoQuery::Picks(faces)) },
        expect: Cardinality::AtLeastOne,
    };
    let Some(around) = read.facts.names_now(named.source, &of_faces) else { return Ok(named) };
    let mut edges = kit::picks_of(held, TopoKind::Edge, named.source, read);
    for name in around {
        if !edges.iter().any(|edge| edge.name == name) {
            edges.push(qymcad_ops::seen_pick(read.doc, read.facts, named.source, name));
        }
    }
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
