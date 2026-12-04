// THE TOLERANCES A BODY LEAVES: the largest tolerance of its sub-shapes and the farthest a curve of an edge stands off a
// face it bounds - what a result is judged by against the ceiling of a blend and what a question of tolerances answers.

#include "common.hpp"

#include <BOPTools_AlgoTools.hxx>
#include <OSD_Parallel.hxx>
#include <ShapeAnalysis_ShapeTolerance.hxx>

#include <algorithm>
#include <vector>

double qym_largest_tolerance(const TopoDS_Shape& s) {
    ShapeAnalysis_ShapeTolerance measure;
    return measure.Tolerance(s, 1, TopAbs_SHAPE);
}

double qym_largest_curve_off_face(const TopoDS_Face& face) {
    double farthest = 0.0;
    for (TopExp_Explorer e(face, TopAbs_EDGE); e.More(); e.Next()) {
        const TopoDS_Edge& edge = TopoDS::Edge(e.Current());
        if (BRep_Tool::Degenerated(edge)) continue;
        double off = 0.0;
        double at = 0.0;
        if (BOPTools_AlgoTools::ComputeTolerance(face, edge, off, at)) farthest = std::max(farthest, off);
    }
    return farthest;
}

double qym_largest_curve_off(const TopoDS_Shape& s, QymParallel lanes) {
    QymShapeIndex faces;
    TopExp::MapShapes(s, TopAbs_FACE, faces);
    std::vector<double> off(static_cast<size_t>(faces.Extent()), 0.0);
    // each face read alone, its curves only read: the pool measures them side by side and the largest is the same. On
    // one thread a rounding of 1 600 edges of a plate of 400 holes measures some 16 000 pairs of a face and an edge
    const auto one = [&](int i) {
        off[static_cast<size_t>(i)] = qym_largest_curve_off_face(TopoDS::Face(faces(i + 1)));
    };
    if (lanes == QymParallel::Pool && faces.Extent() > 1)
        OSD_Parallel::For(0, faces.Extent(), one);
    else
        for (int i = 0; i < faces.Extent(); ++i) one(i);
    return off.empty() ? 0.0 : *std::max_element(off.begin(), off.end());
}
