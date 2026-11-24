//! Fillets and chamfers of named edges, and the exact construction of a blend refused at its size. Wraps the entries
//! of `blend.cpp` and `blend_limit.cpp`.

#![expect(
    unsafe_code,
    reason = "the blend entries of `crate::ffi`, called with requests whose lists live for the call"
)]

use qymcad_kernel_port::{
    BlendEdgeFault, BlendStage, ChainReach, ChamferCorner, EdgeRadius, FilletCorner, FilletSection, NameId,
    RadiusAlong, RadiusAt, RadiusTransition, ReferenceFace, RefusalReason,
};
use qymcad_math::{Angle, Length};

use crate::ffi::{
    Code, QymAloneAsk, QymAloneTry, QymBlendChainAsk, QymBlendCorners, QymBlendKeptAsk, QymBlendLimit,
    QymBlendLimitAsk, QymChainReach, QymChamferAsk, QymChamferSize, QymEdgeChamferRow, QymEdgeFault, QymEdgeRadii,
    QymEdgeRadiusRow, QymFilletAsk, QymFilletRadius, QymFilletSection, QymLegAndAngle, QymRadiusAlong, QymRadiusAt,
    QymRadiusTransition, QymReferenceFace, QymRoomOut, QymRoomTag, QymSlice, QymTwoLegs, QymVertexRadii,
    qym_ask_blend_chain, qym_blend_kept_in, qym_blend_room, qym_build_blend_limit, qym_build_chamfer, qym_build_fillet,
    qym_fillet_alone,
};

use super::handles::{rows_out, shape_out};
use super::status::{BlendCame, Refused, Why, check};
use super::{Context, Label, Shape, name_record, name_records, point_record};

/// How near a vertex of the body a point of a radius at a vertex matches it: 1e-6 mm, the point coming from a
/// rebuild of the same body, so "nearly the same vertex" would be the neighbouring one.
const VERTEX_MATCH: f64 = 1e-6;

/// How the roundings of a fillet meet at a corner and the curve across them: what travels with every build of one
/// fillet, whatever its size.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct FilletForm {
    /// How the roundings meet at a corner of three or more.
    pub(crate) corner: FilletCorner,
    /// The curve across them.
    pub(crate) section: FilletSection,
}

/// The radius of a fillet at the size it is built at.
#[derive(Clone, Copy, Debug)]
pub(crate) enum FilletSize<'a> {
    /// One radius on every edge.
    Constant {
        /// The radius.
        radius: Length,
    },
    /// A radius run out to zero at the ends of a contour that cannot end at it, over the share `over` of each such
    /// end edge.
    RunOut {
        /// The radius.
        radius: Length,
        /// The share of the end edge.
        over: f64,
    },
    /// A chord across the edge, already scaled to the size built at.
    Chord {
        /// The width.
        width: Length,
    },
    /// Radii at vertices and along the edges, every radius already scaled to the size built at.
    Varied {
        /// The radius at ends not listed.
        fallback: Length,
        /// The radii at vertices.
        at: &'a [RadiusAt],
        /// The radii along the edges.
        along: &'a [RadiusAlong],
        /// How the radius goes between two given.
        transition: RadiusTransition,
    },
    /// A radius per set of edges, every radius already scaled to the size built at.
    PerEdge {
        /// The radius of an edge in no set.
        fallback: Length,
        /// The sets of edges and their radii.
        sets: &'a [EdgeRadius],
    },
}

/// The size of a chamfer at the size it is built at.
#[derive(Clone, Copy, Debug)]
pub(crate) enum ChamferLegs {
    /// One leg on both faces.
    Equal {
        /// The leg.
        leg: Length,
    },
    /// A leg on each face.
    Two {
        /// The leg on the reference face.
        first: Length,
        /// The leg on the other.
        second: Length,
        /// The reference face.
        from: ReferenceFace,
    },
    /// A leg and an angle.
    LegAndAngle {
        /// The leg.
        leg: Length,
        /// The angle from the reference face.
        angle: Angle,
        /// The reference face.
        from: ReferenceFace,
    },
}

/// The blend a limiting construction builds.
#[derive(Clone, Copy, Debug)]
pub(crate) enum BlendSize {
    /// A fillet of a radius.
    Fillet {
        /// The radius.
        radius: Length,
    },
    /// A chamfer of two legs.
    Chamfer {
        /// The leg on the reference face.
        first: Length,
        /// The leg on the other.
        second: Length,
        /// The reference face.
        from: ReferenceFace,
    },
    /// A chamfer of a leg and an angle: the second leg is the one the faces of each edge make of the angle.
    LegAndAngle {
        /// The leg on the reference face.
        leg: Length,
        /// The angle from the reference face.
        angle: Angle,
        /// The reference face.
        from: ReferenceFace,
    },
}

