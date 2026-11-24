//! The entries of `cpp/questions.cpp` and its neighbours: questions on held shapes, always on copies where an algorithm
//! may write. The one job owned here: their declarations, read by the safe wrappers of `crate::bridge`.

#![expect(
    unsafe_code,
    reason = "the declarations of the C++ entries of the questions, which the safe wrappers stand on"
)]

use super::{
    QymBlendChainAsk, QymBlendRibbonAsk, QymBoundsAsk, QymBoundsOut, QymChamferAsk, QymClashAsk, QymContext,
    QymEdgeCurvatureAsk, QymFaceAsk, QymFaceAxisOut, QymFullRoundAsk, QymFullRoundOut, QymInterferenceOut, QymKindOut,
    QymMarksOut, QymMinRoundOut, QymNamesAsk, QymNamesHeldOut, QymPairAsk, QymRows, QymShape, QymShareOut, QymStatus,
    QymToleranceOut, QymValidityOut, QymVolumeAsk, QymVolumeOut,
};

unsafe extern "C" {
    // --- questions.cpp: questions on held shapes, always on copies where an algorithm may write -----------------

    /// Solid, sheet or empty, and the counts of solids, shells and faces.
    pub(crate) fn qym_ask_kind(cx: *const QymContext, shape: *const QymShape, out: *mut QymKindOut) -> QymStatus;

    /// The largest tolerance of the shape's vertices, edges and faces.
    pub(crate) fn qym_ask_tolerance(
        cx: *const QymContext,
        shape: *const QymShape,
        out: *mut QymToleranceOut,
    ) -> QymStatus;

    /// The volume, exact or rough, remembered on the shape once counted.
    pub(crate) fn qym_ask_volume(cx: *const QymContext, ask: *const QymVolumeAsk, out: *mut QymVolumeOut) -> QymStatus;

    /// Whether the shape is a sound solid, remembered on the shape once checked.
    pub(crate) fn qym_ask_validity(
        cx: *const QymContext,
        shape: *const QymShape,
        out: *mut QymValidityOut,
    ) -> QymStatus;

    /// What the shape holds of what was learnt of it.
    pub(crate) fn qym_ask_marks(cx: *const QymContext, shape: *const QymShape, out: *mut QymMarksOut) -> QymStatus;

    /// The box of the shape, by the method asked.
    pub(crate) fn qym_ask_bounds(cx: *const QymContext, ask: *const QymBoundsAsk, out: *mut QymBoundsOut) -> QymStatus;

    /// The exact box of the shape told, as an exact box asked of it before gave it.
    pub(crate) fn qym_keep_exact_box(
        cx: *const QymContext,
        shape: *const QymShape,
        bounds: *const QymBoundsOut,
    ) -> QymStatus;

    /// The solids: rows of [`QymSolidRow`] in the order of the shape.
    pub(crate) fn qym_ask_solids(cx: *const QymContext, shape: *const QymShape, rows: *mut *mut QymRows) -> QymStatus;

    /// The faces: rows of [`QymFaceRow`] in the order of the shape.
    pub(crate) fn qym_ask_faces(cx: *const QymContext, shape: *const QymShape, rows: *mut *mut QymRows) -> QymStatus;

    /// The axis of a round face.
    pub(crate) fn qym_ask_face_axis(
        cx: *const QymContext,
        ask: *const QymFaceAsk,
        out: *mut QymFaceAxisOut,
    ) -> QymStatus;

    /// The edges bounding a face: rows of [`QymLabel`], every one of them, however many.
    pub(crate) fn qym_ask_face_edges(
        cx: *const QymContext,
        ask: *const QymFaceAsk,
        rows: *mut *mut QymRows,
    ) -> QymStatus;

    /// The edges a blend of the edges asked takes, along their tangent chain or not: rows of [`QymLabel`], each once.
    pub(crate) fn qym_ask_blend_chain(
        cx: *const QymContext,
        ask: *const QymBlendChainAsk,
        rows: *mut *mut QymRows,
    ) -> QymStatus;

    /// The curvature of the two faces of an edge across it: rows of [`QymCurvatureRow`] at the stations asked, the ones
    /// where both faces have their curvature defined.
    pub(crate) fn qym_ask_edge_curvature(
        cx: *const QymContext,
        ask: *const QymEdgeCurvatureAsk,
        rows: *mut *mut QymRows,
    ) -> QymStatus;

    /// The full round of the face whose edges are asked: the radius inscribed in it and its two flat sides running the
    /// same way, and the two edges it shares with them.
    pub(crate) fn qym_ask_full_round(
        cx: *const QymContext,
        ask: *const QymFullRoundAsk,
        out: *mut QymFullRoundOut,
    ) -> QymStatus;

    /// The section of the ball of the radius asked rolling along an edge between its two faces: rows of
    /// [`QymRibbonRow`] at the stations asked; none for an edge with no two faces of its own.
    pub(crate) fn qym_ask_blend_ribbon(
        cx: *const QymContext,
        ask: *const QymBlendRibbonAsk,
        rows: *mut *mut QymRows,
    ) -> QymStatus;

    /// The face the first leg of each edge of an asymmetric chamfer lies on: rows of [`QymLegRow`], one an edge
    /// bevelled by two legs or a leg and an angle, read as the build of the chamfer reads it.
    pub(crate) fn qym_ask_chamfer_legs(
        cx: *const QymContext,
        ask: *const QymChamferAsk,
        rows: *mut *mut QymRows,
    ) -> QymStatus;

    /// The smallest radius of curvature toward the side a wall of `offset` goes (below nought inward) of any face of
    /// the shape - a convex rounding for a wall inward, a concave one outward - none when no face bends that way.
    pub(crate) fn qym_ask_min_round(
        cx: *const QymContext,
        shape: *const QymShape,
        offset: f64,
        out: *mut QymMinRoundOut,
    ) -> QymStatus;

    /// The volume two placed shapes share, on copies (never `SetNonDestructive`).
    pub(crate) fn qym_ask_interference(
        cx: *const QymContext,
        ask: *const QymClashAsk,
        out: *mut QymInterferenceOut,
    ) -> QymStatus;

    /// Which names the shape carries among its faces or edges: how many it holds under a name, and rows of the
    /// [`QymName`]s asked that it does not carry.
    pub(crate) fn qym_ask_names_held(
        cx: *const QymContext,
        ask: *const QymNamesAsk,
        out: *mut QymNamesHeldOut,
        missing: *mut *mut QymRows,
    ) -> QymStatus;

    /// Whether two shapes share a sub-shape, so the session keeps them on one thread.
    pub(crate) fn qym_ask_shares(cx: *const QymContext, ask: *const QymPairAsk, out: *mut QymShareOut) -> QymStatus;
}
