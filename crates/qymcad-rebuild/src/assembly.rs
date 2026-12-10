//! THE TRANSLATOR from the assembly records to the solver's problem ([`asm_problem`]), and the solve after every
//! rebuild. The one job owned here is "say what the solver solves and take its answer back": components are the
//! solver's bodies at their world placements, joints its mates between connector frames placed on the derived bodies,
//! the one tangent mate its tangent primitive, a width mate its centring primitive over three connector frames,
//! relations its couplings; the answer becomes the placement of every
//! component in its parent and the reading of every slot. Components of a pattern take their placements from the
//! pattern and are held where it puts them.

use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet};

use qymcad_doc::{
    AnyId, ArrayDirection, AxisOnBody, CompPatternAxis, CompPatternField, CompPatternLayout, CompPatternRec,
    CompPatternValue, ComponentRec, DocView, EntityRec, Evaluation, Grounding, Id, ItemRef, JointRec, JointSide,
    JointValue, MateKind, MateRec, NameTable, Nest, RelationRec, RelationSense, SideFacing, SideRoll, SketchRec,
    SlotRole, ValueKey, WorldAsk, WorldPoses, world_by,
};
use qymcad_math::{Angle, AxisLine, Length, Placement, Point3, Unit3, Vec3, tol};
use qymcad_ops::{PlacedComponent, joint_slot, slot_index, slot_takes, solver_kind};
use qymcad_solver::assembly::{
    Amount, Anchor, Anchoring, AsmBody, AsmProblem, AsmRefusal, AsmRequest, AsmResult, Bounds, Contact, Drive,
    JointKind, Limits, Mate, MateKey, Relation, RollKnowledge, Side, SlotIndex, SlotRef, Tangency, TurnUnit, WidthMate,
};
use qymcad_solver::assembly::{BodyKey as SolverBody, Pull as SolverPull};
use qymcad_threads::ThreadBudget;

use crate::axis::{AxisMiss, OnBody, read_axis};
use crate::ctx::whole;
use crate::{
    AssemblyDerived, AssemblyFault, BodyDerived, BodyKey, DatumPlace, Derived, RebuildRefusal, SketchDerived, SlotOf,
    TangentPlaces,
};

mod nested;
#[cfg(test)]
mod tests;

use nested::{Solving, Written, solve_written};

mod contacts;
use contacts::{Order, SurfacesNow, contact_of, refused};
pub(crate) use contacts::{Placed, solve_assembly};
pub use contacts::{PullOf, PullOn, asm_problem, pull_poses};

/// The solver's body of a component.
pub(crate) fn solver_body(component: Id<ComponentRec>) -> SolverBody {
    SolverBody { raw: component.raw() }
}

/// The solver's key of a joint.
pub(crate) fn joint_key(joint: Id<JointRec>) -> MateKey {
    MateKey { raw: joint.raw() }
}

/// The solver's key of the hold of a component grounded inside a sub-assembly to its parent: its own id, a key no
/// joint, mate or relation holds, as one allocator counts every record.
fn grounding_key(component: Id<ComponentRec>) -> MateKey {
    MateKey { raw: component.raw() }
}

/// The solver's key of a mate.
pub(crate) fn mate_key(mate: Id<MateRec>) -> MateKey {
    MateKey { raw: mate.raw() }
}

/// The solver's key of a relation.
pub(crate) fn relation_key(relation: Id<RelationRec>) -> MateKey {
    MateKey { raw: relation.raw() }
}

/// The step between the keys of two holds of one group mate: above every id a document hands out (one allocator
/// counts every record up from 1; 2^48 records are past any document), so a hold never takes the key of another
/// joint, mate or relation, as the id of a record made after the mate would.
const HOLD_STEP: u64 = 1 << 48;

/// The solver's key of the hold `index` of a group mate (its member `index + 1` held to its first): the mate's own key
/// for the first hold, the next ones a [`HOLD_STEP`] apart above it.
pub(crate) fn hold_key(mate: Id<MateRec>, index: usize) -> MateKey {
    let step = u64::try_from(index).unwrap_or(u64::MAX).saturating_mul(HOLD_STEP);
    MateKey { raw: mate.raw().saturating_add(step) }
}