/// How the bevels of the exact construction meet where edges asked share a vertex.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum LimitCorners {
    /// No two edges asked share a vertex: refused where they do.
    Apart,
    /// The bevels meet along mitre lines, no patch at the corner.
    Mitred,
}

/// Which edges a blend is asked of, by name, in the order of the pick: edge `k` labels its surface `Blend`
/// `index = k`.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Blended<'a> {
    /// The body.
    pub(crate) source: &'a Shape,
    /// The edges.
    pub(crate) edges: &'a [NameId],
    /// How far along tangent edges the blend reaches.
    pub(crate) chain: ChainReach,
    /// The edges of a bevel whose first leg lies on the other face of their pair; none for a rounding.
    pub(crate) turned: &'a [NameId],
}

/// The code of how far a blend reaches along tangent edges.
fn chain_record(chain: ChainReach) -> Code<QymChainReach> {
    Code::of(match chain {
        ChainReach::Tangent => QymChainReach::Tangent,
        ChainReach::Asked => QymChainReach::Asked,
    })
}

/// The code of the curve across a rounding.
fn section_record(section: FilletSection) -> Code<QymFilletSection> {
    Code::of(match section {
        FilletSection::Circular => QymFilletSection::Circular,
        FilletSection::Conic { .. } => QymFilletSection::Conic,
        FilletSection::CurvatureContinuous => QymFilletSection::CurvatureContinuous,
    })
}

/// The shoulder of the curve across a rounding as the request carries it: a conic's, nought for any other curve.
fn rho_record(section: FilletSection) -> f64 {
    match section {
        FilletSection::Conic { rho } => rho.share,
        FilletSection::Circular | FilletSection::CurvatureContinuous => 0.0,
    }
}

/// How each edge tried alone reaches along tangent edges and the curve across its rounding.
#[derive(Clone, Copy, Debug)]
pub(crate) struct AloneReach {
    /// How far along tangent edges each try reaches.
    pub(crate) chain: ChainReach,
    /// The curve across each rounding tried.
    pub(crate) section: FilletSection,
}

/// The record of a reference face.
fn reference_record(from: ReferenceFace) -> QymReferenceFace {
    match from {
        ReferenceFace::FirstSide => QymReferenceFace::FirstSide,
        ReferenceFace::SecondSide => QymReferenceFace::SecondSide,
        ReferenceFace::FirstByWalk => QymReferenceFace::FirstByWalk,
        ReferenceFace::SecondByWalk => QymReferenceFace::SecondByWalk,
        ReferenceFace::Face { face } => QymReferenceFace::Face { face: name_record(face) },
    }
}

/// The lists a radius of a fillet hands the kernel by reference: the radii at vertices and along the edges of a varied
/// radius, the rows of a radius per edge; empty for the others.
struct RadiusLists {
    radii: Vec<QymRadiusAt>,
    along: Vec<QymRadiusAlong>,
    rows: Vec<QymEdgeRadiusRow>,
}

impl RadiusLists {
    /// The lists of `size`.
    fn of(size: FilletSize<'_>) -> RadiusLists {
        let mut lists = RadiusLists { radii: Vec::new(), along: Vec::new(), rows: Vec::new() };
        match size {
            FilletSize::Constant { .. } | FilletSize::Chord { .. } | FilletSize::RunOut { .. } => {}
            FilletSize::Varied { at, along, .. } => {
                lists.radii = at.iter().map(|r| QymRadiusAt { at: point_record(r.at), radius: r.radius.mm }).collect();
                lists.along = along
                    .iter()
                    .map(|r| QymRadiusAlong {
                        edge: name_record(r.edge),
                        from: point_record(r.from),
                        share: r.share.share,
                        radius: r.radius.mm,
                    })
                    .collect();
            }
            FilletSize::PerEdge { sets, .. } => {
                lists.rows = sets
                    .iter()
                    .flat_map(|set| {
                        set.edges
                            .iter()
                            .map(|edge| QymEdgeRadiusRow { edge: name_record(*edge), radius: set.radius.mm })
                    })
                    .collect();
            }
        }
        lists
    }
}

