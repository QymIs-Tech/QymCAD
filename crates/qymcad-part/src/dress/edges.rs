//! The rounding of the edges of a body: the fillet (edges, the edges of faces, radii at vertices, corners set back),
//! and what it shares with the chamfer (`chamfer.rs`): the switch along tangent edges, the edges of a face picked, the
//! refusal of an edge of another part and the block the contracts click.

use qymcad_doc::{
    Cardinality, EdgeOwnRadius, EdgeSlot, FeatureCode, FeatureField, FeatureKind, FilletBy, FilletCorner,
    FilletFeature, FilletSection, FilletTransition, Picked, PointRadius, PointSlot, Refusal, RefusalPlace, TopoKind,
    TopoQuery, TopoRef, ValueInput, VertexRadius, VertexSlot,
};
use qymcad_math::Point3;
use qymcad_phrase::{Arg, Phrase, key};
use qymcad_pick::{Hit, WantKind};
use qymcad_tool::{
    ChoiceKey, Condition, Derived, FieldDefault, FieldKey, FieldSet, HitAnswer, IconId, Lit, ModeIs, ModeKey, Need,
    Pick, PressAnswer, PressKey, Shown, SlotKey, SlotValue, SwitchKey, ToolRead, ToolSpec, ToolState, Wanted,
    WorkbenchId, usual,
};

use super::FILLET;
use super::kit::{self, BLOCK, BlockSize, FieldDraft, MANY, Recipe, SlotDraft, SpecBase, WIDER};
use super::per_item::{
    InSet, ItemRead, PerItemDraft, SetsLaid, by_description, groups_apart, groups_of, item_values, lay_sets_described,
    per_item_field, put_item_values, put_set_numbers, sets_of_equal,
};
use super::rule::{Rule, edges_slot};
use crate::common::{PartFault, tool_id};
use qymcad_tool::FrameHooks;
use qymcad_tool::kit::builtin;

mod contract;
pub(in crate::dress) mod count_end;
mod keys;
mod layout;
mod legs;
mod point_arrow;
mod point_click;
mod radius_arrow;
pub(super) use radius_arrow::corner_out;
mod size;
pub(super) mod span;
mod span_arrow;
mod switches;
pub(super) use switches::{
    KEEP_SURFACE, TANGENT, along_tangent, keep_surface, lit_of, overflow_of, reach_of, surface_kept,
};

pub(super) use contract::fillet;
use size::{By, Profile, SizeKeys, TANGENCY_WEIGHT, by_mode, profile_mode, size_fields};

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

/// The switch "Set corners back" of a fillet reopened.
fn set_back(corner: &FilletCorner) -> Lit {
    match corner {
        FilletCorner::Setback { .. } => Lit::On,
        FilletCorner::Ball => Lit::Off,
    }
}

/// The slots of the fillet: the edges (or faces, every edge of which is rounded), the vertices given radii of their
/// own and the edges given a radius at a point along them, offered once an edge is picked and while the fillet goes by
/// the radius (`radius_mode`).
/// The keys the slots of the fillet are laid by: its two slots and the switch that gives its edges radii of their own.
struct SlotKeys<'a> {
    edges: &'a SlotKey,
    vertices: &'a SlotKey,
    points: &'a SlotKey,
    /// When the edges are the ones picked: the laws of single edges hold only then.
    picked: &'a Condition,
}

/// The slots of the fillet; `alone` is when a radius varies along the edges ([`Fillet::new`]).
fn fillet_slots(keys: &SlotKeys<'_>, alone: &Condition) -> Vec<qymcad_tool::SlotSpec> {
    let SlotKeys { edges, vertices, points, picked } = *keys;
    // a radius at a vertex or at a point is a law of edges picked: under a rule the edge clicked only names the body
    let varied = Condition::All(vec![Condition::Filled(edges.clone()), alone.clone(), picked.clone()]);
    let edge_slot = edges_slot(edges);
    // a point along an edge is put by a click on an edge while "Add a point" stands pressed (point_click); any other
    // click on an edge picks it or lets it go; the bar empties the points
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
        shown: Shown::When(kit::when_on(corners)),
    })
}

