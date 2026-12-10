//! The mirrored copy of a part into a new part: taken from the selection, or waiting for a click on a part when
//! nothing was picked, then a plane (a base plane, a datum plane, a planar face of a part); one node of the timeline,
//! reopened from the tree. A node changed is laid by the one rule of a mirrored part ([`mirror_image`]) as a new one
//! is: the shape reflected in the source's frame and the copy moved to the reflection of the source, in one step. The
//! one job owned here: the mirror tool, its spec, hooks and contract.

use qymcad_doc::{
    AnyId, BasePlane, ComponentRec, CopiesMade, FeatureCode, FeatureKind, Id, MirrorPartFeature, Node, NodePlace,
    Refusal,
};
use qymcad_math::{Plane, Unit3, tol};
use qymcad_ops::{AssemblyOp, MirrorPartSpec, OpRequest, PlaceComponent, mirror_image, seen_world};
use qymcad_phrase::{Phrase, key};
use qymcad_pick::{PlaneRef, WantKind};
use qymcad_tool::kit::WIDER;
use qymcad_tool::{
    After, AfterApply, Aim, BoxLayout, BoxPlace, Dependency, Derived, Editing, Ends, Flow, HitAnswer, IconId, Lit,
    Made, Need, OpKind, Pick, PressAnswer, PressKey, PreviewKind, Product, ProductKind, ProductSet, Remember,
    ReopenTarget, Reopens, RowKind, Shown, SlotFill, SlotKey, SlotValue, SwitchKey, SwitchSpec, ToolRead, ToolSpec,
    ToolState, Upstream, UpstreamChange, Wanted, slot_plane, usual,
};

use super::kit::{
    Basis, Built, Counts, FIRST_FRONT, Follows, Held, ONE, Recipe, SlotDraft, Steps, contract, copied_component, head,
    no_press, nothing_derived, one_tool, parts, planes_known, put_down, row_value, sketched_after, slot,
};
use crate::common::{KitFault, ToolGroup, assembly_worked_in, bench, builtin, tool_id};

/// The mirrored copy of a part.
pub(crate) const TOOL: &str = "mirror-part";

/// The top of the mirrored block of the fixture, through the XZ plane: the block's top seen at Y mirrored.
const MIRRORED_TOP: qymcad_math::Point3 = qymcad_math::Point3 { x: 20.0, y: -15.0, z: 10.0 };

/// The base plane whose normal runs along `normal`, either way: a reflection is the same through a plane of either
/// side. None when the node mirrors through a plane that is no base plane of the world (the part turned since).
fn base_along(normal: Unit3) -> Option<BasePlane> {
    BasePlane::ALL
        .into_iter()
        .find(|base| normal.get().cross(base.frame().normal().get()).length() < tol::PARALLEL.to_radians())
}

/// The mirror tool.
struct Mirror {
    spec: ToolSpec,
    part: SlotKey,
    plane: SlotKey,
    clones: SwitchKey,
}

