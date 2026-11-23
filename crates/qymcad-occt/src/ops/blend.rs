//! FILLETS AND CHAMFERS: which edges (the sharp ones of those asked, in the order of their picks), at what size
//! (stepped back at the limiting case after its exact construction), and, a fillet whose edges do not take together,
//! which edge refuses and what radius it does take - the rest rounded, the ones left out said in yellow rather than a
//! wholly red node. The outcome of every blend is kept by the factory's memo under its exact input: a refusal at once,
//! a body as the door cleaned it.

use std::collections::HashSet;

use qymcad_kernel_port::{
    ChainReach, ChamferAsk, ChamferCorner, ChamferSize, EdgeChoice, EdgeRadius, EdgeScope, EdgeTakes, FilletAsk,
    FilletCorner, FilletEdgeIssue, FilletRadius, FilletSection, Junction, LandingNote, NameId, Named, PickedBy,
    RadiusAt, ReferenceFace, RefusalReason, RoleSources,
};
use qymcad_math::{Length, Relative};

use super::{CRACK, Made, OpCx, SizeTaken};
use crate::bridge::{
    self, Alone, AloneReach, AloneTry, BlendSize, Blended, ChamferLegs, Context, FilletForm, FilletSize, LimitCorners,
    Refused, Room, Shape,
};
use crate::door::size::{Against, Attempted, Sized, attempt, steps_within};
use crate::memo::{Asked, Group, MemoKey, SharedMemo};

/// The shares of the end edge a rounding the kernel did not build is tried run out over, the shorter first: on a cone
/// rounded into its apex a run-out over a quarter of the edge was not built, over half and over the whole of it was.
const RUN_OUT_OVER: &[f64] = &[0.5, 1.0];

/// How many halvings the largest radius an edge refused takes alone is found to: the radius asked over 2^7, under 1 %
/// of it. Measured on ten bodies, eight builds found it to 1e-2 and twelve to 1e-3, 18 to 175 ms all told.
const HALVINGS: u32 = 7;

/// The edges a blend takes and what it passed over.
struct Chosen {
    /// The sharp edges on the body, in the order of their picks.
    edges: Vec<NameId>,
    /// The edges asked the body does not have.
    lost: Vec<NameId>,
    /// How many edges were asked.
    asked: usize,
    /// How many smooth junctions were passed over.
    smooth: u32,
    /// Every edge of the body, or the edges asked.
    scope: EdgeScope,
    /// Whether two of the edges share a vertex.
    meeting: Meeting,
}

/// Whether two of the edges of a blend share a vertex: a corner its bevels can be mitred at.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Meeting {
    /// No two share a vertex.
    Apart,
    /// Two or more meet at a vertex.
    AtCorner,
}

/// Whether two of `edges` share a vertex in `listing`.
fn meeting_of(listing: &bridge::EdgeList, edges: &[NameId]) -> Meeting {
    let mut seen = HashSet::new();
    for row in listing.edges.iter().filter(|e| e.label.name().is_some_and(|n| edges.contains(&n))) {
        // a closed edge starts and ends at one vertex: it meets there once
        let ends = [row.start_vertex, row.end_vertex.filter(|end| row.start_vertex != Some(*end))];
        for vertex in ends.into_iter().flatten() {
            if !seen.insert(vertex) {
                return Meeting::AtCorner;
            }
        }
    }
    Meeting::Apart
}

/// How a pick found an edge and where it stands in the pick: the order of the picks.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct PickRank {
    /// How it was found: by its name before by a translation.
    by: PickedBy,
    /// Its place in the pick.
    place: u16,
}

/// The order of an edge among the picks: the pick holding it by its name before one translated onto it, then the
/// lower place; an edge no pick holds after them. A corner patch where blended edges meet is claimed by the first of
/// them (measured on the filter of the examples: in the order they came, a translation moved "corner after pick 4"
/// to "corner after pick 30").
fn pick_rank(sources: &RoleSources, edge: NameId) -> Option<PickRank> {
    match sources {
        RoleSources::Blend { picked } => {
            picked.iter().filter(|p| p.live == edge).map(|p| PickRank { by: p.by, place: p.place }).min()
        }
        RoleSources::NodeOnly | RoleSources::Profile { .. } | RoleSources::Image { .. } => None,
    }
}

