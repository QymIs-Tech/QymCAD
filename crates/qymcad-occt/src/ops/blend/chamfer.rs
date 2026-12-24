//! A CHAMFER of the edges asked: one leg, two legs, or a leg and an angle, alone, in sets of their own legs, or mitred;
//! stepped back at its limiting case. The one job owned here: the chamfer's door, as the fillet's is its parent's.

use super::{
    Asked, Attempted, BlendSize, Blended, ChamferAsk, ChamferCorner, ChamferLegs, ChamferSize, Chosen, Context,
    EdgeChamfer, EdgeLegs, FilletPartial, KeptUnder, Leaning, Legs, Length, LimitCorners, Made, Meeting, MemoKey, OpCx,
    ReferenceFace, RefusalReason, Refused, SETBACK_ASKED, Shape, Sized, attempt, blended_corner, bridge, choose,
    chosen_edges, overflow_asked, partial_asked, reach_asked, remembered, with_largest_share,
};

/// A CHAMFER: one leg, two legs, or a leg and an angle; both legs step back, an angle is no length and stays as
/// asked. Of every edge, each leg is measured on the face of its pair the reference asks, as of edges named.
pub(in crate::ops) fn chamfer(ocx: &mut OpCx<'_>, ask: &ChamferAsk) -> Result<Made, Refused> {
    let source = ocx.source()?;
    let chosen = choose(ocx, source, &ask.edges)?;
    let sized = |asked: Asked, size: ChamferSize| match size {
        ChamferSize::Equal { leg } => asked.tag(1).length(leg),
        ChamferSize::TwoLegs { first, second, from } => {
            super::reference_asked(asked.tag(2).length(first).length(second), from)
        }
        ChamferSize::LegAndAngle { leg, angle, from } => {
            super::reference_asked(asked.tag(3).length(leg).angle(angle), from)
        }
    };
    let asked = sized(chosen.asked(Asked::default().tag(2)), ask.size);
    // the sets, each its edges and its size
    let asked = ask.sets.iter().fold(asked.count(ask.sets.len()), |a, set| {
        sized(set.edges.iter().fold(a.count(set.edges.len()), |a, edge| a.name(*edge)), set.size)
    });
    // the edges turned, each by name: a bevel turned on one edge is another body
    let asked = super::turned_asked(asked, &ask.turned);
    let cx = ocx.cx;
    let asked = match ask.corner {
        ChamferCorner::Flat => asked,
        ChamferCorner::Mitre => asked.tag(MITRE_ASKED),
        ChamferCorner::Blend { setback } => asked.tag(SETBACK_ASKED).length(setback),
    };
    // the span is part of the key: a bevel of a span is another body than the bevel of the whole edge
    let key = MemoKey::of(
        cx,
        source,
        partial_asked(overflow_asked(reach_asked(asked, ask.chain), ask.overflow), ask.partial, &ask.spans),
    )?;
    remembered(ocx, KeptUnder::Blend(key), || {
        let blended = Blended {
            source,
            edges: &chosen.edges,
            chain: ask.chain,
            turned: &ask.turned,
            overflow: ask.overflow,
            partial: ask.partial,
            spans: &ask.spans,
        };
        chamfer_work(cx, blended, &chosen, Bevel { size: ask.size, sets: &ask.sets, corner: ask.corner })
    })
}

