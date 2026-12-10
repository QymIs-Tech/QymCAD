//! THE EDGES OF A ROUNDING REFUSED, ONE BY ONE: which of them refuse the radius alone - the ones the kernel named
//! first - what each takes, found by its faces or by halving, and what does take built.

use qymcad_kernel_port::{EdgeTakes, FilletEdgeIssue, LandingNote, NameId, RefusalReason, TakesNothing};
use qymcad_math::Length;

use super::{Chosen, HALVINGS, Rounding, size_builds};
use crate::bridge::{self, Alone, AloneTry, Blended, FilletSize, Refused, Shape};
use crate::ops::Made;

/// How many radii an edge whose glance took one and whose whole build did not is built whole at, each half the one
/// before, before it is said to take nothing: a bound on the builds of one refusal, not a measure (no edge met so far
/// takes its glance and refuses its whole build).
const WHOLE_TRIES: u32 = 3;

/// What `edge` takes by the measure of its faces in `known`: the largest they hold, where the edge alone builds at it.
fn measured_takes(on: Rounding<'_>, edge: NameId, known: &[FilletEdgeIssue]) -> Option<EdgeTakes> {
    let issue = known.iter().find(|k| k.edge == edge)?;
    let EdgeTakes::UpTo { radius } = issue.takes else { return None };
    size_builds(on, &[edge], radius).then_some(issue.takes)
}

/// What is known of the edges of a rounding refused before any is tried alone: what their faces were measured to
/// hold, and the edges the kernel named in its refusal.
#[derive(Clone, Copy)]
pub(super) struct Suspects<'a> {
    /// The edges whose faces hold less than the radius, each with the largest they hold.
    pub(super) measured: &'a [FilletEdgeIssue],
    /// The edges the kernel named; empty where it named none.
    pub(super) named: &'a [NameId],
    /// The edges the kernel named for meeting another blend - crossing it, or eating a face with it - not for failing
    /// alone: which of such a pair to leave out the kernel does not say.
    pub(super) met: &'a [NameId],
}

/// THE LARGEST RADIUS EACH OF `edges` TAKES ALONE, found by halving between nothing and `radius` ([`HALVINGS`] times),
/// every edge still open tried at once in one call a step - the memory keeps each try, so a second click builds
/// nothing. The glance at an edge alone checks only the faces the rounding made; the radius said to the person is one
/// the whole build of that edge takes, so what the glance takes is built whole before it is said, and an edge whose
/// whole build takes none of it takes `None`.
fn largest_alone(on: Rounding<'_>, edges: &[NameId], radius: Length) -> Result<Vec<Option<Length>>, Refused> {
    if edges.is_empty() {
        return Ok(Vec::new());
    }
    let mut brackets = vec![super::Bracket { low: 0.0, high: radius.mm }; edges.len()];
    for _ in 0..HALVINGS {
        let tries: Vec<AloneTry> = edges
            .iter()
            .zip(&brackets)
            .map(|(edge, bracket)| AloneTry { edge: *edge, radius: Length::mm(bracket.point()) })
            .collect();
        for ((t, alone), bracket) in tries.iter().zip(on.alone(&tries)?).zip(brackets.iter_mut()) {
            match alone {
                Alone::Takes => bracket.low = t.radius.mm,
                Alone::Refuses => bracket.high = t.radius.mm,
            }
        }
    }
    Ok(edges.iter().zip(brackets).map(|(edge, bracket)| built_whole(on, *edge, bracket.low)).collect())
}

/// The radius `edge` takes built whole at `glanced`, the largest the glance at it alone took: that radius where its
/// whole build takes it, else each half of it in turn ([`WHOLE_TRIES`] in all), else `None`.
fn built_whole(on: Rounding<'_>, edge: NameId, glanced: f64) -> Option<Length> {
    let mut at = glanced;
    for _ in 0..WHOLE_TRIES {
        if at <= 0.0 {
            break;
        }
        if on.group(&[edge], Length::mm(at)).is_ok() {
            return Some(Length::mm(at));
        }
        at *= 0.5;
    }
    None
}

