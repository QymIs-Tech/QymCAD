//! The assembly: components and their placements, connectors on geometry, joints between connectors, the mates that
//! are no pair of connectors, the relations between joint slots, the patterns of components and the references into
//! another component's geometry.
//!
//! A record standing on something schema 3 cannot name - a connector on a body that is gone, a joint on such a
//! connector - is left out and counted; a connector made for a joint that is then used by none or by several stands on
//! its own, since schema 3 holds a connector made for one joint to exactly one.

use std::collections::BTreeMap;

use qymcad_doc::{
    AnchorEnd, AttachPoint, CompPatternAxis, CompPatternLayout, CompPatternRec, CompRow, CompRows, ComponentKind,
    ComponentRec, ComponentsFile, ConnectorAnchor, ConnectorFacing, ConnectorLife, ConnectorRec, ExternalRefRec,
    ExternalSource, Grounding, Id, JointHold, JointKind, JointRec, JointScope, JointSide, JointSlot, JointSlots,
    MateKind, MateRec, Name, NameKind, RelationKind, RelationRec, RelationSense, RelationSlot, SecondaryAxis,
    SideChoice, SideFacing, SideRoll, SlotLimits, SlotRec, TangentMate, TangentSurface, Visibility, WidthMate,
    XyzValues,
};
use qymcad_math::{Placement, PlacementRows, Unit3};

use super::super::old::DocumentFile as OldDocument;
use super::super::old::assembly::{
    AnchorRef, AttachPoint as OldAttach, ComponentKind as OldComponentKind, ExternalGeom, JointKind as OldJoint,
    MateConstraint, MateKind as OldMate, RelationKind as OldRelation,
};
use super::super::old::feature::{CompPatternKind, FeatureKind as OldKind, FeatureNode};
use super::sketch::base_plane;
use super::topo::{Picks, Print, RefOf, point3, seen, unit3};
use super::{Ctx, Ordinals, id, name_of};
use crate::note::LeftWhat;
use crate::refusal::UpgradeRefusal;

/// THE COMPONENTS of the old document; a root the old document never made is made, an assembly.
pub(crate) fn components(cx: &mut Ctx<'_>) -> Result<ComponentsFile, UpgradeRefusal> {
    let old = cx.old;
    if !old.components.iter().any(|c| c.id == cx.root && c.parent.is_none()) {
        let root: Id<ComponentRec> = cx.fresh()?;
        cx.root = root.raw();
    }
    let root = id::<ComponentRec>(cx.root)?;
    let mut items = BTreeMap::new();
    let mut ordinals = Ordinals::default();
    let mut places: BTreeMap<Option<u64>, u32> = BTreeMap::new();
    let known = |c: u64| old.components.iter().any(|k| k.id == c);
    for component in &old.components {
        let is_root = component.id == cx.root;
        let parent = if is_root { None } else { Some(component.parent.filter(|p| known(*p)).unwrap_or(cx.root)) };
        let kind = match component.kind {
            OldComponentKind::Assembly => ComponentKind::Assembly,
            OldComponentKind::Part if is_root => ComponentKind::Assembly,
            OldComponentKind::Part => ComponentKind::Part,
        };
        let name_kind = match kind {
            ComponentKind::Assembly => NameKind::Assembly,
            ComponentKind::Part => NameKind::Part,
        };
        let place = places.entry(parent).or_insert(0);
        let made = ComponentRec {
            id: id(component.id)?,
            name: name_of(&component.name, name_kind, ordinals.next(name_kind)),
            kind,
            parent: parent.map(id).transpose()?,
            order: *place,
            placement: Placement::from_rows(PlacementRows { values: component.transform }),
            visibility: if component.visible { Visibility::Shown } else { Visibility::Hidden },
            grounding: if component.grounded { Grounding::Grounded } else { Grounding::Free },
            context_hidden: qymcad_doc::HiddenInContext::default(),
        };
        *place = place.saturating_add(1);
        items.insert(made.id, made);
    }
    items.entry(root).or_insert_with(|| ComponentRec {
        id: root,
        name: Name::Auto(qymcad_doc::AutoName { kind: NameKind::Assembly, ordinal: 1 }),
        kind: ComponentKind::Assembly,
        parent: None,
        order: 0,
        placement: Placement::IDENTITY,
        visibility: Visibility::Shown,
        grounding: Grounding::Grounded,
        context_hidden: qymcad_doc::HiddenInContext::default(),
    });
    // the released program read an active component of 0 as the root (`current_ctx`); one it no longer had is left out
    let opened_in = old
        .active_component
        .filter(|active| *active != 0 && *active != cx.root && known(*active))
        .map(id)
        .transpose()?;
    Ok(ComponentsFile { root, items, opened_in })
}