/// The face the first leg of each edge of the chamfer `ask` lies on, on the body `source`: its edges chosen as the
/// build chooses them, its sizes handed over as the build hands them at their full size.
pub(crate) fn chamfer_legs(cx: &Context, source: &Shape, ask: &ChamferAsk) -> Result<Vec<bridge::LegRow>, Refused> {
    let chosen = chosen_edges(cx, source, &ask.edges)?;
    let sets: Vec<EdgeLegs> =
        ask.sets.iter().map(|set| EdgeLegs { edges: set.edges.clone(), legs: legs_at(set.size, 1.0) }).collect();
    let blended = Blended {
        source,
        edges: &chosen.edges,
        chain: ask.chain,
        turned: &ask.turned,
        overflow: ask.overflow,
        partial: ask.partial,
        spans: &ask.spans,
    };
    bridge::chamfer_legs(cx, blended, legs_at(ask.size, 1.0), &sets)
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

/// THE BEVELS OF SETS OF EDGES OF SIZES OF THEIR OWN: mitred at a corner of three by the exact construction, each
/// edge at the size of its set; else the kernel's, every size stepped back by one factor at its limit, the exact
/// construction of each edge at its own size tried at the limit. At a corner of two edges the kernel's flat corner is
/// their mitre.
fn chamfer_sets(cx: &Context, blended: Blended<'_>, chosen: &Chosen, bevel: Bevel<'_>) -> Result<Made, Refused> {
    let Bevel { size, sets, corner } = bevel;
    let sets_at = |f: f64| -> Vec<EdgeLegs> {
        sets.iter().map(|set| EdgeLegs { edges: set.edges.clone(), legs: legs_at(set.size, f) }).collect()
    };
    let limit_size = limit_size_of(size);
    if corner == ChamferCorner::Mitre && chosen.meeting == Meeting::AtCornerOfThree && whole(blended) {
        return mitred(cx, blended, chosen, Limited { size: limit_size, sets: &sets_at(1.0) });
    }
    if let ChamferCorner::Blend { setback } = corner {
        return blended_corner(cx, blended, chosen, Legs { legs: legs_at(size, 1.0), sets: &sets_at(1.0) }, setback);
    }
    let largest = sets.iter().map(|set| largest_leg(set.size)).fold(largest_leg(size), f64::max);
    let work = |f: f64| bridge::chamfer(cx, blended, legs_at(size, f), &sets_at(f), corner);
    let at_full = sets_at(1.0);
    let corners = if chosen.meeting == Meeting::AtCorner { LimitCorners::Mitred } else { LimitCorners::Apart };
    let exact = || bridge::limit(cx, blended, limit_size, corners, &at_full);
    attempt(&Sized { size: Length::mm(largest), work: &work, limit: exact_kept(blended, &exact), held: None })
        .map(|attempted| chosen.made(attempted))
        .map_err(|refused| chosen.scoped(with_largest_share(refused, &work, chosen.edges.len())))
}

/// The size of a chamfer as the exact construction takes it: one leg on both faces from the first side, two legs or a
/// leg and an angle from the side asked.
fn limit_size_of(size: ChamferSize) -> BlendSize {
    match size {
        ChamferSize::Equal { leg } => BlendSize::Chamfer { first: leg, second: leg, from: ReferenceFace::FirstSide },
        ChamferSize::TwoLegs { first, second, from } => BlendSize::Chamfer { first, second, from },
        ChamferSize::LegAndAngle { leg, angle, from } => BlendSize::LegAndAngle { leg, angle, from },
    }
}

/// What the exact construction is asked: the blend's size and the sets of edges of a size of their own.
#[derive(Clone, Copy)]
struct Limited<'a> {
    size: BlendSize,
    sets: &'a [EdgeLegs],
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
    let limit_size = limit_size_of(size);
    if corner == ChamferCorner::Mitre && chosen.meeting != Meeting::Apart && whole(blended) {
        return mitred(cx, blended, chosen, Limited { size: limit_size, sets: &[] });
    }
    let work = |f: f64| bridge::chamfer(cx, blended, legs(f), &[], corner);
    if let ChamferCorner::Blend { setback } = corner {
        return blended_corner(cx, blended, chosen, Legs { legs: legs(1.0), sets: &[] }, setback);
    }
    // the exact bevels: apart, or where two edges and no three meet at a corner mitred there - a flat corner of two
    // edges is their mitre - which the kernel's flat corner of a convex and a concave edge left at 0.024 to 0.109
    let corners = if chosen.meeting == Meeting::AtCorner { LimitCorners::Mitred } else { LimitCorners::Apart };
    let exact = || bridge::limit(cx, blended, limit_size, corners, &[]);
    // CONCAVE EDGES APART: the bevels of the mitre first, each the fill of its edge ended flat where the face of its
    // second leg runs on or a flat face closes it; the kernel where they are refused. The kernel ends the bevel of an
    // edge under an overhang in corner patches of degree 8, or refuses it, once a far side of the face of its second
    // leg is the tangent edge of a rounding. Reported behaviour: a chamfer of the inner edge under a ridge rounded its
    // ends, and failed at most sizes once the upright edges of the plate were rounded.
    if chosen.leaning == Leaning::AllConcave
        && chosen.meeting == Meeting::Apart
        && whole(blended)
        && let Ok(shape) = bridge::limit(cx, blended, limit_size, LimitCorners::Mitred, &[])
    {
        return Ok(chosen.made(Attempted::as_asked(shape)));
    }
    attempt(&Sized { size: Length::mm(largest), work: &work, limit: exact_kept(blended, &exact), held: None })
        .map(|attempted| chosen.made(attempted))
        .map_err(|refused| chosen.scoped(with_largest_share(refused, &work, chosen.edges.len())))
}

/// Whether a chamfer bevels its edges whole: the exact constructions of its limit, its mitre and its concave edges lay
/// the whole edge and know no span, so a bevel of a span of each edge is the kernel's alone (`blend_span` of the
/// bridge, which cuts the edges at the ends of the span).
fn whole(blended: Blended<'_>) -> bool {
    blended.partial == FilletPartial::Whole
}

/// The exact construction of the limiting case of a bevel, where the bevel rolls along an edge it runs off at, or is
/// left to choose (the construction is the rolled bevel): a bevel kept on its surface past an edge, or of a span of each
/// edge, has no limit of its own built.
fn exact_kept<'l>(
    blended: Blended<'_>,
    exact: &'l dyn Fn() -> Result<Shape, Refused>,
) -> Option<&'l dyn Fn() -> Result<Shape, Refused>> {
    if !whole(blended) {
        return None;
    }
    match blended.overflow {
        qymcad_kernel_port::BlendOverflow::KeepEdge | qymcad_kernel_port::BlendOverflow::Auto => Some(exact),
        qymcad_kernel_port::BlendOverflow::KeepSurface => None,
    }
}

/// THE BEVELS OF EDGES MEETING AT A CORNER MITRED, by the exact construction at the size asked; where it stopped -
/// said as a blend not built - is the corner it lays, said as a mitre not built.
fn mitred(cx: &Context, blended: Blended<'_>, chosen: &Chosen, limited: Limited<'_>) -> Result<Made, Refused> {
    bridge::limit(cx, blended, limited.size, LimitCorners::Mitred, limited.sets)
        .map(|shape| chosen.made(Attempted::as_asked(shape)))
        .map_err(|refused| {
            if matches!(refused.reason(), RefusalReason::BlendNotBuilt { .. }) {
                refused.with_reason(RefusalReason::ChamferMitreNotBuilt)
            } else {
                refused
            }
        })
}