/// The edges of `choice` a blend of `source` takes. Smooth edges (the tangent junctions of earlier blends) have
/// nothing left to round and are passed over; an edge the body does not have is not handed to OCCT, and said.
fn choose(ocx: &OpCx<'_>, source: &Shape, choice: &EdgeChoice) -> Result<Chosen, Refused> {
    let step = "blend/edges";
    let listing = bridge::edges(ocx.cx, source)?;
    if listing.edges.is_empty() {
        return Err(Refused::of(RefusalReason::BodyHasNoEdges, step));
    }
    let named = |junction: Junction| -> Vec<NameId> {
        listing.edges.iter().filter(|e| e.junction == junction).filter_map(|e| e.label.name()).collect()
    };
    let smooth: HashSet<NameId> = named(Junction::Smooth).into_iter().collect();
    let smooth_count = qymcad_value::count32(smooth.len());
    match choice {
        EdgeChoice::Every => {
            let mut sharp = named(Junction::Sharp);
            sharp.dedup();
            if sharp.is_empty() {
                return Err(Refused::of(RefusalReason::AllEdgesSmooth, step));
            }
            let asked = sharp.len();
            let meeting = meeting_of(&listing, &sharp);
            Ok(Chosen {
                edges: sharp,
                lost: Vec::new(),
                asked,
                smooth: smooth_count,
                scope: EdgeScope::EveryEdge,
                meeting,
            })
        }
        EdgeChoice::Named { edges } => {
            if edges.is_empty() {
                return Err(Refused::of(RefusalReason::NothingNamed { what: Named::Edges }, step));
            }
            let on_body: HashSet<NameId> = listing.edges.iter().filter_map(|e| e.label.name()).collect();
            let lost: Vec<NameId> = edges.iter().copied().filter(|e| !on_body.contains(e)).collect();
            if lost.len() == edges.len() {
                let held = qymcad_value::count32(on_body.len());
                return Err(Refused::of(RefusalReason::EdgesNotFound { lost, held }, step));
            }
            let mut kept: Vec<NameId> = Vec::new();
            for e in edges {
                if on_body.contains(e) && !smooth.contains(e) && !kept.contains(e) {
                    kept.push(*e);
                }
            }
            if kept.is_empty() {
                return Err(Refused::of(RefusalReason::AllEdgesSmooth, step));
            }
            kept.sort_by_key(|e| {
                let rank = pick_rank(&ocx.roles.sources, *e);
                (rank.is_none(), rank)
            });
            let meeting = meeting_of(&listing, &kept);
            Ok(Chosen {
                edges: kept,
                lost,
                asked: edges.len(),
                smooth: smooth_count,
                scope: EdgeScope::TheseEdges,
                meeting,
            })
        }
    }
}

impl Chosen {
    /// What an attempt of these edges made, the edges left out said.
    fn made(&self, attempted: Attempted) -> Made {
        let mut made = Made::plain(attempted.shape);
        made.size = attempted.size;
        made.sliver = attempted.sliver;
        made.blend_edges.clone_from(&self.edges);
        if !self.lost.is_empty() {
            made.notes.push(LandingNote::EdgesDropped {
                asked: qymcad_value::count32(self.asked),
                dropped: self.lost.clone(),
            });
        }
        made
    }

    /// A refusal of a blend of every edge says so: the bridge only saw the edges listed.
    fn scoped(&self, refused: Refused) -> Refused {
        match (self.scope, refused.reason()) {
            (EdgeScope::EveryEdge, RefusalReason::BlendNotBuilt { stage, faults, .. }) => {
                refused.with_reason(RefusalReason::BlendNotBuilt { scope: EdgeScope::EveryEdge, stage, faults })
            }
            (EdgeScope::EveryEdge | EdgeScope::TheseEdges, _) => refused,
        }
    }

    /// The bytes of the edges for the memo.
    fn asked(&self, asked: Asked) -> Asked {
        let scope = match self.scope {
            EdgeScope::EveryEdge => 1,
            EdgeScope::TheseEdges => 2,
        };
        let asked = asked.tag(scope).count(self.edges.len());
        let asked = self.edges.iter().fold(asked, |a, e| a.name(*e));
        self.lost.iter().fold(asked.count(self.lost.len()), |a, e| a.name(*e))
    }
}

/// The outcome of `work`, asked of the memo first. A refusal is kept at once; a body is kept by the door once it has
/// cleaned it (`OpCx::keep_cleaned`), so an answer of the memo lands with nothing left to clean.
fn remembered(ocx: &mut OpCx<'_>, key: MemoKey, work: impl FnOnce() -> Result<Made, Refused>) -> Result<Made, Refused> {
    if let Some(found) = ocx.memo.find(ocx.cx, &key) {
        return found;
    }
    let outcome = work();
    // counted where the kernel worked it out, whether or not it is kept after: a stop before the door keeps the body
    // still cost the build
    if !matches!(&outcome, Err(refused) if matches!(refused.reason(), RefusalReason::Stopped)) {
        ocx.memo.count_whole();
    }
    match &outcome {
        Ok(_) => ocx.keep_cleaned = Some(key),
        Err(_) => ocx.memo.keep(ocx.cx, key, &outcome),
    }
    outcome
}

