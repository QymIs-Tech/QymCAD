//! FILLETS AND CHAMFERS: which edges (the sharp ones of those asked, in the order of their picks), at what size
//! (stepped back at the limiting case after its exact construction), and, a fillet whose edges do not take together,
//! which edge refuses and what radius it does take - the rest rounded, the ones left out said in yellow rather than a
//! wholly red node. The outcome of every blend is kept by the factory's memo under its exact input: a refusal at once,
//! a body as the door cleaned it.

use std::collections::{HashMap, HashSet};

use qymcad_kernel_port::{
    BlendOverflow, BlendStage, ChainReach, ChamferAsk, ChamferCorner, ChamferSize, EdgeChamfer, EdgeChoice, EdgeRadius,
    EdgeScope, EdgeSpan, EdgeTakes, FilletAsk, FilletCorner, FilletEdgeIssue, FilletPartial, FilletRadius,
    FilletSection, Junction, LandingNote, NameId, Named, PickedBy, RadiusAlong, RadiusAt, RadiusTransition,
    ReferenceFace, RefusalReason, RoleSources,
};
use qymcad_math::{Length, Relative};

use super::{CRACK, Made, OpCx, SizeTaken};
use crate::bridge::{
    self, Alone, AloneReach, AloneTry, BlendSize, Blended, ChamferLegs, Context, EdgeLegs, FilletForm, FilletSize,
    LimitCorners, Refused, Room, Shape,
};
use crate::door::size::{Against, Attempted, Sized, at_the_limit, attempt, steps_within};
use crate::memo::{Asked, Group, MemoKey, SharedMemo};

mod alone;
mod chamfer;

use alone::{Suspects, one_by_one};
pub(super) use chamfer::chamfer;
pub(crate) use chamfer::chamfer_legs;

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
    /// The edges kept that end at a vertex of a smooth junction: an edge of them that takes no radius is said to run
    /// into the junction of an earlier blend.
    smooth_ended: Vec<NameId>,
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

/// HOW `edges` MEET AT THE VERTICES OF `listing`. A vertex where two edges asked end, a seam, and no other edge is no
/// corner: the two are pieces of one line where the same two faces meet, cut by the seam of one of them, and run on
/// tangent (the root of a boss whose wall is one cylinder with the round corner of the plate under it, cut by
/// the seam of the wall). Reported behaviour: a mitred bevel of that root refused for reaching past its face.
fn meeting_of(listing: &bridge::EdgeList, edges: &[NameId]) -> Meeting {
    let asked = |row: &bridge::EdgeRow| row.label.name().is_some_and(|n| edges.contains(&n));
    // a closed edge starts and ends at one vertex: it meets there once
    let ends = |row: &bridge::EdgeRow| [row.start_vertex, row.end_vertex.filter(|end| row.start_vertex != Some(*end))];
    let mut seen: HashMap<_, usize> = HashMap::new();
    for row in listing.edges.iter().filter(|row| asked(row)) {
        for vertex in ends(row).into_iter().flatten() {
            *seen.entry(vertex).or_default() += 1;
        }
    }
    let ends_of = |kept: &dyn Fn(&bridge::EdgeRow) -> bool| -> HashSet<u32> {
        listing.edges.iter().filter(|row| !asked(row) && kept(row)).flat_map(ends).flatten().collect()
    };
    let seams = ends_of(&|row| row.junction == Junction::Seam);
    let others = ends_of(&|row| row.junction != Junction::Seam);
    let split = |vertex: &u32, n: usize| n == 2 && seams.contains(vertex) && !others.contains(vertex);
    let most = seen.iter().filter(|(vertex, n)| !split(vertex, **n)).map(|(_, n)| *n).max().unwrap_or(0);
    match most {
        0 | 1 => Meeting::Apart,
        2 => Meeting::AtCorner,
        _ => Meeting::AtCornerOfThree,
    }
}

