#pragma once
// THE REQUESTS OF THE WALLS, C++ side: a shell, a plate thickened, faces offset - the twins of their records in
// `src/ffi/walls.rs`, read as those of `ffi_asks.hpp` are.

#include "ffi_records.hpp"

// --- walls of a thickness (shell.cpp) --------------------------------------------------------------------------------

/// `qym_build_shell`: `source` (Source).
struct QymShellAsk {
    const QymShape* source;
    double thickness;
    QymShellSide side;
    QymSlice<QymName> open;
    QymChainReach chain;  ///< whether the faces opened take along the roundings tangent to their rims
};
QYM_LAYOUT(QymShellAsk, 48, 8);
QYM_AT(QymShellAsk, thickness, 8);
QYM_AT(QymShellAsk, side, 16);
QYM_AT(QymShellAsk, open, 24);
QYM_AT(QymShellAsk, chain, 40);

/// What a shell built tells beside its body: how many inner edges a rounding thicker than the wall asked rounded r - t
/// stay sharp, their rounding not built.
struct QymShellNotes {
    uint32_t inner_sharp;
};
QYM_LAYOUT(QymShellNotes, 4, 4);
QYM_AT(QymShellNotes, inner_sharp, 0);

struct QymJoinInto {
    const QymShape* body;  ///< The body the plate joins (Join).
};
enum class QymPlateJoinTag : uint32_t { Apart = 1, Into = 2 };
/// Where a thickened plate goes.
struct QymPlateJoin {
    QymPlateJoinTag tag;
    union {
        QymJoinInto into;
    };
};
QYM_LAYOUT(QymPlateJoin, 16, 8);

struct QymPlateParted {
    QymVec3 along;   ///< The direction the face is looked at along.
    QymPoint3 from;  ///< A point of the plane it is looked at from.
};
struct QymPlateWithin {
    QymPlateParted parted;              ///< How the face is parted.
    QymSlice<const QymShape*> columns;  ///< The solids each sheet is kept within before it is raised (Tool), one at least.
};
enum class QymPlateOfTag : uint32_t { Whole = 1, Parted = 2, Within = 3 };
/// What of the face a plate is raised from: the face whole, each sheet of it that looks one way along a direction, a
/// solid of its own, less what stands behind another sheet as seen from the plane, or what of those sheets stands
/// within the columns, its walls along the normal of the face.
struct QymPlateOf {
    QymPlateOfTag tag;
    union {
        QymPlateParted parted;
        QymPlateWithin within;
    };
};
QYM_LAYOUT(QymPlateOf, 72, 8);

/// `qym_build_thicken`: `source` (Source); `thickness` signed, positive along the face's normal; of a sheet the
/// whole is thickened where `of` is `Whole`, its named face where it is parted or kept within columns.
struct QymThickenAsk {
    const QymShape* source;
    QymName face;
    double thickness;
    QymPlateJoin join;
    QymPlateOf of;
};
QYM_LAYOUT(QymThickenAsk, 112, 8);
QYM_AT(QymThickenAsk, face, 8);
QYM_AT(QymThickenAsk, thickness, 16);
QYM_AT(QymThickenAsk, join, 24);
QYM_AT(QymThickenAsk, of, 40);

/// `qym_build_offset_faces`: `source` (Source); `distance` signed.
struct QymOffsetAsk {
    const QymShape* source;
    QymSlice<QymName> faces;
    double distance;
};
QYM_LAYOUT(QymOffsetAsk, 32, 8);
QYM_AT(QymOffsetAsk, distance, 24);