/// A FILLET. At the limiting case the door steps it back; if the edges asked do not take together, each is tried
/// alone and the refusal says which refuse this radius and which radius they do accept, and the rest are rounded.
pub(super) fn fillet(ocx: &mut OpCx<'_>, ask: &FilletAsk) -> Result<Made, Refused> {
    let source = ocx.source()?;
    let chosen = choose(ocx, source, &ask.edges)?;
    let asked = chosen.asked(Asked::default().tag(1));
    let asked = match &ask.radius {
        FilletRadius::Constant { radius } => asked.tag(1).length(*radius),
        FilletRadius::Chord { width } => asked.tag(3).length(*width),
        FilletRadius::AtVertices { default, at } => {
            let asked = asked.tag(2).length(*default).count(at.len());
            at.iter().fold(asked, |a, r| {
                a.length(Length::mm(r.at.x)).length(Length::mm(r.at.y)).length(Length::mm(r.at.z)).length(r.radius)
            })
        }
        FilletRadius::PerEdge { default, sets } => {
            let asked = asked.tag(5).length(*default).count(sets.len());
            sets.iter().fold(asked, |a, set| {
                set.edges.iter().fold(a.count(set.edges.len()), |a, edge| a.name(*edge)).length(set.radius)
            })
        }
    };
    // the state of the body and the reach read once: the key of the node and the keys of the groups and the edges tried
    // alone inside it, each told apart by the reach
    let state = MemoKey::of(
        ocx.cx,
        source,
        section_asked(corner_asked(reach_asked(Asked::default(), ask.chain), ask.corner), ask.section),
    )?;
    let key = state.with(asked);
    let form = FilletForm { corner: ask.corner, section: ask.section };
    let on = Rounding { cx: ocx.cx, memo: ocx.memo, source, state: &state, chain: ask.chain, form };
    remembered(ocx, key, || fillet_work(on, &chosen, &ask.radius))
}

/// The key of a blend asked of the edges asked only, told apart from one reaching along the tangent chain; a blend
/// reaching the chain adds nothing to its key.
fn reach_asked(asked: Asked, chain: ChainReach) -> Asked {
    match chain {
        ChainReach::Tangent => asked,
        ChainReach::Asked => asked.tag(REACH_ASKED),
    }
}

/// The key of a rounding whose corners stand back from their vertices, told apart from one meeting there; a corner
/// as the roundings meet adds nothing to its key.
fn corner_asked(asked: Asked, corner: FilletCorner) -> Asked {
    match corner {
        FilletCorner::Ball => asked,
        FilletCorner::Setback { distance } => asked.tag(SETBACK_ASKED).length(distance),
    }
}

/// The key of a rounding whose section is not the arc of its radius, told apart by the curve and its shoulder; the arc
/// adds nothing to its key.
fn section_asked(asked: Asked, section: FilletSection) -> Asked {
    match section {
        FilletSection::Circular => asked,
        FilletSection::Conic { rho } => asked.tag(SECTION_ASKED).tag(1).share(rho),
        FilletSection::CurvatureContinuous => asked.tag(SECTION_ASKED).tag(2),
    }
}

/// The tag of a rounding whose section is not the arc, in the key of its node.
const SECTION_ASKED: u8 = 10;

/// The tag of a rounding whose corners stand back, in the key of its node.
const SETBACK_ASKED: u8 = 8;

/// The tag of a blend asked of the edges asked only, in the key of its node.
const REACH_ASKED: u8 = 7;

/// What a fillet works on: the session's calls, the factory's memory, the body asked and its state.
#[derive(Clone, Copy)]
struct Rounding<'a> {
    /// The context of the session's calls.
    cx: &'a Context,
    /// The factory's memory of blends.
    memo: &'a SharedMemo,
    /// The body asked.
    source: &'a Shape,
    /// The state of the body asked and the reach (`MemoKey::of` with the reach asked only).
    state: &'a MemoKey,
    /// How far along tangent edges the rounding reaches.
    chain: ChainReach,
    /// How its roundings meet at a corner and the curve across them.
    form: FilletForm,
}

impl Rounding<'_> {
    /// `edges` rounded together at `radius` on the body asked: a group built on a body in the same state before is
    /// answered from the memory, a copy of its body handed out.
    fn group(&self, edges: &[NameId], radius: Length) -> Result<Shape, Refused> {
        let blended = Blended { source: self.source, edges, chain: self.chain };
        let group = Group { edges, radius };
        if let Some(found) = self.memo.group(self.cx, self.state, group) {
            return found;
        }
        let built = bridge::fillet(self.cx, blended, FilletSize::Constant { radius }, self.form);
        self.memo.keep_group(self.cx, self.state, group, &built);
        built
    }
}