/// THE EDGES OF A ROUNDING REFUSED THAT REFUSE THE RADIUS ALONE. The edges the kernel named, and those whose faces hold
/// less, are tried first: the kernel names every chain of edges it could not start or walk, each in a try of its own
/// (a block of 12 edges, two of them R12: those two named). It names one pair of roundings that cross and stops, and
/// joins no corner while a chain is faulty, so where none of the edges it named refuses alone every edge is tried.
/// One edge asked was tried at the radius already: the group refused is that edge refused, and the same build again
/// refuses again (one build of the eight a refused edge costs, 1.0 s of 7.4 s on the cooler's edges).
fn refusing_alone(
    on: Rounding<'_>,
    chosen: &Chosen,
    radius: Length,
    suspects: Suspects<'_>,
) -> Result<Vec<NameId>, Refused> {
    if let [edge] = chosen.edges.as_slice() {
        return Ok(vec![*edge]);
    }
    let refusing = |edges: &[NameId]| -> Result<Vec<NameId>, Refused> {
        let tries: Vec<AloneTry> = edges.iter().map(|e| AloneTry { edge: *e, radius }).collect();
        let answers = on.alone(&tries)?;
        Ok(edges.iter().zip(answers).filter(|(_, a)| *a == Alone::Refuses).map(|(e, _)| *e).collect())
    };
    if suspects.named.is_empty() {
        return refusing(&chosen.edges);
    }
    let first: Vec<NameId> = chosen
        .edges
        .iter()
        .copied()
        .filter(|e| suspects.named.contains(e) || suspects.measured.iter().any(|k| k.edge == *e))
        .collect();
    let found = refusing(&first)?;
    if found.is_empty() { refusing(&chosen.edges) } else { Ok(found) }
}

/// What each of `refusing` takes: the largest its faces were measured to hold, where the edge alone builds at it as the
/// door builds a size (a rounding exactly at the width of its face is the exact construction's), else the largest it
/// takes alone, found by halving - data, not a phrase.
fn takes_of(
    on: Rounding<'_>,
    chosen: &Chosen,
    refusing: &[NameId],
    radius: Length,
    known: &[FilletEdgeIssue],
) -> Result<Vec<EdgeTakes>, Refused> {
    // an edge that takes nothing says the smooth junction only where it ends at one
    let nothing = |edge: NameId| {
        let why =
            if chosen.smooth_ended.contains(&edge) { TakesNothing::EndsAtSmoothJunction } else { TakesNothing::Unsaid };
        EdgeTakes::Nothing { why }
    };
    let mut up_to: Vec<EdgeTakes> = refusing.iter().map(|edge| nothing(*edge)).collect();
    let mut open: Vec<usize> = Vec::new();
    for (i, edge) in refusing.iter().enumerate() {
        match measured_takes(on, *edge, known) {
            Some(takes) => up_to[i] = takes,
            None => open.push(i),
        }
    }
    let unmeasured: Vec<NameId> = open.iter().map(|i| refusing[*i]).collect();
    for (i, found) in open.into_iter().zip(largest_alone(on, &unmeasured, radius)?) {
        if let Some(radius) = found {
            up_to[i] = EdgeTakes::UpTo { radius };
        }
    }
    Ok(up_to)
}

/// THE EDGES THAT REFUSE told with what they take ([`refusing_alone`], [`takes_of`]), and what does take built
/// ([`built_rest`]). What an edge came to alone on the body asked is kept by the factory's memory: a click adding an
/// edge to the fillet asks the others of the same body again and builds alone only those not tried yet.
pub(super) fn one_by_one(
    on: Rounding<'_>,
    chosen: &Chosen,
    radius: Length,
    suspects: Suspects<'_>,
) -> Result<Made, Refused> {
    let known = suspects.measured;
    let met = suspects.met;
    let step = "fillet/one-by-one";
    let refusing = refusing_alone(on, chosen, radius, suspects)?;
    let up_to = takes_of(on, chosen, &refusing, radius, known)?;
    // the face too narrow for an edge, where its faces were measured
    let narrow = |edge: NameId| known.iter().find(|k| k.edge == edge).and_then(|k| k.narrow);
    let issues: Vec<FilletEdgeIssue> = refusing
        .iter()
        .zip(up_to)
        .map(|(edge, takes)| FilletEdgeIssue { edge: *edge, takes, narrow: narrow(*edge) })
        .collect();
    if issues.is_empty() {
        return each_alone(on, chosen, radius, known);
    }
    let good: Vec<NameId> = chosen.edges.iter().copied().filter(|e| issues.iter().all(|i| i.edge != *e)).collect();
    let Built { shape, taken } = built_rest(on, &good, radius);
    let Some(shape) = shape else {
        return Err(Refused::of(
            RefusalReason::FilletRadiusTooBig { radius, issues, smooth_skipped: chosen.smooth },
            step,
        ));
    };
    let left_out: Vec<NameId> = chosen.edges.iter().copied().filter(|e| !taken.contains(e)).collect();
    // an edge left out that the kernel named for meeting another blend, and that builds whole at the radius alone on
    // the body asked, is a choice between the two the kernel did not make: both edges of the top of a wall as thick as
    // the radius, each eating the edge of the other, left one rounded and the other out - the one left out glanced at
    // as refusing alone, while built whole it takes R2 as its twin does. An edge that does not build alone is left
    // out and said, met or not: the kernel names every edge of a rounding met when one of them fails (8 edges of a cap
    // of R8.6, 6 of them building up to R6.57 alone, the other 2 built)
    if left_out.iter().any(|edge| met.contains(edge) && size_builds(on, &[*edge], radius)) {
        return Err(Refused::of(
            RefusalReason::FilletRadiusTooBig { radius, issues, smooth_skipped: chosen.smooth },
            step,
        ));
    }
    Ok(landed_without(chosen, shape, &left_out, taken))
}