impl Mirror {
    fn new() -> Result<Mirror, KitFault> {
        let bench = bench()?;
        let part = SlotKey::new("part")?;
        let plane = SlotKey::new("plane")?;
        let clones = SwitchKey::new("clones")?;
        let spec = ToolSpec {
            id: tool_id(&bench, TOOL)?,
            head: head(key!("mp-title"), IconId::AssemblyMirror, "assembly/04-arrays")?,
            flow: Flow::Command,
            modes: Vec::new(),
            // on, the image follows the part it mirrors; off, a part of its own, the part's sketches and features
            // copied and its body reflected at their end, an edit of one reaching no other - as the pattern's own
            switches: vec![SwitchSpec {
                look: qymcad_tool::SwitchLook::Tick,
                key: clones.clone(),
                word: builtin(key!("comp-create-clones")),
                default: Lit::On,
                // a mirror reopened stays what it was made: following its part
                shown: Shown::When(qymcad_tool::Condition::Editing(qymcad_tool::EditingKind::New)),
                hint: Some(builtin(key!("comp-create-clones-hint"))),
            }],
            presses: Vec::new(),
            slots: vec![
                slot(SlotDraft {
                    key: part.clone(),
                    ask: key!("tb-mirror-pick-part"),
                    kinds: vec![WantKind::Body],
                    rows: vec![RowKind::Component],
                    takes: ONE,
                    need: Need::Required,
                    shown: Shown::Always,
                }),
                slot(SlotDraft {
                    key: plane.clone(),
                    ask: key!("tb-mirror-pick-plane"),
                    kinds: vec![WantKind::Plane, WantKind::Face],
                    rows: Vec::new(),
                    takes: ONE,
                    need: Need::Required,
                    shown: Shown::Always,
                }),
            ],
            fields: Vec::new(),
            handles: Vec::new(),
            ends: Ends::ApplyCancel,
            after_apply: AfterApply::PutDown,
            product: ProductKind::Several(ProductSet::of(vec![
                ProductKind::Operation(OpKind::Assembly),
                ProductKind::Operation(OpKind::Feature(FeatureCode::MirrorPart)),
            ])?),
            reopens: vec![Reopens::Node(FeatureCode::MirrorPart)],
            remembers: Remember::Nothing,
            box_place: BoxPlace::BySlot(part.clone()),
            // laid in the document while in hand, its copies built and shown before Enter, as the released copy
            // was shown before Enter made it; Enter finishes the gesture, one step
            preview: PreviewKind::Gesture,
            layout: BoxLayout::default(),
        };
        Ok(Mirror { spec, part, plane, clones })
    }
}

impl Recipe for Mirror {
    fn spec(&self) -> &ToolSpec {
        &self.spec
    }

    /// A plane whose place the last rebuild cannot tell (a face that is not flat, a datum not placed) is refused in
    /// words.
    fn hit(&self, state: &ToolState, pick: &Pick, read: &ToolRead<'_>) -> HitAnswer {
        // a mirror reopened keeps the part it reflects: a click is a new plane, as a face clicked would otherwise go to
        // the part, the first slot that takes a face, and the plane could not be changed
        let answer = if state.editing.kind() == qymcad_tool::EditingKind::Existing {
            let plane_only = ToolSpec {
                slots: self.spec.slots.iter().filter(|slot| slot.key == self.plane).cloned().collect(),
                ..self.spec.clone()
            };
            usual::fill_by_wants(&plane_only, state, pick)
        } else {
            usual::fill_by_wants(&self.spec, state, pick)
        };
        let plane = matches!(&answer, HitAnswer::Fill(put) | HitAnswer::Toggle(put) if put.slot == self.plane);
        if plane { planes_known(answer, read) } else { answer }
    }

    fn pressed(&self, _state: &ToolState, _press: &PressKey, _read: &ToolRead<'_>) -> PressAnswer {
        no_press()
    }

    /// The part taken named on the bar, as the released bar named it: the plane asked for it ("the copy of name
    /// appears mirrored in it", `mp-pick`) while no plane is taken, then the plane taken for it (`mp-plane-taken-of`).
    fn derive(&self, state: &ToolState, read: &ToolRead<'_>) -> Derived {
        let part = state.values(&self.part).first().and_then(|value| copied_component(value, read));
        let Some(part) = part else { return nothing_derived() };
        let name = qymcad_doc::display_name_arg(&read.doc, AnyId::Component(part));
        let asks = usual::slot_asks(state, &self.plane, Phrase::new(key!("mp-pick")).with("name", name.clone()));
        let taken = usual::slot_said(state, &self.plane, Phrase::new(key!("mp-plane-taken-of")).with("name", name));
        Derived { words: asks.into_iter().chain(taken).collect(), ..nothing_derived() }
    }