/// The solver's side of a decided side; an undecided side is the one nearest to how the bodies stand.
fn side_of(side: JointSide, nearest: Side) -> Side {
    match side {
        JointSide::Undecided => nearest,
        JointSide::Decided(choice) => match (choice.facing, choice.roll) {
            (SideFacing::Kept, SideRoll::Kept) => Side::AsIs,
            (SideFacing::Turned, SideRoll::Kept) => Side::MainReversed,
            (SideFacing::Kept, SideRoll::HalfTurn) => Side::RollReversed,
            (SideFacing::Turned, SideRoll::HalfTurn) => Side::BothReversed,
        },
    }
}

/// A number of an amount as a reading holds it ([`qymcad_ops::DerivedFacts::slot_reading`]): radians for a turn,
/// millimetres for a travel. Held in degrees, a relation on a turned anchor read 572.96 for a joint standing at 10 deg:
/// the panel turned the degrees to degrees again.
fn reading_of(amount: Amount) -> f64 {
    match amount {
        Amount::Turn(angle) => angle.to_radians(),
        Amount::Travel(length) => length.mm,
    }
}

/// The world placements of the components, and what could not be placed.
struct Poses {
    /// The world placement of each component, the copies of patterns where their patterns put them.
    placed: BTreeMap<Id<ComponentRec>, Placement>,
    faults: Vec<AssemblyFault>,
    /// The world placements where the person put the components, before the patterns place their copies.
    authored: WorldPoses,
}

/// The world placement of every component, the copies of patterns placed by their patterns.
fn world_poses(view: DocView<'_>, evaluation: &Evaluation, on: &LaidOn<'_>) -> Poses {
    let none_moved = BTreeSet::new();
    let ask = WorldAsk { view, placements: &qymcad_doc::Authored, moved: &none_moved };
    let authored = WorldPoses::caught_up(&on.solved.authored, ask);
    let mut poses = authored.all().clone();
    let mut faults = Vec::new();
    for pattern in view.comp_patterns().iter() {
        let Some(source) = poses.get(&pattern.source).copied() else { continue };
        match pattern_steps(view, evaluation, on, pattern) {
            Ok(steps) => {
                for (copy, step) in pattern.copies.iter().zip(steps) {
                    poses.insert(*copy, source.then(step));
                }
            }
            Err(refusal) => faults.push(AssemblyFault { at: AnyId::CompPattern(pattern.id), refusal }),
        }
    }
    // the copy of a sub-assembly carries what it holds: each component inside it is placed through the one walk of
    // the parents, the copies standing in their parents where the pattern put them (their authored place is the
    // source's spot)
    let mut moved = BTreeMap::new();
    for copy in view.comp_patterns().iter().flat_map(|pattern| pattern.copies.iter()) {
        let parent = view.component(*copy).and_then(|c| c.parent);
        let parent_world = parent.and_then(|p| qymcad_doc::component_world(&view, p, &qymcad_doc::Authored).ok());
        if let Some(world) = poses.get(copy)
            && let Some(parent_world) = parent_world
        {
            moved.insert(*copy, world.then(parent_world.inverse()));
        }
    }
    let patterned = Patterned { moved: &moved };
    let components = view.components();
    for component in components.store().iter() {
        let carried = moved
            .keys()
            .any(|copy| *copy != component.id && components.within(Nest { inner: component.id, outer: *copy }));
        if carried && let Ok(world) = qymcad_doc::component_world(&view, component.id, &patterned) {
            poses.insert(component.id, world);
        }
    }
    Poses { placed: poses, faults, authored }
}

/// The places in their parents a pattern of components gave its copies; every other component where it was put.
struct Patterned<'p> {
    moved: &'p BTreeMap<Id<ComponentRec>, Placement>,
}

impl qymcad_doc::Placements for Patterned<'_> {
    fn placement_of(&self, component: &ComponentRec) -> Placement {
        self.moved.get(&component.id).copied().unwrap_or(component.placement)
    }
}

