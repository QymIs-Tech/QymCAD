// THE SURFACES OF A RECOGNITION: the surface each recognised face lies on, as OCCT geometry. A plane, a cylinder, a
// cone, a sphere and a torus are OCCT's own, set in a frame that keeps their seam and poles away from the face; a
// helix, a round helix and a coil are sampled and interpolated; a fitted wall is the B-spline it was fitted as. The
// faces are built on them in `recognised_faces.cpp`.

#include "recognised.hpp"

#include <GeomAPI_PointsToBSplineSurface.hxx>
#include <Geom_BSplineSurface.hxx>
#include <Geom_ConicalSurface.hxx>
#include <Geom_CylindricalSurface.hxx>
#include <Geom_Plane.hxx>
#include <Geom_SphericalSurface.hxx>
#include <Geom_ToroidalSurface.hxx>

#include <NCollection_Array1.hxx>
#include <gp_Pnt.hxx>
#include <NCollection_Array2.hxx>

#include <algorithm>

namespace {

/// A vector shorter than this (mm) has no direction to take a frame by.
constexpr double QYM_NO_LENGTH = 1.0e-9;
/// A helix, a round helix and a coil have no surface of their own in OCCT: they are sampled every 5 deg of their turn
/// and interpolated. A cubic through points 5 deg apart stands off a circle of radius R by R x 1.5e-7.
constexpr double QYM_SAMPLE_ANGLE = M_PI / 36.0;
/// Past the face's own angles round a circle the sampled surface reaches on by this (rad): the loops are trimmed on it,
/// not on its edge.
constexpr double QYM_REACH_ON = 0.2;
/// Past the face's own angles along its turn the sampled surface reaches on by eight samples (0.70 rad): OCCT's
/// interpolation through more than about 72 rows along the turn takes the tangent at an end from a poorly conditioned
/// fit and rings near that end, by 0.056 mm off the tube at the first rows of a spring sampled in 222 rows, dying by
/// about 0.27 a row. Reached on by 0.2 the ring still stood 0.0065 mm off at the end of the face, and sewn at 0.0034
/// mm the wire of the coil and its end stayed apart; by 0.7 they sew, the edge within 0.0012 mm as at the other end.
constexpr double QYM_REACH_ALONG = 8.0 * QYM_SAMPLE_ANGLE;
/// A coil is sampled round its wire every 10 deg.
constexpr int QYM_COIL_ROUND = 36;
/// A closed round helix is sampled round its circle every 5 deg.
constexpr int QYM_ROUND_HELIX_ROUND = 72;
/// The least reach of a helix face across, so a face of no width still spans a surface (mm).
constexpr double QYM_LEAST_REACH = 1.0e-3;
/// An axial share of a helix's profile normal below this leaves the profile along the axis: no surface.
constexpr double QYM_AXIAL_FLOOR = 1.0e-9;
/// A right-handed frame whose Z is `z` and whose X points away from `inside`: OCCT's cylinder, cone, sphere and torus
/// on it have their normal pointing out, and their seam - where the angle round the axis starts - on the far side from
/// the face. A seam or a pole at a face's own corner split a sliver off it: measured on a bar rounded by 2 mm, with
/// every sphere's axis along Z its pole stood at a corner of its patch, and each of the 8 corners came back with a
/// ninth face of 0.0004 mm^2.
gp_Ax3 qym_frame(const gp_Pnt& o, const gp_Dir& z, const gp_Pnt& inside) {
    gp_Vec away = gp_Vec(inside, o);
    away -= gp_Vec(z) * away.Dot(gp_Vec(z));
    if (away.Magnitude() < QYM_NO_LENGTH) {
        const gp_Dir ref = std::abs(z.X()) < 0.9 ? gp_Dir(1, 0, 0) : gp_Dir(0, 1, 0);
        return gp_Ax3(o, z, gp_Dir(gp_Vec(z).Crossed(gp_Vec(ref))));
    }
    return gp_Ax3(o, z, gp_Dir(away));
}

/// The screw's axis, its reference and the third axis of its frame; false when one of them has no length.
struct QymScrewFrame {
    gp_Pnt origin;
    gp_Vec axis;
    gp_Vec x;
    gp_Vec y;
};

bool qym_screw_frame(const QymScrew& s, QymScrewFrame& out) {
    gp_Dir a;
    gp_Dir x;
    if (!qym_dir(s.axis.direction, a) || !qym_dir(s.reference, x)) return false;
    out = QymScrewFrame{qym_pnt(s.axis.origin), gp_Vec(a), gp_Vec(x), gp_Vec(a).Crossed(gp_Vec(x))};
    return true;
}

/// The number of samples over `span` radians at the sampling angle, at least `least`.
int qym_samples(double span, int least) {
    return std::max(least, static_cast<int>(std::ceil(span / QYM_SAMPLE_ANGLE))) + 1;
}

/// A surface interpolated through a grid, or null where it does not come through.
occ::handle<Geom_Surface> qym_through(const NCollection_Array2<gp_Pnt>& grid, bool closed) {
    GeomAPI_PointsToBSplineSurface fit;
    fit.Interpolate(grid, closed);
    return fit.IsDone() ? occ::handle<Geom_Surface>(fit.Surface()) : occ::handle<Geom_Surface>();
}

/// A HELIX: sampled every 5 deg of its turn and at four distances across its reach, interpolated. Along the distance
/// the profile is straight, which a cubic holds exactly. The distance runs outside in, so that the surface's own normal
/// points the way (radial, axial) does; past the face's own distances it reaches on by half its reach.
occ::handle<Geom_Surface> qym_helix_surface(const QymHelixFace& h) {
    QymScrewFrame f;
    if (!qym_screw_frame(h.screw, f) || std::abs(h.axial) < QYM_AXIAL_FLOOR) return occ::handle<Geom_Surface>();
    const double t0 = h.turn.from - QYM_REACH_ALONG;
    const double t1 = h.turn.to + QYM_REACH_ALONG;
    const double wide = std::max(h.reach.to - h.reach.from, QYM_LEAST_REACH);
    const double r0 = std::max(h.reach.from - 0.5 * wide, 0.5 * h.reach.from);
    const double r1 = h.reach.to + 0.5 * wide;
    const int nu = qym_samples(t1 - t0, 8);
    NCollection_Array2<gp_Pnt> grid(1, nu, 1, 4);
    for (int i = 0; i < nu; ++i) {
        const double t = t0 + (t1 - t0) * i / (nu - 1);
        for (int j = 0; j < 4; ++j) {
            const double r = r1 + (r0 - r1) * j / 3.0;
            grid.SetValue(i + 1, j + 1,
                          f.origin.Translated(f.x * (r * std::cos(t)) + f.y * (r * std::sin(t)) +
                                              f.axis * (h.screw.rise * t + (h.offset - h.radial * r) / h.axial)));
        }
    }
    return qym_through(grid, false);
}

/// A ROUND HELIX, sampled every 5 deg along its turn and round its circle, closed round the circle where the face goes
/// all round it. Round the circle it runs backwards, so that its own normal points away from the middle.
occ::handle<Geom_Surface> qym_round_helix_surface(const QymRoundHelixFace& h) {
    QymScrewFrame f;
    if (!qym_screw_frame(h.screw, f)) return occ::handle<Geom_Surface>();
    const double t0 = h.turn.from - QYM_REACH_ALONG;
    const double t1 = h.turn.to + QYM_REACH_ALONG;
    const bool closed = h.circle.to - h.circle.from > 2.0 * M_PI - 2.0 * QYM_REACH_ON;
    const double f0 = closed ? 0.0 : h.circle.from - QYM_REACH_ON;
    const double f1 = closed ? 2.0 * M_PI : h.circle.to + QYM_REACH_ON;
    const int nu = closed ? QYM_ROUND_HELIX_ROUND : qym_samples(f1 - f0, 4);
    const int nv = qym_samples(t1 - t0, 8);
    NCollection_Array2<gp_Pnt> grid(1, nu, 1, nv);
    for (int j = 0; j < nv; ++j) {
        const double t = t0 + (t1 - t0) * j / (nv - 1);
        const gp_Vec out = f.x * std::cos(t) + f.y * std::sin(t);
        for (int i = 0; i < nu; ++i) {
            const double phi = closed ? -2.0 * M_PI * i / nu : f1 - (f1 - f0) * i / (nu - 1);
            grid.SetValue(i + 1, j + 1,
                          f.origin.Translated(out * (h.middle + h.round * std::cos(phi)) +
                                              f.axis * (h.height + h.round * std::sin(phi) + h.screw.rise * t)));
        }
    }
    return qym_through(grid, closed);
}

/// A COIL, sampled every 10 deg round the wire and every 5 deg along its turn, interpolated closed round the wire.
/// Round the wire it runs the way that keeps its own normal pointing out of the wire.
occ::handle<Geom_Surface> qym_coil_surface(const QymCoilFace& c) {
    QymScrewFrame f;
    if (!qym_screw_frame(c.screw, f)) return occ::handle<Geom_Surface>();
    const double t0 = c.turn.from - QYM_REACH_ALONG;
    const double t1 = c.turn.to + QYM_REACH_ALONG;
    const int nv = qym_samples(t1 - t0, 8);
    NCollection_Array2<gp_Pnt> grid(1, QYM_COIL_ROUND, 1, nv);
    for (int j = 0; j < nv; ++j) {
        const double t = t0 + (t1 - t0) * j / (nv - 1);
        const gp_Vec out = f.x * std::cos(t) + f.y * std::sin(t);
        const gp_Vec ahead = (f.y * std::cos(t) - f.x * std::sin(t)) * c.radius + f.axis * c.screw.rise;
        if (!(ahead.Magnitude() > gp::Resolution())) return occ::handle<Geom_Surface>();
        const gp_Vec tangent = ahead.Normalized();
        const gp_Vec normal = -out;
        const gp_Vec binormal = tangent.Crossed(normal);
        const gp_Pnt middle = f.origin.Translated(out * c.radius + f.axis * (c.lift + c.screw.rise * t));
        for (int i = 0; i < QYM_COIL_ROUND; ++i) {
            const double phi = 2.0 * M_PI * i / QYM_COIL_ROUND;
            grid.SetValue(i + 1, j + 1,
                          middle.Translated((normal * std::cos(phi) + binormal * std::sin(phi)) * c.wire));
        }
    }
    return qym_through(grid, true);
}

/// Clamped knots as distinct values and their multiplicities, or false where they do not count `poles + 4`.
bool qym_knots(const QymSlice<double>& flat, uint32_t poles, std::vector<double>& knots, std::vector<int>& mults) {
    for (const double k : qym_items(flat)) {
        if (!knots.empty() && !(k > knots.back())) {
            ++mults.back();
            continue;
        }
        knots.push_back(k);
        mults.push_back(1);
    }
    return flat.len == static_cast<size_t>(poles) + 4 && knots.size() >= 2;
}

/// A FITTED WALL: a bicubic B-spline surface on its clamped knots, its poles row by row.
occ::handle<Geom_Surface> qym_spline_surface(const QymSplineFace& s) {
    if (s.poles_u < 4 || s.poles_v < 4 || !qym_slice_ok(s.poles) || !qym_slice_ok(s.knots_u) ||
        !qym_slice_ok(s.knots_v))
        return occ::handle<Geom_Surface>();
    if (s.poles.len != static_cast<size_t>(s.poles_u) * s.poles_v) return occ::handle<Geom_Surface>();
    std::vector<double> ku;
    std::vector<double> kv;
    std::vector<int> mu;
    std::vector<int> mv;
    if (!qym_knots(s.knots_u, s.poles_u, ku, mu) || !qym_knots(s.knots_v, s.poles_v, kv, mv))
        return occ::handle<Geom_Surface>();
    const int nu = static_cast<int>(s.poles_u);
    const int nv = static_cast<int>(s.poles_v);
    NCollection_Array2<gp_Pnt> poles(1, nu, 1, nv);
    for (int b = 0; b < nv; ++b)
        for (int a = 0; a < nu; ++a) poles(a + 1, b + 1) = qym_pnt(s.poles.ptr[static_cast<size_t>(b * nu + a)]);
    NCollection_Array1<double> knots_u(1, static_cast<int>(ku.size()));
    NCollection_Array1<double> knots_v(1, static_cast<int>(kv.size()));
    NCollection_Array1<int> mults_u(1, static_cast<int>(mu.size()));
    NCollection_Array1<int> mults_v(1, static_cast<int>(mv.size()));
    for (size_t i = 0; i < ku.size(); ++i) {
        knots_u(static_cast<int>(i) + 1) = ku[i];
        mults_u(static_cast<int>(i) + 1) = mu[i];
    }
    for (size_t i = 0; i < kv.size(); ++i) {
        knots_v(static_cast<int>(i) + 1) = kv[i];
        mults_v(static_cast<int>(i) + 1) = mv[i];
    }
    return new Geom_BSplineSurface(poles, knots_u, knots_v, mults_u, mults_v, 3, 3);
}

}  // namespace