/// The edges of `edges` that end at a vertex a smooth junction of the body ends at.
fn smooth_ended(listing: &bridge::EdgeList, edges: &[NameId]) -> Vec<NameId> {
    let ends = |row: &bridge::EdgeRow| [row.start_vertex, row.end_vertex];
    let smooth: HashSet<_> =
        listing.edges.iter().filter(|e| e.junction == Junction::Smooth).flat_map(ends).flatten().collect();
    listing
        .edges
        .iter()
        .filter(|row| ends(row).into_iter().flatten().any(|v| smooth.contains(&v)))
        .filter_map(|row| row.label.name())
        .filter(|name| edges.contains(name))
        .collect()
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
    let mut chosen = chosen_edges(ocx.cx, source, choice)?;
    // the edges named in the order of their picks
    if matches!(choice, EdgeChoice::Named { .. }) {
        chosen.edges.sort_by_key(|e| {
            let rank = pick_rank(&ocx.roles.sources, *e);
            (rank.is_none(), rank)
        });
    }
    Ok(chosen)
}

/// THE EDGES OF `source` A BLEND OF `choice` TAKES, in the order of the body: every sharp edge, or the edges named
/// the body has that are not smooth junctions, each once; refused where none is left.
fn chosen_edges(cx: &Context, source: &Shape, choice: &EdgeChoice) -> Result<Chosen, Refused> {
    let step = "blend/edges";
    let listing = bridge::edges(cx, source)?;
    if listing.edges.is_empty() {
        return Err(Refused::of(RefusalReason::BodyHasNoEdges, step));
    }
    let named = |kept: fn(Junction) -> bool| -> Vec<NameId> {
        listing.edges.iter().filter(|e| kept(e.junction)).filter_map(|e| e.label.name()).collect()
    };
    let smooth: HashSet<NameId> = named(|j| j == Junction::Smooth).into_iter().collect();
    match choice {
        EdgeChoice::Every => {
            let mut sharp = named(Junction::is_sharp);
            sharp.dedup();
            if sharp.is_empty() {
                return Err(Refused::of(RefusalReason::AllEdgesSmooth, step));
            }
            let asked = sharp.len();
            let meeting = meeting_of(&listing, &sharp);
            let smooth_ended = smooth_ended(&listing, &sharp);
            Ok(Chosen {
                smooth_ended,
                edges: sharp,
                lost: Vec::new(),
                asked,
                smooth: qymcad_value::count32(smooth.len()),
                scope: EdgeScope::EveryEdge,
                meeting,
            })
        }
        EdgeChoice::Named { edges } => named_edges(&listing, edges, &smooth),
    }
}