/// The world moves of the copies of a pattern of components from its source, in the order of its copies: a grid of
/// up to three rows with the source at its first place, or turns about an axis sharing a whole turn or ending at a
/// partial angle, the rule the circular array of bodies keeps.
fn pattern_steps(
    view: DocView<'_>,
    evaluation: &Evaluation,
    on: &LaidOn<'_>,
    pattern: &CompPatternRec,
) -> Result<Vec<Placement>, qymcad_doc::Refusal> {
    let numbers = PatternNumbers { evaluation, pattern: pattern.id };
    match &pattern.layout {
        CompPatternLayout::Linear(rows) => {
            // a row along a line runs the way that line runs now; a row of its own the way it was given; a row of one
            // instance lays nothing, and the line it names is not read, so a line gone does not stop the others
            let way = |row: &qymcad_doc::CompRow, direction: ArrayDirection| -> Result<Unit3, qymcad_doc::Refusal> {
                match &row.along {
                    Some(along) if numbers.count(direction)? > 1 => {
                        Ok(pattern_line(view, on, pattern, along)?.direction)
                    }
                    Some(_) | None => Ok(row.direction),
                }
            };
            let ways = Ways {
                first: way(&rows.first, ArrayDirection::First)?,
                second: way(&rows.second, ArrayDirection::Second)?,
                third: way(&rows.third, ArrayDirection::Third)?,
            };
            linear_steps(&numbers, &ways)
        }
        CompPatternLayout::Circular { axis, .. } => {
            let line = pattern_line(view, on, pattern, axis)?;
            turns(&numbers, line)
        }
    }
}

/// The numbers of one pattern of components, read from the evaluation.
struct PatternNumbers<'e> {
    evaluation: &'e Evaluation,
    pattern: Id<CompPatternRec>,
}

impl PatternNumbers<'_> {
    /// A number of the pattern; its fault placed at its value.
    fn number(&self, field: CompPatternField) -> Result<f64, qymcad_doc::Refusal> {
        let key = ValueKey::CompPattern(CompPatternValue { pattern: self.pattern, field });
        self.evaluation.number(&key).map_err(|fault| fault.refusal().at(key))
    }

    /// The count of copies along a direction, at least one.
    fn count(&self, direction: ArrayDirection) -> Result<u32, qymcad_doc::Refusal> {
        self.number(CompPatternField::Count(direction)).map(|n| whole(n).max(1))
    }
}

/// The steps of the three rows of a grid.
struct Steps {
    first: Vec3,
    second: Vec3,
    third: Vec3,
}

/// The ways the three rows of a linear pattern run, in the world.
struct Ways {
    first: Unit3,
    second: Unit3,
    third: Unit3,
}

/// The moves of a linear pattern: the steps of its rows along `ways`, then its counts, read in that order.
fn linear_steps(numbers: &PatternNumbers<'_>, ways: &Ways) -> Result<Vec<Placement>, qymcad_doc::Refusal> {
    let along = |way: Unit3, direction: ArrayDirection| -> Result<Vec3, qymcad_doc::Refusal> {
        Ok(way.get() * numbers.number(CompPatternField::Step(direction))?)
    };
    let steps = Steps {
        first: along(ways.first, ArrayDirection::First)?,
        second: along(ways.second, ArrayDirection::Second)?,
        third: along(ways.third, ArrayDirection::Third)?,
    };
    let counts = Counts {
        first: numbers.count(ArrayDirection::First)?,
        second: numbers.count(ArrayDirection::Second)?,
        third: numbers.count(ArrayDirection::Third)?,
    };
    Ok(grid(&steps, &counts))
}

/// Every place of the grid but the source's first one.
fn grid(steps: &Steps, counts: &Counts) -> Vec<Placement> {
    let mut out = Vec::new();
    for l in 0..counts.third {
        for j in 0..counts.second {
            for i in 0..counts.first {
                if i == 0 && j == 0 && l == 0 {
                    continue;
                }
                out.push(Placement::shift(
                    steps.first * f64::from(i) + steps.second * f64::from(j) + steps.third * f64::from(l),
                ));
            }
        }
    }
    out
}

/// The world line a pattern of components reads - the axis a circular one turns about, the line a row of a linear one
/// runs along: given, a datum axis where it stands, an axis of a body, or a line of a sketch.
fn pattern_line(
    view: DocView<'_>,
    on: &LaidOn<'_>,
    pattern: &CompPatternRec,
    axis: &CompPatternAxis,
) -> Result<AxisLine, qymcad_doc::Refusal> {
    Ok(match axis {
        CompPatternAxis::Fixed { origin, direction } => AxisLine { origin: *origin, direction: *direction },
        CompPatternAxis::Datum(datum) => {
            let not_placed = || {
                RebuildRefusal::DatumNotPlaced { datum: AnyId::Axis(*datum) }
                    .at(qymcad_doc::RefusalPlace::Record(AnyId::CompPattern(pattern.id)))
            };
            let Some(DatumPlace::Axis(local)) = on.datums.get(&AnyId::Axis(*datum)).copied() else {
                return Err(not_placed());
            };
            let world = world_by(&view, ItemRef::Record(AnyId::Axis(*datum)), &qymcad_doc::Authored)
                .map_err(|_| not_placed())?;
            local.moved(world)
        }
        CompPatternAxis::Body(axis) => pattern_body_axis(view, on, pattern, axis)?,
        CompPatternAxis::Line(line) => pattern_line_axis(view, on, pattern, *line)?,
    })
}

