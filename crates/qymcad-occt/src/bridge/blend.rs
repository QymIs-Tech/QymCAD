//! Fillets and chamfers of named edges, and the exact construction of a blend refused at its size. Wraps the entries
//! of `blend.cpp` and `blend_limit.cpp`.

#![expect(
    unsafe_code,
    reason = "the blend entries of `crate::ffi`, called with requests whose lists live for the call"
)]

use qymcad_kernel_port::{
    BlendEdgeFault, BlendOverflow, BlendStage, ChainReach, ChamferCorner, EdgeRadius, EdgeSpan, FilletCorner,
    FilletPartial, FilletSection, NameId, RadiusAlong, RadiusAt, RadiusTransition, ReferenceFace, RefusalReason,
};
use qymcad_math::{Angle, Length, Point3, Unit3};

use crate::ffi::{
    Code, QymAloneAsk, QymAloneTry, QymBlendChainAsk, QymBlendCorners, QymBlendKeptAsk, QymBlendLimit,
    QymBlendLimitAsk, QymChainReach, QymChamferAsk, QymChamferSize, QymEdgeChamferRow, QymEdgeFault, QymEdgeRadii,
    QymEdgeRadiusRow, QymEdgeSpanRow, QymFilletAsk, QymFilletRadius, QymFilletSection, QymLegAndAngle, QymLegRow,
    QymName, QymOverflow, QymPartial, QymRadiusAlong, QymRadiusAt, QymRadiusTransition, QymReferenceFace, QymRoomOut,
    QymRoomTag, QymSlice, QymTiltedChord, QymTwoLegs, QymVertexRadii, qym_add_contours_laid_on_surface,
    qym_ask_blend_chain, qym_ask_chamfer_legs, qym_blend_kept_in, qym_blend_room, qym_build_blend_limit,
    qym_build_chamfer, qym_build_fillet, qym_contours_laid_on_surface, qym_fillet_alone,
};

use super::handles::{rows_out, shape_out};
use super::status::{BlendCame, Refused, Why, check};
use super::{Context, Label, Shape, name_record, name_records, point_of, point_record, unit_of};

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
    /// A chord turned about its middle, its width already scaled to the size built at.
    TiltedChord {
        /// The width across the edge.
        width: Length,
        /// The turn from even.
        tilt: Angle,
        /// The face of each edge whose leg the tilt lengthens.
        from: ReferenceFace,
    },
    /// A leg on each face, already scaled to the size built at, the first on the face `from` names.
    TwoLegs {
        /// The leg on the reference face.
        first: Length,
        /// The leg on the other face.
        second: Length,
        /// The face of each edge the first leg lies on.
        from: ReferenceFace,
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
    /// What the blend does where its contact runs off its face past an edge.
    pub(crate) overflow: BlendOverflow,
    /// How much of each edge the blend works: the whole edge, or a span of it.
    pub(crate) partial: FilletPartial,
    /// The edges of a partial blend given a span of their own.
    pub(crate) spans: &'a [EdgeSpan],
}

/// The span of each edge a blend works, as the kernel reads it: its kind, its start and end shares (the whole edge for
/// [`FilletPartial::Whole`]), and the rows of the edges given a span of their own, held for the call.
struct SpanRecords {
    partial: Code<QymPartial>,
    start: f64,
    end: f64,
    rows: Vec<QymEdgeSpanRow>,
}

impl SpanRecords {
    /// The span of `blended`.
    fn of(blended: &Blended<'_>) -> SpanRecords {
        let rows = blended
            .spans
            .iter()
            .flat_map(|set| {
                set.edges.iter().map(|edge| QymEdgeSpanRow {
                    edge: name_record(*edge),
                    start: set.start.share,
                    end: set.end.share,
                })
            })
            .collect();
        match blended.partial {
            FilletPartial::Whole => SpanRecords { partial: Code::of(QymPartial::Whole), start: 0.0, end: 1.0, rows },
            FilletPartial::Span { start, end } => {
                SpanRecords { partial: Code::of(QymPartial::Span), start: start.share, end: end.share, rows }
            }
        }
    }
}

