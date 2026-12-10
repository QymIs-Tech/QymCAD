//! The contacts of the mates of an assembly and the problem of its poses: the surfaces in touch now, the plane a part
//! lies on, the pull of a part dragged, and the places refused.

use super::{
    AnyId, AsmProblem, AsmRefusal, AsmRequest, AsmResult, AssemblyDerived, AssemblyFault, BTreeMap, BTreeSet,
    ComponentRec, Contact, Derived, DocView, Evaluation, HOLD_STEP, Id, LaidOn, Length, MateRec, PlacedComponent,
    Placement, Point3, Problem, Side, SlotOf, SolverPull, Solving, TangentPlaces, ThreadBudget, Unit3, WorldAsk,
    WorldPoses, Written, joint_key, joint_slot, problem, reading_of, relation_key, solve_written, solver_body, tol,
};

/// Which surface of a tangent mate the solver takes first: the plane of a round surface laid on a plane (its Z the
/// normal the radius is measured along), else the surface picked first.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Order {
    /// The surface picked first is the solver's first.
    AsGiven,
    /// The surface picked second is: the two are swapped.
    Swapped,
}

/// The two surfaces of a tangent mate in the world, as the parts stand before the solve.
#[derive(Clone, Copy)]
pub(super) struct SurfacesNow {
    pub(super) first: Placement,
    pub(super) second: Placement,
}

/// The contact of a tangent mate's two surfaces, the distance it holds, which surface the solver takes first and how
/// it lays the first on the second.
pub(super) struct ContactOf {
    pub(super) contact: Contact,
    pub(super) distance: Length,
    pub(super) order: Order,
    pub(super) side: Side,
}

/// The contact of two surfaces as the parts stand, the side kept: two round surfaces touch outside (the sum of the
/// radii) or one inside the other (their difference), whichever is nearer to how far apart they stand, so a shaft in a
/// bushing stays in it; two cylinders whose axes run against each other are laid with the first turned half about its
/// X, so neither is turned over; a sphere or a cylinder stands on the side of the plane its centre or its axis is on, so
/// a ball or a shaft under a plate stays under it. The released program kept the side of a sphere only and laid a
/// cylinder at its radius along the plane's normal: a shaft under a plate was moved above it.
pub(super) fn contact_of(places: &TangentPlaces, now: SurfacesNow) -> Option<ContactOf> {
    use qymcad_kernel_port::SurfaceKind as K;
    let a = places.first;
    let b = places.second;
    let nearer = |apart: f64| {
        let outside = a.radius.mm + b.radius.mm;
        let inside = (a.radius.mm - b.radius.mm).abs();
        Length::mm(if (apart - inside).abs() < (apart - outside).abs() { inside } else { outside })
    };
    let laid = |contact: Contact, distance: Length, order: Order| {
        Some(ContactOf { contact, distance, order, side: Side::AsIs })
    };
    match a.kind {
        K::Cylinder => match b.kind {
            K::Plane => laid(
                Contact::CylinderOnPlane,
                over(OnPlane { plane: now.second, round: now.first }, a.radius),
                Order::Swapped,
            ),
            K::Cylinder => {
                let first = now.first.direction(Unit3::Z.get());
                let second = now.second.direction(Unit3::Z.get());
                let gap = now.second.shift - now.first.shift;
                let apart = (gap - first * first.dot(gap)).length();
                let side = if first.dot(second) < 0.0 { Side::MainReversed } else { Side::AsIs };
                Some(ContactOf {
                    contact: Contact::CylinderOnCylinder,
                    distance: nearer(apart),
                    order: Order::AsGiven,
                    side,
                })
            }
            K::Cone | K::Sphere | K::Torus | K::Free => None,
        },
        K::Sphere => match b.kind {
            K::Plane => laid(
                Contact::SphereOnPlane,
                over(OnPlane { plane: now.second, round: now.first }, a.radius),
                Order::Swapped,
            ),
            K::Sphere => {
                laid(Contact::SphereOnSphere, nearer((now.second.shift - now.first.shift).length()), Order::AsGiven)
            }
            K::Cylinder | K::Cone | K::Torus | K::Free => None,
        },
        K::Plane => match b.kind {
            K::Cylinder => laid(
                Contact::CylinderOnPlane,
                over(OnPlane { plane: now.first, round: now.second }, b.radius),
                Order::AsGiven,
            ),
            K::Sphere => laid(
                Contact::SphereOnPlane,
                over(OnPlane { plane: now.first, round: now.second }, b.radius),
                Order::AsGiven,
            ),
            K::Plane | K::Cone | K::Torus | K::Free => None,
        },
        K::Cone | K::Torus | K::Free => None,
    }
}