/// The turns of a circular pattern about `line`: its copies share a whole turn, or step up to a partial angle with
/// the last at its end.
fn turns(numbers: &PatternNumbers<'_>, line: AxisLine) -> Result<Vec<Placement>, qymcad_doc::Refusal> {
    let angle = numbers.number(CompPatternField::Angle)?;
    let copies = numbers.count(ArrayDirection::First)?;
    let whole_turn = (angle.abs() - 360.0).abs() <= WHOLE_TURN || angle.abs() > 360.0;
    let gaps = if whole_turn { copies } else { copies.saturating_sub(1).max(1) };
    let step = angle / f64::from(gaps);
    Ok((1..copies).map(|k| Placement::about_line(line, Angle::degrees(step * f64::from(k)))).collect())
}

/// The instances along each row of a grid.
struct Counts {
    first: u32,
    second: u32,
    third: u32,
}

/// How close to a whole turn the angle of a circular pattern is taken as one, in degrees: its copies then share the
/// turn instead of the last landing on the source. A thousandth of a degree, as for the circular array of bodies.
const WHOLE_TURN: f64 = 1e-3;

/// What the assembly is laid on besides its records: the datums placed, the bodies built and the table of names their
/// references resolve against.
pub(crate) struct LaidOn<'a> {
    pub(crate) datums: &'a BTreeMap<AnyId, DatumPlace>,
    pub(crate) bodies: &'a BTreeMap<BodyKey, BodyDerived>,
    /// The sketches placed, each on its plane in the frame of its part: a line of one is an axis of a pattern.
    pub(crate) sketches: &'a BTreeMap<Id<SketchRec>, SketchDerived>,
    pub(crate) names: &'a NameTable,
    /// The assembly as last solved: the world placements it composed are caught up, not composed again.
    pub(crate) solved: &'a AssemblyDerived,
}

/// The world line of a circular pattern's axis on a line of a sketch: the line laid on its sketch's plane as the
/// sketch was solved ([`crate::sketch::line_axis`]), in the frame of the sketch's part, and carried into the world by
/// where that part stands, so the pattern follows the line when it is dragged or the sketch is moved.
fn pattern_line_axis(
    view: DocView<'_>,
    on: &LaidOn<'_>,
    pattern: &CompPatternRec,
    line: Id<EntityRec>,
) -> Result<AxisLine, qymcad_doc::Refusal> {
    let place = qymcad_doc::RefusalPlace::Record(AnyId::CompPattern(pattern.id));
    let sketch = view.sketch_of(AnyId::Entity(line)).ok_or_else(|| crate::ctx::gone(AnyId::Entity(line)))?;
    let held = view.sketch(sketch).ok_or_else(|| crate::ctx::gone(AnyId::Sketch(sketch)))?;
    let derived =
        on.sketches.get(&sketch).ok_or_else(|| RebuildRefusal::SketchNotPlaced { sketch }.at(place.clone()))?;
    let reader = AnyId::CompPattern(pattern.id);
    let local = crate::sketch::line_axis(derived.settled.built_from(held), derived.frame, line, reader)?;
    let world = world_by(&view, ItemRef::Record(AnyId::Sketch(sketch)), &qymcad_doc::Authored)
        .map_err(|_| RebuildRefusal::SketchNotPlaced { sketch }.at(place))?;
    Ok(local.moved(world))
}

