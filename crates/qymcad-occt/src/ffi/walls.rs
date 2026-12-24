//! The requests of the walls of a thickness: a shell, a plate thickened, faces offset - the twins of
//! `cpp/ffi_walls.hpp`, read as the requests of `asks.rs` are.

use super::{Code, QymChainReach, QymName, QymPoint3, QymShape, QymShellSide, QymSlice, QymVec3};

/// `qym_build_shell`: faces opened, walls left; each inner wall labelled `ShellWall` after the name of the face it
/// is the image of.
#[repr(C)]
#[derive(Clone, Copy)]
pub(crate) struct QymShellAsk {
    /// The body (input [`super::QymInput::Source`]).
    pub(crate) source: *const QymShape,
    /// The wall thickness, above zero.
    pub(crate) thickness: f64,
    /// Which way the wall goes.
    pub(crate) side: Code<QymShellSide>,
    /// The faces opened.
    pub(crate) open: QymSlice<QymName>,
    /// Whether the faces opened take along the roundings tangent to their rims.
    pub(crate) chain: Code<QymChainReach>,
}
layout!(QymShellAsk, size 48, align 8, source @ 0, thickness @ 8, side @ 16, open @ 24, chain @ 40);

/// What `qym_build_shell` tells beside the body it hands out.
#[repr(C)]
#[derive(Clone, Copy, Default)]
pub(crate) struct QymShellNotes {
    /// How many inner edges a rounding thicker than the wall asked rounded r - t stay sharp.
    pub(crate) inner_sharp: u32,
}
layout!(QymShellNotes, size 4, align 4, inner_sharp @ 0);

/// Where a thickened plate goes: [`qymcad_kernel_port::PlateJoin`].
#[repr(C, u32)]
#[derive(Clone, Copy)]
#[expect(dead_code, reason = "written by Rust and read by C++ only: rustc sees no read of the payload")]
pub(crate) enum QymPlateJoin {
    /// A body of its own.
    Apart = 1,
    /// United with a held body.
    Into {
        /// The body (input [`super::QymInput::Join`]).
        body: *const QymShape,
    } = 2,
}
layout!(QymPlateJoin, size 16, align 8);

/// What of a face a plate is raised from.
#[repr(C, u32)]
#[derive(Clone, Copy)]
#[expect(dead_code, reason = "written by Rust and read by C++ only: rustc sees no read of the payload")]
pub(crate) enum QymPlateOf {
    /// The face whole.
    Whole = 1,
    /// Each sheet of the face that looks one way along a direction, a solid of its own, less what another hides.
    Parted {
        /// The direction.
        along: QymVec3,
        /// A point of the plane the face is seen from.
        from: QymPoint3,
    } = 2,
    /// Those sheets kept within columns before they are raised, the walls along the normal of the face.
    Within {
        /// The direction.
        along: QymVec3,
        /// A point of the plane the face is seen from.
        from: QymPoint3,
        /// The columns (input [`super::QymInput::Tool`]), one at least; each meets the face.
        columns: QymSlice<*const QymShape>,
    } = 3,
}
layout!(QymPlateOf, size 72, align 8);

/// `qym_build_thicken`: a face made a plate; the offset side labelled `Thickened` after the face, each wall
/// `ThickenWall` after the boundary edge it is swept from.
#[repr(C)]
#[derive(Clone, Copy)]
pub(crate) struct QymThickenAsk {
    /// The body holding the face (input [`super::QymInput::Source`]).
    pub(crate) source: *const QymShape,
    /// The face.
    pub(crate) face: QymName,
    /// The thickness, signed: positive along the face's normal.
    pub(crate) thickness: f64,
    /// Where the plate goes.
    pub(crate) join: QymPlateJoin,
    /// What of the face it is raised from.
    pub(crate) of: QymPlateOf,
}
layout!(QymThickenAsk, size 112, align 8, source @ 0, face @ 8, thickness @ 16, join @ 24, of @ 40);

/// `qym_build_offset_faces`: faces offset into a sheet, each labelled `Instance` `index 0` after its source face.
#[repr(C)]
#[derive(Clone, Copy)]
pub(crate) struct QymOffsetAsk {
    /// The body (input [`super::QymInput::Source`]).
    pub(crate) source: *const QymShape,
    /// The faces.
    pub(crate) faces: QymSlice<QymName>,
    /// The distance along the normals, signed.
    pub(crate) distance: f64,
}
layout!(QymOffsetAsk, size 32, align 8, source @ 0, faces @ 8, distance @ 24);