/// THE SURFACE OF A FACE; `inside` a point amid it. A sphere's axis is laid square to the way the face lies from the
/// centre, so both poles stand aside of it. Null for a free form (it fills its border) and where a direction has no
/// length.
occ::handle<Geom_Surface> qym_recognised_surface(const QymRecSurface& s, const gp_Pnt& inside) {
    gp_Dir z;
    switch (s.tag) {
        case QymRecSurfaceTag::Plane:
            if (!qym_dir(s.plane.normal, z)) break;
            return new Geom_Plane(qym_pnt(s.plane.origin), z);
        case QymRecSurfaceTag::Cylinder:
            if (!qym_dir(s.cylinder.axis.direction, z)) break;
            return new Geom_CylindricalSurface(qym_frame(qym_pnt(s.cylinder.axis.origin), z, inside),
                                               s.cylinder.radius);
        case QymRecSurfaceTag::Cone:
            if (!qym_dir(s.cone.axis, z)) break;
            return new Geom_ConicalSurface(qym_frame(qym_pnt(s.cone.apex), z, inside), s.cone.half_angle, 0.0);
        case QymRecSurfaceTag::Sphere: {
            const gp_Pnt centre = qym_pnt(s.sphere.centre);
            gp_Vec toward(centre, inside);
            if (toward.Magnitude() < QYM_NO_LENGTH) toward = gp_Vec(1, 0, 0);
            const gp_Vec ref = std::abs(toward.Normalized().Z()) < 0.9 ? gp_Vec(0, 0, 1) : gp_Vec(1, 0, 0);
            return new Geom_SphericalSurface(qym_frame(centre, gp_Dir(toward.Crossed(ref)), inside), s.sphere.radius);
        }
        case QymRecSurfaceTag::Torus:
            if (!qym_dir(s.torus.axis, z)) break;
            return new Geom_ToroidalSurface(qym_frame(qym_pnt(s.torus.centre), z, inside), s.torus.major,
                                            s.torus.minor);
        case QymRecSurfaceTag::Helix: return qym_helix_surface(s.helix);
        case QymRecSurfaceTag::RoundHelix: return qym_round_helix_surface(s.round_helix);
        case QymRecSurfaceTag::Coil: return qym_coil_surface(s.coil);
        case QymRecSurfaceTag::Spline: return qym_spline_surface(s.spline);
        case QymRecSurfaceTag::Free: break;
    }
    return occ::handle<Geom_Surface>();
}
