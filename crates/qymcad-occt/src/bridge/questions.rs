//! The questions asked of held shapes, never changing them: what a shape is, its volume, soundness, box, solids,
//! faces, the axis and edges of a face, the smallest rounding, the volume two shapes share, which names it carries,
//! whether two shapes share a sub-shape. Wraps `questions.cpp`.

#![expect(
    unsafe_code,
    reason = "the question entries of `crate::ffi`, called with records that live for the call and outputs that are \
              locals"
)]

use qymcad_kernel_port::{BodyMarks, FaceAxis, MadeFaces, NameId, RibbonSection, StationCount, SurfaceKind, Validity};
use qymcad_math::{AxisLine, Box3, Length, Placement, Point3, Span3, Unit3, Volume};

use crate::ffi::{
    Code, QymAxis, QymBlendRibbonAsk, QymBodyKind, QymBoundsAsk, QymBoundsOut, QymBoxMethod, QymBoxState, QymClashAsk,
    QymCurvatureRow, QymEdgeCurvatureAsk, QymElement, QymFaceAsk, QymFaceAxisOut, QymFaceRow, QymHas,
    QymInterferenceOut, QymKindOut, QymLabel, QymMark, QymMarksOut, QymMeasure, QymMinRoundOut, QymName, QymNamesAsk,
    QymNamesHeldOut, QymPairAsk, QymPlacedShape, QymPoint3, QymPrecision, QymRibbonRow, QymRoundness, QymShareOut,
    QymSharing, QymSlice, QymSolidRow, QymSurfaceKind, QymToleranceOut, QymValidity, QymValidityOut, QymVec3,
    QymVolumeAsk, QymVolumeOut, qym_ask_blend_ribbon, qym_ask_bounds, qym_ask_edge_curvature, qym_ask_face_axis,
    qym_ask_face_edges, qym_ask_faces, qym_ask_interference, qym_ask_kind, qym_ask_marks, qym_ask_min_round,
    qym_ask_names_held, qym_ask_shares, qym_ask_solids, qym_ask_tolerance, qym_ask_validity, qym_ask_volume,
    qym_keep_exact_box,
};

use super::handles::{answer_and_rows, rows_out};
use super::status::{Refused, check};
use super::{Context, Label, Shape, name_record, name_records, placement_record, point_of, unit_of};

/// What a shape is, by its sub-shapes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum BodyKindOf {
    /// It holds at least one solid.
    Solid,
    /// It holds faces and no solid.
    Sheet,
    /// It holds no face.
    Empty,
}

/// The answer of [`kind`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Kind {
    /// Solid, sheet or empty.
    pub(crate) body: BodyKindOf,
    /// How many solids.
    pub(crate) solids: u32,
    /// How many shells.
    pub(crate) shells: u32,
}

/// How exactly a volume is integrated.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Precision {
    /// Exactly.
    Exact,
    /// To about one per cent.
    Rough,
}

/// How a box is measured.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum BoxMethod {
    /// The loose box of the geometry: what the deflection of a display mesh is taken from.
    Loose,
    /// The exact box.
    Exact,
    /// The box of the poles of every curve and surface.
    Poles,
    /// The exact box of the faces the operation that made the shape made or trimmed; the whole shape where none are
    /// known of it.
    NewFaces,
}

/// One solid of a shape.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct SolidRow {
    /// Its centre of mass.
    pub(crate) centre: Point3,
    /// Its volume.
    pub(crate) volume: Volume,
}

/// A face of a shape as `qym_ask_faces` lists it: [`qymcad_kernel_port::FaceInfo`] with its label, which the
/// session reads as a name.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct FaceRow {
    /// Its label.
    pub(crate) label: Label,
    /// The kind of its surface.
    pub(crate) kind: SurfaceKind,
    /// The point of its surface at the middle of its parametric bounds.
    pub(crate) at: Point3,
    /// The normal there.
    pub(crate) normal: Unit3,
    /// The normal of its surface at the middle of the surface's own parameter bounds, if the surface gives one there.
    pub(crate) surface_normal: Option<Unit3>,
    /// The axis of a round face.
    pub(crate) axis: FaceAxis,
}

