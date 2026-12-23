//! Exact files as bytes: a file read into its tree and solids, and a tree written as the bytes of a file. Wraps the
//! entries of `exchange.cpp`; the spelling of names and the decisions made before the bridge is asked are
//! `crate::exchange`'s.

#![expect(
    unsafe_code,
    reason = "the exchange entries of `crate::ffi`, and the reading of the view of an import, which stays alive until \
              this module frees it"
)]

use core::ptr::{self, NonNull};

use qymcad_kernel_port::{
    ExactFormat, FaceIndex, ImportNode, LengthUnit, NodeIndex, ReadFaceColour, SolidOfFile, WriteFaceColour,
};
use qymcad_math::{Box3, Placement, Rgb};

use crate::ffi::{
    Code, QymExportNodeRow, QymFormat, QymHas, QymImport, QymImportNodeRow, QymImportView, QymLengthUnit, QymOptIndex,
    QymOptRgb, QymOptShape, QymReadAsk, QymReadFaceColourRow, QymRgb, QymShape, QymSlice, QymStatus, QymStr,
    QymWriteAsk, QymWriteFaceColourRow, qym_exchange_read, qym_exchange_write, qym_import_free, qym_import_view,
};

use super::handles::rows_out;
use super::questions::box_of;
use super::status::{Refused, check};
use super::{Context, Shape, name_record, placement_of, placement_record};

/// One solid of a file read.
pub(crate) struct SolidRead {
    /// Its blob.
    pub(crate) blob: Vec<u8>,
    /// The box of its points.
    pub(crate) bounds: Box3,
    /// How many faces it has.
    pub(crate) faces: u32,
}

/// A file read: its tree as the port holds it and its solids.
pub(crate) struct ReadFile {
    /// The nodes, each naming its parent by place.
    pub(crate) nodes: Vec<ImportNode>,
    /// The solids, in the order the nodes count them.
    pub(crate) solids: Vec<SolidRead>,
}

/// One node of a tree to write, its body held.
pub(crate) struct ExportRow<'a> {
    /// The name, spelled for the format.
    pub(crate) name: String,
    /// Its parent.
    pub(crate) parent: Option<NodeIndex>,
    /// Where it stands in its parent.
    pub(crate) place: Placement,
    /// The body of a part.
    pub(crate) body: Option<&'a Shape>,
    /// The node whose product it repeats.
    pub(crate) same_as: Option<NodeIndex>,
    /// Its colour.
    pub(crate) colour: Option<Rgb>,
    /// Colours of single faces of its body.
    pub(crate) face_colours: &'a [WriteFaceColour],
}

/// An import the bridge handed out, freed on drop (its solids with it).
struct ImportGuard {
    /// The import.
    ptr: NonNull<QymImport>,
}

impl Drop for ImportGuard {
    fn drop(&mut self) {
        // SAFETY: the import was handed out by `qym_exchange_read` and is owned by this guard alone.
        let _freed: QymStatus = unsafe { qym_import_free(self.ptr.as_ptr()) };
    }
}

/// The record of a format.
fn format_record(format: ExactFormat) -> Code<QymFormat> {
    Code::of(match format {
        ExactFormat::Step => QymFormat::Step,
        ExactFormat::Iges => QymFormat::Iges,
    })
}

/// The record of an optional index.
fn index_record(index: Option<u32>) -> QymOptIndex {
    match index {
        Some(index) => QymOptIndex { state: Code::of(QymHas::Present), index },
        None => QymOptIndex { state: Code::of(QymHas::Absent), index: 0 },
    }
}

/// The record of an optional colour.
fn colour_record(colour: Option<Rgb>) -> QymOptRgb {
    match colour {
        Some(c) => QymOptRgb { state: Code::of(QymHas::Present), rgb: QymRgb { r: c.r, g: c.g, b: c.b } },
        None => QymOptRgb { state: Code::of(QymHas::Absent), rgb: QymRgb { r: 0, g: 0, b: 0 } },
    }
}

/// The bytes of a file to read, and the path of a file holding them for a format OCCT reads only from a path.
#[derive(Clone, Copy)]
pub(crate) struct FileBytes<'a> {
    /// The bytes.
    pub(crate) bytes: &'a [u8],
    /// A file holding the same bytes, in UTF-8; `None` for a format read from the bytes (STEP).
    pub(crate) path: Option<&'a str>,
}