/// The edges of `blended` rounded, meeting at their corners as `corner` asks.
pub(crate) fn fillet(
    cx: &Context,
    blended: Blended<'_>,
    size: FilletSize<'_>,
    form: FilletForm,
) -> Result<Shape, Refused> {
    let names = name_records(blended.edges);
    let lists = RadiusLists::of(size);
    let RadiusLists { radii, along, rows } = &lists;
    let radius = match size {
        FilletSize::Constant { radius } => QymFilletRadius::Constant { radius: radius.mm },
        FilletSize::Chord { width } => QymFilletRadius::Chord { width: width.mm },
        FilletSize::RunOut { radius, over } => QymFilletRadius::RunOut { radius: radius.mm, over },
        FilletSize::Varied { fallback, transition, .. } => QymFilletRadius::Varied(QymVertexRadii {
            fallback: fallback.mm,
            at: QymSlice::of(radii),
            within: VERTEX_MATCH,
            along: QymSlice::of(along),
            transition: Code::of(match transition {
                RadiusTransition::Smooth => QymRadiusTransition::Smooth,
                RadiusTransition::Straight => QymRadiusTransition::Straight,
            }),
        }),
        FilletSize::PerEdge { fallback, .. } => {
            QymFilletRadius::PerEdge(QymEdgeRadii { fallback: fallback.mm, at: QymSlice::of(rows) })
        }
    };
    let ask = QymFilletAsk {
        source: blended.source.ptr(),
        edges: QymSlice::of(&names),
        radius,
        chain: chain_record(blended.chain),
        section: section_record(form.section),
        setback: match form.corner {
            FilletCorner::Ball => 0.0,
            FilletCorner::Setback { distance } => distance.mm,
        },
        rho: rho_record(form.section),
    };
    let mut faults = vec![Code::of(QymEdgeFault::Clear); names.len()];
    let made = shape_out("fillet/build", |out| {
        // SAFETY: the request, its lists and the shape it points to live for the call; `out` points at a local and
        // `faults` has one place an edge asked.
        unsafe { qym_build_fillet(cx.record(), &raw const ask, out, faults.as_mut_ptr()) }
    });
    let made = with_faults(made, blended.edges, &faults);
    // a blend the kernel was handed is work done, built or refused; a run-out with no end to run out at was not
    if !matches!(&made, Err(refused) if refused.came == BlendCame::Unasked) {
        qymcad_math::work::did(qymcad_math::work::WorkKind::BlendBuilt, 1);
    }
    made
}

/// A set of the edges of a chamfer and its legs.
#[derive(Clone, Debug)]
pub(crate) struct EdgeLegs {
    /// The edges of the set.
    pub(crate) edges: Vec<NameId>,
    /// Their legs.
    pub(crate) legs: ChamferLegs,
}

/// The record of the legs of a bevel.
fn legs_record(legs: ChamferLegs) -> QymChamferSize {
    match legs {
        ChamferLegs::Equal { leg } => QymChamferSize::Equal { leg: leg.mm },
        ChamferLegs::Two { first, second, from } => {
            QymChamferSize::TwoLegs(QymTwoLegs { first: first.mm, second: second.mm, from: reference_record(from) })
        }
        ChamferLegs::LegAndAngle { leg, angle, from } => QymChamferSize::LegAndAngle(QymLegAndAngle {
            leg: leg.mm,
            angle: angle.to_radians(),
            from: reference_record(from),
        }),
    }
}

/// The edges of `blended` bevelled at `legs`, the edges of `sets` at the legs of their set.
pub(crate) fn chamfer(
    cx: &Context,
    blended: Blended<'_>,
    legs: ChamferLegs,
    sets: &[EdgeLegs],
    corner: ChamferCorner,
) -> Result<Shape, Refused> {
    qymcad_math::work::did(qymcad_math::work::WorkKind::BlendBuilt, 1);
    let names = name_records(blended.edges);
    let turned = name_records(blended.turned);
    let own: Vec<QymEdgeChamferRow> = sets
        .iter()
        .flat_map(|set| {
            let size = legs_record(set.legs);
            set.edges.iter().map(move |edge| QymEdgeChamferRow { edge: name_record(*edge), size })
        })
        .collect();
    let ask = QymChamferAsk {
        source: blended.source.ptr(),
        edges: QymSlice::of(&names),
        size: legs_record(legs),
        chain: chain_record(blended.chain),
        setback: match corner {
            ChamferCorner::Flat | ChamferCorner::Mitre => 0.0,
            ChamferCorner::Blend { setback } => setback.mm,
        },
        own: QymSlice::of(&own),
        turned: QymSlice::of(&turned),
    };
    let mut faults = vec![Code::of(QymEdgeFault::Clear); names.len()];
    let made = shape_out("chamfer/build", |out| {
        // SAFETY: the request, its list and the shape it points to live for the call; `out` points at a local and
        // `faults` has one place an edge asked.
        unsafe { qym_build_chamfer(cx.record(), &raw const ask, out, faults.as_mut_ptr()) }
    });
    with_faults(made, blended.edges, &faults)
}