/// The world line of a circular pattern's axis taken off a body: read on the body as built by the one reading of a
/// body axis ([`crate::axis::read_axis`]), in the frame of the body's part, and carried into the world by where the
/// part stands, so the pattern follows the edge or the face it was picked on.
fn pattern_body_axis(
    view: DocView<'_>,
    on: &LaidOn<'_>,
    pattern: &CompPatternRec,
    axis: &AxisOnBody,
) -> Result<AxisLine, qymcad_doc::Refusal> {
    let place = qymcad_doc::RefusalPlace::Record(AnyId::CompPattern(pattern.id));
    let key = BodyKey::from(axis.body);
    let derived =
        on.bodies.get(&key).ok_or_else(|| RebuildRefusal::InputNotBuilt { maker: axis.body.node }.at(place.clone()))?;
    let read =
        read_axis(&OnBody { derived, names: on.names, witnessing: None }, &axis.axis).map_err(|miss| match miss {
            AxisMiss::Lost(fault) => RebuildRefusal::Reference(fault).at(place.clone()),
            AxisMiss::FaceNotRound => RebuildRefusal::FaceNotRound.at(place.clone()),
            AxisMiss::PointsMeet => RebuildRefusal::AxisPointsMeet.at(place.clone()),
        })?;
    let world = world_by(&view, derived.placed_by(), &qymcad_doc::Authored)
        .map_err(|_| RebuildRefusal::InputNotBuilt { maker: axis.body.node }.at(place.clone()))?;
    Ok(read.line.moved(world))
}

/// The problem and what could not go into it.
pub(crate) struct Problem {
    pub(crate) asm: AsmProblem,
    pub(crate) faults: Vec<AssemblyFault>,
    joints: BTreeMap<MateKey, Id<JointRec>>,
    /// The world placements where the person put the components, as the problem read them.
    authored: WorldPoses,
}

/// Whether `component` is grounded inside a sub-assembly: fixed in its parent, not in the world, as the released
/// program held it (grounded means fixed within its own assembly) and as a part grounded in a sub-assembly of Fusion
/// moves with it. The first joint made inside a sub-assembly grounds one of its children.
fn grounded_in_sub(component: &ComponentRec, root: Id<ComponentRec>) -> bool {
    component.grounding == Grounding::Grounded && component.parent.is_some_and(|parent| parent != root)
}

/// The assembly problem of a revision, its anchors and tangent surfaces as the rebuild placed them.
fn problem(
    view: DocView<'_>,
    evaluation: &Evaluation,
    anchors: &BTreeMap<Id<qymcad_doc::ConnectorRec>, Placement>,
    tangents: &BTreeMap<Id<MateRec>, TangentPlaces>,
    on: &LaidOn<'_>,
) -> Problem {
    let Poses { placed: poses, faults: placed_faults, authored } = world_poses(view, evaluation, on);
    let copies: Vec<Id<ComponentRec>> = view.comp_patterns().iter().flat_map(|p| p.copies.iter().copied()).collect();
    let bodies = solver_bodies(view, &poses, &copies);
    let mut laid = Laid { mates: Vec::new(), widths: Vec::new(), faults: placed_faults, joints: BTreeMap::new() };
    let places = MatePlaces { anchors, tangents, poses: &poses };
    lay_joints(view, evaluation, &places, &mut laid);
    lay_mates(view, &places, &mut laid);
    hold_grounded_in_sub(view, &poses, &mut laid);
    let relations = relations(view, evaluation, &mut laid.faults);
    let Laid { mates, widths, faults, joints } = laid;
    Problem { asm: AsmProblem { bodies, mates, widths, relations }, faults, joints, authored }
}

/// What the joints and the mates of the assembly lay for the solver, and the faults met on the way.
struct Laid {
    mates: Vec<Mate>,
    widths: Vec<WidthMate>,
    faults: Vec<AssemblyFault>,
    joints: BTreeMap<MateKey, Id<JointRec>>,
}

/// The bodies of the solver: every component but the root at its pose, grounded where it is grounded in the world or
/// a copy of a pattern.
fn solver_bodies(
    view: DocView<'_>,
    poses: &BTreeMap<Id<ComponentRec>, Placement>,
    copies: &[Id<ComponentRec>],
) -> Vec<AsmBody> {
    let root = view.root();
    view.components()
        .store()
        .iter()
        .filter(|c| c.id != root)
        .filter_map(|c| {
            let pose = poses.get(&c.id).copied()?;
            let anchoring =
                if (c.grounding == Grounding::Grounded && !grounded_in_sub(c, root)) || copies.contains(&c.id) {
                    Anchoring::Grounded
                } else {
                    Anchoring::Free
                };
            Some(AsmBody { key: solver_body(c.id), pose, anchoring })
        })
        .collect()
}