/// The pattern of components an old pattern node holds; `None` when its source or a copy is gone.
pub(crate) fn comp_pattern(cx: &mut Ctx<'_>, node: &FeatureNode) -> Result<Option<CompPatternRec>, UpgradeRefusal> {
    let OldKind::ComponentPattern { src, kind, copies, .. } = &node.kind else { return Ok(None) };
    let old = cx.old;
    let Some(source) = old.components.iter().find(|c| c.id == *src) else { return Ok(None) };
    let parent = source.parent.unwrap_or(cx.root);
    let n = node.id;
    let layout = match kind {
        CompPatternKind::Linear { dir, step, count, more } => {
            let row = |cx: &mut Ctx<'_>, keys: RowKeys, row: RowOf<'_>| CompRow {
                direction: unit3(row.dir).unwrap_or(Unit3::X),
                step: cx.value(n, keys.step, row.step),
                count: cx.value(n, keys.count, f64::from(row.count.max(1))),
                along: None,
            };
            CompPatternLayout::Linear(Box::new(CompRows {
                first: row(cx, RowKeys { step: "cstep", count: "count" }, RowOf { dir, step: *step, count: *count }),
                second: row(
                    cx,
                    RowKeys { step: "cstep2", count: "count2" },
                    RowOf { dir: &more.second.dir, step: more.second.step, count: more.second.count },
                ),
                third: row(
                    cx,
                    RowKeys { step: "cstep3", count: "count3" },
                    RowOf { dir: &more.third.dir, step: more.third.step, count: more.third.count },
                ),
            }))
        }
        CompPatternKind::Circular { origin, dir, angle, count, axis } => {
            let axis = if *axis != 0 && old.datum_axes.iter().any(|a| a.id == *axis) {
                CompPatternAxis::Datum(id(*axis)?)
            } else {
                CompPatternAxis::Fixed { origin: point3(origin), direction: unit3(dir).unwrap_or(Unit3::Z) }
            };
            CompPatternLayout::Circular {
                axis,
                angle: cx.value(n, "cangle", *angle),
                count: cx.value(n, "count", f64::from((*count).max(1))),
            }
        }
    };
    let pattern_id: Id<CompPatternRec> = cx.fresh()?;
    Ok(Some(CompPatternRec {
        id: pattern_id,
        name: name_of(&node.name, NameKind::CompPattern, 1),
        parent: id(parent)?,
        source: id(*src)?,
        layout,
        copies: copies.iter().map(|c| id(*c)).collect::<Result<Vec<_>, _>>()?,
        made: qymcad_doc::CopiesMade::Clones,
    }))
}

/// The keys of the formulas of one direction of a pattern of components.
struct RowKeys {
    step: &'static str,
    count: &'static str,
}

/// One direction of an old pattern of components.
struct RowOf<'r> {
    dir: &'r super::super::old::shape::Xyz,
    step: f64,
    count: u32,
}