/// A ROUNDING WHOSE EDGES EACH TAKE THE RADIUS ALONE and not together: neighbouring fillets cross on a face they
/// share. Where its width was measured and every edge builds together at the least they share, that is said; else the
/// edges that do not take together are looked for ([`apart`]) and the rest built, the edges left out said in yellow;
/// where they are too many to leave out, refused as edges that take the radius one by one.
fn each_alone(on: Rounding<'_>, chosen: &Chosen, radius: Length, known: &[FilletEdgeIssue]) -> Result<Made, Refused> {
    let step = "fillet/one-by-one";
    let shared = known.iter().filter_map(|k| match k.takes {
        EdgeTakes::UpTo { radius } => Some(radius.mm),
        EdgeTakes::Nothing { .. } => None,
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
    match apart(on, &chosen.edges, radius)? {
        Apart::Found { left_out, rest, shape } => Ok(landed_without(chosen, shape, &left_out, rest)),
        Apart::TooMany => Err(Refused::of(RefusalReason::FilletEdgesOneByOne { radius }, step)),
    }
}

/// How many builds the search for the edges that do not take together may spend, a factor on the edges asked, the
/// edges put back counted: a plate of 12 edges took 16 to 22, a part of 44 edges 22, a bar of 20 x 2 x 2 22 to 30 -
/// each a whole build of the rounding.
const SEARCH_BUILDS_PER_EDGE: usize = 2;

/// How many edges the search for the edges that do not take together looks through at most: two builds an edge of a
/// whole rounding - a plate of 165 edges at 3.1 s a build would wait some 17 minutes.
const SEARCH_EDGES: usize = 40;

/// What the search for the edges that do not take together found: the edges left out, the rest in the order of
/// their picks and its body; or more to leave out than the search is to spend or than half the edges asked.
enum Apart {
    Found { left_out: Vec<NameId>, rest: Vec<NameId>, shape: Shape },
    TooMany,
}

/// The builds of the search, counted against its budget.
struct Search<'a> {
    on: Rounding<'a>,
    radius: Length,
    budget: usize,
    spent: std::cell::Cell<usize>,
}

impl Search<'_> {
    /// The rounding of `set` built: its body, `None` where it does not build or the budget is spent; a stop as it is.
    fn builds(&self, set: &[NameId]) -> Result<Option<Shape>, Refused> {
        if self.spent.get() > self.budget {
            return Ok(None);
        }
        self.spent.set(self.spent.get() + 1);
        match self.on.group(set, self.radius) {
            Ok(shape) => Ok(Some(shape)),
            Err(refused) if matches!(refused.reason(), RefusalReason::Stopped) => Err(refused),
            Err(_) => Ok(None),
        }
    }

    /// Whether the budget is spent.
    fn spent(&self) -> bool {
        self.spent.get() > self.budget
    }
}

/// THE EDGES THAT DO NOT TAKE TOGETHER, where each takes the radius alone and the kernel names none: the shortest
/// prefix of the edges (in the order of their picks) that does not build is found by halving, its last edge left out,
/// and so again until the rest builds ([`shortest_failing`]); then each edge left out is put back in its place, kept
/// where the set builds with it ([`put_back`]). Measured: every edge of a plate 20 x 20 x 2 R1.6 - four left out, one
/// an upright face, in 22 builds; a part of 44 edges R1.6 - the two uprights of its rib. Past [`SEARCH_EDGES`] edges,
/// half of them to leave out, or [`SEARCH_BUILDS_PER_EDGE`] builds an edge spent, too many.
fn apart(on: Rounding<'_>, edges: &[NameId], radius: Length) -> Result<Apart, Refused> {
    if edges.len() > SEARCH_EDGES {
        return Ok(Apart::TooMany);
    }
    let search = Search { on, radius, budget: SEARCH_BUILDS_PER_EDGE * edges.len(), spent: std::cell::Cell::new(0) };
    let mut rest: Vec<NameId> = edges.to_vec();
    let mut left_out: Vec<NameId> = Vec::new();
    let shape = loop {
        if let Some(shape) = search.builds(&rest)? {
            break shape;
        }
        left_out.push(rest.remove(shortest_failing(&search, &rest)? - 1));
        if 2 * left_out.len() >= edges.len() || search.spent() {
            return Ok(Apart::TooMany);
        }
    };
    let found = put_back(&search, edges, Kept { rest, shape }, left_out)?;
    Ok(Apart::Found { left_out: found.left_out, rest: found.kept.rest, shape: found.kept.shape })
}

