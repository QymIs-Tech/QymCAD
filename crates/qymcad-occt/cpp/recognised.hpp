#pragma once
// WHAT THE SPLIT FILES OF A RECOGNISED BODY SHARE: what the faces of a recognition came to, the building of the faces
// (`recognised_faces.cpp`) and of their surfaces (`recognised_surfaces.cpp`), read by the entries of `recognised.cpp`.
// One definition and one declaration each, so the files cannot drift apart.

#include "common.hpp"

#include <Geom_Surface.hxx>
#include <TopoDS_Face.hxx>
#include <TopoDS_Vertex.hxx>

#include <vector>

/// What the faces of a recognition came to: one vertex per corner and one edge per edge of the ask (null where its
/// curve could not be made), made in `recognised.cpp`; the faces built on them and the place in the ask of each, made
/// in `recognised_faces.cpp`; how many surface faces were refused and edges lost, and the step of tolerance everything
/// is built to.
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

/// The faces of a recognition built on their surfaces and on the edges of `built`, each by the rule its surface asks,
/// into `built`. Defined in `recognised_faces.cpp`.
void qym_recognised_faces(const QymRecognisedAsk& ask, QymRecognisedFaces& built);

/// The surface of a recognised face, `inside` a point amid it; null for a free form and where it cannot be made.
/// Defined in `recognised_surfaces.cpp`.
occ::handle<Geom_Surface> qym_recognised_surface(const QymRecSurface& s, const gp_Pnt& inside);