/// A round surface standing on a plane: the plane's frame and the frame of the sphere's centre or the cylinder's axis.
#[derive(Clone, Copy)]
struct OnPlane {
    plane: Placement,
    round: Placement,
}

/// The radius of a sphere or a cylinder over a plane, signed by the side of the plane its centre or its axis stands on
/// (the origin of its frame): below the plane's normal it is held below.
fn over(on: OnPlane, radius: Length) -> Length {
    let OnPlane { plane, round } = on;
    if plane.direction(Unit3::Z.get()).dot(round.shift - plane.shift) < 0.0 { Length::mm(-radius.mm) } else { radius }
}

/// THE ASSEMBLY PROBLEM of the revision `view` shows, with its values `evaluation`, its connectors placed on the
/// bodies of `derived`: what the rebuild hands the solver after every run, and what a drag of a component asks it.
///
/// Every joint enters whatever its [`qymcad_doc::JointScope`]: the scope says from which assembly a joint is seen and
/// driven, not whether it holds. A joint of a nested assembly, raised to the root or not, holds its parts in every
/// context; which joint a drag from a context leads is the asker's choice of [`qymcad_solver::assembly::Pull`].
#[must_use]
pub fn asm_problem(view: &DocView<'_>, evaluation: &Evaluation, derived: &Derived) -> AsmProblem {
    let solved = derived.assembly();
    let on = LaidOn {
        datums: derived.datums(),
        bodies: derived.bodies(),
        sketches: derived.sketches(),
        names: derived.names(),
        solved,
    };
    problem(*view, evaluation, &solved.anchors, &solved.tangents, &on).asm
}

/// A component grabbed at a point and led toward the pointer, in the world.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PullOf {
    /// The component the solver moves.
    pub component: Id<ComponentRec>,
    /// The point grabbed, in the world, where the drag began.
    pub grip: Point3,
    /// Where the pointer is now, in the world.
    pub to: Point3,
}

/// What a pull reads: the revision, its values, its derived data and the thread budget the solve spreads over.
#[derive(Clone, Copy)]
pub struct PullOn<'a> {
    /// The revision.
    pub view: DocView<'a>,
    /// Its values.
    pub evaluation: &'a Evaluation,
    /// Its derived data: the bodies the connectors stand on, the last solve.
    pub derived: &'a Derived,
    /// The one thread budget.
    pub threads: &'a ThreadBudget,
}

/// THE POSES OF A PULL: the assembly problem of the revision ([`asm_problem`]) solved with the grabbed point led toward
/// the pointer along the freedoms the joints leave (a request of the solver, never a constraint row), so a mechanism
/// follows as a chain and no joint is broken by a drag. Every component the pull moves from where the last solve put
/// it, at its new place in its parent: what the end of the drag writes ([`qymcad_ops::AssemblyOp::Pull`]). `None` when
/// the component stands nowhere the last solve knows.
#[must_use]
pub fn pull_poses(on: PullOn<'_>, pull: PullOf) -> Option<Vec<PlacedComponent>> {
    let world = qymcad_doc::component_world(&on.view, pull.component, on.derived.assembly()).ok()?;
    let asm = asm_problem(&on.view, on.evaluation, on.derived);
    let request = SolverPull { body: solver_body(pull.component), grip: world.inverse().point(pull.grip), to: pull.to };
    let solving = Solving { view: on.view, authored: &on.derived.assembly().authored };
    let written = solve_written(solving, asm, &AsmRequest { pull: Some(request), threads: on.threads });
    let before = &on.derived.assembly().poses;
    let moved = written
        .local
        .into_iter()
        .filter(|(component, now)| before.get(component).is_none_or(|was| !was.same_as(*now, tol::SAME_POINT)))
        .map(|(component, placement)| PlacedComponent { component, placement })
        .collect();
    Some(moved)
}

/// The anchors and tangent surfaces of an assembly, as the pass placed them.
pub(crate) struct Placed {
    pub(crate) anchors: BTreeMap<Id<qymcad_doc::ConnectorRec>, Placement>,
    pub(crate) tangents: BTreeMap<Id<MateRec>, TangentPlaces>,
    pub(crate) faults: Vec<AssemblyFault>,
}