/// The length of the shortest prefix of `rest` that does not build, `rest` itself not building: found by halving, a
/// prefix of no edge building. The set is kept in the order of the picks: the kernel's answer depends on it.
fn shortest_failing(search: &Search<'_>, rest: &[NameId]) -> Result<usize, Refused> {
    let mut low = 1_usize;
    let mut high = rest.len();
    while low < high {
        let middle = low + (high - low) / 2;
        if search.builds(&rest[..middle])?.is_some() {
            low = middle + 1;
        } else {
            high = middle;
        }
    }
    Ok(high)
}

/// A set that builds and its body.
struct Kept {
    rest: Vec<NameId>,
    shape: Shape,
}

/// What putting the edges left out back came to: the set that builds, and the edges still left out.
struct PutBack {
    kept: Kept,
    left_out: Vec<NameId>,
}

/// Each edge of `left_out` put back into `kept` in its place among `edges`, kept where the set builds with it (put
/// back at the end, a set of a part refused that builds in its place). The body of the last set that built is kept
/// here, the memory of groups holding fewer sets than the search tries.
fn put_back(search: &Search<'_>, edges: &[NameId], kept: Kept, left_out: Vec<NameId>) -> Result<PutBack, Refused> {
    let Kept { mut rest, mut shape } = kept;
    let mut still_out = Vec::new();
    for edge in left_out {
        let with: Vec<NameId> = edges.iter().copied().filter(|e| rest.contains(e) || *e == edge).collect();
        match search.builds(&with)? {
            Some(built) => {
                shape = built;
                rest = with;
            }
            None => still_out.push(edge),
        }
    }
    Ok(PutBack { kept: Kept { rest, shape }, left_out: still_out })
}

/// The rounding of the edges of `rest` landed as `shape`, the edges asked and not rounded - left out, or not on the
/// body - said in yellow where there are any.
fn landed_without(chosen: &Chosen, shape: Shape, left_out: &[NameId], rest: Vec<NameId>) -> Made {
    let mut made = Made::plain(shape);
    let mut dropped: Vec<NameId> = left_out.to_vec();
    dropped.extend(chosen.lost.iter().copied());
    if !dropped.is_empty() {
        made.notes.push(LandingNote::EdgesDropped { asked: qymcad_value::count32(chosen.asked), dropped });
    }
    made.blend_edges = rest;
    made
}

/// The edges of a rounding that take, built: the shape, none where none of them builds, and the edges it took.
struct Built {
    shape: Option<Shape>,
    taken: Vec<NameId>,
}

/// THE EDGES THAT TAKE, BUILT: as a group, or one at a time on top of one another - edge by edge on the running result
/// often builds where the group fails at once; one that does not take on top of the rest (the rounds conflicting) is
/// passed over, the most is built.
fn built_rest(on: Rounding<'_>, good: &[NameId], radius: Length) -> Built {
    if good.is_empty() {
        return Built { shape: None, taken: Vec::new() };
    }
    if let Ok(shape) = on.group(good, radius) {
        return Built { shape: Some(shape), taken: good.to_vec() };
    }
    if good.len() == 1 {
        return Built { shape: None, taken: good.to_vec() };
    }
    let mut running: Option<Shape> = None;
    let mut taken = Vec::new();
    for edge in good {
        let next = match running.as_ref() {
            Some(base) => {
                let blended = Blended {
                    source: base,
                    edges: &[*edge],
                    chain: on.chain,
                    turned: &[],
                    overflow: on.overflow,
                    partial: on.partial,
                    spans: on.spans,
                };
                bridge::fillet(on.cx, blended, FilletSize::Constant { radius }, on.form)
            }
            None => on.group(&[*edge], radius),
        };
        if let Ok(mut next) = next {
            // a count that cannot be added leaves the body as built, its contours kept on their surface unsaid
            if let Some(base) = running.as_ref() {
                drop(bridge::add_contours_laid_on_surface(&mut next, base));
            }
            running = Some(next);
            taken.push(*edge);
        }
    }
    Built { shape: running, taken }
}