/// The fillet of the chosen edges at `radius`.
fn fillet_work(on: Rounding<'_>, chosen: &Chosen, radius: &FilletRadius) -> Result<Made, Refused> {
    let Rounding { cx, source, chain, .. } = on;
    let blended = Blended { source, edges: &chosen.edges, chain };
    match radius {
        FilletRadius::Constant { radius } => {
            let radius = *radius;
            let work = |f: f64| on.group(&chosen.edges, Length::mm(radius.mm * f));
            let limit = || bridge::limit(cx, blended, BlendSize::Fillet { radius }, LimitCorners::Apart);
            match attempt(&Sized { size: radius, work: &work, limit: arc_limit(on.form, &limit) }) {
                Ok(attempted) => Ok(chosen.made(attempted)),
                Err(refused) => match (chosen.scope, refused.reason()) {
                    // a corner set back that the kernel does not build where the roundings meeting there do: the
                    // setback is said, and no edge is built alone, where its corner would be lost
                    (_, RefusalReason::BlendNotBuilt { .. })
                        if matches!(on.form.corner, FilletCorner::Setback { .. }) =>
                    {
                        Err(setback_refused(on, chosen, FilletSize::Constant { radius }, refused))
                    }
                    (_, RefusalReason::BlendNotBuilt { .. }) if let Some(made) = ran_out(on, chosen, radius) => {
                        Ok(made)
                    }
                    (EdgeScope::TheseEdges, RefusalReason::BlendNotBuilt { faults, .. }) => {
                        // refused: what the faces hold, measured, says the largest an edge past it takes, and the edges
                        // the kernel named are the ones looked at first
                        let measured = past_room(&chosen.edges, &bridge::room(cx, blended)?, radius);
                        let named: Vec<NameId> = faults.iter().map(|f| f.edge).collect();
                        one_by_one(on, chosen, radius, Suspects { measured: &measured, named: &named })
                    }
                    (EdgeScope::EveryEdge | EdgeScope::TheseEdges, _) => Err(chosen.scoped(refused)),
                },
            }
        }
        FilletRadius::Chord { width } => {
            // the chord steps back as a radius does; the exact construction at the limit knows radii only
            let width = *width;
            let work =
                |f: f64| bridge::fillet(cx, blended, FilletSize::Chord { width: Length::mm(width.mm * f) }, on.form);
            attempt(&Sized { size: width, work: &work, limit: None })
                .map(|attempted| chosen.made(attempted))
                .map_err(|refused| chosen.scoped(refused))
        }
        FilletRadius::AtVertices { default, at } => {
            // every radius steps back by one factor, the default and those at the vertices alike
            let largest = at.iter().map(|r| r.radius.mm).fold(default.mm, f64::max);
            let work = |f: f64| {
                let scaled: Vec<RadiusAt> =
                    at.iter().map(|r| RadiusAt { at: r.at, radius: Length::mm(r.radius.mm * f) }).collect();
                let size = FilletSize::AtVertices { fallback: Length::mm(default.mm * f), at: &scaled };
                bridge::fillet(cx, blended, size, on.form)
            };
            attempt(&Sized { size: Length::mm(largest), work: &work, limit: None })
                .map(|attempted| chosen.made(attempted))
                .map_err(|refused| chosen.scoped(refused))
        }
        FilletRadius::PerEdge { default, sets } => {
            // every radius steps back by one factor, the default and those of the sets alike; no exact construction
            // of the limit lays radii that differ edge by edge
            let largest = sets.iter().map(|set| set.radius.mm).fold(default.mm, f64::max);
            let work = |f: f64| {
                let scaled: Vec<EdgeRadius> = sets
                    .iter()
                    .map(|set| EdgeRadius { edges: set.edges.clone(), radius: Length::mm(set.radius.mm * f) })
                    .collect();
                let size = FilletSize::PerEdge { fallback: Length::mm(default.mm * f), sets: &scaled };
                bridge::fillet(cx, blended, size, on.form)
            };
            attempt(&Sized { size: Length::mm(largest), work: &work, limit: None })
                .map(|attempted| chosen.made(attempted))
                .map_err(|refused| match (on.form.corner, refused.reason()) {
                    // a corner set back the kernel does not build where the roundings meeting there do: the setback
                    // is said
                    (FilletCorner::Setback { .. }, RefusalReason::BlendNotBuilt { .. }) => {
                        setback_refused(on, chosen, FilletSize::PerEdge { fallback: *default, sets }, refused)
                    }
                    _ => chosen.scoped(refused),
                })
        }
    }
}