/// The fault of `at`, which the solver could not take for `refusal`, in the solver's own words.
pub(super) fn refused(at: AnyId, refusal: AsmRefusal) -> AssemblyFault {
    AssemblyFault {
        at,
        refusal: qymcad_doc::Refusal {
            cause: qymcad_doc::RefusalCode::Said(qymcad_phrase::Notice::of(&refusal)),
            at: qymcad_doc::RefusalPlace::Record(at),
        },
    }
}

/// The record the solver could not take: the joint, the relation or the mate a key of the problem stands for (a mate
/// by any of its holds, [`hold_key`]), or the component of a body.
fn refused_record(view: DocView<'_>, refusal: AsmRefusal) -> Option<AnyId> {
    let key = match refusal {
        AsmRefusal::UnknownBody { mate, .. } | AsmRefusal::OneBody { mate } | AsmRefusal::NotOfSlot { mate, .. } => {
            mate
        }
        AsmRefusal::LooseRelation { relation } => relation,
        AsmRefusal::DuplicateBody { body } => {
            let root = view.root();
            return view
                .components()
                .store()
                .iter()
                .find(|c| c.id != root && solver_body(c.id) == body)
                .map(|c| AnyId::Component(c.id));
        }
    };
    let joint = view.joints().iter().find(|j| joint_key(j.id) == key).map(|j| AnyId::Joint(j.id));
    let relation = || view.relations().iter().find(|r| relation_key(r.id) == key).map(|r| AnyId::Relation(r.id));
    let mate = || view.mates().iter().find(|m| key.raw % HOLD_STEP == m.id.raw()).map(|m| AnyId::Mate(m.id));
    joint.or_else(relation).or_else(mate)
}

/// Solves the assembly of a revision: the placement of every component in its parent and the reading of every slot.
pub(crate) fn solve_assembly(
    view: DocView<'_>,
    evaluation: &Evaluation,
    placed: Placed,
    on: &LaidOn<'_>,
    threads: &ThreadBudget,
) -> AssemblyDerived {
    let Problem { asm, mut faults, joints, authored } =
        problem(view, evaluation, &placed.anchors, &placed.tangents, on);
    faults.extend(placed.faults);
    // the side each joint is laid on, an undecided one as the nearest taken here: what a tool shows as in effect
    let sides = asm
        .mates
        .iter()
        .filter_map(|mate| Some((*joints.get(&mate.key)?, qymcad_ops::side_choice(mate.side))))
        .collect();
    let solving = Solving { view, authored: &authored };
    let Written { local, solution } = solve_written(solving, asm, &AsmRequest { pull: None, threads });
    // WHAT THE SOLVER COULD NOT TAKE IS SAID beside its record, as the rebuild says what it could not translate: a
    // joint on one component, a value of a slot its kind does not have, a relation to a slot no joint solves. Left
    // unsaid, such a joint stood as holding while the solver had left it out.
    faults.extend(solution.refusals().iter().filter_map(|refusal| {
        let at = refused_record(view, *refusal)?;
        Some(refused(at, *refusal))
    }));
    let readings = match solution.result() {
        AsmResult::Held { readings, .. } | AsmResult::Partly { readings, .. } => readings.to_vec(),
    };
    let readings = readings
        .iter()
        .filter_map(|r| {
            joints
                .get(&r.slot.mate)
                .map(|joint| (SlotOf { joint: *joint, slot: joint_slot(r.slot.slot) }, reading_of(r.value)))
        })
        .collect();
    let mut solved = AssemblyDerived {
        poses: local,
        readings,
        groups: solution.groups().to_vec(),
        anchors: placed.anchors,
        tangents: placed.tangents,
        sides,
        faults,
        authored,
        worlds: WorldPoses::default(),
    };
    solved.worlds = solved.worlds_from(view, on.solved);
    solved
}

impl AssemblyDerived {
    /// THE WORLD PLACEMENTS THIS SOLVE PUTS THE COMPONENTS AT in `view`, caught up from those of `before`, the
    /// assembly last solved: the components this solve placed otherwise than `before` did are composed again with
    /// everything they hold.
    fn worlds_from(&self, view: DocView<'_>, before: &AssemblyDerived) -> WorldPoses {
        let differs = |id: &Id<ComponentRec>| self.poses.get(id) != before.poses.get(id);
        let moved: BTreeSet<Id<ComponentRec>> =
            self.poses.keys().chain(before.poses.keys()).filter(|id| differs(id)).copied().collect();
        WorldPoses::caught_up(&before.worlds, WorldAsk { view, placements: self, moved: &moved })
    }
}
