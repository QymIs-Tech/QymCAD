//! FILLETS AND CHAMFERS: which edges (the sharp ones of those asked, in the order of their picks), at what size
//! (stepped back at the limiting case after its exact construction), and, a fillet whose edges do not take together,
//! which edge refuses and what radius it does take - the rest rounded, the ones left out said in yellow rather than a
//! wholly red node. The outcome of every blend is kept by the factory's memo under its exact input: a refusal at once,
//! a body as the door cleaned it.

use std::collections::{HashMap, HashSet};

use qymcad_kernel_port::{
    BlendStage, ChainReach, ChamferAsk, ChamferCorner, ChamferSize, EdgeChamfer, EdgeChoice, EdgeRadius, EdgeScope,
    EdgeTakes, FilletAsk, FilletCorner, FilletEdgeIssue, FilletRadius, FilletSection, Junction, LandingNote, NameId,
    Named, PickedBy, RadiusAlong, RadiusAt, RadiusTransition, ReferenceFace, RefusalReason, RoleSources,
};
use qymcad_math::{Length, Relative};

use super::{CRACK, Made, OpCx, SizeTaken};
use crate::bridge::{
    self, Alone, AloneReach, AloneTry, BlendSize, Blended, ChamferLegs, Context, EdgeLegs, FilletForm, FilletSize,
    LimitCorners, Refused, Room, Shape,
};
use crate::door::size::{Against, Attempted, Sized, attempt, steps_within};
use crate::memo::{Asked, Group, MemoKey, SharedMemo};

mod alone;
use alone::{Suspects, one_by_one};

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

/// Whether the edges of a blend share a vertex: a corner its bevels can be mitred at, of two edges - where a flat
/// corner and a mitre are one bevel - or of three or more.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Meeting {
    /// No two share a vertex.
    Apart,
    /// Two meet at a vertex, and no three at any.
    AtCorner,
    /// Three or more meet at a vertex.
    AtCornerOfThree,
}