impl Rounding<'_> {
    /// What each edge of `tries` comes to rounded alone on the body asked, in the order of the tries: an edge tried on
    /// a body in the same state before is answered from the memory, the others are tried together in one call.
    fn alone(&self, tries: &[AloneTry]) -> Result<Vec<Alone>, Refused> {
        let known: Vec<Option<Alone>> = tries.iter().map(|t| self.memo.alone(self.state, t.edge, t.radius)).collect();
        let open: Vec<AloneTry> = tries.iter().zip(&known).filter(|(_, k)| k.is_none()).map(|(t, _)| *t).collect();
        let mut built = bridge::fillet_alone(
            self.cx,
            self.source,
            &open,
            AloneReach { chain: self.chain, section: self.form.section },
        )?
        .into_iter();
        let mut out = Vec::with_capacity(tries.len());
        for (t, k) in tries.iter().zip(known) {
            let alone = k.unwrap_or_else(|| {
                let alone = built.next().unwrap_or(Alone::Refuses);
                self.memo.keep_alone(self.state, t.edge, t.radius, alone);
                alone
            });
            out.push(alone);
        }
        Ok(out)
    }
}

/// The edges of `edges` whose faces hold less than `radius`, each with the largest it takes: a radius the step back of
/// a size lands within the largest is held, and the exact construction at the limit or the step back builds it.
fn past_room(edges: &[NameId], rooms: &[Room], radius: Length) -> Vec<FilletEdgeIssue> {
    edges
        .iter()
        .zip(rooms)
        .filter_map(|(edge, room)| match room {
            Room::Holds { largest } if !steps_within(Against { asked: radius, largest: *largest }) => {
                Some(FilletEdgeIssue { edge: *edge, takes: EdgeTakes::UpTo { radius: *largest } })
            }
            Room::Holds { .. } | Room::Unbounded => None,
        })
        .collect()
}

/// THE ROUNDING RUN OUT TO NOTHING where it cannot end at its radius: refused at its size, it is tried with the radius
/// brought down to zero at the ends of its contours that need it, over each share of [`RUN_OUT_OVER`] of the end edge in
/// turn; the first that builds lands, said in yellow. Built afresh, past the memory of groups, whose key is the radius.
fn ran_out(on: Rounding<'_>, chosen: &Chosen, radius: Length) -> Option<Made> {
    let blended = Blended { source: on.source, edges: &chosen.edges, chain: on.chain };
    RUN_OUT_OVER.iter().find_map(|over| {
        let shape = bridge::fillet(on.cx, blended, FilletSize::RunOut { radius, over: *over }, on.form).ok()?;
        let mut made = chosen.made(Attempted { shape, size: SizeTaken::AsAsked, sliver: CRACK });
        made.notes.push(LandingNote::RanOut { over: Relative { share: *over } });
        Some(made)
    })
}

/// The refusal of a rounding whose corners set back the kernel did not build: the setback said where the same edges
/// round with their corners met (a setback under the radius, or past an edge beside the corner), else what refused.
fn setback_refused(on: Rounding<'_>, chosen: &Chosen, size: FilletSize<'_>, refused: Refused) -> Refused {
    let FilletCorner::Setback { distance } = on.form.corner else { return chosen.scoped(refused) };
    // built afresh, not through the memory of groups: its key is the state of the body with the setback asked
    let blended = Blended { source: on.source, edges: &chosen.edges, chain: on.chain };
    let met = FilletForm { corner: FilletCorner::Ball, section: on.form.section };
    if bridge::fillet(on.cx, blended, size, met).is_ok() {
        Refused::of(RefusalReason::CornerSetbackNotBuilt { setback: distance }, "fillet/corner")
    } else {
        chosen.scoped(refused)
    }
}

/// What `edge` takes by the measure of its faces in `known`: the largest they hold, where the edge alone builds at it.
fn measured_takes(on: Rounding<'_>, edge: NameId, known: &[FilletEdgeIssue]) -> Option<EdgeTakes> {
    let issue = known.iter().find(|k| k.edge == edge)?;
    let EdgeTakes::UpTo { radius } = issue.takes else { return None };
    size_builds(on, &[edge], radius).then_some(issue.takes)
}

/// Whether `edges` round together at `radius` as the door builds a size: at it, at the exact construction of its
/// limiting case, or a hair short.
fn size_builds(on: Rounding<'_>, edges: &[NameId], radius: Length) -> bool {
    let blended = Blended { source: on.source, edges, chain: on.chain };
    let work = |f: f64| on.group(edges, Length::mm(radius.mm * f));
    let limit = || bridge::limit(on.cx, blended, BlendSize::Fillet { radius }, LimitCorners::Apart);
    attempt(&Sized { size: radius, work: &work, limit: arc_limit(on.form, &limit) }).is_ok()
}

/// The exact construction of the limiting case of a rounding, where its section is the arc of its radius: that
/// construction lays the arc, and a conic or a curve continuous in curvature has no limit of its own built.
fn arc_limit(
    form: FilletForm,
    limit: &dyn Fn() -> Result<Shape, Refused>,
) -> Option<&dyn Fn() -> Result<Shape, Refused>> {
    (form.section == FilletSection::Circular).then_some(limit)
}

