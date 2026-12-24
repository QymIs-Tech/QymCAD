// FLAT FACES OF STRAIGHT EDGES, measured by their corners: the area, the border and the share of a volume are sums over
// the edges, exact, where the integration of a face costs some 50 us. A body made of a mesh has tens of thousands.

#include "common.hpp"

#include <algorithm>

#include <BRepAdaptor_Curve.hxx>
#include <BRepAdaptor_Surface.hxx>
#include <BRep_Tool.hxx>
#include <TopExp.hxx>
#include <TopExp_Explorer.hxx>
#include <TopoDS.hxx>
#include <TopoDS_Edge.hxx>
#include <TopoDS_Face.hxx>
#include <TopoDS_Vertex.hxx>

bool qym_flat_and_straight(const TopoDS_Face& face) {
    if (BRepAdaptor_Surface(face, false).GetType() != GeomAbs_Plane) return false;
    for (TopExp_Explorer ex(face, TopAbs_EDGE); ex.More(); ex.Next()) {
        const TopoDS_Edge& edge = TopoDS::Edge(ex.Current());
        if (BRep_Tool::Degenerated(edge)) continue;
        if (BRepAdaptor_Curve(edge).GetType() != GeomAbs_Line) return false;
    }
    return true;
}

std::optional<QymFlatFace> qym_flat_face(const TopoDS_Face& face) {
    if (!qym_flat_and_straight(face)) return std::nullopt;
    QymFlatFace flat{gp_XYZ(0.0, 0.0, 0.0), gp_XYZ(0.0, 0.0, 0.0), 0.0, 0.0};
    bool begun = false;
    for (TopExp_Explorer ex(face.Oriented(TopAbs_FORWARD), TopAbs_EDGE); ex.More(); ex.Next()) {
        const TopAbs_Orientation side = ex.Current().Orientation();
        // an edge lying inside the face bounds nothing
        if (side != TopAbs_FORWARD && side != TopAbs_REVERSED) continue;
        // the vertices, not the ends of the lines: two edges share a vertex, so every loop closes
        TopoDS_Vertex from;
        TopoDS_Vertex to;
        TopExp::Vertices(TopoDS::Edge(ex.Current()), from, to, true);
        if (from.IsNull() || to.IsNull()) return std::nullopt;
        const gp_XYZ a = BRep_Tool::Pnt(from).XYZ();
        const gp_XYZ b = BRep_Tool::Pnt(to).XYZ();
        if (!begun) flat.on = a;
        begun = true;
        flat.area += (a - flat.on).Crossed(b - flat.on) * 0.5;
        flat.border += (b - a).Modulus();
        flat.off = std::max({flat.off, BRep_Tool::Tolerance(from), BRep_Tool::Tolerance(to)});
    }
    if (!begun) return std::nullopt;
    if (face.Orientation() == TopAbs_REVERSED) flat.area.Reverse();
    return flat;
}

std::optional<double> qym_flat_volume(const TopoDS_Shape& solid, const gp_Pnt& origin) {
    double volume = 0.0;
    for (TopExp_Explorer ex(solid, TopAbs_FACE); ex.More(); ex.Next()) {
        const TopAbs_Orientation side = ex.Current().Orientation();
        // a face lying inside the solid bounds none of it, as OCCT's own walk passes it over
        if (side != TopAbs_FORWARD && side != TopAbs_REVERSED) continue;
        const std::optional<QymFlatFace> flat = qym_flat_face(TopoDS::Face(ex.Current()));
        if (!flat) return std::nullopt;
        volume += flat->area.Dot(flat->on - origin.XYZ()) / 3.0;
    }
    return volume;
}