/// Where the blend of an edge stopped, as the kernel told it; `None` for an edge it named no fault on, or a code of
/// no variant.
fn edge_stage(fault: Code<QymEdgeFault>) -> Option<BlendStage> {
    match fault.get()? {
        QymEdgeFault::Clear => None,
        QymEdgeFault::Unsaid => Some(BlendStage::Unsaid),
        QymEdgeFault::NoStart => Some(BlendStage::NoStart),
        QymEdgeFault::WalkStopped => Some(BlendStage::WalkStopped),
        QymEdgeFault::Twisted => Some(BlendStage::Twisted),
        QymEdgeFault::Corner => Some(BlendStage::Corner),
        QymEdgeFault::Crossing => Some(BlendStage::Crossing),
        QymEdgeFault::FaceEaten => Some(BlendStage::FaceEaten),
    }
}

/// A refusal of the kernel's blend with the edges it named put into it: `faults` holds one place an edge of `edges`.
fn with_faults(
    made: Result<Shape, Refused>,
    edges: &[NameId],
    faults: &[Code<QymEdgeFault>],
) -> Result<Shape, Refused> {
    made.map_err(|mut refused| {
        if let Why::Kernel(
            RefusalReason::BlendNotBuilt { faults: named, .. } | RefusalReason::ChamferTooBig { faults: named, .. },
        ) = &mut refused.why
        {
            *named = edges
                .iter()
                .zip(faults)
                .filter_map(|(edge, fault)| Some(BlendEdgeFault { edge: *edge, why: edge_stage(*fault)? }))
                .collect();
        }
        refused
    })
}

/// The exact construction of a blend: straight edges between planar faces meeting convexly, sharing no vertex or,
/// bevels `Mitred`, meeting along mitre lines where they do, and, reaching along the tangent chain, with no tangent
/// edge running on from them; anything else refused with `BlendNotBuilt`. What a blend refused at its size is tried at,
/// and how a bevel with mitred corners is built.
pub(crate) fn limit(
    cx: &Context,
    blended: Blended<'_>,
    size: BlendSize,
    corners: LimitCorners,
) -> Result<Shape, Refused> {
    let names = name_records(blended.edges);
    let turned = name_records(blended.turned);
    let blend = match size {
        BlendSize::Fillet { radius } => QymBlendLimit::Fillet { radius: radius.mm },
        BlendSize::Chamfer { first, second, from } => {
            QymBlendLimit::Chamfer(QymTwoLegs { first: first.mm, second: second.mm, from: reference_record(from) })
        }
        BlendSize::LegAndAngle { leg, angle, from } => QymBlendLimit::LegAndAngle(QymLegAndAngle {
            leg: leg.mm,
            angle: angle.to_radians(),
            from: reference_record(from),
        }),
    };
    let ask = QymBlendLimitAsk {
        source: blended.source.ptr(),
        edges: QymSlice::of(&names),
        blend,
        chain: chain_record(blended.chain),
        corners: Code::of(match corners {
            LimitCorners::Apart => QymBlendCorners::Apart,
            LimitCorners::Mitred => QymBlendCorners::Mitred,
        }),
        turned: QymSlice::of(&turned),
    };
    shape_out("blend/limit", |out| {
        // SAFETY: the request, its list and the shape it points to live for the call; `out` points at a local.
        unsafe { qym_build_blend_limit(cx.record(), &raw const ask, out) }
    })
}

/// What the faces beside an edge hold of a rounding, measured on its planar faces before any build.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Room {
    /// They hold a rounding up to `largest`, and no larger.
    Holds {
        /// The largest radius.
        largest: Length,
    },
    /// Not measured (an edge or a face not of planes and lines): the kernel tells.
    Unbounded,
}