/// What is known of the edges of a rounding refused before any is tried alone: what their faces were measured to
/// hold, and the edges the kernel named in its refusal.
#[derive(Clone, Copy)]
struct Suspects<'a> {
    /// The edges whose faces hold less than the radius, each with the largest they hold.
    measured: &'a [FilletEdgeIssue],
    /// The edges the kernel named; empty where it named none.
    named: &'a [NameId],
}

/// THE LARGEST RADIUS EACH OF `edges` TAKES ALONE, found by halving between nothing and `radius` ([`HALVINGS`] times),
/// every edge still open tried at once in one call a step - the memory keeps each try, so a second click builds
/// nothing. The glance at an edge alone checks only the faces the rounding made; the radius said to the person is one
/// the whole build of that edge takes, so what the glance takes is built whole before it is said, and an edge whose
/// whole build takes none of it takes [`EdgeTakes::Nothing`].
fn largest_alone(on: Rounding<'_>, edges: &[NameId], radius: Length) -> Result<Vec<EdgeTakes>, Refused> {
    let mut low = vec![0.0_f64; edges.len()];
    let mut high = vec![radius.mm; edges.len()];
    for _ in 0..HALVINGS {
        let tries: Vec<AloneTry> = edges
            .iter()
            .zip(low.iter().zip(&high))
            .map(|(edge, (l, h))| AloneTry { edge: *edge, radius: Length::mm(f64::midpoint(*l, *h)) })
            .collect();
        for ((t, alone), (l, h)) in tries.iter().zip(on.alone(&tries)?).zip(low.iter_mut().zip(high.iter_mut())) {
            match alone {
                Alone::Takes => *l = t.radius.mm,
                Alone::Refuses => *h = t.radius.mm,
            }
        }
    }
    Ok(edges
        .iter()
        .zip(low)
        .map(|(edge, low)| {
            let at = Length::mm(low);
            if low > 0.0 && on.group(&[*edge], at).is_ok() {
                EdgeTakes::UpTo { radius: at }
            } else {
                EdgeTakes::Nothing
            }
        })
        .collect())
}

/// THE EDGES THAT REFUSE told with what they take, and what does take built: the rest as a group, or one at a time on
/// top of one another - edge by edge on the running result often builds where the group fails at once. The edges the
/// kernel named are tried alone at the radius, and only they; where it named none, every edge is. What an edge came to
/// alone on the body asked is kept by the factory's memory: a click adding an edge to the fillet asks all the others of
/// the same body again, and builds only the new one; the edges not known yet are tried side by side.
fn one_by_one(on: Rounding<'_>, chosen: &Chosen, radius: Length, suspects: Suspects<'_>) -> Result<Made, Refused> {
    let known = suspects.measured;
    let cx = on.cx;
    let step = "fillet/one-by-one";
    let one = |base: &Shape, edge: NameId| {
        let blended = Blended { source: base, edges: &[edge], chain: on.chain };
        bridge::fillet(cx, blended, FilletSize::Constant { radius }, on.form)
    };
    // one edge alone was tried at the radius already: the group refused is that edge refused, and the same build again
    // refuses again (one build of the eight a refused edge costs, 1.0 s of 7.4 s on the cooler's edges)
    // the kernel names every chain of edges it could not start or walk, each in a try of its own; a chain it did not
    // name started and walked (a block of 12 edges, two of them R12: 2 named, those two)
    let looked_at: Vec<NameId> = if suspects.named.is_empty() {
        chosen.edges.clone()
    } else {
        chosen
            .edges
            .iter()
            .copied()
            .filter(|e| suspects.named.contains(e) || known.iter().any(|k| k.edge == *e))
            .collect()
    };
    let at_radius = match (chosen.edges.as_slice(), looked_at.as_slice()) {
        ([_], _) => vec![Alone::Refuses; looked_at.len()],
        (_, edges) => on.alone(&edges.iter().map(|e| AloneTry { edge: *e, radius }).collect::<Vec<_>>())?,
    };
    let refusing: Vec<NameId> =
        looked_at.iter().zip(&at_radius).filter(|(_, a)| **a == Alone::Refuses).map(|(e, _)| *e).collect();
    // what each refusing edge takes: the largest its faces were measured to hold, where the edge alone builds at it as
    // the door builds a size (a rounding exactly at the width of its face is the exact construction's), else the
    // largest it takes alone, found by halving - data, not a phrase
    let mut up_to: Vec<EdgeTakes> = vec![EdgeTakes::Nothing; refusing.len()];
    let mut open: Vec<usize> = Vec::new();
    for (i, edge) in refusing.iter().enumerate() {
        match measured_takes(on, *edge, known) {
            Some(takes) => up_to[i] = takes,
            None => open.push(i),
        }
    }
    let unmeasured: Vec<NameId> = open.iter().map(|i| refusing[*i]).collect();
    for (i, takes) in open.into_iter().zip(largest_alone(on, &unmeasured, radius)?) {
        up_to[i] = takes;
    }
    let issues: Vec<FilletEdgeIssue> =
        refusing.iter().zip(up_to).map(|(edge, takes)| FilletEdgeIssue { edge: *edge, takes }).collect();
    if issues.is_empty() {
        // each takes alone and not together: neighbouring fillets cross on a face they share; where its width was
        // measured and every edge builds together at the least they share, that is said
        let shared = known.iter().filter_map(|k| match k.takes {
            EdgeTakes::UpTo { radius } => Some(radius.mm),
            EdgeTakes::Nothing => None,
        });
        if let Some(least) = shared.reduce(f64::min)
            && size_builds(on, &chosen.edges, Length::mm(least))
        {
            let issues = known.to_vec();
            return Err(Refused::of(
                RefusalReason::FilletRadiusTooBig { radius, issues, smooth_skipped: chosen.smooth },
                step,
            ));
        }
        return Err(Refused::of(RefusalReason::FilletEdgesOneByOne { radius }, step));
    }
    let good: Vec<NameId> = chosen.edges.iter().copied().filter(|e| issues.iter().all(|i| i.edge != *e)).collect();
    let mut taken = good.clone();
    let mut shape = if good.is_empty() { None } else { on.group(&good, radius).ok() };
    if shape.is_none() && good.len() > 1 {
        // one that does not take on top of the rest - the rounds conflicting - is passed over, the most is built
        let mut running: Option<Shape> = None;
        taken.clear();
        for edge in &good {
            let next = match running.as_ref() {
                Some(base) => one(base, *edge),
                None => on.group(&[*edge], radius),
            };
            if let Ok(next) = next {
                running = Some(next);
                taken.push(*edge);
            }
        }
        shape = running;
    }
    let Some(shape) = shape else {
        let issues = issues.clone();
        return Err(Refused::of(
            RefusalReason::FilletRadiusTooBig { radius, issues, smooth_skipped: chosen.smooth },
            step,
        ));
    };
    let mut made = Made::plain(shape);
    let mut dropped: Vec<NameId> = chosen.edges.iter().copied().filter(|e| !taken.contains(e)).collect();
    dropped.extend(chosen.lost.iter().copied());
    made.notes.push(LandingNote::EdgesDropped { asked: qymcad_value::count32(chosen.asked), dropped });
    made.blend_edges = taken;
    Ok(made)
}