/// How `edges` meet at the vertices of `listing`.
fn meeting_of(listing: &bridge::EdgeList, edges: &[NameId]) -> Meeting {
    let mut seen: HashMap<_, usize> = HashMap::new();
    for row in listing.edges.iter().filter(|e| e.label.name().is_some_and(|n| edges.contains(&n))) {
        // a closed edge starts and ends at one vertex: it meets there once
        let ends = [row.start_vertex, row.end_vertex.filter(|end| row.start_vertex != Some(*end))];
        for vertex in ends.into_iter().flatten() {
            *seen.entry(vertex).or_default() += 1;
        }
    }
    let most = seen.values().copied().max().unwrap_or(0);
    match most {
        0 | 1 => Meeting::Apart,
        2 => Meeting::AtCorner,
        _ => Meeting::AtCornerOfThree,
    }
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
    let named = |kept: fn(Junction) -> bool| -> Vec<NameId> {
        listing.edges.iter().filter(|e| kept(e.junction)).filter_map(|e| e.label.name()).collect()
    };
    let smooth: HashSet<NameId> = named(|j| j == Junction::Smooth).into_iter().collect();
    let smooth_count = qymcad_value::count32(smooth.len());
    match choice {
        EdgeChoice::Every => {
            let mut sharp = named(Junction::is_sharp);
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
            (EdgeScope::EveryEdge, RefusalReason::BlendNotBuilt { stage, faults, builds_at, .. }) => refused
                .with_reason(RefusalReason::BlendNotBuilt { scope: EdgeScope::EveryEdge, stage, faults, builds_at }),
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
        FilletRadius::Varied { default, at, along, transition } => {
            let asked = asked.tag(2).length(*default).count(at.len());
            let asked = at.iter().fold(asked, |a, r| a.point(r.at).length(r.radius));
            let asked = along
                .iter()
                .fold(asked.count(along.len()), |a, r| a.name(r.edge).point(r.from).share(r.share).length(r.radius));
            match transition {
                RadiusTransition::Smooth => asked.tag(1),
                RadiusTransition::Straight => asked.tag(2),
            }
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
        let blended = Blended { source: self.source, edges, chain: self.chain, turned: &[] };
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
    let blended = Blended { source, edges: &chosen.edges, chain, turned: &[] };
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
                        let met: Vec<NameId> = faults
                            .iter()
                            .filter(|f| matches!(f.why, BlendStage::Crossing | BlendStage::FaceEaten))
                            .map(|f| f.edge)
                            .collect();
                        one_by_one(on, chosen, radius, Suspects { measured: &measured, named: &named, met: &met })
                    }
                    // edges asked built past the ceiling of their tolerance, or every edge built not sound - or built
                    // and refused by the kernel itself for a face they ate whole, every contour named alike: the edges
                    // that do not take together are looked for, none of them the kernel's suspect (every edge past the
                    // ceiling is told at once)
                    (EdgeScope::TheseEdges, RefusalReason::ToleranceOverCeiling { .. })
                    | (
                        EdgeScope::EveryEdge,
                        RefusalReason::BlendNotBuilt { stage: BlendStage::NotSound | BlendStage::FaceEaten, .. },
                    ) => {
                        let measured = past_room(&chosen.edges, &bridge::room(cx, blended)?, radius);
                        one_by_one(on, chosen, radius, Suspects { measured: &measured, named: &[], met: &[] })
                    }
                    (EdgeScope::EveryEdge | EdgeScope::TheseEdges, _) => {
                        Err(chosen.scoped(with_largest_share(refused, &work, chosen.edges.len())))
                    }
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
                .map_err(|refused| chosen.scoped(with_largest_share(refused, &work, chosen.edges.len())))
        }
        FilletRadius::Varied { default, at, along, transition } => {
            // every radius steps back by one factor, the default and those at the vertices and along the edges alike
            let largest =
                at.iter().map(|r| r.radius).chain(along.iter().map(|r| r.radius)).fold(default.mm, |m, r| m.max(r.mm));
            let work = |f: f64| {
                let scaled: Vec<RadiusAt> =
                    at.iter().map(|r| RadiusAt { at: r.at, radius: Length::mm(r.radius.mm * f) }).collect();
                let along: Vec<RadiusAlong> =
                    along.iter().map(|r| RadiusAlong { radius: Length::mm(r.radius.mm * f), ..*r }).collect();
                let size = FilletSize::Varied {
                    fallback: Length::mm(default.mm * f),
                    at: &scaled,
                    along: &along,
                    transition: *transition,
                };
                bridge::fillet(cx, blended, size, on.form)
            };
            attempt(&Sized { size: Length::mm(largest), work: &work, limit: None })
                .map(|attempted| chosen.made(attempted))
                .map_err(|refused| chosen.scoped(with_largest_share(refused, &work, chosen.edges.len())))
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
                    _ => chosen.scoped(with_largest_share(refused, &work, chosen.edges.len())),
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
/// brought down to zero at the ends of its contours that need it, over each share of [`RUN_OUT_OVER`] of the end edge
/// in turn; the first that builds lands, said in yellow. Built afresh, past the memory of groups, whose key is the
/// radius.
fn ran_out(on: Rounding<'_>, chosen: &Chosen, radius: Length) -> Option<Made> {
    let blended = Blended { source: on.source, edges: &chosen.edges, chain: on.chain, turned: &[] };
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
    let blended = Blended { source: on.source, edges: &chosen.edges, chain: on.chain, turned: &[] };
    let met = FilletForm { corner: FilletCorner::Ball, section: on.form.section };
    if bridge::fillet(on.cx, blended, size, met).is_ok() {
        Refused::of(RefusalReason::CornerSetbackNotBuilt { setback: distance }, "fillet/corner")
    } else {
        chosen.scoped(refused)
    }
}

/// Whether `edges` round together at `radius` as the door builds a size: at it, at the exact construction of its
/// limiting case, or a hair short.
fn size_builds(on: Rounding<'_>, edges: &[NameId], radius: Length) -> bool {
    let blended = Blended { source: on.source, edges, chain: on.chain, turned: &[] };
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
    let sized = |asked: Asked, size: ChamferSize| match size {
        ChamferSize::Equal { leg } => asked.tag(1).length(leg),
        ChamferSize::TwoLegs { first, second, from } => reference(asked.tag(2).length(first).length(second), from),
        ChamferSize::LegAndAngle { leg, angle, from } => reference(asked.tag(3).length(leg).angle(angle), from),
    };
    let asked = sized(chosen.asked(Asked::default().tag(2)), ask.size);
    // the sets, each its edges and its size
    let asked = ask.sets.iter().fold(asked.count(ask.sets.len()), |a, set| {
        sized(set.edges.iter().fold(a.count(set.edges.len()), |a, edge| a.name(*edge)), set.size)
    });
    // the edges turned, each by name: a bevel turned on one edge is another body
    let asked = ask.turned.iter().fold(asked.count(ask.turned.len()), |a, edge| a.name(*edge));
    let cx = ocx.cx;
    let asked = match ask.corner {
        ChamferCorner::Flat => asked,
        ChamferCorner::Mitre => asked.tag(MITRE_ASKED),
        ChamferCorner::Blend { setback } => asked.tag(SETBACK_ASKED).length(setback),
    };
    let key = MemoKey::of(cx, source, reach_asked(asked, ask.chain))?;
    remembered(ocx, key, || {
        let blended = Blended { source, edges: &chosen.edges, chain: ask.chain, turned: &ask.turned };
        chamfer_work(cx, blended, &chosen, Bevel { size: ask.size, sets: &ask.sets, corner: ask.corner })
    })
}

/// The tag of a bevel whose corners are mitred, in the key of its node; one whose corners are blended takes the tag of
/// a rounding's setback with its distance.
const MITRE_ASKED: u8 = 9;

/// What a chamfer is asked: its size, the sets of edges of a size of their own, and how its bevels meet at a corner.
#[derive(Clone, Copy, Debug)]
struct Bevel<'a> {
    size: ChamferSize,
    sets: &'a [EdgeChamfer],
    corner: ChamferCorner,
}

/// The legs of a bevel of `size` at the share `f` of it: both legs step back, an angle is no length and stays.
fn legs_at(size: ChamferSize, f: f64) -> ChamferLegs {
    let scaled = |l: Length| Length::mm(l.mm * f);
    match size {
        ChamferSize::Equal { leg } => ChamferLegs::Equal { leg: scaled(leg) },
        ChamferSize::TwoLegs { first, second, from } => {
            ChamferLegs::Two { first: scaled(first), second: scaled(second), from }
        }
        ChamferSize::LegAndAngle { leg, angle, from } => ChamferLegs::LegAndAngle { leg: scaled(leg), angle, from },
    }
}

/// The length a step back of a bevel of `size` scales: the second leg of an angle is the kernel's, made of the faces of
/// each edge.
fn largest_leg(size: ChamferSize) -> f64 {
    match size {
        ChamferSize::Equal { leg } | ChamferSize::LegAndAngle { leg, .. } => leg.mm,
        ChamferSize::TwoLegs { first, second, .. } => first.mm.max(second.mm),
    }
}

/// THE BEVELS OF SETS OF EDGES OF SIZES OF THEIR OWN, the kernel's, every size stepped back by one factor at its limit:
/// no exact construction of the limit lays sizes that differ edge by edge, and none mitres them at a corner of three -
/// refused `ChamferMitreNotBuilt` there. At a corner of two edges the kernel's flat corner is their mitre.
fn chamfer_sets(cx: &Context, blended: Blended<'_>, chosen: &Chosen, bevel: Bevel<'_>) -> Result<Made, Refused> {
    let Bevel { size, sets, corner } = bevel;
    if corner == ChamferCorner::Mitre && chosen.meeting == Meeting::AtCornerOfThree {
        return Err(chosen.scoped(Refused::of(RefusalReason::ChamferMitreNotBuilt, "chamfer/corner")));
    }
    let sets_at = |f: f64| -> Vec<EdgeLegs> {
        sets.iter().map(|set| EdgeLegs { edges: set.edges.clone(), legs: legs_at(set.size, f) }).collect()
    };
    if let ChamferCorner::Blend { setback } = corner {
        return blended_corner(cx, blended, chosen, Legs { legs: legs_at(size, 1.0), sets: &sets_at(1.0) }, setback);
    }
    let largest = sets.iter().map(|set| largest_leg(set.size)).fold(largest_leg(size), f64::max);
    let work = |f: f64| bridge::chamfer(cx, blended, legs_at(size, f), &sets_at(f), corner);
    attempt(&Sized { size: Length::mm(largest), work: &work, limit: None })
        .map(|attempted| chosen.made(attempted))
        .map_err(|refused| chosen.scoped(with_largest_share(refused, &work, chosen.edges.len())))
}

/// The chamfer of the chosen edges: mitred where two of them meet at a corner, the exact construction of the bevels
/// carried past it, built at the size asked and refused in words where it is not built; else - flat, or no corner to
/// mitre - the kernel's, stepped back at its limit.
fn chamfer_work(cx: &Context, blended: Blended<'_>, chosen: &Chosen, bevel: Bevel<'_>) -> Result<Made, Refused> {
    if !bevel.sets.is_empty() {
        return chamfer_sets(cx, blended, chosen, bevel);
    }
    let Bevel { size, corner, .. } = bevel;
    let legs = |f: f64| legs_at(size, f);
    let largest = largest_leg(size);
    let limit_size = match size {
        ChamferSize::Equal { leg } => BlendSize::Chamfer { first: leg, second: leg, from: ReferenceFace::FirstSide },
        ChamferSize::TwoLegs { first, second, from } => BlendSize::Chamfer { first, second, from },
        ChamferSize::LegAndAngle { leg, angle, from } => BlendSize::LegAndAngle { leg, angle, from },
    };
    if corner == ChamferCorner::Mitre && chosen.meeting != Meeting::Apart {
        return mitred(cx, blended, chosen, limit_size);
    }
    let work = |f: f64| bridge::chamfer(cx, blended, legs(f), &[], corner);
    if let ChamferCorner::Blend { setback } = corner {
        return blended_corner(cx, blended, chosen, Legs { legs: legs(1.0), sets: &[] }, setback);
    }
    // the exact bevels: apart, or where two edges and no three meet at a corner mitred there - a flat corner of two
    // edges is their mitre - which the kernel's flat corner of a convex and a concave edge left at 0.024 to 0.109
    let corners = if chosen.meeting == Meeting::AtCorner { LimitCorners::Mitred } else { LimitCorners::Apart };
    let exact = || bridge::limit(cx, blended, limit_size, corners);
    attempt(&Sized { size: Length::mm(largest), work: &work, limit: Some(&exact) })
        .map(|attempted| chosen.made(attempted))
        .map_err(|refused| chosen.scoped(with_largest_share(refused, &work, chosen.edges.len())))
}

/// THE BEVELS OF EDGES MEETING AT A CORNER MITRED, by the exact construction at the size asked; where it stopped -
/// said as a blend not built - is the corner it lays, said as a mitre not built.
fn mitred(cx: &Context, blended: Blended<'_>, chosen: &Chosen, size: BlendSize) -> Result<Made, Refused> {
    bridge::limit(cx, blended, size, LimitCorners::Mitred).map(|shape| chosen.made(Attempted::as_asked(shape))).map_err(
        |refused| {
            if matches!(refused.reason(), RefusalReason::BlendNotBuilt { .. }) {
                refused.with_reason(RefusalReason::ChamferMitreNotBuilt)
            } else {
                refused
            }
        },
    )
}

/// How many edges a blend refused may hold to be halved for the largest share of its size that builds: seven builds of
/// the whole blend - 0.93 s for every edge of a cube of 10, 65 ms for a plate with a boss, and by the 3.1 s a build of
/// a plate of 165 edges some 22 s, which a refusal does not wait.
const SHARE_EDGES: usize = 40;

/// A REFUSAL OF A BLEND WITH THE LARGEST SHARE OF ITS SIZE THAT BUILDS SAID IN IT, found by halving the work at a share
/// of its size: a chamfer of one leg past its faces as the largest leg, any other blend not built as the share (a
/// bevel of two legs or of a leg and an angle, a rounding of every edge, of radii per edge or at vertices, by a
/// chord). A blend of more than [`SHARE_EDGES`] edges, and any other refusal, as it is.
fn with_largest_share(refused: Refused, work: &dyn Fn(f64) -> Result<Shape, Refused>, edges: usize) -> Refused {
    if edges > SHARE_EDGES {
        return refused;
    }
    if let RefusalReason::ChamferTooBig { leg, faults, largest: None } = refused.reason() {
        return match largest_share(work) {
            Ok(share) => {
                let largest = share.map(|f| Length::mm(leg.mm * f));
                refused.with_reason(RefusalReason::ChamferTooBig { leg, faults, largest })
            }
            Err(stopped) => stopped,
        };
    }
    if let RefusalReason::BlendNotBuilt { scope, stage, faults, builds_at: None } = refused.reason() {
        return match largest_share(work) {
            Ok(share) => {
                let builds_at = share.map(|share| Relative { share });
                refused.with_reason(RefusalReason::BlendNotBuilt { scope, stage, faults, builds_at })
            }
            Err(stopped) => stopped,
        };
    }
    refused
}

/// How far short of the middle of its span a halving tries: 2^-9 of it. A blend refused on a round size and built past
/// it leaves holes exactly there - the rim of a torus cut through its middle, asked R8 and R4, refuses 2.000 and builds
/// to 3 - and halving a round size lands on them (said 1.94 and 1.97); a hair short of the middle every hole measured
/// was passed, the worst answer 1.3 % under the largest against 2.5 %.
const HALVING_SHORT: f64 = 1.0 / 512.0;

/// What a halving holds between: the largest size that built and the smallest that did not.
#[derive(Clone, Copy, Debug)]
pub(super) struct Bracket {
    /// The largest that built.
    pub(super) low: f64,
    /// The smallest that did not.
    pub(super) high: f64,
}

impl Bracket {
    /// The size a halving tries next ([`HALVING_SHORT`]).
    pub(super) fn point(self) -> f64 {
        self.low + (self.high - self.low) * (0.5 - HALVING_SHORT)
    }
}

/// THE LARGEST SHARE OF ITS SIZE A BLEND REFUSED BUILDS AT, found by halving between nothing and the size asked
/// ([`HALVINGS`] times), each try the whole blend at that share; `None` where none of it builds; a stop as it is.
fn largest_share(work: &dyn Fn(f64) -> Result<Shape, Refused>) -> Result<Option<f64>, Refused> {
    let mut bracket = Bracket { low: 0.0, high: 1.0 };
    for _ in 0..HALVINGS {
        let middle = bracket.point();
        match work(middle) {
            Ok(_) => bracket.low = middle,
            Err(refused) if matches!(refused.reason(), RefusalReason::Stopped) => return Err(refused),
            Err(_) => bracket.high = middle,
        }
    }
    let low = bracket.low;
    Ok((low > 0.0).then_some(low))
}

/// The legs of a bevel and the sets of edges of legs of their own.
#[derive(Clone, Copy)]
struct Legs<'a> {
    legs: ChamferLegs,
    sets: &'a [EdgeLegs],
}

/// A chamfer whose corners are blended standing back `setback`, built at the size asked: stepped back, the legs would
/// shrink under the setback, and a corner standing back no farther than its bevels reach came folded over (legs of 2
/// standing back 2, stepped back to 1.98). Refused, the setback is said where the same edges bevel with their corners
/// flat (a setback no farther than a bevel reaches, or past an edge beside the corner), else what refused.
fn blended_corner(
    cx: &Context,
    blended: Blended<'_>,
    chosen: &Chosen,
    legs: Legs<'_>,
    setback: Length,
) -> Result<Made, Refused> {
    let Legs { legs, sets } = legs;
    bridge::chamfer(cx, blended, legs, sets, ChamferCorner::Blend { setback })
        .map(|shape| chosen.made(Attempted::as_asked(shape)))
        .map_err(|refused| {
            if bridge::chamfer(cx, blended, legs, sets, ChamferCorner::Flat).is_ok() {
                Refused::of(RefusalReason::CornerSetbackNotBuilt { setback }, "chamfer/corner")
            } else {
                chosen.scoped(refused)
            }
        })
}
