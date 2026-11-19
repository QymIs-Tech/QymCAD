//! The facts the naming reads and the labels it writes: the facts of one walk of a shape, the sides of the pieces of
//! split faces, labels replaced in place, and one label per edge. The C++ side makes no name; the Rust naming engine
//! (`crate::naming`) reads these and writes names back. Wraps the entries of `naming.cpp`.

#![expect(
    unsafe_code,
    reason = "the naming entries of `crate::ffi`, and the reading of the view of the facts they hand out, which stays \
              alive until this module frees it"
)]

use core::ptr::{self, NonNull};

use qymcad_kernel_port::{NameId, Side};
use qymcad_math::{Point3, Vec3};

use crate::ffi::{
    QymAbsorbedRow, QymEdgeFacesRow, QymEdgeMiddleRow, QymEdgeOnFaceRow, QymEndFaceRow, QymFacePlaceRow,
    QymFaceSplitRow, QymLabel, QymNamingFacts, QymNamingFactsView, QymOnFace, QymPieceSideRow, QymPieceSidesAsk,
    QymRelabel, QymRelabelAsk, QymRelabelOut, QymSameSurfaceRow, QymSide, QymSlice, QymStatus, QymUnshareOut,
    qym_naming_facts, qym_naming_facts_free, qym_naming_facts_view, qym_naming_piece_sides, qym_naming_relabel,
    qym_naming_unshare_edges,
};

use super::handles::rows_out;
use super::status::{Refused, check};
use super::{Context, Label, Shape, point_of, vector_of};
use crate::naming::NameOrder;

/// Where a labelled face lies: the point of its surface at the middle of its parametric bounds and the normal there.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct FacePlace {
    /// The face.
    pub(crate) face: Label,
    /// The point.
    pub(crate) at: Point3,
    /// The normal, out of the material.
    pub(crate) normal: Vec3,
}

/// A face sharing its surface with an earlier face.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct SameSurface {
    /// The face.
    pub(crate) face: Label,
    /// The first face met on that surface.
    pub(crate) first: Label,
}

/// The two faces of an edge.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct EdgeFaces {
    /// The edge.
    pub(crate) edge: Label,
    /// One face.
    pub(crate) first: Label,
    /// The other.
    pub(crate) second: Label,
}

/// A face meeting an end of an edge, not one of its own two.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct EndFace {
    /// The edge.
    pub(crate) edge: Label,
    /// The face.
    pub(crate) face: Label,
}

/// Where an edge stands.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct EdgeMiddle {
    /// The edge.
    pub(crate) edge: Label,
    /// Its point at half its length.
    pub(crate) at: Point3,
}

/// What an edge with one face on both sides is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(crate) enum OnFace {
    /// The seam where the surface closes along U.
    SeamAlongU,
    /// The seam where it closes along V.
    SeamAlongV,
    /// An edge inside the face.
    Inside,
}

/// An edge with one face on both sides and where it stands on it, in millionths of the face's range.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct EdgeOnFace {
    /// The edge.
    pub(crate) edge: Label,
    /// What kind of edge.
    pub(crate) kind: OnFace,
    /// The first place.
    pub(crate) along: u32,
    /// The second place.
    pub(crate) across: u32,
}

/// A piece of a face the operation split.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct FaceSplit {
    /// The piece.
    pub(crate) face: Label,
    /// The face it was cut from.
    pub(crate) split_of: Label,
}

/// A label that gave way when two faces merged.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct AbsorbedRow {
    /// The label that gave way.
    pub(crate) loser: Label,
    /// The label of the merged face.
    pub(crate) winner: Label,
}

/// Everything the naming asks of a shape, read in one walk.
#[derive(Clone, Debug, PartialEq, Default)]
pub(crate) struct NamingFacts {
    /// Where each labelled face lies.
    pub(crate) face_places: Vec<FacePlace>,
    /// The faces on one surface.
    pub(crate) same_surfaces: Vec<SameSurface>,
    /// The faces of each labelled edge.
    pub(crate) edge_faces: Vec<EdgeFaces>,
    /// The faces at the ends of each labelled edge.
    pub(crate) end_faces: Vec<EndFace>,
    /// Where each labelled edge stands.
    pub(crate) edge_middles: Vec<EdgeMiddle>,
    /// The edges with one face on both sides.
    pub(crate) edges_on_face: Vec<EdgeOnFace>,
    /// The pieces of split faces.
    pub(crate) face_splits: Vec<FaceSplit>,
    /// The labels absorbed by merges.
    pub(crate) absorbed: Vec<AbsorbedRow>,
}