    /// The part reflected through the plane picked, where it stands in the world: the copy made in the assembly worked
    /// in at the reflection of the part through the plane. A reopened node gets the reflection put into it by the rule
    /// a new copy is made by ([`mirror_image`]: the plane's normal in the part's own frame, where the part is seen in
    /// the world inside every assembly above it), and its copy moved to the reflection of the part, in one step.
    fn build(&self, inputs: usual::Inputs<'_>, read: &ToolRead<'_>) -> Result<Product, Wanted> {
        let wants_part = || Wanted::Slot(self.part.clone());
        let source = inputs.items(&self.part).first().and_then(|v| copied_component(v, read)).ok_or_else(wants_part)?;
        let into = assembly_worked_in(read.doc, read.path).ok_or_else(wants_part)?;
        let wants_plane = || Wanted::Slot(self.plane.clone());
        let plane =
            inputs.items(&self.plane).first().and_then(|value| slot_plane(value, read)).ok_or_else(wants_plane)?;
        let request = match inputs.editing() {
            Editing::Node(node) if member_of(node, read).is_some() => {
                let of = member_of(node, read).ok_or_else(wants_part)?;
                whole_image(GroupEdit { node, of, plane }, read).ok_or_else(wants_plane)?
            }
            Editing::Node(node) => {
                let seen = seen_world(read.doc, read.facts, AnyId::Component(source)).map_err(|_| wants_part())?;
                let image = mirror_image(seen, plane);
                let kind = FeatureKind::MirrorPart(MirrorPartFeature { source, normal: image.normal, of: None });
                let at = usual::NewAt { part: into, place: NodePlace::AtBar };
                let mut steps = Steps::default();
                steps.push(None, usual::feature_request(&inputs.editing(), &at, kind));
                let copy = read.doc.node(node).map(|n| n.part);
                let parent = copy.and_then(|copy| read.doc.component(copy)).and_then(|c| c.parent);
                if let (Some(component), Some(parent)) = (copy, parent)
                    && let Ok(frame) = seen_world(read.doc, read.facts, AnyId::Component(parent))
                {
                    let copy_moved = PlaceComponent { component, placement: image.world.then(frame.inverse()) };
                    steps.push(Some(self.plane.code()), OpRequest::Assembly(AssemblyOp::Place(copy_moved)));
                }
                steps.request().ok_or_else(wants_plane)?
            }
            Editing::New
            | Editing::Joint(_)
            | Editing::Relation(_)
            | Editing::SketchItem(_)
            | Editing::CompPattern(_)
            | Editing::Connector(_)
            | Editing::Param(_)
            | Editing::Mate(_) => {
                let made = match inputs.lit(&self.clones) {
                    Lit::On => CopiesMade::Clones,
                    Lit::Off => CopiesMade::Parts,
                };
                OpRequest::Assembly(AssemblyOp::MirrorPart(MirrorPartSpec { source, plane, into, made }))
            }
        };
        Ok(Product::Operation(Box::new(request)))
    }

    /// The source into its slot; the plane into its slot when the node's normal, seen in the world through the
    /// source's placement, runs along a base plane's; otherwise the plane waits to be picked again.
    fn reopen(&self, target: &ReopenTarget, read: &ToolRead<'_>) -> Result<ToolState, Refusal> {
        let mut state = usual::reopen_from_values(&self.spec, target, read)?;
        let ReopenTarget::Node(node) = *target else { return Ok(state) };
        let Some(FeatureKind::MirrorPart(mirror)) = read.doc.node(node).map(|n| &n.kind) else { return Ok(state) };
        state.slots.insert(self.part.clone(), SlotFill::of(vec![row_value(AnyId::Component(mirror.source))]));
        let placement = seen_world(read.doc, read.facts, AnyId::Component(mirror.source)).ok();
        let world = placement.and_then(|p| p.direction(mirror.normal.get()).unit());
        if let Some(base) = world.and_then(base_along) {
            state.slots.insert(self.plane.clone(), SlotFill::of(vec![SlotValue::Plane(PlaneRef::Base(base))]));
        }
        Ok(state)
    }

    fn after(&self, _state: &ToolState, _made: &Made, _read: &ToolRead<'_>) -> After {
        put_down()
    }
}

