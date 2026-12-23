//! The one blob version: a shape as bytes (the exact shape and its labels, no triangulation) and back. Wraps the
//! entries of `blob.cpp`.

#![expect(unsafe_code, reason = "the blob entries of `crate::ffi`, called with records that live for the call")]

use qymcad_kernel_port::ShapeBytes;

use crate::ffi::{QymBytesAsk, QymSlice, qym_blob_read, qym_blob_state, qym_blob_write};

use super::handles::{rows_out, shape_out};
use super::status::Refused;
use super::{Context, Shape};

/// `shape` as blob bytes.
pub(crate) fn write(cx: &Context, shape: &Shape) -> Result<Vec<u8>, Refused> {
    rows_out("blob/write", |out| {
        // SAFETY: the context and the shape live for the call; `out` points at a local the entry writes once.
        unsafe { qym_blob_write(cx.record(), shape.ptr(), out) }
    })
}

/// A shape from blob bytes; bytes of another version or damaged refused with `ShapeBytesUnreadable`.
pub(crate) fn read(cx: &Context, bytes: &[u8]) -> Result<Shape, Refused> {
    let ask = QymBytesAsk { bytes: QymSlice::of(bytes) };
    shape_out("blob/read", |out| {
        // SAFETY: the request and the bytes it borrows live for the call; `out` points at a local.
        unsafe { qym_blob_read(cx.record(), &raw const ask, out) }
    })
}

/// THE BLOB OF `shape` AS IT SETTLES: written, read back and written once more. OCCT's binary stream is not its own
/// fixed point - a coordinate written as 0 reads back as -0 (measured on a block with one edge rounded: one byte of 6482
/// differed) - while a second round trip changes nothing, so a body built in one session and the same body loaded from
/// its blob in another write alike, and a document opened and saved writes the bytes it was opened from.
///
/// Remembered on the shape: the three passes took 38-55 ms for the bodies of the filter of the examples (its largest
/// 309 KB) on every save of a part's bodies for a trial, and once more for the key of every blend asked of a body.
pub(crate) fn settled<'s>(cx: &Context, shape: &'s Shape) -> Result<&'s ShapeBytes, Refused> {
    if let Some(bytes) = shape.settled().get() {
        return Ok(bytes);
    }
    let bytes = write(cx, &read(cx, &write(cx, shape)?)?)?;
    Ok(shape.settled().get_or_init(|| ShapeBytes::new(bytes)))
}

/// A shape from the bytes a save wrote ([`settled`]), the bytes remembered as its settled blob: written again they come
/// out the same, so a body loaded for a trial keys its blends and is saved again with no pass of OCCT's stream.
pub(crate) fn read_settled(cx: &Context, saved: &ShapeBytes) -> Result<Shape, Refused> {
    let shape = read(cx, saved.bytes())?;
    // a shape just read has no settled blob yet: the cell takes this one
    let _fresh = shape.settled().set(saved.clone());
    Ok(shape)
}

/// THE STATE OF `shape`, as bytes that do not depend on the order of its elements: the count of its solids and shells,
/// then its faces (label, orientation, the kind of surface, five by five points over its bounds), its edges (label, the
/// label of the face beside, five points along the curve) and its vertices, each list sorted. The same body built twice
/// can list its elements in another order: a boolean on a copy of a body walks it otherwise than on the body itself
/// (OCCT keys its maps by the address of a sub-shape), so the blob of the same body differed from one rebuild to the
/// next, 206 bytes of 102 504 on the cooler of the samples, all of them records in another order.
pub(crate) fn state(cx: &Context, shape: &Shape) -> Result<Vec<u8>, Refused> {
    rows_out("blob/state", |out| {
        // SAFETY: the context and the shape live for the call; `out` points at a local the entry writes once.
        unsafe { qym_blob_state(cx.record(), shape.ptr(), out) }
    })
}