/// A CHAMFER: one leg, two legs, or a leg and an angle; both legs step back, an angle is no length and stays as
/// asked. Of every edge, each leg is measured on the face of its pair the reference asks, as of edges named.
pub(super) fn chamfer(ocx: &mut OpCx<'_>, ask: &ChamferAsk) -> Result<Made, Refused> {
    let source = ocx.source()?;
    let chosen = choose(ocx, source, &ask.edges)?;
    let reference = |a: Asked, from: ReferenceFace| match from {
        ReferenceFace::FirstSide => a.tag(1),
        ReferenceFace::SecondSide => a.tag(2),
        ReferenceFace::Face { face } => a.tag(3).name(face),
        ReferenceFace::FirstByWalk => a.tag(4),
        ReferenceFace::SecondByWalk => a.tag(5),
    };
    let asked = chosen.asked(Asked::default().tag(2));
    let asked = match ask.size {
        ChamferSize::Equal { leg } => asked.tag(1).length(leg),
        ChamferSize::TwoLegs { first, second, from } => reference(asked.tag(2).length(first).length(second), from),
        ChamferSize::LegAndAngle { leg, angle, from } => reference(asked.tag(3).length(leg).angle(angle), from),
    };
    let cx = ocx.cx;
    let asked = match ask.corner {
        ChamferCorner::Flat => asked,
        ChamferCorner::Mitre => asked.tag(MITRE_ASKED),
        ChamferCorner::Blend { setback } => asked.tag(SETBACK_ASKED).length(setback),
    };
    let key = MemoKey::of(cx, source, reach_asked(asked, ask.chain))?;
    remembered(ocx, key, || {
        let blended = Blended { source, edges: &chosen.edges, chain: ask.chain };
        chamfer_work(cx, blended, &chosen, Bevel { size: ask.size, corner: ask.corner })
    })
}

/// The tag of a bevel whose corners are mitred, in the key of its node; one whose corners are blended takes the tag of a
/// rounding's setback with its distance.
const MITRE_ASKED: u8 = 9;

/// What a chamfer is asked: its size and how its bevels meet at a corner.
#[derive(Clone, Copy, Debug)]
struct Bevel {
    size: ChamferSize,
    corner: ChamferCorner,
}