/// The records of the assembly that join components.
pub(crate) struct Joined {
    /// The connectors.
    pub(crate) connectors: BTreeMap<Id<ConnectorRec>, ConnectorRec>,
    /// The joints.
    pub(crate) joints: BTreeMap<Id<JointRec>, JointRec>,
    /// The mates.
    pub(crate) mates: BTreeMap<Id<MateRec>, MateRec>,
    /// The relations.
    pub(crate) relations: BTreeMap<Id<RelationRec>, RelationRec>,
    /// The references into another component's geometry.
    pub(crate) external_refs: BTreeMap<Id<ExternalRefRec>, ExternalRefRec>,
}

/// What a connector stands on; `None` when its body is gone.
fn anchor(cx: &mut Ctx<'_>, anchor: &AnchorRef) -> Result<Option<ConnectorAnchor>, UpgradeRefusal> {
    let old = cx.old;
    Ok(Some(match anchor {
        AnchorRef::Origin => ConnectorAnchor::Origin,
        AnchorRef::BasePlane(base) => ConnectorAnchor::BasePlane(base_plane(*base)),
        AnchorRef::FaceCenter(body, face) => {
            let Some(at) = cx.bodies.get(body).copied() else { return Ok(None) };
            let hint = seen(Print { at: &face.centroid, way: &face.normal });
            let face = RefOf { node: at.node, hint, names: &mut cx.names, picks: Picks::Any }.one(old, face.id);
            ConnectorAnchor::FaceCentre { body: at.body_ref()?, face }
        }
        AnchorRef::EdgeMid(body, edge) => {
            let Some(at) = cx.bodies.get(body).copied() else { return Ok(None) };
            let edge = RefOf { node: at.node, hint: None, names: &mut cx.names, picks: Picks::Any }.one(old, *edge);
            ConnectorAnchor::EdgeMiddle { body: at.body_ref()?, edge }
        }
        AnchorRef::Vertex(body, edge, end) => {
            let Some(at) = cx.bodies.get(body).copied() else { return Ok(None) };
            let edge = RefOf { node: at.node, hint: None, names: &mut cx.names, picks: Picks::Any }.one(old, *edge);
            ConnectorAnchor::Vertex {
                body: at.body_ref()?,
                edge,
                end: if *end { AnchorEnd::Finish } else { AnchorEnd::Start },
            }
        }
    }))
}

/// THE RECORDS THAT JOIN COMPONENTS: connectors, joints, mates, relations, external references.
pub(crate) fn joined(
    cx: &mut Ctx<'_>,
    _patterns: &BTreeMap<Id<CompPatternRec>, CompPatternRec>,
) -> Result<Joined, UpgradeRefusal> {
    let connectors = connectors(cx)?;
    let joints = joints(cx, &connectors)?;
    let mates = mates(cx, &connectors)?;
    let relations = relations(cx, &joints)?;
    let external_refs = external_refs(cx)?;
    let connectors = settle_lives(connectors, &joints, &mates);
    Ok(Joined { connectors, joints, mates, relations, external_refs })
}

/// The connectors whose owner and anchor the step keeps.
fn connectors(cx: &mut Ctx<'_>) -> Result<BTreeMap<Id<ConnectorRec>, ConnectorRec>, UpgradeRefusal> {
    let old = cx.old;
    let mut out = BTreeMap::new();
    let mut ordinals = Ordinals::default();
    for c in &old.connectors {
        let ordinal = ordinals.next(NameKind::Connector);
        let owner_known = old.components.iter().any(|k| k.id == c.owner);
        let Some(made_anchor) = anchor(cx, &c.anchor)?.filter(|_| owner_known) else {
            cx.left(LeftWhat::AssemblyRecord);
            continue;
        };
        let secondary = match &c.axis_ref {
            Some(along) => anchor(cx, along)?.map_or(SecondaryAxis::Derived, SecondaryAxis::Along),
            None => SecondaryAxis::Derived,
        };
        let n = c.id;
        let made = ConnectorRec {
            id: id(c.id)?,
            name: name_of(&c.name, NameKind::Connector, ordinal),
            life: if c.standalone { ConnectorLife::Standalone } else { ConnectorLife::OfJoint },
            owner: id(c.owner)?,
            anchor: made_anchor,
            point: match c.point {
                OldAttach::Middle => AttachPoint::Middle,
                OldAttach::Start => AttachPoint::Start,
                OldAttach::End => AttachPoint::End,
            },
            facing: if c.flip { ConnectorFacing::Reversed } else { ConnectorFacing::AsAnchor },
            offset: XyzValues {
                x: cx.value(n, "x", c.offset_xyz.x),
                y: cx.value(n, "y", c.offset_xyz.y),
                z: cx.value(n, "z", c.offset_xyz.z),
            },
            turn: cx.value(n, "turn", c.rot_deg),
            secondary,
        };
        out.insert(made.id, made);
    }
    Ok(out)
}

