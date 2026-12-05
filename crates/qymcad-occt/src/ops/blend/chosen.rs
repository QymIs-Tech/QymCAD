//! WHICH EDGES A BLEND TAKES: the sharp ones of those asked, in the order of their picks, the smooth junctions passed
//! over, the edges asked the body does not have, and whether two of them meet at a vertex.

use std::collections::{HashMap, HashSet};

use qymcad_kernel_port::{
    EdgeChoice, EdgeScope, Junction, LandingNote, Lean, NameId, Named, PickedBy, RefusalReason, RoleSources,
};

use super::{Made, OpCx};
use crate::bridge::{self, Context, Refused, Shape};
use crate::door::size::Attempted;
use crate::memo::Asked;

/// The edges a blend takes and what it passed over.
pub(super) struct Chosen {
    /// The sharp edges on the body, in the order of their picks.
    pub(super) edges: Vec<NameId>,
    /// The edges asked the body does not have.
    pub(super) lost: Vec<NameId>,
    /// How many edges were asked.
    pub(super) asked: usize,
    /// How many smooth junctions were passed over.
    pub(super) smooth: u32,
    /// The edges kept that end at a vertex of a smooth junction: an edge of them that takes no radius is said to run
    /// into the junction of an earlier blend.
    pub(super) smooth_ended: Vec<NameId>,
    /// Every edge of the body, or the edges asked.
    pub(super) scope: EdgeScope,
    /// Whether two of the edges share a vertex.
    pub(super) meeting: Meeting,
    /// Which way the edges go.
    pub(super) leaning: Leaning,
}

/// Which way the edges of a blend go: every one concave - its blend lays material on - or not.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Leaning {
    /// Every edge is concave.
    AllConcave,
    /// One edge or more is convex, or not told.
    Other,
}

/// Which way `edges` of `listing` go, each told by its junction at its middle.
fn leaning_of(listing: &bridge::EdgeList, edges: &[NameId]) -> Leaning {
    let concave = |row: &bridge::EdgeRow| row.junction == Junction::Sharp { lean: Some(Lean::Concave) };
    let asked = listing.edges.iter().filter(|row| row.label.name().is_some_and(|n| edges.contains(&n)));
    if asked.clone().all(concave) && asked.count() > 0 { Leaning::AllConcave } else { Leaning::Other }
}

/// Whether the edges of a blend share a vertex: a corner its bevels can be mitred at, of two edges - where a flat
/// corner and a mitre are one bevel - or of three or more.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Meeting {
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
pub(super) fn choose(ocx: &OpCx<'_>, source: &Shape, choice: &EdgeChoice) -> Result<Chosen, Refused> {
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
pub(super) fn chosen_edges(cx: &Context, source: &Shape, choice: &EdgeChoice) -> Result<Chosen, Refused> {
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
            let leaning = leaning_of(&listing, &sharp);
            let smooth_ended = smooth_ended(&listing, &sharp);
            Ok(Chosen {
                smooth_ended,
                edges: sharp,
                lost: Vec::new(),
                asked,
                smooth: qymcad_value::count32(smooth.len()),
                scope: EdgeScope::EveryEdge,
                meeting,
                leaning,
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
    let leaning = leaning_of(listing, &kept);
    let smooth_ended = smooth_ended(listing, &kept);
    Ok(Chosen {
        smooth_ended,
        edges: kept,
        lost,
        asked: edges.len(),
        smooth: qymcad_value::count32(skipped.len()),
        scope: EdgeScope::TheseEdges,
        meeting,
        leaning,
    })
}

impl Chosen {
    /// What an attempt of these edges made, the edges left out said.
    pub(super) fn made(&self, attempted: Attempted) -> Made {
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
    pub(super) fn scoped(&self, refused: Refused) -> Refused {
        match (self.scope, refused.reason()) {
            (EdgeScope::EveryEdge, RefusalReason::BlendNotBuilt { stage, faults, builds_at, .. }) => refused
                .with_reason(RefusalReason::BlendNotBuilt { scope: EdgeScope::EveryEdge, stage, faults, builds_at }),
            (EdgeScope::EveryEdge | EdgeScope::TheseEdges, _) => refused,
        }
    }

    /// The bytes of the edges for the memo.
    pub(super) fn asked(&self, asked: Asked) -> Asked {
        let scope = match self.scope {
            EdgeScope::EveryEdge => 1,
            EdgeScope::TheseEdges => 2,
        };
        let asked = asked.tag(scope).count(self.edges.len());
        let asked = self.edges.iter().fold(asked, |a, e| a.name(*e));
        self.lost.iter().fold(asked.count(self.lost.len()), |a, e| a.name(*e))
    }
}