/// THE EDGES NAMED A BLEND TAKES: those the body has that are not smooth junctions, each once, in the order named;
/// refused where none was named, none is on the body, or every one named is smooth.
fn named_edges(listing: &bridge::EdgeList, edges: &[NameId], smooth: &HashSet<NameId>) -> Result<Chosen, Refused> {
    let step = "blend/edges";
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
    // the smooth junctions left out are those named, each once - not every smooth edge of the body
    let skipped: HashSet<NameId> = edges.iter().copied().filter(|e| smooth.contains(e)).collect();
    let meeting = meeting_of(listing, &kept);
    let smooth_ended = smooth_ended(listing, &kept);
    Ok(Chosen {
        smooth_ended,
        edges: kept,
        lost,
        asked: edges.len(),
        smooth: qymcad_value::count32(skipped.len()),
        scope: EdgeScope::TheseEdges,
        meeting,
    })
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
    // a full round is the rounding of the two edges of its face with its sides at the radius the three faces hold
    if let FilletRadius::FullRound = ask.radius {
        let round = bridge::full_round(ocx.cx, source, &chosen.edges)?;
        let laid = FilletAsk {
            edges: EdgeChoice::Named { edges: vec![round.first, round.second] },
            radius: FilletRadius::Constant { radius: round.radius },
            ..ask.clone()
        };
        return fillet(ocx, &laid);
    }
    let asked = chosen.asked(Asked::default().tag(1));
    let asked = match &ask.radius {
        FilletRadius::Constant { radius } => asked.tag(1).length(*radius),
        FilletRadius::Chord { width } => asked.tag(3).length(*width),
        // laid as a rounding of its two edges above, keyed as that
        FilletRadius::FullRound => asked.tag(6),
        FilletRadius::Varied { default, at, along, transition } => {
            let asked = asked.tag(2).length(*default).count(at.len());
            let asked = at.iter().fold(asked, |a, r| a.point(r.at).length(r.radius));
            let asked = along.iter().fold(asked.count(along.len()), |a, r| {
                a.name(r.edge).point(r.from).point(r.toward).share(r.share).length(r.radius)
            });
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
        partial_asked(
            overflow_asked(
                section_asked(corner_asked(reach_asked(Asked::default(), ask.chain), ask.corner), ask.section),
                ask.overflow,
            ),
            ask.partial,
            &ask.spans,
        ),
    )?;
    let key = state.with(asked);
    let form = FilletForm { corner: ask.corner, section: ask.section, partial: ask.partial };
    let on = Rounding {
        cx: ocx.cx,
        memo: ocx.memo,
        source,
        state: &state,
        chain: ask.chain,
        overflow: ask.overflow,
        spans: &ask.spans,
        form,
    };
    remembered(ocx, key, || fillet_work(on, &chosen, &ask.radius).map(|made| said_on_surface(made, ask.overflow)))
}

/// A ROUNDING ASKED ROLLED ALONG ITS EDGES WHOSE END CLOSES ON NO FACE is built kept to its surface by the kernel, and
/// says so in yellow: an edge R3 between the rounded feet of two bosses holds its end only with the ball on the plate's
/// side extended into the boss. Left to choose ([`BlendOverflow::Auto`]) it chooses between the two unsaid.
fn said_on_surface(mut made: Made, overflow: BlendOverflow) -> Made {
    // a count that cannot be read says nothing: the body itself is built
    let contours = bridge::contours_laid_on_surface(&made.shape).unwrap_or(0);
    match overflow {
        BlendOverflow::KeepEdge if contours > 0 => made.notes.push(LandingNote::KeptOnSurface { contours }),
        BlendOverflow::KeepEdge | BlendOverflow::KeepSurface | BlendOverflow::Auto => {}
    }
    made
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
        FilletSection::CurvatureContinuous { weight } => asked.tag(SECTION_ASKED).tag(2).share(weight),
    }
}

/// The key of a blend kept on its surface past an edge, or left to choose, told apart from one rolling along the edge;
/// rolling along it adds nothing to its key.
pub(super) fn overflow_asked(asked: Asked, overflow: BlendOverflow) -> Asked {
    match overflow {
        BlendOverflow::KeepEdge => asked,
        BlendOverflow::KeepSurface => asked.tag(OVERFLOW_ASKED),
        BlendOverflow::Auto => asked.tag(OVERFLOW_AUTO),
    }
}

/// The key of a rounding of a span of each edge, told apart by the shares the span runs between; the whole edge adds
/// nothing to its key.
fn partial_asked(asked: Asked, partial: FilletPartial, spans: &[EdgeSpan]) -> Asked {
    match partial {
        FilletPartial::Whole => asked,
        FilletPartial::Span { start, end } => {
            // each edge given a span of its own, by name and its shares: another span is another body
            spans.iter().fold(asked.tag(PARTIAL_ASKED).share(start).share(end).count(spans.len()), |a, set| {
                set.edges.iter().fold(a.count(set.edges.len()), |a, edge| a.name(*edge)).share(set.start).share(set.end)
            })
        }
    }
}

/// The tag of a rounding of a span of each edge, in the key of its node.
const PARTIAL_ASKED: u8 = 12;

/// The tag of a blend kept on its surface past an edge, in the key of its node.
const OVERFLOW_ASKED: u8 = 11;

/// The tag of a blend left to choose - rolled along its edges if that builds, else kept to the surface - in the key of
/// its node.
const OVERFLOW_AUTO: u8 = 13;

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
    /// What it does where its contact runs off its face past an edge.
    overflow: BlendOverflow,
    /// The edges given a span of their own.
    spans: &'a [EdgeSpan],
    /// How its roundings meet at a corner and the curve across them.
    form: FilletForm,
}