/// Which side of a face beside it a piece lies on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct PieceSide {
    /// The piece.
    pub(crate) piece: Label,
    /// The face beside it.
    pub(crate) beside: Label,
    /// The side.
    pub(crate) side: Side,
}

/// One label replaced by another.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Relabel {
    /// The label it was.
    pub(crate) from: Label,
    /// The name it becomes.
    pub(crate) to: NameId,
    /// The order of that name, which the merge rule of the bridge reads (`qym_label_wins`).
    pub(crate) order: NameOrder,
}

/// The labels replaced in one call: of faces and of edges.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Relabels<'a> {
    /// Face labels.
    pub(crate) faces: &'a [Relabel],
    /// Edge labels.
    pub(crate) edges: &'a [Relabel],
}

/// Naming facts the bridge handed out, freed on drop.
struct FactsGuard {
    /// The facts.
    ptr: NonNull<QymNamingFacts>,
}

impl Drop for FactsGuard {
    fn drop(&mut self) {
        // SAFETY: the facts were handed out by `qym_naming_facts` and are owned by this guard alone.
        let _freed: QymStatus = unsafe { qym_naming_facts_free(self.ptr.as_ptr()) };
    }
}

/// The rows of a slice of the view, each read by `read`.
///
/// # Safety
///
/// `slice` was written into the view of facts that stay alive and unchanged until this returns.
unsafe fn rows_of<T: Copy, R>(
    slice: QymSlice<T>,
    step: &'static str,
    read: impl Fn(&T) -> Option<R>,
) -> Result<Vec<R>, Refused> {
    // SAFETY: the caller's promise: the facts the view belongs to live while the rows are read.
    let rows = unsafe { slice.read() }.ok_or_else(|| Refused::fault(step, "facts behind a broken pointer"))?;
    rows.iter().map(|r| read(r).ok_or_else(|| Refused::fault(step, "a fact of no code"))).collect()
}

/// The label of a record, `None` for a code of no variant.
fn label(record: QymLabel) -> Option<Label> {
    Label::of(record)
}

/// Everything the naming asks of `shape`, in one walk.
pub(crate) fn facts(cx: &Context, shape: &Shape) -> Result<NamingFacts, Refused> {
    let step = "naming/facts";
    let mut out: *mut QymNamingFacts = ptr::null_mut();
    // SAFETY: the context and the shape live for the call; `out` is a local the entry writes once.
    let status = unsafe { qym_naming_facts(cx.record(), shape.ptr(), &raw mut out) };
    check(&status, step)?;
    let guard =
        NonNull::new(out).map(|ptr| FactsGuard { ptr }).ok_or_else(|| Refused::fault(step, "Ok with no facts"))?;
    let mut view = QymNamingFactsView {
        face_places: QymSlice { ptr: ptr::null(), len: 0 },
        same_surfaces: QymSlice { ptr: ptr::null(), len: 0 },
        edge_faces: QymSlice { ptr: ptr::null(), len: 0 },
        end_faces: QymSlice { ptr: ptr::null(), len: 0 },
        edge_middles: QymSlice { ptr: ptr::null(), len: 0 },
        edges_on_face: QymSlice { ptr: ptr::null(), len: 0 },
        face_splits: QymSlice { ptr: ptr::null(), len: 0 },
        absorbed: QymSlice { ptr: ptr::null(), len: 0 },
    };
    // SAFETY: the facts are alive while `guard` lives; the view is a local.
    let status = unsafe { qym_naming_facts_view(guard.ptr.as_ptr().cast_const(), &raw mut view) };
    check(&status, step)?;
    // SAFETY: every slice belongs to the facts `guard` keeps alive until the end of this function.
    let facts = unsafe { read_view(&view, step)? };
    drop(guard);
    Ok(facts)
}

