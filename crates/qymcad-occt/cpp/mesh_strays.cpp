// HOW FAR THE TRIANGLES OF A SHAPE STRAY FROM ITS FACES, measured on the triangles its faces keep. The deflection given
// to the mesher is a wish: a ball of R20 asked at 0.02 mm strays 0.041, a free face asked at 0.01 strays 0.015. The one
// job owned here: the greatest distance from a point of a triangle to the surface of its face.

#include "common.hpp"

#include <BRepAdaptor_Surface.hxx>
#include <BRep_Tool.hxx>
#include <Poly_Triangulation.hxx>
#include <TopExp.hxx>
#include <TopoDS.hxx>

#include <algorithm>
#include "collections.hpp"

namespace {

/// The parts a side of a triangle is cut into for the points it is measured at: 12 points a triangle, its corners left
/// out. Against 52 points a triangle, over balls of R1 to R75, a torus, blends and free faces, they missed at most 4
/// per cent of the greatest distance.
constexpr int QYM_LATTICE = 4;
/// The steps a point goes to the nearest one of a free surface: it starts at the point of the triangle's own
/// parameters, a facet away, and four of Newton's steps bring it within 1e-9 mm.
constexpr int QYM_NEAREST_STEPS = 4;
/// The triangles measured between two hearings of the stop.
constexpr int QYM_TRIANGLES_A_HEARING = 1024;

/// How far `p` stands from the free surface `ad`, sought from the parameters `at`: the least met on the way, so a step
/// gone astray never says less than a distance to a real point of the surface.
double qym_near_free(const BRepAdaptor_Surface& ad, const gp_Pnt& p, gp_Pnt2d at) {
    double least = RealLast();
    for (int k = 0; k <= QYM_NEAREST_STEPS; ++k) {
        gp_Pnt on;
        gp_Vec du, dv;
        ad.D1(at.X(), at.Y(), on, du, dv);
        const gp_Vec off(on, p);
        least = std::min(least, off.Magnitude());
        const double uu = du.Dot(du), uv = du.Dot(dv), vv = dv.Dot(dv);
        const double det = uu * vv - uv * uv;
        if (!(det > gp::Resolution())) break;
        const double a = off.Dot(du), b = off.Dot(dv);
        at.SetX(std::clamp(at.X() + (a * vv - b * uv) / det, ad.FirstUParameter(), ad.LastUParameter()));
        at.SetY(std::clamp(at.Y() + (b * uu - a * uv) / det, ad.FirstVParameter(), ad.LastVParameter()));
    }
    return least;
}

/// How far `p` stands from the surface `ad`. A round surface gives its nearest point at once; on a free one the point
/// at the triangle's own parameters `at` tells it when it is within `within`, and is an upper bound then.
double qym_off_surface(const BRepAdaptor_Surface& ad, const gp_Pnt& p, const gp_Pnt2d& at, double within) {
    switch (ad.GetType()) {
        case GeomAbs_Cylinder:
        case GeomAbs_Cone:
        case GeomAbs_Sphere:
        case GeomAbs_Torus: {
            const gp_Pnt2d foot = qym_uv_on(ad, p);
            return ad.Value(foot.X(), foot.Y()).Distance(p);
        }
        default: {
            const double off = ad.Value(at.X(), at.Y()).Distance(p);
            return off <= within ? off : std::min(off, qym_near_free(ad, p, at));
        }
    }
}

/// The greatest distance from the triangles of `face` to its surface; nothing for a flat face, whose triangles lie on
/// it. False for a face with no triangles, or with triangles that do not say where they stand on its surface.
bool qym_face_strays(const QymContext& cx, const TopoDS_Face& face, double within, double& most) {
    TopLoc_Location loc;
    const occ::handle<Poly_Triangulation> t = BRep_Tool::Triangulation(face, loc);
    if (t.IsNull()) return false;
    const BRepAdaptor_Surface ad(face, false);
    if (ad.GetType() == GeomAbs_Plane) return true;
    if (!t->HasUVNodes()) return false;
    const gp_Trsf place = loc.Transformation();
    for (int i = 1; i <= t->NbTriangles(); ++i) {
        if (i % QYM_TRIANGLES_A_HEARING == 0) qym_hear(cx);
        int n[3];
        t->Triangle(i).Get(n[0], n[1], n[2]);
        gp_XYZ corner[3];
        gp_XY at[3];
        for (int k = 0; k < 3; ++k) {
            corner[k] = t->Node(n[k]).Transformed(place).XYZ();
            at[k] = t->UVNode(n[k]).XY();
        }
        for (int a = 0; a < QYM_LATTICE; ++a) {
            for (int b = 0; a + b <= QYM_LATTICE; ++b) {
                const int c = QYM_LATTICE - a - b;
                if (b == QYM_LATTICE || c == QYM_LATTICE) continue;
                const auto mixed = [&](const auto& of) { return (of[0] * a + of[1] * b + of[2] * c) / QYM_LATTICE; };
                most = std::max(most, qym_off_surface(ad, gp_Pnt(mixed(corner)), gp_Pnt2d(mixed(at)), within));
            }
        }
    }
    return true;
}

}  // namespace

extern "C" QymStatus qym_mesh_strays(const QymContext* cx, const QymStraysAsk* ask, double* out) noexcept {
    return qym_guarded("mesh/strays", [&]() -> QymStatus {
        const QymStatus need =
            qym_need("mesh/strays", {{"null context", cx}, {"null request", ask}, {"null output", out}});
        if (!qym_is_ok(need)) return need;
        *out = 0.0;
        if (!qym_alive(ask->shape)) return qym_not_held(QymInput::Asked, "mesh/strays");
        if (!(ask->within > 0.0)) return qym_not_above_zero(QymSizeName::Distance, "mesh/strays");
        QymShapeIndex faces;
        TopExp::MapShapes(ask->shape->shape, TopAbs_FACE, faces);
        double most = 0.0;
        for (int i = 1; i <= faces.Extent(); ++i) {
            qym_hear(*cx);
            if (!qym_face_strays(*cx, TopoDS::Face(faces(i)), ask->within, most))
                return qym_refuse(QymReason::NotTessellated, "mesh/strays", "a face keeps no triangles to measure");
        }
        *out = most;
        return qym_ok();
    });
}