/// An exact file read from its bytes, or from the path of a file holding them.
pub(crate) fn read(cx: &Context, format: ExactFormat, file: FileBytes<'_>) -> Result<ReadFile, Refused> {
    let step = "exchange/read";
    let ask = QymReadAsk {
        format: format_record(format),
        bytes: QymSlice::of(file.bytes),
        path: QymStr::of(file.path.unwrap_or_default()),
    };
    let mut out: *mut QymImport = ptr::null_mut();
    // SAFETY: the request, the bytes and the path it borrows live for the call; `out` is a local the entry writes
    // once.
    let status = unsafe { qym_exchange_read(cx.record(), &raw const ask, &raw mut out) };
    check(&status, step)?;
    let guard =
        NonNull::new(out).map(|ptr| ImportGuard { ptr }).ok_or_else(|| Refused::fault(step, "Ok with no import"))?;
    let mut view = QymImportView {
        nodes: QymSlice { ptr: ptr::null(), len: 0 },
        face_colours: QymSlice { ptr: ptr::null(), len: 0 },
        solids: QymSlice { ptr: ptr::null(), len: 0 },
    };
    // SAFETY: the import is alive while `guard` lives; the view is a local.
    let status = unsafe { qym_import_view(guard.ptr.as_ptr().cast_const(), &raw mut view) };
    check(&status, step)?;
    let broken = || Refused::fault(step, "an import holds items behind a broken pointer");
    // SAFETY: the slices belong to the import `guard` keeps alive until the end of this function.
    let (rows, colours, solids) = unsafe { (view.nodes.read(), view.face_colours.read(), view.solids.read()) };
    let (rows, colours, solids) = (rows.ok_or_else(broken)?, colours.ok_or_else(broken)?, solids.ok_or_else(broken)?);
    let nodes = rows
        .iter()
        .map(|row| {
            // SAFETY: the row and the text it points to belong to the import `guard` keeps alive.
            unsafe { node_of(row, colours, step) }
        })
        .collect::<Result<Vec<_>, Refused>>()?;
    let solids = solids
        .iter()
        .map(|row| {
            // SAFETY: the bytes belong to the import `guard` keeps alive; only a copy of them is kept.
            let blob = unsafe { row.blob.read() }.ok_or_else(broken)?;
            Ok(SolidRead {
                blob: blob.to_vec(),
                bounds: box_of(&row.bounds, step)?,
                faces: u32::try_from(row.faces).map_err(|_| Refused::fault(step, "too many faces"))?,
            })
        })
        .collect::<Result<Vec<_>, Refused>>()?;
    drop(guard);
    Ok(ReadFile { nodes, solids })
}

/// One node of an import as the port holds it.
///
/// # Safety
///
/// `row` belongs to an import that stays alive and unchanged until this returns.
unsafe fn node_of(
    row: &QymImportNodeRow,
    colours: &[QymReadFaceColourRow],
    step: &'static str,
) -> Result<ImportNode, Refused> {
    let name = match row.name.held() {
        Some(text) => {
            // SAFETY: the caller's promise: the text belongs to the import, alive while its rows are read.
            let bytes = unsafe { text.bytes() }.ok_or_else(|| Refused::fault(step, "a name behind null"))?;
            Some(String::from_utf8_lossy(bytes).into_owned())
        }
        None => None,
    };
    let first = usize::try_from(row.face_colours_first).unwrap_or(usize::MAX);
    let count = usize::try_from(row.face_colours_count).unwrap_or(0);
    let own = colours
        .get(first..first.saturating_add(count))
        .ok_or_else(|| Refused::fault(step, "face colours run past the import"))?;
    let colour = row.colour.held().map(|rgb| Rgb { r: rgb.r, g: rgb.g, b: rgb.b });
    Ok(ImportNode {
        name,
        parent: row.parent.held().map(|index| NodeIndex { index }),
        place: placement_of(row.place),
        solid: row.solid.held().map(|index| SolidOfFile { index }),
        colour,
        repeat_of: row.repeat_of.held().map(|index| NodeIndex { index }),
        face_colours: own
            .iter()
            .map(|c| ReadFaceColour {
                face: FaceIndex { index: c.face },
                colour: Rgb { r: c.colour.r, g: c.colour.g, b: c.colour.b },
            })
            .collect(),
    })
}

/// A tree written as the bytes of a file in `format`, in `unit`.
pub(crate) fn write(
    cx: &Context,
    format: ExactFormat,
    unit: LengthUnit,
    rows: &[ExportRow<'_>],
) -> Result<Vec<u8>, Refused> {
    let mut colours: Vec<QymWriteFaceColourRow> = Vec::new();
    let mut nodes: Vec<QymExportNodeRow> = Vec::with_capacity(rows.len());
    for row in rows {
        let first = qymcad_value::count32(colours.len());
        colours.extend(row.face_colours.iter().map(|c| QymWriteFaceColourRow {
            face: name_record(c.face),
            colour: QymRgb { r: c.colour.r, g: c.colour.g, b: c.colour.b },
        }));
        let count = qymcad_value::count32(row.face_colours.len());
        let body = match row.body {
            Some(shape) => QymOptShape { state: Code::of(QymHas::Present), shape: shape.ptr() },
            None => QymOptShape { state: Code::of(QymHas::Absent), shape: ptr::null::<QymShape>() },
        };
        nodes.push(QymExportNodeRow {
            name: QymStr::of(&row.name),
            parent: index_record(row.parent.map(|p| p.index)),
            place: placement_record(row.place),
            body,
            same_as: index_record(row.same_as.map(|p| p.index)),
            colour: colour_record(row.colour),
            face_colours_first: first,
            face_colours_count: count,
        });
    }
    let ask = QymWriteAsk {
        format: format_record(format),
        unit: Code::of(match unit {
            LengthUnit::Millimetre => QymLengthUnit::Millimetre,
            LengthUnit::Inch => QymLengthUnit::Inch,
        }),
        nodes: QymSlice::of(&nodes),
        face_colours: QymSlice::of(&colours),
    };
    rows_out("exchange/write", |out| {
        // SAFETY: the request, its lists, the names they borrow and the shapes they point to live for the call; `out`
        // points at a local the entry writes once.
        unsafe { qym_exchange_write(cx.record(), &raw const ask, out) }
    })
}
