//! THE EDGES OF A ROUNDING REFUSED, ONE BY ONE: which of them refuse the radius alone - the ones the kernel named
//! first - what each takes, found by its faces or by halving, and what does take built.

use qymcad_kernel_port::{EdgeTakes, FilletEdgeIssue, LandingNote, NameId, RefusalReason};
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
}

/// THE LARGEST RADIUS EACH OF `edges` TAKES ALONE, found by halving between nothing and `radius` ([`HALVINGS`] times),
/// every edge still open tried at once in one call a step - the memory keeps each try, so a second click builds
/// nothing. The glance at an edge alone checks only the faces the rounding made; the radius said to the person is one
/// the whole build of that edge takes, so what the glance takes is built whole before it is said, and an edge whose
/// whole build takes none of it takes [`EdgeTakes::Nothing`].
fn largest_alone(on: Rounding<'_>, edges: &[NameId], radius: Length) -> Result<Vec<EdgeTakes>, Refused> {
    if edges.is_empty() {
        return Ok(Vec::new());
    }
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
    Ok(edges.iter().zip(low).map(|(edge, low)| built_whole(on, *edge, low)).collect())
}

/// What `edge` takes built whole at `glanced`, the largest the glance at it alone took: that radius where its whole
/// build takes it, else each half of it in turn ([`WHOLE_TRIES`] in all), else nothing.
fn built_whole(on: Rounding<'_>, edge: NameId, glanced: f64) -> EdgeTakes {
    let mut at = glanced;
    for _ in 0..WHOLE_TRIES {
        if at <= 0.0 {
            break;
        }
        if on.group(&[edge], Length::mm(at)).is_ok() {
            return EdgeTakes::UpTo { radius: Length::mm(at) };
        }
        at *= 0.5;
    }
    EdgeTakes::Nothing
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
    refusing: &[NameId],
    radius: Length,
    known: &[FilletEdgeIssue],
) -> Result<Vec<EdgeTakes>, Refused> {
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
    let step = "fillet/one-by-one";
    let refusing = refusing_alone(on, chosen, radius, suspects)?;
    let up_to = takes_of(on, &refusing, radius, known)?;
    let issues: Vec<FilletEdgeIssue> =
        refusing.iter().zip(up_to).map(|(edge, takes)| FilletEdgeIssue { edge: *edge, takes }).collect();
    if issues.is_empty() {
        return Err(each_alone(on, chosen, radius, known));
    }
    let good: Vec<NameId> = chosen.edges.iter().copied().filter(|e| issues.iter().all(|i| i.edge != *e)).collect();
    let Built { shape, taken } = built_rest(on, &good, radius);
    let Some(shape) = shape else {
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

/// THE REFUSAL OF A ROUNDING WHOSE EDGES EACH TAKE THE RADIUS ALONE and not together: neighbouring fillets cross on a
/// face they share; where its width was measured and every edge builds together at the least they share, that is
/// said.
fn each_alone(on: Rounding<'_>, chosen: &Chosen, radius: Length, known: &[FilletEdgeIssue]) -> Refused {
    let step = "fillet/one-by-one";
    let shared = known.iter().filter_map(|k| match k.takes {
        EdgeTakes::UpTo { radius } => Some(radius.mm),
        EdgeTakes::Nothing => None,
    });
    if let Some(least) = shared.reduce(f64::min)
        && size_builds(on, &chosen.edges, Length::mm(least))
    {
        let issues = known.to_vec();
        return Refused::of(RefusalReason::FilletRadiusTooBig { radius, issues, smooth_skipped: chosen.smooth }, step);
    }
    Refused::of(RefusalReason::FilletEdgesOneByOne { radius }, step)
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
                let blended = Blended { source: base, edges: &[*edge], chain: on.chain };
                bridge::fillet(on.cx, blended, FilletSize::Constant { radius }, on.form)
            }
            None => on.group(&[*edge], radius),
        };
        if let Ok(next) = next {
            running = Some(next);
            taken.push(*edge);
        }
    }
    Built { shape: running, taken }
}