/// Whether two shapes share a sub-shape.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Sharing {
    /// They share one: they stay on one thread.
    Shares,
    /// They share none.
    Apart,
}

/// What a names question found: how many elements of the kind the shape holds under a name, and the names asked it
/// does not carry.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct NamesHeld {
    /// How many named elements of the kind the shape holds.
    pub(crate) held: u32,
    /// The names asked that are not on the shape.
    pub(crate) missing: Vec<NameId>,
}

/// Faces or edges.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Element {
    /// Faces.
    Face,
    /// Edges.
    Edge,
}

/// What a shape is.
pub(crate) fn kind(cx: &Context, shape: &Shape) -> Result<Kind, Refused> {
    let step = "ask/kind";
    let mut out = QymKindOut { kind: Code::of(QymBodyKind::Empty), solids: 0, shells: 0, faces: 0 };
    // SAFETY: the context and the shape live for the call; `out` is a local.
    let status = unsafe { qym_ask_kind(cx.record(), shape.ptr(), &raw mut out) };
    check(&status, step)?;
    let kind = match out.kind.get() {
        Some(QymBodyKind::Solid) => BodyKindOf::Solid,
        Some(QymBodyKind::Sheet) => BodyKindOf::Sheet,
        Some(QymBodyKind::Empty) => BodyKindOf::Empty,
        None => return Err(Refused::fault(step, "a kind of no code")),
    };
    Ok(Kind { body: kind, solids: out.solids, shells: out.shells })
}

/// The largest tolerance of a shape's vertices, edges and faces: how far apart the elements it holds as meeting may
/// stand.
pub(crate) fn tolerance(cx: &Context, shape: &Shape) -> Result<Length, Refused> {
    let mut out = QymToleranceOut { largest: 0.0 };
    // SAFETY: the context and the shape live for the call; `out` is a local.
    let status = unsafe { qym_ask_tolerance(cx.record(), shape.ptr(), &raw mut out) };
    check(&status, "ask/tolerance")?;
    Ok(Length::mm(out.largest))
}

/// The volume, zero for a sheet and for an empty shape.
pub(crate) fn volume(cx: &Context, shape: &Shape, precision: Precision) -> Result<Volume, Refused> {
    let precision = match precision {
        Precision::Exact => QymPrecision::Exact,
        Precision::Rough => QymPrecision::Rough,
    };
    let ask = QymVolumeAsk { shape: shape.ptr(), precision: Code::of(precision) };
    let mut out = QymVolumeOut { volume: 0.0 };
    // SAFETY: the context, the request and the shape it points to live for the call; `out` is a local.
    let status = unsafe { qym_ask_volume(cx.record(), &raw const ask, &raw mut out) };
    check(&status, "ask/volume")?;
    Ok(Volume::mm3(out.volume))
}

/// Whether the shape is sound.
pub(crate) fn validity(cx: &Context, shape: &Shape) -> Result<Validity, Refused> {
    let step = "ask/validity";
    let mut out = QymValidityOut { validity: Code::of(QymValidity::Broken) };
    // SAFETY: the context and the shape live for the call; `out` is a local.
    let status = unsafe { qym_ask_validity(cx.record(), shape.ptr(), &raw mut out) };
    check(&status, step)?;
    match out.validity.get() {
        Some(QymValidity::Sound) => Ok(Validity::Sound),
        Some(QymValidity::Broken) => Ok(Validity::Broken),
        None => Err(Refused::fault(step, "a validity of no code")),
    }
}