/// The mates of the joints; a joint that cannot be laid is a fault of it.
fn lay_joints(view: DocView<'_>, evaluation: &Evaluation, places: &MatePlaces<'_>, laid: &mut Laid) {
    for joint in view.joints().iter() {
        match joint_mate(view, evaluation, places.anchors, places.poses, joint) {
            Ok(JointLaid { mate, unread }) => {
                laid.faults
                    .extend(unread.into_iter().map(|refusal| AssemblyFault { at: AnyId::Joint(joint.id), refusal }));
                laid.joints.insert(mate.key, joint.id);
                laid.mates.push(mate);
            }
            Err(refusal) => laid.faults.push(AssemblyFault { at: AnyId::Joint(joint.id), refusal }),
        }
    }
}

/// The mates and widths of the mate records; one that cannot be laid is a fault of it.
fn lay_mates(view: DocView<'_>, places: &MatePlaces<'_>, laid: &mut Laid) {
    for mate in view.mates().iter() {
        match mate_mates(places, view, mate) {
            Ok(SolverMates::Joints(mut more)) => laid.mates.append(&mut more),
            Ok(SolverMates::Width(width)) => laid.widths.push(*width),
            Err(refusal) => laid.faults.push(AssemblyFault { at: AnyId::Mate(mate.id), refusal }),
        }
    }
}

/// Every component grounded inside a sub-assembly that a joint or a mate touches, held rigid to its parent.
fn hold_grounded_in_sub(view: DocView<'_>, poses: &BTreeMap<Id<ComponentRec>, Placement>, laid: &mut Laid) {
    let root = view.root();
    // A COMPONENT GROUNDED INSIDE A SUB-ASSEMBLY IS HELD RIGID TO ITS PARENT, so a joint on it moves the sub-assembly
    // with it. Held fixed in the world instead, a machine nested three deep (the beam grounded in its assembly, the
    // carriage in its own) put two grounded bodies on each slider, the one group of the machine did not hold, and the
    // solve gave no reading and left the head where it was authored whatever its drive. Only a component a joint or a
    // mate touches is held: one nothing touches is carried by its parent the same either way.
    let touched: BTreeSet<SolverBody> = laid
        .mates
        .iter()
        .flat_map(|m| [m.first.body, m.second.body])
        .chain(laid.widths.iter().flat_map(|w| [w.first_wall.body, w.second_wall.body, w.tab.body]))
        .collect();
    for c in view.components().store().iter().filter(|c| grounded_in_sub(c, root)) {
        let Some(parent) = c.parent else { continue };
        let (Some(world), Some(parent_world)) = (poses.get(&c.id), poses.get(&parent)) else { continue };
        if !touched.contains(&solver_body(c.id)) {
            continue;
        }
        laid.mates.push(Mate {
            key: grounding_key(c.id),
            kind: JointKind::Rigid,
            first: Anchor {
                body: solver_body(parent),
                local: world.then(parent_world.inverse()),
                roll: RollKnowledge::Known,
            },
            second: Anchor { body: solver_body(c.id), local: Placement::IDENTITY, roll: RollKnowledge::Known },
            side: Side::AsIs,
            drive: Drive::default(),
            limits: Limits::default(),
        });
    }
}

/// The relations between slots of joints; a loose one is a fault of it.
fn relations(view: DocView<'_>, evaluation: &Evaluation, faults: &mut Vec<AssemblyFault>) -> Vec<Relation> {
    let mut relations = Vec::new();
    for r in view.relations().iter() {
        // a relation whose first joint is gone or has no such slot is as loose as one the solver refuses, and said so
        let motion = view
            .joint(r.first.joint)
            .and_then(|first| solver_kind(first.kind, first.slide).slot(slot_index(r.first.slot)));
        let Some(motion) = motion.map(|slot| slot.motion) else {
            faults.push(refused(AnyId::Relation(r.id), AsmRefusal::LooseRelation { relation: relation_key(r.id) }));
            continue;
        };
        let key = ValueKey::Relation(r.id);
        let ratio = match evaluation.number(&key) {
            Ok(ratio) => ratio,
            Err(fault) => {
                faults.push(AssemblyFault { at: AnyId::Relation(r.id), refusal: fault.refusal().at(key) });
                continue;
            }
        };
        let sense = match r.sense {
            RelationSense::Same => 1.0,
            RelationSense::Reversed => -1.0,
        };
        relations.push(Relation {
            key: relation_key(r.id),
            driver: SlotRef { mate: joint_key(r.first.joint), slot: slot_index(r.first.slot) },
            driven: SlotRef { mate: joint_key(r.second.joint), slot: slot_index(r.second.slot) },
            ratio: ratio * sense,
            // captured from the readings (`phase_of`), so in their units: radians for a turn
            phase: Amount::of(motion, r.phase, TurnUnit::Radians),
        });
    }
    relations
}