impl Rounding<'_> {
    /// `edges` rounded together at `radius` on the body asked: a group built on a body in the same state before is
    /// answered from the memory, a copy of its body handed out.
    fn group(&self, edges: &[NameId], radius: Length) -> Result<Shape, Refused> {
        let blended = Blended {
            source: self.source,
            edges,
            chain: self.chain,
            turned: &[],
            overflow: self.overflow,
            spans: self.spans,
        };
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
    let Rounding { cx, source, chain, overflow, spans, .. } = on;
    let blended = Blended { source, edges: &chosen.edges, chain, turned: &[], overflow, spans };
    match radius {
        FilletRadius::Constant { radius } => {
            let radius = *radius;
            let work = |f: f64| on.group(&chosen.edges, Length::mm(radius.mm * f));
            let limit = || bridge::limit(cx, blended, BlendSize::Fillet { radius }, LimitCorners::Apart, &[]);
            // what the faces hold, measured once: asked of a body built not sound, and of every refusal below
            let rooms = std::cell::OnceCell::new();
            let room = || rooms.get_or_init(|| bridge::room(cx, blended)).clone();
            let held = || room().is_ok_and(|rooms| held_at_the_limit(&rooms, radius));
            match attempt(&Sized { size: radius, work: &work, limit: arc_limit(on, &limit), held: Some(&held) }) {
                Ok(attempted) => Ok(chosen.made(attempted)),
                Err(refused) => match (chosen.scope, refused.reason()) {
                    // a corner set back that the kernel does not build where the roundings meeting there do: the
                    // setback is said, and no edge is built alone, where its corner would be lost
                    (_, RefusalReason::BlendNotBuilt { .. })
                        if matches!(on.form.corner, FilletCorner::Setback { .. }) =>
                    {
                        Err(setback_refused(on, chosen, FilletSize::Constant { radius }, refused))
                    }
                    // a span of each edge is not tried edge by edge on the whole edges: its refusal stands with the
                    // largest share of the radius that builds
                    _ if on.form.partial != FilletPartial::Whole => {
                        Err(chosen.scoped(with_largest_share(refused, &work, chosen.edges.len())))
                    }
                    (_, RefusalReason::BlendNotBuilt { .. }) if let Some(made) = ran_out(on, chosen, radius) => {
                        Ok(made)
                    }
                    (EdgeScope::TheseEdges, RefusalReason::BlendNotBuilt { faults, .. }) => {
                        // refused: what the faces hold, measured, says the largest an edge past it takes, and the edges
                        // the kernel named are the ones looked at first
                        let measured = past_room(&chosen.edges, &room()?, radius);
                        let named: Vec<NameId> = faults.iter().map(|f| f.edge).collect();
                        let met: Vec<NameId> = faults
                            .iter()
                            .filter(|f| matches!(f.why, BlendStage::Crossing | BlendStage::FaceEaten))
                            .map(|f| f.edge)
                            .collect();
                        one_by_one(on, chosen, radius, Suspects { measured: &measured, named: &named, met: &met })
                    }
                    // edges asked healed past the ceiling of their tolerance (built past it is a blend not built of its
                    // stage, its edges named, above), or every edge built not sound - or built
                    // and refused by the kernel itself for a face they ate whole, every contour named alike: the edges
                    // that do not take together are looked for, none of them the kernel's suspect (every edge past the
                    // ceiling is told at once)
                    (EdgeScope::TheseEdges, RefusalReason::ToleranceOverCeiling { .. })
                    | (
                        EdgeScope::EveryEdge,
                        RefusalReason::BlendNotBuilt { stage: BlendStage::NotSound | BlendStage::FaceEaten, .. },
                    ) => {
                        let measured = past_room(&chosen.edges, &room()?, radius);
                        one_by_one(on, chosen, radius, Suspects { measured: &measured, named: &[], met: &[] })
                    }
                    (EdgeScope::EveryEdge | EdgeScope::TheseEdges, _) => {
                        Err(chosen.scoped(with_largest_share(refused, &work, chosen.edges.len())))
                    }
                },
            }
        }
        FilletRadius::FullRound => Err(Refused::fault("fillet", "a full round reached the rounding unlaid")),
        FilletRadius::Chord { width } => {
            // the chord steps back as a radius does; the exact construction at the limit knows radii only
            let width = *width;
            let work =
                |f: f64| bridge::fillet(cx, blended, FilletSize::Chord { width: Length::mm(width.mm * f) }, on.form);
            attempt(&Sized { size: width, work: &work, limit: None, held: None })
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
            attempt(&Sized { size: Length::mm(largest), work: &work, limit: None, held: None })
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
            attempt(&Sized { size: Length::mm(largest), work: &work, limit: None, held: None })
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
            AloneReach { chain: self.chain, section: self.form.section, overflow: self.overflow },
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

/// Whether a rounding of `radius` stands at the limit the faces of one of its edges hold, by what `rooms` measured.
fn held_at_the_limit(rooms: &[Room], radius: Length) -> bool {
    rooms.iter().any(|room| match room {
        Room::Holds { largest, .. } => at_the_limit(Against { asked: radius, largest: *largest }),
        Room::Unbounded => false,
    })
}

/// The edges of `edges` whose faces hold less than `radius`, each with the largest it takes: a radius the step back of
/// a size lands within the largest is held, and the exact construction at the limit or the step back builds it.
fn past_room(edges: &[NameId], rooms: &[Room], radius: Length) -> Vec<FilletEdgeIssue> {
    edges
        .iter()
        .zip(rooms)
        .filter_map(|(edge, room)| match room {
            Room::Holds { largest, narrow } if !steps_within(Against { asked: radius, largest: *largest }) => {
                Some(FilletEdgeIssue { edge: *edge, takes: EdgeTakes::UpTo { radius: *largest }, narrow: *narrow })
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
    let blended = Blended {
        source: on.source,
        edges: &chosen.edges,
        chain: on.chain,
        turned: &[],
        overflow: on.overflow,
        spans: on.spans,
    };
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
    let blended = Blended {
        source: on.source,
        edges: &chosen.edges,
        chain: on.chain,
        turned: &[],
        overflow: on.overflow,
        spans: on.spans,
    };
    let met = FilletForm { corner: FilletCorner::Ball, section: on.form.section, partial: on.form.partial };
    if bridge::fillet(on.cx, blended, size, met).is_ok() {
        Refused::of(RefusalReason::CornerSetbackNotBuilt { setback: distance }, "fillet/corner")
    } else {
        chosen.scoped(refused)
    }
}

/// Whether `edges` round together at `radius` as the door builds a size: at it, at the exact construction of its
/// limiting case, or a hair short.
fn size_builds(on: Rounding<'_>, edges: &[NameId], radius: Length) -> bool {
    let blended =
        Blended { source: on.source, edges, chain: on.chain, turned: &[], overflow: on.overflow, spans: on.spans };
    let work = |f: f64| on.group(edges, Length::mm(radius.mm * f));
    let limit = || bridge::limit(on.cx, blended, BlendSize::Fillet { radius }, LimitCorners::Apart, &[]);
    let held = || bridge::room(on.cx, blended).is_ok_and(|rooms| held_at_the_limit(&rooms, radius));
    attempt(&Sized { size: radius, work: &work, limit: arc_limit(on, &limit), held: Some(&held) }).is_ok()
}

/// The exact construction of the limiting case of a rounding, where its section is the arc of its radius over each
/// whole edge: that construction lays the arc along the whole edge, and a conic, a curve continuous in curvature, a
/// span of the edge or a rounding kept on its surface past an edge have no limit of their own built; one left to choose
/// takes the rolled limit, the construction rolling along the edges.
fn arc_limit<'l>(
    on: Rounding<'_>,
    limit: &'l dyn Fn() -> Result<Shape, Refused>,
) -> Option<&'l dyn Fn() -> Result<Shape, Refused>> {
    let FilletForm { section, partial, .. } = on.form;
    let rolls = match on.overflow {
        BlendOverflow::KeepEdge | BlendOverflow::Auto => true,
        BlendOverflow::KeepSurface => false,
    };
    (section == FilletSection::Circular && partial == FilletPartial::Whole && rolls).then_some(limit)
}

/// How many edges a blend refused may hold to be halved for the largest share of its size that builds: seven builds of
/// the whole blend - 0.93 s for every edge of a cube of 10, 65 ms for a plate with a boss, and by the 3.1 s a build of
/// a plate of 165 edges some 22 s, which a refusal does not wait. A blend left to choose builds a share refused rolled
/// once more kept to its surface where the refusal is one keeping to it may mend, so its halving takes up to twice as
/// many builds.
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