/// What the shape holds of what was learnt of it: the check of a sound solid once made, and whether the faces the
/// operation that made it made or trimmed are known.
pub(crate) fn marks(cx: &Context, shape: &Shape) -> Result<BodyMarks, Refused> {
    let step = "ask/marks";
    let unknown = Code::of(QymMark::Unknown);
    let mut out = QymMarksOut { checked: unknown, validity: Code::of(QymValidity::Sound), made_faces: unknown };
    // SAFETY: the context and the shape live for the call; `out` is a local.
    let status = unsafe { qym_ask_marks(cx.record(), shape.ptr(), &raw mut out) };
    check(&status, step)?;
    let checked = match (out.checked.get(), out.validity.get()) {
        (Some(QymMark::Unknown), _) => None,
        (Some(QymMark::Known), Some(QymValidity::Sound)) => Some(Validity::Sound),
        (Some(QymMark::Known), Some(QymValidity::Broken)) => Some(Validity::Broken),
        (None, _) | (Some(QymMark::Known), None) => return Err(Refused::fault(step, "a mark of no code")),
    };
    let made_faces = match out.made_faces.get() {
        Some(QymMark::Known) => MadeFaces::Known,
        Some(QymMark::Unknown) => MadeFaces::Unknown,
        None => return Err(Refused::fault(step, "a mark of no code")),
    };
    Ok(BodyMarks { checked, made_faces })
}

/// The box of the shape, by the method asked.
pub(crate) fn bounds(cx: &Context, shape: &Shape, method: BoxMethod) -> Result<Box3, Refused> {
    let step = "ask/bounds";
    let method = match method {
        BoxMethod::Loose => QymBoxMethod::Loose,
        BoxMethod::Exact => QymBoxMethod::Exact,
        BoxMethod::Poles => QymBoxMethod::Poles,
        BoxMethod::NewFaces => QymBoxMethod::NewFaces,
    };
    let ask = QymBoundsAsk { shape: shape.ptr(), method: Code::of(method) };
    let zero = QymPoint3 { x: 0.0, y: 0.0, z: 0.0 };
    let mut out = QymBoundsOut { state: Code::of(QymBoxState::Empty), min: zero, max: zero };
    // SAFETY: the context, the request and the shape it points to live for the call; `out` is a local.
    let status = unsafe { qym_ask_bounds(cx.record(), &raw const ask, &raw mut out) };
    check(&status, step)?;
    match out.state.get() {
        Some(QymBoxState::Empty) => Ok(Box3::Empty),
        Some(QymBoxState::Spanned) => Ok(Box3::Spanned(Span3 { min: point_of(out.min), max: point_of(out.max) })),
        None => Err(Refused::fault(step, "a box of no state")),
    }
}

/// The exact box of `shape` told, as [`bounds`] by [`BoxMethod::Exact`] gave it for a body of the same blob: asked
/// again, the shape answers it without the search over its surfaces.
pub(crate) fn keep_exact_box(cx: &Context, shape: &Shape, exact: Box3) -> Result<(), Refused> {
    let zero = QymPoint3 { x: 0.0, y: 0.0, z: 0.0 };
    let told = match exact {
        Box3::Empty => QymBoundsOut { state: Code::of(QymBoxState::Empty), min: zero, max: zero },
        Box3::Spanned(span) => QymBoundsOut {
            state: Code::of(QymBoxState::Spanned),
            min: QymPoint3 { x: span.min.x, y: span.min.y, z: span.min.z },
            max: QymPoint3 { x: span.max.x, y: span.max.y, z: span.max.z },
        },
    };
    // SAFETY: the context, the shape and the box live for the call.
    let status = unsafe { qym_keep_exact_box(cx.record(), shape.ptr(), &raw const told) };
    check(&status, "keep/exact-box")
}