/// The world frame of a connector: its owner's world placement after its frame in the owner.
fn anchor_of(
    anchors: &BTreeMap<Id<qymcad_doc::ConnectorRec>, Placement>,
    view: DocView<'_>,
    connector: Id<qymcad_doc::ConnectorRec>,
) -> Result<Anchor, qymcad_doc::Refusal> {
    let not_placed = || {
        RebuildRefusal::AnchorNotPlaced { connector }.at(qymcad_doc::RefusalPlace::Record(AnyId::Connector(connector)))
    };
    let record = view.connector(connector).ok_or_else(not_placed)?;
    let local = anchors.get(&connector).copied().ok_or_else(not_placed)?;
    // the frame of every anchor is known about its main axis: a second axis worked out from a face or an edge is laid by
    // one rule in the coordinates of the part (`anchors::anchor_frame`: `Frame3::from_normal` at no turn), a vertex
    // takes the axes of its part, the same at every rebuild; a rigid joint on face centres leaves 0 freedoms, the
    // released count, though the released X axis came from the face's own geometry (its long side)
    Ok(Anchor { body: solver_body(record.owner), local, roll: RollKnowledge::Known })
}

/// The solver's mate of one joint.
fn joint_mate(
    view: DocView<'_>,
    evaluation: &Evaluation,
    anchors: &BTreeMap<Id<qymcad_doc::ConnectorRec>, Placement>,
    poses: &BTreeMap<Id<ComponentRec>, Placement>,
    joint: &JointRec,
) -> Result<JointLaid, qymcad_doc::Refusal> {
    let mut first = anchor_of(anchors, view, joint.first)?;
    let second = anchor_of(anchors, view, joint.second)?;
    // an end on a part a joint moves inside the end's owner travels with that part and is never solved: the click of
    // such an end is refused, and a joint whose end came to stand there later is left out and named the same
    for end in [joint.first, joint.second] {
        if let Some(record) = view.connector(end) {
            qymcad_ops::on_still_geometry(view, record.owner, &record.anchor)?;
        }
    }
    let kind = solver_kind(joint.kind, joint.slide);
    if let qymcad_doc::JointHold::AsBuilt { relative } = joint.hold {
        first.local = relative.then(first.local);
    }
    // a drive or a limit that does not read is left out of the solve - the joint still holds its connectors - and said
    let not_read: RefCell<Vec<qymcad_doc::Refusal>> = RefCell::new(Vec::new());
    // a drive only where the kind holds a value, a limit only on a freedom: what a kind change left stored on a slot
    // of the old kind does not act
    let slot = |index: SlotIndex, role: SlotRole| -> Option<Amount> {
        let motion = kind.slot(index)?.motion;
        let key = ValueKey::Joint(JointValue { joint: joint.id, slot: joint_slot(index), role });
        let value = joint.slots.get(joint_slot(index));
        let set = match role {
            SlotRole::Drive => value.drive.is_some(),
            SlotRole::LimitMin => value.limits.min.is_some(),
            SlotRole::LimitMax => value.limits.max.is_some(),
        } && slot_takes(joint.kind, joint_slot(index), role);
        if !set {
            return None;
        }
        match evaluation.number(&key) {
            Ok(number) => Some(Amount::of(motion, number, TurnUnit::Degrees)),
            Err(fault) => {
                not_read.borrow_mut().push(fault.refusal().at(key));
                None
            }
        }
    };
    let bounds =
        |index: SlotIndex| Bounds { low: slot(index, SlotRole::LimitMin), high: slot(index, SlotRole::LimitMax) };
    let drive = Drive {
        first: slot(SlotIndex::First, SlotRole::Drive),
        second: slot(SlotIndex::Second, SlotRole::Drive),
        third: slot(SlotIndex::Third, SlotRole::Drive),
    };
    let limits =
        Limits { first: bounds(SlotIndex::First), second: bounds(SlotIndex::Second), third: bounds(SlotIndex::Third) };
    let world = |anchor: &Anchor| {
        let owner = poses.iter().find(|(id, _)| id.raw() == anchor.body.raw).map_or(Placement::IDENTITY, |(_, p)| *p);
        anchor.local.then(owner)
    };
    let nearest = qymcad_solver::assembly::nearest_side(qymcad_solver::assembly::WorldFrames {
        first: world(&first),
        second: world(&second),
    });
    let mate =
        Mate { key: joint_key(joint.id), kind, first, second, side: side_of(joint.side, nearest), drive, limits };
    Ok(JointLaid { mate, unread: not_read.into_inner() })
}