/// The kind of a joint.
fn joint_kind(kind: OldJoint) -> JointKind {
    match kind {
        OldJoint::Rigid => JointKind::Rigid,
        OldJoint::Revolute => JointKind::Revolute,
        OldJoint::Slider => JointKind::Slider,
        OldJoint::Cylindrical => JointKind::Cylindrical,
        OldJoint::Planar => JointKind::Planar,
        OldJoint::Ball => JointKind::Ball,
        OldJoint::PinSlot => JointKind::PinSlot,
        OldJoint::Parallel => JointKind::Parallel,
    }
}

/// The keys schema 2 kept the formulas of the three slots of a joint under: the drive, the least, the greatest.
const SLOT_KEYS: [SlotKeys; 3] = [
    SlotKeys { drive: "angle", min: "min0", max: "max0" },
    SlotKeys { drive: "offset", min: "min1", max: "max1" },
    SlotKeys { drive: "offset2", min: "min2", max: "max2" },
];

/// The keys of the formulas of one slot.
struct SlotKeys {
    drive: &'static str,
    min: &'static str,
    max: &'static str,
}

/// The joints on connectors the step keeps.
fn joints(
    cx: &mut Ctx<'_>,
    connectors: &BTreeMap<Id<ConnectorRec>, ConnectorRec>,
) -> Result<BTreeMap<Id<JointRec>, JointRec>, UpgradeRefusal> {
    let old = cx.old;
    let mut out = BTreeMap::new();
    let mut ordinals = Ordinals::default();
    for j in &old.joints {
        let ordinal = ordinals.next(NameKind::Joint);
        let first = id::<ConnectorRec>(j.a)?;
        let second = id::<ConnectorRec>(j.b)?;
        if !connectors.contains_key(&first) || !connectors.contains_key(&second) || first == second {
            cx.left(LeftWhat::AssemblyRecord);
            continue;
        }
        let n = j.id;
        let drives = j.drive.all();
        let mins = j.limit_min.all();
        let maxes = j.limit_max.all();
        let slot = |cx: &mut Ctx<'_>, at: usize| -> SlotRec {
            let keys = &SLOT_KEYS[at];
            let held = |cx: &mut Ctx<'_>, key: &str, number: Option<f64>| match number {
                Some(number) => Some(cx.value(n, key, number)),
                None => cx.formula(n, key),
            };
            SlotRec {
                drive: held(cx, keys.drive, drives[at]),
                limits: SlotLimits { min: held(cx, keys.min, mins[at]), max: held(cx, keys.max, maxes[at]) },
            }
        };
        let slots = JointSlots { first: slot(cx, 0), second: slot(cx, 1), third: slot(cx, 2) };
        let side = if j.flip_decided {
            JointSide::Decided(SideChoice {
                facing: if j.flip { SideFacing::Turned } else { SideFacing::Kept },
                roll: if j.roll_flip { SideRoll::HalfTurn } else { SideRoll::Kept },
            })
        } else {
            JointSide::Undecided
        };
        let hold = match j.as_built {
            Some(values) => JointHold::AsBuilt { relative: Placement::from_rows(PlacementRows { values }) },
            None => JointHold::Align,
        };
        let made = JointRec {
            id: id(j.id)?,
            name: name_of(&j.name, NameKind::Joint, ordinal),
            kind: joint_kind(j.kind),
            first,
            second,
            slots,
            side,
            scope: if j.global { JointScope::Global } else { JointScope::Local },
            hold,
            slide: qymcad_doc::slide_default(),
        };
        out.insert(made.id, made);
    }
    Ok(out)
}