/// The solids, in the order of the shape.
pub(crate) fn solids(cx: &Context, shape: &Shape) -> Result<Vec<SolidRow>, Refused> {
    let rows: Vec<QymSolidRow> = rows_out("ask/solids", |out| {
        // SAFETY: the context and the shape live for the call; `out` points at a local the entry writes once.
        unsafe { qym_ask_solids(cx.record(), shape.ptr(), out) }
    })?;
    Ok(rows.into_iter().map(|r| SolidRow { centre: point_of(r.centre), volume: Volume::mm3(r.volume) }).collect())
}

/// The faces, in the order of the shape.
pub(crate) fn faces(cx: &Context, shape: &Shape) -> Result<Vec<FaceRow>, Refused> {
    let step = "ask/faces";
    let rows: Vec<QymFaceRow> = rows_out(step, |out| {
        // SAFETY: the context and the shape live for the call; `out` points at a local the entry writes once.
        unsafe { qym_ask_faces(cx.record(), shape.ptr(), out) }
    })?;
    rows.into_iter()
        .map(|r| {
            let label = Label::of(r.face).ok_or_else(|| Refused::fault(step, "a face label of no code"))?;
            let kind = match r.kind.get() {
                Some(QymSurfaceKind::Plane) => SurfaceKind::Plane,
                Some(QymSurfaceKind::Cylinder) => SurfaceKind::Cylinder,
                Some(QymSurfaceKind::Cone) => SurfaceKind::Cone,
                Some(QymSurfaceKind::Sphere) => SurfaceKind::Sphere,
                Some(QymSurfaceKind::Torus) => SurfaceKind::Torus,
                Some(QymSurfaceKind::Free) => SurfaceKind::Free,
                None => return Err(Refused::fault(step, "a surface of no kind")),
            };
            let normal = unit_of(r.normal).ok_or_else(|| Refused::fault(step, "a face normal of no length"))?;
            let axis = axis_of(r.axis, step)?;
            Ok(FaceRow { label, kind, at: point_of(r.at), normal, surface_normal: unit_of(r.surface_normal), axis })
        })
        .collect()
}

/// The axis of the face `face` of `shape`.
pub(crate) fn face_axis(cx: &Context, shape: &Shape, face: NameId) -> Result<FaceAxis, Refused> {
    let step = "ask/face-axis";
    let ask = QymFaceAsk { shape: shape.ptr(), face: name_record(face) };
    let zero = QymPoint3 { x: 0.0, y: 0.0, z: 0.0 };
    let none = QymVec3 { x: 0.0, y: 0.0, z: 0.0 };
    let mut out =
        QymFaceAxisOut { state: Code::of(QymRoundness::NotRound), axis: QymAxis { origin: zero, direction: none } };
    // SAFETY: the context, the request and the shape it points to live for the call; `out` is a local.
    let status = unsafe { qym_ask_face_axis(cx.record(), &raw const ask, &raw mut out) };
    check(&status, step)?;
    axis_of(out, step)
}

/// The axis a face's answer carries.
fn axis_of(out: QymFaceAxisOut, step: &'static str) -> Result<FaceAxis, Refused> {
    match out.state.get() {
        Some(QymRoundness::NotRound) => Ok(FaceAxis::NotRound),
        Some(QymRoundness::Round) => {
            let direction = unit_of(out.axis.direction).ok_or_else(|| Refused::fault(step, "an axis of no length"))?;
            Ok(FaceAxis::Axis { axis: AxisLine { origin: point_of(out.axis.origin), direction } })
        }
        None => Err(Refused::fault(step, "a roundness of no code")),
    }
}

/// The labels of the edges bounding the face `face` of `shape`.
pub(crate) fn face_edges(cx: &Context, shape: &Shape, face: NameId) -> Result<Vec<Label>, Refused> {
    let step = "ask/face-edges";
    let ask = QymFaceAsk { shape: shape.ptr(), face: name_record(face) };
    let rows: Vec<QymLabel> = rows_out(step, |out| {
        // SAFETY: the context, the request and the shape it points to live for the call; `out` points at a local.
        unsafe { qym_ask_face_edges(cx.record(), &raw const ask, out) }
    })?;
    rows.into_iter().map(|r| Label::of(r).ok_or_else(|| Refused::fault(step, "an edge label of no code"))).collect()
}