/// A joint laid for the solver, and the values of its slots that did not read: the joint holds without them, each
/// said beside it.
struct JointLaid {
    mate: Mate,
    unread: Vec<qymcad_doc::Refusal>,
}

/// Where the pass placed what a mate record rests on: the connector frames, the tangent surfaces and the components.
struct MatePlaces<'p> {
    anchors: &'p BTreeMap<Id<qymcad_doc::ConnectorRec>, Placement>,
    tangents: &'p BTreeMap<Id<MateRec>, TangentPlaces>,
    poses: &'p BTreeMap<Id<ComponentRec>, Placement>,
}

/// What a mate record becomes in the solver's problem.
enum SolverMates {
    /// Joints between pairs of frames: a group's rigid holds, a tangent mate's tangency.
    Joints(Vec<Mate>),
    /// The solver's own width mate.
    Width(Box<WidthMate>),
}

/// The solver's mates of one mate record: a group holds its members as they stand, a tangent mate lays its surfaces
/// on each other, a width mate centres its tab between the frames of its two walls (a connector not placed is
/// reported, as for a joint).
fn mate_mates(places: &MatePlaces<'_>, view: DocView<'_>, mate: &MateRec) -> Result<SolverMates, qymcad_doc::Refusal> {
    let MatePlaces { anchors, tangents, poses } = *places;
    let refused =
        || RebuildRefusal::MateNotSolvable { mate: mate.id }.at(qymcad_doc::RefusalPlace::Record(AnyId::Mate(mate.id)));
    match &mate.kind {
        MateKind::Group { members } => {
            let Some((first, rest)) = members.split_first() else { return Ok(SolverMates::Joints(Vec::new())) };
            let first_world = poses.get(first).copied().ok_or_else(refused)?;
            let mut out = Vec::new();
            for (index, member) in rest.iter().enumerate() {
                let world = poses.get(member).copied().ok_or_else(refused)?;
                let relative = world.then(first_world.inverse());
                out.push(Mate {
                    key: hold_key(mate.id, index),
                    kind: JointKind::Rigid,
                    first: Anchor { body: solver_body(*first), local: relative, roll: RollKnowledge::Known },
                    second: Anchor {
                        body: solver_body(*member),
                        local: Placement::IDENTITY,
                        roll: RollKnowledge::Known,
                    },
                    side: Side::AsIs,
                    drive: Drive::default(),
                    limits: Limits::default(),
                });
            }
            Ok(SolverMates::Joints(out))
        }
        MateKind::Tangent(t) => {
            let places = tangents.get(&mate.id).ok_or_else(refused)?;
            let world = |owner: &Id<ComponentRec>, local: Placement| poses.get(owner).map(|pose| local.then(*pose));
            let now = SurfacesNow {
                first: world(&t.first.owner, places.first.local).ok_or_else(refused)?,
                second: world(&t.second.owner, places.second.local).ok_or_else(refused)?,
            };
            let contact = contact_of(places, now).ok_or_else(refused)?;
            let picked_first =
                Anchor { body: solver_body(t.first.owner), local: places.first.local, roll: RollKnowledge::Unknown };
            let picked_second =
                Anchor { body: solver_body(t.second.owner), local: places.second.local, roll: RollKnowledge::Unknown };
            let first = match contact.order {
                Order::AsGiven => picked_first,
                Order::Swapped => picked_second,
            };
            let second = match contact.order {
                Order::AsGiven => picked_second,
                Order::Swapped => picked_first,
            };
            Ok(SolverMates::Joints(vec![Mate {
                key: mate_key(mate.id),
                kind: JointKind::Tangent(Tangency { contact: contact.contact, distance: contact.distance }),
                first,
                second,
                side: contact.side,
                drive: Drive::default(),
                limits: Limits::default(),
            }]))
        }
        MateKind::Width(walls) => Ok(SolverMates::Width(Box::new(WidthMate {
            key: mate_key(mate.id),
            first_wall: anchor_of(anchors, view, walls.first_wall)?,
            second_wall: anchor_of(anchors, view, walls.second_wall)?,
            tab: anchor_of(anchors, view, walls.tab)?,
        }))),
    }
}