/// The facts of a view, copied out.
///
/// # Safety
///
/// The view belongs to facts that stay alive and unchanged until this returns.
unsafe fn read_view(view: &QymNamingFactsView, step: &'static str) -> Result<NamingFacts, Refused> {
    // SAFETY: the caller's promise, passed on to every slice of the view.
    unsafe {
        Ok(NamingFacts {
            face_places: rows_of(view.face_places, step, |r: &QymFacePlaceRow| {
                Some(FacePlace { face: label(r.face)?, at: point_of(r.at), normal: vector_of(r.normal) })
            })?,
            same_surfaces: rows_of(view.same_surfaces, step, |r: &QymSameSurfaceRow| {
                Some(SameSurface { face: label(r.face)?, first: label(r.first)? })
            })?,
            edge_faces: rows_of(view.edge_faces, step, |r: &QymEdgeFacesRow| {
                Some(EdgeFaces { edge: label(r.edge)?, first: label(r.first)?, second: label(r.second)? })
            })?,
            end_faces: rows_of(view.end_faces, step, |r: &QymEndFaceRow| {
                Some(EndFace { edge: label(r.edge)?, face: label(r.face)? })
            })?,
            edge_middles: rows_of(view.edge_middles, step, |r: &QymEdgeMiddleRow| {
                Some(EdgeMiddle { edge: label(r.edge)?, at: point_of(r.at) })
            })?,
            edges_on_face: rows_of(view.edges_on_face, step, |r: &QymEdgeOnFaceRow| {
                let kind = match r.kind.get()? {
                    QymOnFace::SeamAlongU => OnFace::SeamAlongU,
                    QymOnFace::SeamAlongV => OnFace::SeamAlongV,
                    QymOnFace::Inside => OnFace::Inside,
                };
                Some(EdgeOnFace { edge: label(r.edge)?, kind, along: r.along, across: r.across })
            })?,
            face_splits: rows_of(view.face_splits, step, |r: &QymFaceSplitRow| {
                Some(FaceSplit { face: label(r.face)?, split_of: label(r.split_of)? })
            })?,
            absorbed: rows_of(view.absorbed, step, |r: &QymAbsorbedRow| {
                Some(AbsorbedRow { loser: label(r.loser)?, winner: label(r.winner)? })
            })?,
        })
    }
}

/// Which side of each face beside it every piece of `pieces` lies on.
pub(crate) fn piece_sides(cx: &Context, shape: &Shape, pieces: &[Label]) -> Result<Vec<PieceSide>, Refused> {
    let step = "naming/piece-sides";
    let records: Vec<QymLabel> = pieces.iter().map(|l| l.record()).collect();
    let ask = QymPieceSidesAsk { shape: shape.ptr(), pieces: QymSlice::of(&records) };
    let rows: Vec<QymPieceSideRow> = rows_out(step, |out| {
        // SAFETY: the request, its list and the shape it points to live for the call; `out` points at a local.
        unsafe { qym_naming_piece_sides(cx.record(), &raw const ask, out) }
    })?;
    rows.iter()
        .map(|r| {
            let side = match r.side.get() {
                Some(QymSide::Front) => Side::Front,
                Some(QymSide::Back) => Side::Back,
                Some(QymSide::On) => Side::On,
                None => return Err(Refused::fault(step, "a side of no code")),
            };
            let piece = label(r.piece).ok_or_else(|| Refused::fault(step, "a piece label of no code"))?;
            let beside = label(r.beside).ok_or_else(|| Refused::fault(step, "a label of no code"))?;
            Ok(PieceSide { piece, beside, side })
        })
        .collect()
}

/// Labels of `shape` replaced in place; the split and absorbed records cleared.
pub(crate) fn relabel(cx: &Context, shape: &mut Shape, relabels: Relabels<'_>) -> Result<(), Refused> {
    let record = |r: &Relabel| QymRelabel { from: r.from.record(), to: Label::named_record(r.to, r.order) };
    let faces: Vec<QymRelabel> = relabels.faces.iter().map(record).collect();
    let edges: Vec<QymRelabel> = relabels.edges.iter().map(record).collect();
    let ask = QymRelabelAsk { shape: shape.ptr_mut(), faces: QymSlice::of(&faces), edges: QymSlice::of(&edges) };
    let mut out = QymRelabelOut { faces: 0, edges: 0 };
    // SAFETY: the shape is owned by the caller and borrowed mutably for the call, so nothing else reads it while it
    // changes; the request and its lists live for the call; `out` is a local.
    let status = unsafe { qym_naming_relabel(cx.record(), &raw const ask, &raw mut out) };
    check(&status, "naming/relabel")
}

/// One label, one edge: every edge wearing a label another edge also wears gets a Positional label of its own.
pub(crate) fn unshare_edges(cx: &Context, shape: &mut Shape) -> Result<u32, Refused> {
    let mut out = QymUnshareOut { given: 0 };
    // SAFETY: the shape is owned by the caller and borrowed mutably for the call; `out` is a local.
    let status = unsafe { qym_naming_unshare_edges(cx.record(), shape.ptr_mut(), &raw mut out) };
    check(&status, "naming/unshare")?;
    Ok(out.given)
}