/// One station of an edge: where, the direction across it, and the normal curvature of each of its faces that way.
#[derive(Clone, Copy, Debug)]
pub(crate) struct CurvatureRow {
    /// The point of the edge.
    pub(crate) at: Point3,
    /// The direction across it.
    pub(crate) across: Option<Unit3>,
    /// The first face and its curvature.
    pub(crate) first: FaceCurvatureRow,
    /// The second face and its curvature.
    pub(crate) second: FaceCurvatureRow,
}

/// The curvature of one face across an edge.
#[derive(Clone, Copy, Debug)]
pub(crate) struct FaceCurvatureRow {
    /// The face, where it carries a label.
    pub(crate) face: Option<Label>,
    /// The normal curvature, 1/mm, signed to the face's outward normal.
    pub(crate) curvature: f64,
}

/// The curvature of the two faces of `edge` across it at `stations` along it.
pub(crate) fn edge_curvature(
    cx: &Context,
    shape: &Shape,
    edge: NameId,
    stations: StationCount,
) -> Result<Vec<CurvatureRow>, Refused> {
    let step = "ask/edge-curvature";
    let ask = QymEdgeCurvatureAsk { shape: shape.ptr(), edge: name_record(edge), stations: stations.get() };
    let rows: Vec<QymCurvatureRow> = rows_out(step, |out| {
        // SAFETY: the context, the request and the shape it points to live for the call; `out` points at a local.
        unsafe { qym_ask_edge_curvature(cx.record(), &raw const ask, out) }
    })?;
    // a face the shape holds no label of is handed as a label of no code: no name
    Ok(rows
        .into_iter()
        .map(|r| CurvatureRow {
            at: point_of(r.at),
            across: unit_of(r.across),
            first: FaceCurvatureRow { face: Label::of(r.first_face), curvature: r.first },
            second: FaceCurvatureRow { face: Label::of(r.second_face), curvature: r.second },
        })
        .collect())
}

/// The sections of the ball of `radius` rolling along `edge` between its two faces, at `stations` from end to end.
pub(crate) fn blend_ribbon(
    cx: &Context,
    shape: &Shape,
    edge: NameId,
    radius: Length,
    stations: StationCount,
) -> Result<Vec<RibbonSection>, Refused> {
    let step = "ask/blend-ribbon";
    let ask =
        QymBlendRibbonAsk { shape: shape.ptr(), edge: name_record(edge), radius: radius.mm, stations: stations.get() };
    let rows: Vec<QymRibbonRow> = rows_out(step, |out| {
        // SAFETY: the context, the request and the shape it points to live for the call; `out` points at a local.
        unsafe { qym_ask_blend_ribbon(cx.record(), &raw const ask, out) }
    })?;
    Ok(rows
        .into_iter()
        .map(|r| RibbonSection {
            at: point_of(r.at),
            centre: point_of(r.centre),
            first: point_of(r.first),
            second: point_of(r.second),
        })
        .collect())
}

/// The tightest radius of curvature of a face of the shape toward the side a wall of signed `offset` goes (below nought
/// inward), or none where no face bends that way.
pub(crate) fn min_round(cx: &Context, shape: &Shape, offset: Length) -> Result<Option<Length>, Refused> {
    let step = "ask/min-round";
    let mut out = QymMinRoundOut { state: Code::of(QymHas::Absent), radius: 0.0 };
    // SAFETY: the context and the shape live for the call; `out` is a local.
    let status = unsafe { qym_ask_min_round(cx.record(), shape.ptr(), offset.mm, &raw mut out) };
    check(&status, step)?;
    match out.state.get() {
        Some(QymHas::Absent) => Ok(None),
        Some(QymHas::Present) => Ok(Some(Length::mm(out.radius))),
        None => Err(Refused::fault(step, "a rounding of no state")),
    }
}