/// The chamfer of the chosen edges: mitred where two of them meet at a corner, the exact construction of the bevels
/// carried past it, built at the size asked and refused in words where it is not built; else - flat, or no corner to
/// mitre - the kernel's, stepped back at its limit.
fn chamfer_work(cx: &Context, blended: Blended<'_>, chosen: &Chosen, bevel: Bevel) -> Result<Made, Refused> {
    let Bevel { size, corner } = bevel;
    let scaled = |l: Length, f: f64| Length::mm(l.mm * f);
    let legs = |f: f64| match size {
        ChamferSize::Equal { leg } => ChamferLegs::Equal { leg: scaled(leg, f) },
        ChamferSize::TwoLegs { first, second, from } => {
            ChamferLegs::Two { first: scaled(first, f), second: scaled(second, f), from }
        }
        ChamferSize::LegAndAngle { leg, angle, from } => ChamferLegs::LegAndAngle { leg: scaled(leg, f), angle, from },
    };
    // the length a step back scales: the second leg of an angle is the kernel's, made of the faces of each edge
    let largest = match size {
        ChamferSize::Equal { leg } | ChamferSize::LegAndAngle { leg, .. } => leg.mm,
        ChamferSize::TwoLegs { first, second, .. } => first.mm.max(second.mm),
    };
    let limit_size = match size {
        ChamferSize::Equal { leg } => BlendSize::Chamfer { first: leg, second: leg, from: ReferenceFace::FirstSide },
        ChamferSize::TwoLegs { first, second, from } => BlendSize::Chamfer { first, second, from },
        ChamferSize::LegAndAngle { leg, angle, from } => BlendSize::LegAndAngle { leg, angle, from },
    };
    if corner == ChamferCorner::Mitre && chosen.meeting == Meeting::AtCorner {
        return bridge::limit(cx, blended, limit_size, LimitCorners::Mitred)
            .map(|shape| chosen.made(Attempted::as_asked(shape)))
            .map_err(|refused| {
                // the exact construction says where it stopped as a blend not built: for a mitre, the corner it lays
                if matches!(refused.reason(), RefusalReason::BlendNotBuilt { .. }) {
                    refused.with_reason(RefusalReason::ChamferMitreNotBuilt)
                } else {
                    refused
                }
            });
    }
    let work = |f: f64| bridge::chamfer(cx, blended, legs(f), corner);
    if let ChamferCorner::Blend { setback } = corner {
        return blended_corner(cx, blended, chosen, legs(1.0), setback);
    }
    let exact = || bridge::limit(cx, blended, limit_size, LimitCorners::Apart);
    attempt(&Sized { size: Length::mm(largest), work: &work, limit: Some(&exact) })
        .map(|attempted| chosen.made(attempted))
        .map_err(|refused| {
            // a leg past the faces: the largest the chamfer of these edges builds at is said with it
            if let RefusalReason::ChamferTooBig { leg, faults, largest: None } = refused.reason() {
                let largest = largest_share(&work).map(|f| scaled(leg, f));
                chosen.scoped(refused.with_reason(RefusalReason::ChamferTooBig { leg, faults, largest }))
            } else {
                chosen.scoped(refused)
            }
        })
}

/// THE LARGEST SHARE OF ITS SIZE A BLEND REFUSED BUILDS AT, found by halving between nothing and the size asked
/// ([`HALVINGS`] times), each try the whole blend at that share; `None` where none of it builds.
fn largest_share(work: &dyn Fn(f64) -> Result<Shape, Refused>) -> Option<f64> {
    let mut low = 0.0_f64;
    let mut high = 1.0_f64;
    for _ in 0..HALVINGS {
        let middle = f64::midpoint(low, high);
        if work(middle).is_ok() {
            low = middle;
        } else {
            high = middle;
        }
    }
    (low > 0.0).then_some(low)
}

/// A chamfer whose corners are blended standing back `setback`, built at the size asked: stepped back, the legs would
/// shrink under the setback, and a corner standing back no farther than its bevels reach came folded over (legs of 2
/// standing back 2, stepped back to 1.98). Refused, the setback is said where the same edges bevel with their corners
/// flat (a setback no farther than a bevel reaches, or past an edge beside the corner), else what refused.
fn blended_corner(
    cx: &Context,
    blended: Blended<'_>,
    chosen: &Chosen,
    legs: ChamferLegs,
    setback: Length,
) -> Result<Made, Refused> {
    bridge::chamfer(cx, blended, legs, ChamferCorner::Blend { setback })
        .map(|shape| chosen.made(Attempted::as_asked(shape)))
        .map_err(|refused| {
            if bridge::chamfer(cx, blended, legs, ChamferCorner::Flat).is_ok() {
                Refused::of(RefusalReason::CornerSetbackNotBuilt { setback }, "chamfer/corner")
            } else {
                chosen.scoped(refused)
            }
        })
}