/// The code of what a blend does where its contact runs off its face.
fn overflow_record(overflow: BlendOverflow) -> Code<QymOverflow> {
    Code::of(match overflow {
        BlendOverflow::KeepEdge => QymOverflow::KeepEdge,
        BlendOverflow::KeepSurface => QymOverflow::KeepSurface,
        BlendOverflow::Auto => QymOverflow::Auto,
    })
}

/// The code of how far a blend reaches along tangent edges.
pub(super) fn chain_record(chain: ChainReach) -> Code<QymChainReach> {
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
        FilletSection::CurvatureContinuous { .. } => QymFilletSection::CurvatureContinuous,
    })
}

/// The share of the kernel's curve at the weight 1 of a curve continuous in curvature: its second pole 0.15 of the way
/// from where it touches a face to where the tangents meet (`BlendFunc_SectionFamily::Leg`).
const LEG_AT_WEIGHT_ONE: f64 = 0.15;

/// The one number of the curve across a rounding as the request carries it: a conic's shoulder, the leg of a curve
/// continuous in curvature - its weight times [`LEG_AT_WEIGHT_ONE`] - nought for the arc.
fn rho_record(section: FilletSection) -> f64 {
    match section {
        FilletSection::Conic { rho } => rho.share,
        FilletSection::CurvatureContinuous { weight } => weight.share * LEG_AT_WEIGHT_ONE,
        FilletSection::Circular => 0.0,
    }
}