/// What the faces beside each edge of `blended` hold of a rounding, in the order of its edges (`qym_blend_room`): a
/// face w wide across a straight edge between planes holds up to w tan(angle / 2), two parallel edges asked on it share
/// the width.
pub(crate) fn room(cx: &Context, blended: Blended<'_>) -> Result<Vec<Room>, Refused> {
    let names = name_records(blended.edges);
    let ask = QymBlendLimitAsk {
        source: blended.source.ptr(),
        edges: QymSlice::of(&names),
        blend: QymBlendLimit::Fillet { radius: 1.0 },
        chain: chain_record(blended.chain),
        corners: Code::of(QymBlendCorners::Apart),
        // a rounding has no legs to turn
        turned: QymSlice::of(&[]),
    };
    let mut rooms = vec![QymRoomOut { tag: Code::of(QymRoomTag::Unbounded), largest: 0.0 }; names.len()];
    // SAFETY: the request, its list and the shape it points to live for the call; `rooms` has one place an edge.
    let status = unsafe { qym_blend_room(cx.record(), &raw const ask, rooms.as_mut_ptr()) };
    check(&status, "blend/room")?;
    Ok(rooms
        .into_iter()
        .map(|r| match r.tag.get() {
            Some(QymRoomTag::Holds) => Room::Holds { largest: Length::mm(r.largest) },
            Some(QymRoomTag::Unbounded) | None => Room::Unbounded,
        })
        .collect())
}

/// One edge rounded alone at one radius.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct AloneTry {
    /// The edge.
    pub(crate) edge: NameId,
    /// The radius.
    pub(crate) radius: Length,
}

/// What one edge came to, rounded alone on a body at a radius.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Alone {
    /// It took the radius.
    Takes,
    /// It refused it.
    Refuses,
}

/// What each edge of `tries` comes to rounded alone on `source` reaching `chain`, in the order of the tries: each try
/// is the fillet of that one edge as [`fillet`] would build it, the body thrown away. On OCCT's pool the tries run side
/// by side (`qym_fillet_alone`).
pub(crate) fn fillet_alone(
    cx: &Context,
    source: &Shape,
    tries: &[AloneTry],
    reach: AloneReach,
) -> Result<Vec<Alone>, Refused> {
    let records: Vec<QymAloneTry> =
        tries.iter().map(|t| QymAloneTry { edge: name_record(t.edge), radius: t.radius.mm }).collect();
    let ask = QymAloneAsk {
        source: source.ptr(),
        tries: QymSlice::of(&records),
        chain: chain_record(reach.chain),
        section: section_record(reach.section),
        rho: rho_record(reach.section),
    };
    let mut took = vec![0_u32; records.len()];
    // SAFETY: the request, its list and the shape it points to live for the call; `took` has one place a try.
    let status = unsafe { qym_fillet_alone(cx.record(), &raw const ask, took.as_mut_ptr()) };
    check(&status, "fillet/alone")?;
    Ok(took.into_iter().map(|t| if t == 1 { Alone::Takes } else { Alone::Refuses }).collect())
}

/// A result of a blend and the body it blends, for the check that it stands within it ([`kept_in`]).
#[derive(Clone, Copy)]
pub(crate) struct BlendPair<'a> {
    /// The body blended.
    pub(crate) source: &'a Shape,
    /// The result.
    pub(crate) made: &'a Shape,
}

/// THE CHECK THAT A BLEND STANDS WITHIN THE BODY IT BLENDS (`qym_blend_kept_in`), the one every blend passes before it
/// lands: refused `BlendPastBody` where the result stands further past the body than `reach` and its size allow.
pub(crate) fn kept_in(cx: &Context, pair: BlendPair<'_>, reach: Length) -> Result<(), Refused> {
    let ask = QymBlendKeptAsk { source: pair.source.ptr(), made: pair.made.ptr(), reach: reach.mm };
    // SAFETY: the context, the request and both shapes it points to live for the call; the entry writes nothing.
    let status = unsafe { qym_blend_kept_in(cx.record(), &raw const ask) };
    check(&status, "blend/check")
}

/// The edges a blend of `edges` of `shape` takes, reaching along their tangent chain as `chain` asks: the chains the
/// kernel lays of them, read without a build, each edge once.
pub(crate) fn blend_chain(
    cx: &Context,
    shape: &Shape,
    edges: &[NameId],
    chain: ChainReach,
) -> Result<Vec<Label>, Refused> {
    let step = "ask/blend-chain";
    let names = name_records(edges);
    let ask = QymBlendChainAsk { shape: shape.ptr(), edges: QymSlice::of(&names), chain: chain_record(chain) };
    let rows: Vec<crate::ffi::QymLabel> = rows_out(step, |out| {
        // SAFETY: the context, the request, its list and the shape it points to live for the call; `out` points at a
        // local.
        unsafe { qym_ask_blend_chain(cx.record(), &raw const ask, out) }
    })?;
    rows.into_iter().map(|r| Label::of(r).ok_or_else(|| Refused::fault(step, "an edge label of no code"))).collect()
}