/// The fillet's own switches: along tangent edges and - while it goes by the radius - a radius per edge, on the bar;
/// corners set back and the surface kept past an edge, folded in its box.
struct BarKeys<'a> {
    tangent: &'a SwitchKey,
    corners: &'a SwitchKey,
    surface: &'a SwitchKey,
    per_edge: &'a SwitchKey,
}

fn bar_switches(keys: &BarKeys<'_>, radius_mode: Condition) -> Vec<qymcad_tool::SwitchSpec> {
    let mut standing = kit::switch(keys.corners, key!("cmd-corner-setback"));
    standing.hint = Some(builtin(key!("cmd-corner-setback-hint")));
    let mut each = kit::switch(keys.per_edge, key!("cmd-radius-per-edge"));
    each.hint = Some(builtin(key!("cmd-radius-per-edge-hint")));
    each.shown = Shown::When(radius_mode);
    vec![along_tangent(keys.tangent), standing, keep_surface(keys.surface), each]
}

/// The fillet: edges picked (or faces, every edge of which is rounded and keeps up as the face gains edges), one
/// radius; each vertex picked gets a radius of its own, the field's number until one is typed at that vertex.
struct Fillet {
    spec: ToolSpec,
    /// The two legs of the mode "Two legs".
    legs: legs::Legs,
    /// The rule the edges are taken by.
    rule: Rule,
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
    surface: SwitchKey,
    span: span::Span,
    /// The arrows of the points along the edges, one at every point.
    arrow: point_arrow::PointArrow,
    /// The arrows of the radii: the fillet's, each edge's own, each point's.
    radii: radius_arrow::RadiusArrows,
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

impl Transition {
    /// The keys of the mode and its two choices.
    fn new() -> Result<Transition, PartFault> {
        Ok(Transition {
            group: ModeKey::new("transition")?,
            smooth: ChoiceKey::new("transition-smooth")?,
            straight: ChoiceKey::new("transition-straight")?,
        })
    }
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

/// The quantity the number `field` of a fillet is shown in, as the fillet's table declares it
/// ([`qymcad_ops::kind_field_spec`], the declaration the tool's field is made from): what a number the tool puts into
/// that field (a point clicked, a span turned with its end, a reopen) is written in, so a share reads per cent as the
/// person types it.
pub(super) fn shown_of(field: FeatureField) -> Option<qymcad_value::Quantity> {
    qymcad_ops::kind_field_spec(FeatureCode::Fillet, field).map(|spec| spec.quantity)
}

/// The two fields of each point along an edge - where it stands, opening in the middle, and its radius, opening at the
/// fillet's - shown while a point is set and `alone` holds, as its slot is.
fn point_fields(at_point: &AtPoint, points: &SlotKey, alone: &Condition) -> PointFields {
    let pointed = Condition::All(vec![Condition::Filled(points.clone()), alone.clone()]);
    let share = per_item_field(PerItemDraft {
        grouping: qymcad_tool::Grouping::Each,
        key: at_point.share.clone(),
        kind: FeatureCode::Fillet,
        caption: key!("f-share-at-point"),
        first: FeatureField::PointShare(PointSlot { index: 0 }),
        slot: points.clone(),
        shown: pointed.clone(),
        default: FieldDefault::Number(POINT_SHARE),
    });
    let radius = per_item_field(PerItemDraft {
        grouping: qymcad_tool::Grouping::Each,
        key: at_point.radius.clone(),
        kind: FeatureCode::Fillet,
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

/// THE BUTTON "ADD A POINT": pressed, the clicks on edges put points where they land ([`point_click`]); pressed again
/// they pick edges again. Offered while the fillet goes by the radius (`radius_mode`) and its edges take no radius of
/// their own (`alone`).
fn point_press(add: &PressKey, alone: Condition) -> qymcad_tool::PressSpec {
    let mut press = kit::press(add, key!("cmd-add-point"));
    press.hint = Some(builtin(key!("cmd-add-point-hint")));
    // shown before an edge is picked too: a button that came with the first edge moved the bar under the pointer;
    // pressed with no edge, the first click on an edge picks it and puts the point
    press.shown = Shown::When(alone);
    press
}

/// The field of the radius of each edge `own` at the slot `edges`, shown under `shown`: it opens at the fillet's
/// radius as it stands (`derive`).
fn own_radius_field(own: &FieldKey, edges: &SlotKey, shown: Condition) -> qymcad_tool::FieldSpec {
    per_item_field(PerItemDraft {
        grouping: qymcad_tool::Grouping::BySet,
        key: own.clone(),
        kind: FeatureCode::Fillet,
        caption: key!("f-radius-of-edge"),
        first: FeatureField::OwnRadius(EdgeSlot { index: 0 }),
        slot: edges.clone(),
        shown,
        default: FieldDefault::Derived,
    })
}

impl Fillet {
    fn new(bench: &WorkbenchId) -> Result<Fillet, PartFault> {
        let edges = SlotKey::new("edges")?;
        let vertices = SlotKey::new("vertices")?;
        let radius = FieldKey::new(RADIUS)?;
        let chord = FieldKey::new(CHORD)?;
        let at_vertex = FieldKey::new("vertex-radius")?;
        let by = By::new()?;
        let profile = Profile::new()?;
        let rho = FieldKey::new(RHO)?;
        let legs = legs::Legs::new()?;
        let mut spec = kit::spec(SpecBase {
            id: tool_id(bench, FILLET)?,
            name: key!("cmd-fillet"),
            icon: IconId::PartFillet,
            help: "part/05-fillet",
            node: FeatureCode::Fillet,
            by: edges.clone(),
        })?;
        let rule = Rule::new()?;
        spec.modes = vec![rule.mode(), by_mode(&by), profile_mode(&profile)];
        // radii at vertices are a law of the radius: a rounding by a chord makes its own
        let radius_mode = Condition::Mode(ModeIs { group: by.group.clone(), choice: by.radius.clone() });
        let per_edge = SwitchKey::new(PER_EDGE)?;
        let points = SlotKey::new("points")?;
        let transition = Transition::new()?;
        // A RADIUS VARIES ALONG THE EDGES while the fillet goes by the radius and its edges take no radius of their
        // own: the corners and the points, their fields, their arrows, "Add a point" and the transition between them
        // stand only then, and only then does the rounding send their laws ([`Fillet::laws`])
        let alone = Condition::All(vec![radius_mode.clone(), Condition::Not(Box::new(kit::when_on(&per_edge)))]);
        let given = Condition::All(vec![
            alone.clone(),
            Condition::Any(vec![Condition::Filled(vertices.clone()), Condition::Filled(points.clone())]),
        ]);
        spec.modes.push(transition_mode(&transition, given));
        let keys = SlotKeys { edges: &edges, vertices: &vertices, points: &points, picked: &rule.by_picks() };
        spec.slots = fillet_slots(&keys, &alone);
        let at_point = AtPoint { share: FieldKey::new("point-share")?, radius: FieldKey::new("point-radius")? };
        let point = point_fields(&at_point, &points, &alone);
        let per_vertex = vertex_radius_field(&at_vertex, &vertices, alone.clone());
        let sizes = SizeKeys { radius: &radius, chord: &chord, rho: &rho, edges: &edges, by: &by, profile: &profile };
        spec.fields = size_fields(&sizes);
        legs.lay(&mut spec, &by, &edges);
        spec.fields.extend([per_vertex, point.share, point.radius]);
        let tangent = SwitchKey::new(TANGENT)?;
        let corners = SwitchKey::new(SETBACK_CORNERS)?;
        let surface = SwitchKey::new(KEEP_SURFACE)?;
        let span = span::Span::new(FeatureCode::Fillet)?;
        let arrow = point_arrow::PointArrow::new(&points, &at_point.share)?;
        spec.handles.push(arrow.spec());
        span.lay(&mut spec, &edges);
        let setback = FieldKey::new(SETBACK)?;
        spec.fields.push(setback_field(&setback, &edges, &corners));
        let own = FieldKey::new(OWN)?;
        let per_edge_shown = rule.on_picks(Condition::All(vec![kit::when_on(&per_edge), radius_mode.clone()]));
        spec.fields.push(own_radius_field(&own, &edges, per_edge_shown));
        let radii = radius_arrow::RadiusArrows::new(&radius_arrow::RadiusKeys {
            edges: &edges,
            points: &points,
            per_edge: &per_edge,
            radius: &radius,
            chord: &chord,
            own: &own,
            share: &at_point.share,
            at_point: &at_point.radius,
            vertices: &vertices,
            at_vertex: &at_vertex,
        })?;
        spec.handles.extend(radii.specs());
        let add_point = PressKey::new(ADD_POINT)?;
        spec.presses.push(point_press(&add_point, alone));
        // a radius per edge and points along an edge are laws of edges picked one by one
        let single = rule.on_picks(radius_mode);
        let keys = BarKeys { tangent: &tangent, corners: &corners, surface: &surface, per_edge: &per_edge };
        layout::lay_switches(&mut spec, &keys, &span, single);
        spec.switches.extend(rule.switches());
        rule.hide_tangent(&mut spec.switches, &tangent);
        kit::keeping(&mut spec, &[&radius, &chord, &rho, &profile.weight, &setback]);
        Ok(Fillet {
            spec,
            legs,
            rule,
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
            surface,
            span,
            arrow,
            radii,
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

impl Fillet {
    /// The edges picked with the radius each holds, where the switch "Radius per edge" is ticked: one entry an edge, in
    /// the order they were picked; a face picked gives the radius at it to its edges but those picked apart.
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
        // them back in (`kit::put_edges_or_faces`), so the first set holds the first edge picked; the reopen finds a
        // value's set by the names of its edges
        let at = |kind| ItemRead { slot: &self.edges, field: &self.own, kind, by: qymcad_tool::Grouping::BySet };
        let edges = item_values(inputs, read, source, &at(TopoKind::Edge))?;
        let faces = item_values(inputs, read, source, &at(TopoKind::Face))?;
        // a face's set is its edges but those picked apart, which are sets of their own
        let apart = TopoQuery::Picks(edges.iter().map(|one| one.pick).collect());
        let of_face = |face: Picked| TopoRef {
            query: TopoQuery::Minus {
                from: Box::new(TopoQuery::Adjacent { faces: Box::new(TopoQuery::Pick(face)) }),
                take: Box::new(apart.clone()),
            },
            expect: Cardinality::AtLeastOne,
        };
        // the records in the order of the sets of the box, so the first is the first set - the field's
        let mut numbered: Vec<InSet<EdgeOwnRadius>> = edges
            .into_iter()
            .map(|one| InSet {
                set: one.number,
                record: EdgeOwnRadius { edge: TopoRef::one(one.pick), radius: one.value },
            })
            .chain(faces.into_iter().map(|one| InSet {
                set: one.number,
                record: EdgeOwnRadius { edge: of_face(one.pick), radius: one.value },
            }))
            .collect();
        numbered.sort_by_key(|one| one.set);
        let each: Vec<EdgeOwnRadius> = numbered.into_iter().map(|one| one.record).collect();
        // a set the menu of a pick filled is recorded by its description, so it follows the part
        let each = by_description(each, inputs, &self.edges, |set| &mut set.edge);
        // edges given one radius are one set of the node, its edges picked
        Ok(sets_of_equal(each, |a, b| a.radius == b.radius, |set| &mut set.edge))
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
        let at = |field| ItemRead { slot: &self.points, field, kind: TopoKind::Edge, by: qymcad_tool::Grouping::Each };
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

/// The laws of the radius of a fillet besides its one number: a radius at each vertex, of each edge and at each point.
struct Laws {
    at_vertices: Vec<VertexRadius>,
    edge_radii: Vec<EdgeOwnRadius>,
    along: Vec<PointRadius>,
}

impl Fillet {
    /// The laws the inputs hold: none by a chord, which makes its own; a radius at a vertex on any set without a radius
    /// per edge; a radius per edge, or else the points along an edge, for the edges picked alone.
    fn laws(
        &self,
        inputs: usual::Inputs<'_>,
        read: &ToolRead<'_>,
        source: qymcad_doc::BodyRef,
    ) -> Result<Laws, Wanted> {
        let none = Laws { at_vertices: Vec::new(), edge_radii: Vec::new(), along: Vec::new() };
        if kit::chosen(inputs, &self.by.group, &self.by.chord) {
            return Ok(none);
        }
        let at = ItemRead {
            slot: &self.vertices,
            field: &self.at_vertex,
            kind: TopoKind::Vertex,
            by: qymcad_tool::Grouping::Each,
        };
        // while each edge takes a radius of its own, the vertices and the points picked are hidden with their slots and
        // send no law: the rebuild refuses radii of the edges beside radii at vertices. Reported behaviour: a vertex
        // picked, then "Radius per edge" ticked, refuses the fillet with nothing shown to undo.
        let by_edge = inputs.lit(&self.per_edge) == Lit::On;
        let at_vertices = if by_edge {
            Vec::new()
        } else {
            item_values(inputs, read, source, &at)?
                .into_iter()
                .map(|one| VertexRadius { vertex: TopoRef::one(one.pick), radius: one.value })
                .collect()
        };
        if !self.rule.picks_now(inputs) {
            return Ok(Laws { at_vertices, ..none });
        }
        let along = if by_edge { Vec::new() } else { self.along(inputs, read, source)? };
        Ok(Laws { at_vertices, edge_radii: self.own_radii(inputs, read, source)?, along })
    }
}

/// The radius at each vertex picked, shown once a vertex is picked and while `shown` holds (`alone`, as its slot).
fn vertex_radius_field(at_vertex: &FieldKey, vertices: &SlotKey, shown: Condition) -> qymcad_tool::FieldSpec {
    per_item_field(PerItemDraft {
        grouping: qymcad_tool::Grouping::Each,
        key: at_vertex.clone(),
        kind: FeatureCode::Fillet,
        caption: key!("f-radius-at-vertex"),
        first: FeatureField::VertexRadius(VertexSlot { index: 0 }),
        slot: vertices.clone(),
        shown: Condition::All(vec![Condition::Filled(vertices.clone()), shown]),
        default: FieldDefault::Number(FILLET_RADIUS),
    })
}

impl Recipe for Fillet {
    fn spec(&self) -> &ToolSpec {
        &self.spec
    }

    fn derive(&self, state: &ToolState, read: &ToolRead<'_>) -> Derived {
        let radius = state.input(&self.radius).cloned().unwrap_or(ValueInput::Literal(FILLET_RADIUS));
        Derived {
            words: self.rule.said(state, &self.edges).into_iter().collect(),
            defaults: [
                FieldSet { field: self.own.clone(), input: radius.clone() },
                FieldSet { field: self.at_point.radius.clone(), input: radius },
            ]
            .into_iter()
            .chain(self.span.defaults(state))
            .collect(),
            taken: self.rule.lit(state, &self.edges, &self.tangent, read),
            handles: [
                self.arrow.places(state, read, &self.span.ends),
                self.radii.places(state, read, &self.span.ends),
                self.legs.ring_place(state, &self.edges, &self.by, read).into_iter().collect(),
                self.span.arrows(&self.edges, state, read),
                self.span.ends.places(self.end_keys(state), state, read),
            ]
            .concat(),
            says: self
                .points_armed(state)
                .then(|| qymcad_notice::Notice {
                    tone: qymcad_phrase::Tone::Info,
                    phrase: Phrase::new(key!("vp-fillet-point-armed")),
                })
                .into_iter()
                .collect(),
            items: point_click::point_rows(state, &self.points),
            ..Derived::default()
        }
    }

    fn build(&self, inputs: usual::Inputs<'_>, read: &ToolRead<'_>) -> Result<FeatureKind, Wanted> {
        let edges = self.rule.edges(inputs, &self.edges, read)?;
        let source = edges.source;
        let chorded = kit::chosen(inputs, &self.by.group, &self.by.chord);
        let full = kit::chosen(inputs, &self.by.group, &self.by.full);
        let laws = self.laws(inputs, read, source)?;
        let legs = self.legs.record(inputs, &self.by, read, source)?;
        Ok(FeatureKind::Fillet(FilletFeature {
            legs: legs.legs,
            counted_from: self.span.ends.record(self.end_keys(inputs.state()), inputs, read, source),
            partial: self.span.partial(inputs)?,
            edge_spans: self.span.edge_spans(inputs, read, span::SpanOn { edges: &self.edges, source })?,
            overflow: overflow_of(inputs.lit(&self.surface)),
            source,
            edges: TopoRef { query: edges.query, expect: Cardinality::AtLeastOne },
            // a full round reads no radius: the kernel finds the one its faces hold
            radius: self.sized(inputs, legs.first)?,
            edge_radii: laws.edge_radii,
            along: laws.along,
            transition: transition_of(inputs, &self.transition),
            at_vertices: laws.at_vertices,
            reach: self.rule.reach(inputs, &self.tangent),
            corner: match inputs.lit(&self.corners) {
                Lit::On => FilletCorner::Setback { distance: kit::value(inputs, &self.setback)? },
                Lit::Off => FilletCorner::Ball,
            },
            by: if full {
                FilletBy::FullRound
            } else if chorded {
                FilletBy::Chord
            } else {
                FilletBy::Radius
            },
            section: self.profile.section(inputs, &self.rho)?,
            tangency: if kit::chosen(inputs, &self.profile.group, &self.profile.curvature) {
                kit::value(inputs, &self.profile.weight)?
            } else {
                qymcad_doc::Value::literal(TANGENCY_WEIGHT)
            },
        }))
    }

    fn read_back(&self, kind: &FeatureKind, state: &mut ToolState) {
        let FeatureKind::Fillet(fillet) = kind else { return };
        self.rule.read_back(state, &self.edges, fillet.source, &fillet.edges.query);
        kit::set_switch(state, &self.tangent, lit_of(fillet.reach));
        kit::set_switch(state, &self.corners, set_back(&fillet.corner));
        kit::set_switch(state, &self.surface, surface_kept(fillet.overflow));
        self.span.read_back(&fillet.partial, &fillet.edge_spans, &self.edges, state);
        self.span.ends.read_back(&fillet.counted_from, fillet.source, state);
        let by = match fillet.by {
            FilletBy::Radius => &self.by.radius,
            FilletBy::Chord => &self.by.chord,
            FilletBy::FullRound => &self.by.full,
        };
        kit::set_mode(state, &self.by.group, by);
        self.legs.read_back(&fillet.legs, fillet.source, &self.by, state);
        let profile = match fillet.section {
            FilletSection::Circular => &self.profile.circular,
            FilletSection::Conic { .. } => &self.profile.conic,
            FilletSection::CurvatureContinuous => &self.profile.curvature,
        };
        kit::set_mode(state, &self.profile.group, profile);
        // the edges are put back first, in the order they were picked: an edge of the first set follows the field,
        // which the reopen fills with that set's radius by its name; an edge of any other set holds its set's radius
        kit::set_switch(state, &self.per_edge, if fillet.edge_radii.is_empty() { Lit::Off } else { Lit::On });
        let records: Vec<&TopoRef> = fillet.edge_radii.iter().map(|own| &own.edge).collect();
        let radii: Vec<&qymcad_doc::Value> = fillet.edge_radii.iter().map(|own| &own.radius).collect();
        let groups = groups_apart(&records, groups_of(&radii));
        let holding = lay_sets_described(
            state,
            &self.edges,
            SetsLaid { records: &records, groups: &groups, source: fillet.source },
        );
        put_set_numbers(state, &self.own, &groups, &radii, &holding);
        // The field holds the first vertex's radius (read with its name by the reopen); every other vertex is given
        // its own number back, so a vertex typed apart stays apart.
        for vertex in &fillet.at_vertices {
            crate::common::put_ref(state, &self.vertices, fillet.source, &vertex.vertex, TopoKind::Vertex);
        }
        put_item_values(state, &self.at_vertex, fillet.at_vertices.iter().map(|vertex| &vertex.radius), None);
        for point in &fillet.along {
            crate::common::put_ref(state, &self.points, fillet.source, &point.edge, TopoKind::Edge);
        }
        let share_shown = shown_of(FeatureField::PointShare(PointSlot { index: 0 }));
        put_item_values(state, &self.at_point.share, fillet.along.iter().map(|point| &point.share), share_shown);
        put_item_values(state, &self.at_point.radius, fillet.along.iter().map(|point| &point.radius), None);
        let transition = match fillet.transition {
            FilletTransition::Smooth => &self.transition.smooth,
            FilletTransition::Straight => &self.transition.straight,
        };
        kit::set_mode(state, &self.transition.group, transition);
    }

    /// While "Add a point" stands pressed, a click on an edge puts a point there ([`point_click::point_at_click`]);
    /// any other click goes where its kind goes.
    fn hit(&self, state: &ToolState, pick: &Pick, read: &ToolRead<'_>) -> HitAnswer {
        let answer = self.legs.turning.let_go(state, kit::fill_on_one_body(&self.spec, state, pick));
        if !self.points_armed(state) {
            return answer;
        }
        let keys = point_click::PointKeys {
            edges: &self.edges,
            points: &self.points,
            share: &self.at_point.share,
            ends: &self.span.ends,
        };
        point_click::point_at_click(point_click::Click { state, pick, read }, answer, keys)
    }

    /// "Add a point" sends the clicks on edges to the points; pressed again they pick edges again. Under a rule it is
    /// refused: points are laid on edges picked one by one.
    fn pressed(&self, state: &ToolState, press: &PressKey) -> PressAnswer {
        if *press != self.add_point {
            return PressAnswer::Pass;
        }
        if !self.rule.picks_in(state) {
            return PressAnswer::Refuse(crate::common::refused(key!("msg-add-point-picked"), RefusalPlace::Whole));
        }
        kit::toggled_on_press(state, press, kit::Toggle { button: &self.add_point, armed: point_click::POINT_NEXT })
    }

    fn frame(&self) -> Option<&dyn FrameHooks> {
        Some(self)
    }

    /// The arrow of the end an edge counts from clicked: the other end counted from ([`count_end`]); the arrow of the
    /// first leg of an edge clicked: the edge turned ([`legs`]).
    fn handle_clicked(&self, state: &ToolState, click: &qymcad_tool::HandleClick) -> Option<ToolState> {
        self.span
            .ends
            .clicked(self.end_keys(state), state, click)
            .or_else(|| self.legs.turning.clicked(state, &self.edges, click))
    }
}

impl FrameHooks for Fillet {
    fn beside(&self, _state: &ToolState, hit: &Hit) -> Option<Refusal> {
        edge_of_another_part(hit)
    }

    fn chose(&self, state: &ToolState, mode: &ModeIs, _read: &ToolRead<'_>) -> Option<ToolState> {
        self.rule.chose(state, mode, &self.edges)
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