/// The sub-assembly the mirrored part of `node` was mirrored as a member of ([`MirrorPartFeature::of`]).
fn member_of(node: Id<Node>, read: &ToolRead<'_>) -> Option<Id<ComponentRec>> {
    let kind = &read.doc.node(node)?.kind;
    if let FeatureKind::MirrorPart(mirror) = kind { mirror.of } else { None }
}

/// A node of the mirror of a sub-assembly reopened: the node, the sub-assembly mirrored, the plane picked.
#[derive(Clone, Copy)]
struct GroupEdit {
    node: Id<Node>,
    of: Id<ComponentRec>,
    plane: Plane,
}

/// THE MIRROR OF A SUB-ASSEMBLY CHANGED WHOLE: one node of it reopened, the plane picked moves the image sub-assembly
/// to the reflection of the source and gives every node of the image the plane's normal in its own source's frame,
/// each image part placed at the reflection of its source inside the image moved - in one step, as the mirror of the
/// sub-assembly was made in one. `None` when a place cannot be read.
fn whole_image(edit: GroupEdit, read: &ToolRead<'_>) -> Option<OpRequest> {
    let doc = read.doc;
    let world = |id| seen_world(doc, read.facts, AnyId::Component(id)).ok();
    let image_assembly = doc.component(doc.node(edit.node)?.part)?.parent?;
    let into = doc.component(image_assembly)?.parent?;
    let assembly = mirror_image(world(edit.of)?, edit.plane).world;
    let mut steps = Steps::default();
    let moved = PlaceComponent { component: image_assembly, placement: assembly.then(world(into)?.inverse()) };
    steps.push(None, OpRequest::Assembly(AssemblyOp::Place(moved)));
    let members =
        doc.timeline().in_order().filter(|n| doc.component(n.part).and_then(|c| c.parent) == Some(image_assembly));
    for member in members {
        let FeatureKind::MirrorPart(mirror) = &member.kind else { continue };
        if mirror.of != Some(edit.of) {
            continue;
        }
        let image = mirror_image(world(mirror.source)?, edit.plane);
        let kind = FeatureKind::MirrorPart(MirrorPartFeature { normal: image.normal, ..mirror.clone() });
        let at = usual::NewAt { part: member.part, place: NodePlace::AtBar };
        steps.push(None, usual::feature_request(&Editing::Node(member.id), &at, kind));
        let placed = PlaceComponent { component: member.part, placement: image.world.then(assembly.inverse()) };
        steps.push(None, OpRequest::Assembly(AssemblyOp::Place(placed)));
    }
    steps.request()
}

/// The contract of the mirror: the block picked before the tool, mirrored through its own front face, the XZ plane, as
/// the released acceptance clicked it (the tree of an assembly shows no row of a base plane to click): two parts, one
/// node; the sketch of the block made wider, the mirrored part follows it, as a sketch laid on the mirrored block after
/// its node does.
fn built() -> Result<Built, KitFault> {
    let tool = Mirror::new()?;
    let made = parts(&Counts { parts: 2, grounded: 0, joints: 0, assemblies: 0 });
    let contract = contract(Basis {
        tool: tool.spec.id.clone(),
        fixture: "block-in-assembly-picked",
        picks: vec![Aim::Face(FIRST_FRONT)],
        wrong: Vec::new(),
        typical: Vec::new(),
        reopened: Vec::new(),
        modes: Vec::new(),
        switches: Vec::new(),
        skips: Vec::new(),
        result: made.clone(),
        node: Some(FeatureCode::MirrorPart),
        undo: Some(key!("mp-title")),
        fixtures: Vec::new(),
        sequences: Vec::new(),
        follows: Follows {
            upstream: Some(Upstream { change: UpstreamChange::SketchDimension { to: WIDER }, outcome: made.clone() }),
            dependency: Some(Dependency {
                laid: Some(sketched_after(MIRRORED_TOP)?),
                follows: FeatureCode::Sketch,
                outcome: made,
            }),
        },
    })?;
    Ok(Built { tool: Held::tool(tool), contract })
}

/// The tools of the group and their contracts.
pub(crate) fn group() -> ToolGroup {
    one_tool(built())
}
