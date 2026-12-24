#pragma once
// WHAT THE SPLIT FILES OF A RECOGNISED BODY SHARE: what the faces of a recognition came to, the making of its corners
// and edges (`recognised_edges.cpp`), the building of the faces (`recognised_faces.cpp`) and of their surfaces
// (`recognised_surfaces.cpp`), read by the entries of `recognised.cpp`. One definition and one declaration each, so the
// files cannot drift apart.

#include "collections.hpp"
#include "common.hpp"

#include <Geom_Surface.hxx>
#include <TopoDS_Face.hxx>
#include <TopoDS_Vertex.hxx>

#include <vector>

/// A corner's tolerance is half again over the most an end of a curve that ends there stands off it: a corner is placed
/// on its faces' surfaces as nearly as they allow, not on the curve two of them meet in. An edge's
/// tolerance half again over the most it parts from its surface: the kernel's own check samples the edge elsewhere, and
/// at a tenth over it found edges of a smooth handle off by their tolerance to the last digit.
inline constexpr double QYM_HALF_AGAIN = 1.5;

/// What the faces of a recognition came to: one vertex per corner and one edge per edge of the ask (null where its
/// curve could not be made), made in `recognised_edges.cpp`; the faces built on them and the place in the ask of each,
/// made in `recognised_faces.cpp`; how many surface faces were refused and edges lost, and the step of tolerance
/// everything is built to.
struct QymRecognisedFaces {
    std::vector<TopoDS_Face> faces;
    /// The place in `QymRecognisedAsk::faces` of each of `faces`.
    std::vector<uint32_t> places;
    std::vector<TopoDS_Vertex> corners;
    std::vector<TopoDS_Edge> edges;
    uint32_t refused = 0;
    uint32_t lost_edges = 0;
    double step = 0.0;
};

/// THE CORNERS AND THE EDGES: a vertex per corner, its tolerance spanning how far the curves ending in it stand off it,
/// and an edge per curve; a closed edge has a vertex of its own at its start. Into `built`; the stop of `cx` heard at
/// every curve. Defined in `recognised_edges.cpp`.
void qym_edges_and_corners(const QymContext& cx, const QymRecognisedAsk& ask, QymRecognisedFaces& built);

/// The faces of a recognition built on their surfaces and on the edges of `built`, each by the rule its surface asks,
/// into `built`; the stop of `cx` heard at every face. Defined in `recognised_faces.cpp`.
void qym_recognised_faces(const QymContext& cx, const QymRecognisedAsk& ask, QymRecognisedFaces& built);

/// The surface of a recognised face, `inside` a point amid it; null for a free form and where it cannot be made.
/// Defined in `recognised_surfaces.cpp`.
occ::handle<Geom_Surface> qym_recognised_surface(const QymRecSurface& s, const gp_Pnt& inside);

/// The faces of `body` the drawing of it at `drawn` has a hole in, the triangles laid into the body. The stop of `cx`
/// is heard within the mesher and among the faces. Defined in `recognised_drawn.cpp`.
QymShapeSet qym_not_filled(const QymContext& cx, const TopoDS_Shape& body, const QymDrawnAt& drawn);