/// How each edge tried alone reaches along tangent edges and the curve across its rounding.
#[derive(Clone, Copy, Debug)]
pub(crate) struct AloneReach {
    /// How far along tangent edges each try reaches.
    pub(crate) chain: ChainReach,
    /// The curve across each rounding tried.
    pub(crate) section: FilletSection,
    /// What each rounding tried does where its contact runs off its face.
    pub(crate) overflow: BlendOverflow,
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
            FilletSize::Constant { .. }
            | FilletSize::Chord { .. }
            | FilletSize::RunOut { .. }
            | FilletSize::TwoLegs { .. }
            | FilletSize::TiltedChord { .. } => {}
            FilletSize::Varied { at, along, .. } => {
                lists.radii = at.iter().map(|r| QymRadiusAt { at: point_record(r.at), radius: r.radius.mm }).collect();
                lists.along = along
                    .iter()
                    .map(|r| QymRadiusAlong {
                        edge: name_record(r.edge),
                        from: point_record(r.from),
                        toward: point_record(r.toward),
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

/// How many contours of the rounding that made `shape`, asked rolled along their edges, the kernel built kept to their
/// surface: the end of the roll closed on no face there.
pub(crate) fn contours_laid_on_surface(shape: &Shape) -> Result<u32, Refused> {
    let mut count = 0;
    // SAFETY: the shape lives for the call and is only read; `count` is a local.
    let status = unsafe { qym_contours_laid_on_surface(shape.ptr(), &raw mut count) };
    check(&status, "blend/laid-on-surface").map(|()| count)
}

/// The contours of `from`, a rounding built before on the same body, added to those of `shape` built kept to their
/// surface: edges rounded one at a time on the result of the one before count them all.
pub(crate) fn add_contours_laid_on_surface(shape: &mut Shape, from: &Shape) -> Result<(), Refused> {
    let more = contours_laid_on_surface(from)?;
    // SAFETY: both shapes live for the call; only the count of `shape` changes, which no blob of it holds.
    let status = unsafe { qym_add_contours_laid_on_surface(shape.ptr_mut(), more) };
    check(&status, "blend/laid-on-surface")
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
        FilletSize::TwoLegs { first, second, from } => {
            QymFilletRadius::TwoLegs(QymTwoLegs { first: first.mm, second: second.mm, from: reference_record(from) })
        }
        FilletSize::TiltedChord { width, tilt, from } => QymFilletRadius::TiltedChord(QymTiltedChord {
            width: width.mm,
            tilt: tilt.to_radians(),
            from: reference_record(from),
        }),
    };
    let turned = name_records(blended.turned);
    let span = SpanRecords::of(&blended);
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
        overflow: overflow_record(blended.overflow),
        partial: span.partial,
        part_start: span.start,
        part_end: span.end,
        own_spans: QymSlice::of(&span.rows),
        turned: QymSlice::of(&turned),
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

/// The lists a request of a chamfer points at, held for the call: the edges asked, the edges turned, and the edges of
/// the sets each with the size of its set.
struct ChamferRecords {
    names: Vec<QymName>,
    turned: Vec<QymName>,
    own: Vec<QymEdgeChamferRow>,
    span: SpanRecords,
}

impl ChamferRecords {
    /// The lists of `blended` and `sets`.
    fn of(blended: &Blended<'_>, sets: &[EdgeLegs]) -> ChamferRecords {
        let own = sets
            .iter()
            .flat_map(|set| {
                let size = legs_record(set.legs);
                set.edges.iter().map(move |edge| QymEdgeChamferRow { edge: name_record(*edge), size })
            })
            .collect();
        ChamferRecords {
            names: name_records(blended.edges),
            turned: name_records(blended.turned),
            own,
            span: SpanRecords::of(blended),
        }
    }

    /// The request of the chamfer of `blended` at `legs`, its corners standing back `setback` (zero: as they meet),
    /// pointing at these lists.
    fn ask(&self, blended: &Blended<'_>, legs: ChamferLegs, setback: f64) -> QymChamferAsk {
        QymChamferAsk {
            source: blended.source.ptr(),
            edges: QymSlice::of(&self.names),
            size: legs_record(legs),
            chain: chain_record(blended.chain),
            setback,
            own: QymSlice::of(&self.own),
            turned: QymSlice::of(&self.turned),
            overflow: overflow_record(blended.overflow),
            partial: self.span.partial,
            part_start: self.span.start,
            part_end: self.span.end,
            own_spans: QymSlice::of(&self.span.rows),
        }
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
    let records = ChamferRecords::of(&blended, sets);
    let setback = match corner {
        ChamferCorner::Flat | ChamferCorner::Mitre => 0.0,
        ChamferCorner::Blend { setback } => setback.mm,
    };
    let ask = records.ask(&blended, legs, setback);
    let names = &records.names;
    let mut faults = vec![Code::of(QymEdgeFault::Clear); names.len()];
    let made = shape_out("chamfer/build", |out| {
        // SAFETY: the request, its list and the shape it points to live for the call; `out` points at a local and
        // `faults` has one place an edge asked.
        unsafe { qym_build_chamfer(cx.record(), &raw const ask, out, faults.as_mut_ptr()) }
    });
    with_faults(made, blended.edges, &faults)
}

/// The face the first leg of an edge of a chamfer lies on: the middle of the edge, the direction from there into that
/// face, and the face where it carries a label.
#[derive(Clone, Copy, Debug)]
pub(crate) struct LegRow {
    /// The edge, by the name it was asked by.
    pub(crate) edge: NameId,
    /// The middle of the edge.
    pub(crate) at: Point3,
    /// The direction into the face of the first leg.
    pub(crate) into: Unit3,
    /// The direction of the edge there.
    pub(crate) along: Unit3,
    /// The face, where it carries a label.
    pub(crate) face: Option<Label>,
}

/// The face the first leg of each edge of the chamfer of `blended` at `legs` and `sets` lies on, read as its build
/// reads it; no row for an edge bevelled by one leg.
pub(crate) fn chamfer_legs(
    cx: &Context,
    blended: Blended<'_>,
    legs: ChamferLegs,
    sets: &[EdgeLegs],
) -> Result<Vec<LegRow>, Refused> {
    let step = "ask/chamfer-legs";
    let records = ChamferRecords::of(&blended, sets);
    let ask = records.ask(&blended, legs, 0.0);
    let rows: Vec<QymLegRow> = rows_out(step, |out| {
        // SAFETY: the context, the request, its lists and the shape it points to live for the call; `out` points at a
        // local.
        unsafe { qym_ask_chamfer_legs(cx.record(), &raw const ask, out) }
    })?;
    // a direction the kernel could not tell is no row
    Ok(rows
        .into_iter()
        .filter_map(|r| {
            Some(LegRow {
                edge: NameId::from_bits(r.edge.bits),
                at: point_of(r.at),
                into: unit_of(r.into)?,
                along: unit_of(r.along)?,
                face: Label::of(r.face),
            })
        })
        .collect())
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
        QymEdgeFault::NotSound => Some(BlendStage::NotSound),
        QymEdgeFault::OverCeiling => Some(BlendStage::OverCeiling),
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
    sets: &[EdgeLegs],
) -> Result<Shape, Refused> {
    let records = ChamferRecords::of(&blended, sets);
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
        edges: QymSlice::of(&records.names),
        blend,
        chain: chain_record(blended.chain),
        corners: Code::of(match corners {
            LimitCorners::Apart => QymBlendCorners::Apart,
            LimitCorners::Mitred => QymBlendCorners::Mitred,
        }),
        turned: QymSlice::of(&records.turned),
        own: QymSlice::of(&records.own),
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
        /// The face that holds no more: none where it is not told.
        narrow: Option<NameId>,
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
        // a rounding has no legs to turn, and no sizes of its own
        turned: QymSlice::of(&[]),
        own: QymSlice::of(&[]),
    };
    let mut rooms = vec![
        QymRoomOut { tag: Code::of(QymRoomTag::Unbounded), largest: 0.0, narrow: QymName { bits: 0 } };
        names.len()
    ];
    // SAFETY: the request, its list and the shape it points to live for the call; `rooms` has one place an edge.
    let status = unsafe { qym_blend_room(cx.record(), &raw const ask, rooms.as_mut_ptr()) };
    check(&status, "blend/room")?;
    Ok(rooms
        .into_iter()
        .map(|r| match r.tag.get() {
            Some(QymRoomTag::Holds) => Room::Holds {
                largest: Length::mm(r.largest),
                narrow: (r.narrow.bits != 0).then(|| NameId::from_bits(r.narrow.bits)),
            },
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
        overflow: overflow_record(reach.overflow),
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

/// The full round of the face whose edges are `edges`: the radius inscribed in it and its two flat sides running the
/// same way, and the two edges it shares with them.
#[derive(Clone, Copy, Debug)]
pub(crate) struct FullRound {
    /// The radius.
    pub(crate) radius: Length,
    /// The edge of the face with its first side.
    pub(crate) first: NameId,
    /// The edge of the face with its second side.
    pub(crate) second: NameId,
}

/// The full round of the face of `shape` whose edges are `edges`, or its refusal `FullRoundNotFound`.
pub(crate) fn full_round(cx: &Context, shape: &Shape, edges: &[NameId]) -> Result<FullRound, Refused> {
    let step = "ask/full-round";
    let names = name_records(edges);
    let ask = crate::ffi::QymFullRoundAsk { shape: shape.ptr(), edges: QymSlice::of(&names) };
    let mut out = crate::ffi::QymFullRoundOut { radius: 0.0, first: QymName { bits: 0 }, second: QymName { bits: 0 } };
    // SAFETY: the context, the request, its list and the shape it points to live for the call; `out` is a local.
    let status = unsafe { crate::ffi::qym_ask_full_round(cx.record(), &raw const ask, &raw mut out) };
    check(&status, step)?;
    Ok(FullRound {
        radius: Length::mm(out.radius),
        first: NameId::from_bits(out.first.bits),
        second: NameId::from_bits(out.second.bits),
    })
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