/// The groups, widths and tangencies on records the step keeps.
fn mates(
    cx: &mut Ctx<'_>,
    connectors: &BTreeMap<Id<ConnectorRec>, ConnectorRec>,
) -> Result<BTreeMap<Id<MateRec>, MateRec>, UpgradeRefusal> {
    let old = cx.old;
    let mut out = BTreeMap::new();
    let mut ordinals = Ordinals::default();
    for m in &old.mate_constraints {
        let ordinal = ordinals.next(NameKind::Mate);
        let kind = mate_kind(cx, m, connectors)?;
        let Some(kind) = kind else {
            cx.left(LeftWhat::AssemblyRecord);
            continue;
        };
        let made = MateRec { id: id(m.id)?, name: name_of(&m.name, NameKind::Mate, ordinal), kind };
        out.insert(made.id, made);
    }
    Ok(out)
}

/// The schema-3 kind of an old mate; `None` when what it ties is not kept.
fn mate_kind(
    cx: &mut Ctx<'_>,
    m: &MateConstraint,
    connectors: &BTreeMap<Id<ConnectorRec>, ConnectorRec>,
) -> Result<Option<MateKind>, UpgradeRefusal> {
    match m.kind {
        OldMate::Group => group(cx.old, m),
        OldMate::Width => width(m, connectors),
        OldMate::Tangent => tangent(cx, m),
    }
}

/// A group of the components kept, of two at least.
fn group(old: &OldDocument, m: &MateConstraint) -> Result<Option<MateKind>, UpgradeRefusal> {
    let members: Vec<Id<ComponentRec>> = m
        .members
        .iter()
        .filter(|c| old.components.iter().any(|k| k.id == **c))
        .map(|c| id(*c))
        .collect::<Result<_, _>>()?;
    Ok((members.len() >= 2).then_some(MateKind::Group { members }))
}

/// A width over three different connectors kept.
fn width(
    m: &MateConstraint,
    connectors: &BTreeMap<Id<ConnectorRec>, ConnectorRec>,
) -> Result<Option<MateKind>, UpgradeRefusal> {
    let ends: Vec<Id<ConnectorRec>> = m.anchors.iter().map(|c| id(*c)).collect::<Result<_, _>>()?;
    Ok(match ends.as_slice() {
        [first_wall, second_wall, tab]
            if [first_wall, second_wall, tab].iter().all(|c| connectors.contains_key(c))
                && first_wall != second_wall
                && first_wall != tab
                && second_wall != tab =>
        {
            Some(MateKind::Width(WidthMate { first_wall: *first_wall, second_wall: *second_wall, tab: *tab }))
        }
        _ => None,
    })
}

/// A tangency of two surfaces whose anchors read.
fn tangent(cx: &mut Ctx<'_>, m: &MateConstraint) -> Result<Option<MateKind>, UpgradeRefusal> {
    let [first, second] = m.faces.as_slice() else { return Ok(None) };
    let a = anchor(cx, &first.anchor)?;
    let b = anchor(cx, &second.anchor)?;
    Ok(match (a, b) {
        (Some(a), Some(b)) => Some(MateKind::Tangent(TangentMate {
            first: TangentSurface { owner: id(first.owner)?, surface: a },
            second: TangentSurface { owner: id(second.owner)?, surface: b },
        })),
        _ => None,
    })
}

/// A slot of a joint by its number.
fn joint_slot(slot: usize) -> Option<JointSlot> {
    u8::try_from(slot).ok().and_then(JointSlot::at)
}