/// The volume two placed shapes share, or `None` when the kernel could not measure it.
pub(crate) fn interference(cx: &Context, pair: PlacedPair<'_>) -> Result<Option<Volume>, Refused> {
    let step = "ask/interference";
    let placed = |p: PlacedShape<'_>| QymPlacedShape { shape: p.shape.ptr(), place: placement_record(p.place) };
    let ask = QymClashAsk { first: placed(pair.first), second: placed(pair.second) };
    let mut out = QymInterferenceOut { state: Code::of(QymMeasure::Unmeasured), volume: 0.0 };
    // SAFETY: the context, the request and the shapes it points to live for the call; `out` is a local.
    let status = unsafe { qym_ask_interference(cx.record(), &raw const ask, &raw mut out) };
    check(&status, step)?;
    match out.state.get() {
        Some(QymMeasure::Measured) => Ok(Some(Volume::mm3(out.volume))),
        Some(QymMeasure::Unmeasured) => Ok(None),
        None => Err(Refused::fault(step, "a measure of no state")),
    }
}

/// Two placed shapes asked about together.
#[derive(Clone, Copy)]
pub(crate) struct PlacedPair<'a> {
    /// One.
    pub(crate) first: PlacedShape<'a>,
    /// The other.
    pub(crate) second: PlacedShape<'a>,
}

/// Two shapes asked about together.
#[derive(Clone, Copy)]
pub(crate) struct ShapePair<'a> {
    /// One.
    pub(crate) first: &'a Shape,
    /// The other.
    pub(crate) second: &'a Shape,
}

/// A shape and where it stands, for a clash.
#[derive(Clone, Copy)]
pub(crate) struct PlacedShape<'a> {
    /// The shape.
    pub(crate) shape: &'a Shape,
    /// Where it stands.
    pub(crate) place: Placement,
}

/// Which of `names` the faces or edges of `shape` do not carry, and how many it holds under a name.
pub(crate) fn names_held(
    cx: &Context,
    shape: &Shape,
    element: Element,
    names: &[NameId],
) -> Result<NamesHeld, Refused> {
    let records = name_records(names);
    let element = match element {
        Element::Face => QymElement::Face,
        Element::Edge => QymElement::Edge,
    };
    let ask = QymNamesAsk { shape: shape.ptr(), element: Code::of(element), names: QymSlice::of(&records) };
    let start = QymNamesHeldOut { held: 0 };
    let answered = answer_and_rows::<QymNamesHeldOut, QymName>("ask/names-held", start, |out, rows| {
        // SAFETY: the context, the request, the shape and the list it points to live for the call; `out` and `rows`
        // point at locals the entry writes once.
        unsafe { qym_ask_names_held(cx.record(), &raw const ask, out, rows) }
    })?;
    Ok(NamesHeld {
        held: answered.answer.held,
        missing: answered.rows.into_iter().map(|n| NameId::from_bits(n.bits)).collect(),
    })
}

/// Whether two shapes share a sub-shape, so they must stay on one thread.
pub(crate) fn shares(cx: &Context, pair: ShapePair<'_>) -> Result<Sharing, Refused> {
    let step = "ask/shares";
    let ask = QymPairAsk { first: pair.first.ptr(), second: pair.second.ptr() };
    let mut out = QymShareOut { sharing: Code::of(QymSharing::Shares) };
    // SAFETY: the context, the request and the shapes it points to live for the call; `out` is a local.
    let status = unsafe { qym_ask_shares(cx.record(), &raw const ask, &raw mut out) };
    check(&status, step)?;
    match out.sharing.get() {
        Some(QymSharing::Shares) => Ok(Sharing::Shares),
        Some(QymSharing::Apart) => Ok(Sharing::Apart),
        None => Err(Refused::fault(step, "a sharing of no code")),
    }
}

#[cfg(test)]
mod tests;
