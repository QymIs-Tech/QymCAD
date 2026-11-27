// THE NORMAL OF A PLANE FACE: `qym_plane_out`, the one door every build that reads which way a flat face looks
// asks.
#pragma once

#include <BRepAdaptor_Surface.hxx>
#include <TopoDS_Face.hxx>
#include <gp_Ax3.hxx>
#include <gp_Dir.hxx>

#include <optional>

/// THE NORMAL OF A PLANE FACE out of the body, or none where the face is no plane. The axis of a plane is its normal
/// only where its frame is right-handed: a frame turned left-handed bends its surface the other way (the planes of a
/// box primitive), where the axis alone read a bevel of 45 deg to the side beside it as 135 deg.
inline std::optional<gp_Dir> qym_plane_out(const TopoDS_Face& f) {
    const BRepAdaptor_Surface s(f, false);
    if (s.GetType() != GeomAbs_Plane) return std::nullopt;
    const gp_Ax3 frame = s.Plane().Position();
    gp_Dir n = frame.Direction();
    if (!frame.Direct()) n.Reverse();
    if (f.Orientation() == TopAbs_REVERSED) n.Reverse();
    return n;
}
