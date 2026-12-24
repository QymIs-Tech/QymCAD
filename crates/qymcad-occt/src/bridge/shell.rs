//! Walls of a thickness: the shell, the plate thickened from a face, faces offset into a sheet. Wraps the entries of
//! `shell.cpp` and `offset_faces.cpp`.

#![expect(
    unsafe_code,
    reason = "the shell entries of `crate::ffi`, called with requests whose lists live for the call"
)]

use qymcad_kernel_port::{ChainReach, NameId, ShellSide};
use qymcad_math::{Length, Point3, Unit3};

use crate::ffi::{
    Code, QymOffsetAsk, QymPlateJoin, QymPlateOf, QymShape, QymShellAsk, QymShellNotes, QymShellSide, QymSlice,
    QymThickenAsk, qym_build_offset_faces, qym_build_shell, qym_build_thicken,
};

use super::blend::chain_record;
use super::handles::shape_out;
use super::status::Refused;
use super::{Context, Shape, name_record, name_records, point_record, unit_record};

/// `open` opened and walls of `thickness` left; each inner wall labelled `ShellWall` after its face.
pub(crate) fn shell(cx: &Context, source: &Shape, walls: ShellWalls<'_>) -> Result<Walled, Refused> {
    let names = name_records(walls.open);
    let side = match walls.side {
        ShellSide::Inward => QymShellSide::Inward,
        ShellSide::Outward => QymShellSide::Outward,
        ShellSide::Centred => QymShellSide::Centred,
    };
    let ask = QymShellAsk {
        source: source.ptr(),
        thickness: walls.thickness.mm,
        side: Code::of(side),
        open: QymSlice::of(&names),
        chain: chain_record(walls.reach),
    };
    let mut notes = QymShellNotes::default();
    let shape = shape_out("shell/build", |out| {
        // SAFETY: the request, its list and the shape it points to live for the call; `out` and `notes` point at
        // locals.
        unsafe { qym_build_shell(cx.record(), &raw const ask, out, &raw mut notes) }
    })?;
    Ok(Walled { shape, inner_sharp: notes.inner_sharp })
}

/// The walls a shell built, and how many inner edges a rounding thicker than the wall asked rounded stay sharp.
pub(crate) struct Walled {
    /// The walled body.
    pub(crate) shape: Shape,
    /// The inner edges left sharp, their rounding r - t not built.
    pub(crate) inner_sharp: u32,
}

/// The walls of a shell.
#[derive(Clone, Copy, Debug)]
pub(crate) struct ShellWalls<'a> {
    /// The thickness.
    pub(crate) thickness: Length,
    /// Which way.
    pub(crate) side: ShellSide,
    /// The faces opened.
    pub(crate) open: &'a [NameId],
    /// Whether they take along the roundings tangent to their rims.
    pub(crate) reach: ChainReach,
}

/// The face `face` of `source` made a plate of `thickness` (signed), joined into `join` when given.
pub(crate) fn thicken(cx: &Context, source: &Shape, plate: Plate<'_>) -> Result<Shape, Refused> {
    let join = match plate.join {
        None => QymPlateJoin::Apart,
        Some(body) => QymPlateJoin::Into { body: body.ptr() },
    };
    let pointers: Vec<*const QymShape> = match plate.of {
        PlateOf::Within { columns, .. } => columns.iter().map(Shape::ptr).collect(),
        PlateOf::Whole | PlateOf::Parted { .. } => Vec::new(),
    };
    let of = match plate.of {
        PlateOf::Whole => QymPlateOf::Whole,
        PlateOf::Parted { along, from } => QymPlateOf::Parted { along: unit_record(along), from: point_record(from) },
        PlateOf::Within { along, from, columns: _ } => {
            QymPlateOf::Within { along: unit_record(along), from: point_record(from), columns: QymSlice::of(&pointers) }
        }
    };
    let thickness = plate.thickness.mm;
    let ask = QymThickenAsk { source: source.ptr(), face: name_record(plate.face), thickness, join, of };
    shape_out("thicken/build", |out| {
        // SAFETY: the request and the shapes it points to live for the call; `out` points at a local.
        unsafe { qym_build_thicken(cx.record(), &raw const ask, out) }
    })
}

/// What of a face a plate is raised from.
#[derive(Clone, Copy, Debug)]
pub(crate) enum PlateOf<'a> {
    /// The face whole.
    Whole,
    /// The face divided along its outline seen along a direction: each sheet of it that looks one way is a solid of its
    /// own, less what stands behind another as seen from a plane. A round seen from its side is its front alone; of an
    /// arc of 270 deg the back is left where the front does not cover it.
    Parted {
        /// The direction.
        along: Unit3,
        /// A point of the plane it is seen from.
        from: Point3,
    },
    /// Those sheets kept within columns before they are raised, so the walls stand along the normal of the face; a
    /// column that meets none of them refuses the whole ([`qymcad_kernel_port::RefusalReason::NothingInCommon`]).
    Within {
        /// The direction.
        along: Unit3,
        /// A point of the plane it is seen from.
        from: Point3,
        /// The columns, one at least.
        columns: &'a [Shape],
    },
}

/// A plate as asked.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Plate<'a> {
    /// The face.
    pub(crate) face: NameId,
    /// The thickness, signed along the face's normal.
    pub(crate) thickness: Length,
    /// The body it joins.
    pub(crate) join: Option<&'a Shape>,
    /// What of the face it is raised from.
    pub(crate) of: PlateOf<'a>,
}

/// `faces` of `source` offset by `distance` into a sheet, each labelled `Instance` after its face.
pub(crate) fn offset_faces(cx: &Context, source: &Shape, faces: &[NameId], distance: Length) -> Result<Shape, Refused> {
    let names = name_records(faces);
    let ask = QymOffsetAsk { source: source.ptr(), faces: QymSlice::of(&names), distance: distance.mm };
    shape_out("offset-faces/build", |out| {
        // SAFETY: the request, its list and the shape it points to live for the call; `out` points at a local.
        unsafe { qym_build_offset_faces(cx.record(), &raw const ask, out) }
    })
}