/// The relations between slots of joints the step keeps.
fn relations(
    cx: &mut Ctx<'_>,
    joints: &BTreeMap<Id<JointRec>, JointRec>,
) -> Result<BTreeMap<Id<RelationRec>, RelationRec>, UpgradeRefusal> {
    let old = cx.old;
    let mut out = BTreeMap::new();
    let mut ordinals = Ordinals::default();
    for r in &old.relations {
        let ordinal = ordinals.next(NameKind::Relation);
        let kind = match r.kind {
            OldRelation::Gear => RelationKind::Gear,
            OldRelation::RackPinion => RelationKind::RackPinion,
            OldRelation::Screw => RelationKind::Screw,
            OldRelation::Linear => RelationKind::Linear,
        };
        let a = id::<JointRec>(r.a)?;
        let b = id::<JointRec>(r.b)?;
        let slots = joint_slot(r.slot_a).zip(joint_slot(r.slot_b));
        let Some((slot_a, slot_b)) = slots.filter(|_| joints.contains_key(&a) && joints.contains_key(&b)) else {
            cx.left(LeftWhat::AssemblyRecord);
            continue;
        };
        let first = RelationSlot { joint: a, slot: slot_a };
        let second = RelationSlot { joint: b, slot: slot_b };
        let one_joint = a == b;
        let fits = match kind.joints() {
            qymcad_doc::RelationJoints::One => one_joint,
            qymcad_doc::RelationJoints::Two => !one_joint,
        };
        if first == second || !fits {
            cx.left(LeftWhat::AssemblyRecord);
            continue;
        }
        let made = RelationRec {
            id: id(r.id)?,
            name: name_of(&r.name, NameKind::Relation, ordinal),
            kind,
            first,
            second,
            ratio: cx.value(r.id, "ratio", r.value),
            sense: if r.reversed { RelationSense::Reversed } else { RelationSense::Same },
            phase: r.phase,
        };
        out.insert(made.id, made);
    }
    Ok(out)
}

/// The references into another component's geometry whose body the step keeps.
fn external_refs(cx: &mut Ctx<'_>) -> Result<BTreeMap<Id<ExternalRefRec>, ExternalRefRec>, UpgradeRefusal> {
    let old = cx.old;
    let mut out = BTreeMap::new();
    for r in &old.external_refs {
        let ExternalGeom::Face(body, face) = &r.to_geometry;
        let consumer_known = old.components.iter().any(|k| k.id == r.from_component);
        let Some(at) = cx.bodies.get(body).copied().filter(|at| consumer_known && at.part != r.from_component) else {
            cx.left(LeftWhat::AssemblyRecord);
            continue;
        };
        let hint = seen(Print { at: &face.centroid, way: &face.normal });
        let face = RefOf { node: at.node, hint, names: &mut cx.names, picks: Picks::Any }.one(old, face.id);
        let made = ExternalRefRec {
            id: id(r.id)?,
            consumer: id(r.from_component)?,
            source: ExternalSource::Face { body: at.body_ref()?, face },
        };
        out.insert(made.id, made);
    }
    Ok(out)
}

/// A connector made for a joint that no joint or width uses, or several do, stands on its own.
fn settle_lives(
    mut connectors: BTreeMap<Id<ConnectorRec>, ConnectorRec>,
    joints: &BTreeMap<Id<JointRec>, JointRec>,
    mates: &BTreeMap<Id<MateRec>, MateRec>,
) -> BTreeMap<Id<ConnectorRec>, ConnectorRec> {
    let mut uses: BTreeMap<Id<ConnectorRec>, usize> = BTreeMap::new();
    for joint in joints.values() {
        for end in [joint.first, joint.second] {
            *uses.entry(end).or_insert(0) += 1;
        }
    }
    for mate in mates.values() {
        if let MateKind::Width(width) = &mate.kind {
            for end in [width.first_wall, width.second_wall, width.tab] {
                *uses.entry(end).or_insert(0) += 1;
            }
        }
    }
    for connector in connectors.values_mut() {
        if connector.life == ConnectorLife::OfJoint && uses.get(&connector.id).copied().unwrap_or(0) != 1 {
            connector.life = ConnectorLife::Standalone;
        }
    }
    connectors
}
