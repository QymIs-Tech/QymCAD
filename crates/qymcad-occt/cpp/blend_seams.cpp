// THE SEAMS MOVED OFF THE ENDS OF THE EDGES OF A BLEND: a rounding or a bevel meeting the seam of a round face at the
// end of its edge - the seam going straight on from it - is refused by the kernel or comes back broken, and handed an
// edge lying along a seam it crashes in the corner of three bevels at a pole. The body is given its round faces with
// their seams half a turn away, every label carried, and the blend (`blend.cpp`) is tried on that; whether an edge of
// the blend lies along a seam at all is told here too (`qym_along_a_seam`).

#include "build.hpp"
#include "naming.hpp"

#include <BRepAdaptor_Curve.hxx>
#include <BRepTools.hxx>
#include <BRepTools_Modification.hxx>
#include <BRepTools_ReShape.hxx>
#include <BRep_Builder.hxx>
#include <BRep_Tool.hxx>
#include <Bnd_Box2d.hxx>
#include <Geom2d_Line.hxx>
#include <Geom2d_TrimmedCurve.hxx>
#include <Geom_BSplineCurve.hxx>
#include <Geom_Circle.hxx>
#include <Geom_ConicalSurface.hxx>
#include <Geom_CylindricalSurface.hxx>
#include <Geom_Line.hxx>
#include <Geom_RectangularTrimmedSurface.hxx>
#include <Geom_SphericalSurface.hxx>
#include <Geom_SurfaceOfRevolution.hxx>
#include <Geom_ToroidalSurface.hxx>
#include <Geom_TrimmedCurve.hxx>
#include <Precision.hxx>
#include <ShapeAnalysis.hxx>
#include <ShapeAnalysis_Curve.hxx>
#include <ShapeAnalysis_Edge.hxx>
#include <ShapeBuild_ReShape.hxx>
#include <ShapeExtend.hxx>
#include <ShapeFix_ComposeShell.hxx>
#include <ShapeUpgrade_ClosedFaceDivide.hxx>
#include <ShapeUpgrade_ShapeDivideClosed.hxx>
#include <ShapeUpgrade_SplitSurface.hxx>
#include <ShapeUpgrade_UnifySameDomain.hxx>
#include <ShapeUpgrade_WireDivide.hxx>
#include <TColStd_SequenceOfReal.hxx>
#include <NCollection_HSequence.hxx>
#include <TopExp.hxx>
#include <TopTools_ShapeMapHasher.hxx>
#include <NCollection_IndexedMap.hxx>
#include <TopoDS.hxx>
#include <gp_Vec2d.hxx>

#include <algorithm>
#include <cmath>
#include <optional>
#include <NCollection_List.hxx>
#include <NCollection_Map.hxx>
#include <TopoDS_Shape.hxx>
#include "collections.hpp"

namespace {

/// Half a turn, radians.
constexpr double HALF_TURN = 3.14159265358979323846;
/// How many points of a trace of a seam its box is filled from, as the cutting of closed faces fills it.
constexpr int BOX_SAMPLES = 20;
/// A trace on a face whose direction leans off a parameter by less than this runs along it.
constexpr double ISO_STRAIGHT = 1e-12;
/// What an exact iso line may stand off the spline it replaces beyond ten tolerances of its edge.
constexpr double ISO_SLACK = 1e-7;

/// THE SAME SURFACE WITH ITS SEAM `angle` AWAY from the seam edge `seam` of face `f`. A seam stands where the parameter
/// starts: a round surface turned about its own axis is the very same surface with its parameter starting further
/// round. A seam along the other parameter - the circle of a torus - moves with the torus made a circle
/// swept about the axis, the circle starting on its far side. `du`, `dv`: what a point's parameters gain on it.
struct Turn {
    occ::handle<Geom_Surface> surface;
    double du;
    double dv;
};

/// Which parameter a seam of a face cuts across: it runs along the other one, at a constant value of its own.
enum class SeamAcross { FirstParameter, SecondParameter, NoTrace };

SeamAcross seam_across(const TopoDS_Face& f, const TopoDS_Edge& seam) {
    double a = 0.0;
    double b = 0.0;
    const occ::handle<Geom2d_Curve> pc = BRep_Tool::CurveOnSurface(seam, f, a, b);
    if (pc.IsNull()) return SeamAcross::NoTrace;
    const gp_Pnt2d p0 = pc->Value(a);
    const gp_Pnt2d p1 = pc->Value(b);
    return std::abs(p1.X() - p0.X()) < std::abs(p1.Y() - p0.Y()) ? SeamAcross::FirstParameter
                                                                   : SeamAcross::SecondParameter;
}

Turn turned_surface(const TopoDS_Face& f, const TopoDS_Edge& seam, double angle) {
    TopLoc_Location loc;
    const occ::handle<Geom_Surface> g = BRep_Tool::Surface(f, loc);
    if (g.IsNull() || !loc.IsIdentity()) return Turn{nullptr, 0.0, 0.0};
    const SeamAcross across = seam_across(f, seam);
    if (across == SeamAcross::NoTrace) return Turn{nullptr, 0.0, 0.0};
    const bool at_u = across == SeamAcross::FirstParameter;
    occ::handle<Geom_Surface> base = g;
    if (auto tr = occ::down_cast<Geom_RectangularTrimmedSurface>(g)) base = tr->BasisSurface();
    // turned about its own axis by `angle`, a round surface's angle of every point drops by it: a frame laid the other
    // way round runs its turn the other way, and is turned back by it, the new seam at the old turn `angle` either way
    const auto about_axis = [angle](gp_Ax3 ax) {
        ax.Rotate(ax.Axis(), ax.Direct() ? angle : -angle);
        return ax;
    };
    if (at_u) {
        if (auto c = occ::down_cast<Geom_CylindricalSurface>(base))
            return Turn{new Geom_CylindricalSurface(about_axis(c->Position()), c->Radius()), -angle, 0.0};
        if (auto c = occ::down_cast<Geom_ConicalSurface>(base))
            return Turn{new Geom_ConicalSurface(about_axis(c->Position()), c->SemiAngle(), c->RefRadius()), -angle,
                        0.0};
        if (auto c = occ::down_cast<Geom_SphericalSurface>(base))
            return Turn{new Geom_SphericalSurface(about_axis(c->Position()), c->Radius()), -angle, 0.0};
        if (auto c = occ::down_cast<Geom_ToroidalSurface>(base))
            return Turn{new Geom_ToroidalSurface(about_axis(c->Position()), c->MajorRadius(), c->MinorRadius()),
                        -angle, 0.0};
        if (auto c = occ::down_cast<Geom_SurfaceOfRevolution>(base)) {
            occ::handle<Geom_Curve> turned = occ::down_cast<Geom_Curve>(c->BasisCurve()->Copy());
            turned->Rotate(c->Axis(), angle);
            return Turn{new Geom_SurfaceOfRevolution(turned, c->Axis()), -angle, 0.0};
        }
        return Turn{nullptr, 0.0, 0.0};
    }
    // a torus across its tube: the same torus as a circle swept about the axis, the circle starting on its far side;
    // turned half a turn only
    if (angle != HALF_TURN) return Turn{nullptr, 0.0, 0.0};
    if (auto c = occ::down_cast<Geom_ToroidalSurface>(base)) {
        const gp_Ax3& p = c->Position();
        if (!p.Direct()) return Turn{nullptr, 0.0, 0.0};
        const gp_Pnt centre = p.Location().Translated(gp_Vec(p.XDirection()) * c->MajorRadius());
        // the circle C(v) = centre + r (cos v X + sin v Z): its normal is X ^ Z = -Y; started at -X it is C(v' + pi)
        const occ::handle<Geom_Circle> tube =
            new Geom_Circle(gp_Ax2(centre, p.YDirection().Reversed(), p.XDirection().Reversed()), c->MinorRadius());
        return Turn{new Geom_SurfaceOfRevolution(tube, p.Axis()), 0.0, -HALF_TURN};
    }
    return Turn{nullptr, 0.0, 0.0};
}

/// Which ways a round face comes round to itself: across one of its parameters, or across both - a torus whole about
/// its axis and round its tube.
enum class Closure { OneWay, BothWays };

/// A round face to turn, its seam that touches an end of an edge to blend, which ways it is closed, and the surface it
/// is laid on turned.
struct RoundFace {
    TopoDS_Face face;
    TopoDS_Edge seam;
    Closure closure;
    Turn turn;
    double angle;
};

/// The eighths of a turn a seam moved to the corners' farthest is tried at, and the lines the cut of closed faces in
/// three lays a third and two thirds of a turn on from it: measured on a plate whose half-boss R8 has its seam on one
/// end of its foot rounding R1 and the other end half a turn round, walled 2 inward - refused there, built with the
/// seam a quarter turn on, its thirds 30 deg off the nearest corner.
constexpr int EIGHTHS = 8;

/// How far round `seam` of `f` - a seam across its first parameter - is moved: the eighth of a turn whose line, and the
/// lines a third and two thirds of a turn on from it, stand farthest in angle from every vertex of the face.
double farthest_from_corners(const TopoDS_Face& f, const TopoDS_Edge& seam) {
    double a = 0.0;
    double b = 0.0;
    const occ::handle<Geom2d_Curve> pc = BRep_Tool::CurveOnSurface(seam, f, a, b);
    const double u0 = pc.IsNull() ? 0.0 : pc->Value(a).X();
    const double turn = 2.0 * HALF_TURN;
    const auto apart = [turn](double x) {
        const double r = std::fmod(std::fmod(x, turn) + turn, turn);
        return std::min(r, turn - r);
    };
    double best = HALF_TURN;
    double clearest = -1.0;
    for (int k = 1; k < EIGHTHS; ++k) {
        const double angle = turn * k / EIGHTHS;
        double nearest = turn;
        for (TopExp_Explorer vx(f, TopAbs_VERTEX); vx.More(); vx.Next()) {
            const double u = BRep_Tool::Parameters(TopoDS::Vertex(vx.Current()), f).X();
            for (const double line : {angle, angle + turn / 3.0, angle + 2.0 * turn / 3.0})
                nearest = std::min(nearest, apart(u - u0 - line));
        }
        if (nearest > clearest) {
            clearest = nearest;
            best = angle;
        }
    }
    return best;
}

/// Whether `f` has seams across both of its parameters.
Closure closure_of(const TopoDS_Face& f) {
    bool across_u = false;
    bool across_v = false;
    for (TopExp_Explorer ex(f, TopAbs_EDGE); ex.More(); ex.Next()) {
        const TopoDS_Edge e = TopoDS::Edge(ex.Current());
        if (!BRepTools::IsReallyClosed(e, f)) continue;
        const SeamAcross across = seam_across(f, e);
        if (across == SeamAcross::FirstParameter) across_u = true;
        if (across == SeamAcross::SecondParameter) across_v = true;
    }
    return across_u && across_v ? Closure::BothWays : Closure::OneWay;
}

/// Where a face is cut for its seam: across which parameter, and how far round from the old seam.
struct SeamCut {
    SeamAcross across;
    double angle;
};

/// THE CUTTING OF CLOSED FACES (`ShapeUpgrade_ClosedFaceDivide`), a face closed both ways cut across the seam that
/// moves alone, and a face whose seam goes other than half a turn cut where it goes - at the share angle / 2 pi of the
/// gap between the two traces of its seam, half way for half a turn. Cut across both seams, the piece of a torus
/// holding the cut quarter ran its lines past the period, 6.28 to 6.62, where its neighbour ran 0 to 0.34, and the
/// pieces could not be joined back. Cut across one, the two pieces keep the run of the other parameter the face had.
/// The cut is made as the base class makes it: the surface split at the middle of the gap between the two traces of the
/// seam, the face laid on the pieces by `ShapeFix_ComposeShell`.
class AcrossTheSeam : public ShapeUpgrade_ClosedFaceDivide {
public:
    /// A face cut where its seam goes -> the parameter its seam to move cuts across and how far round it goes: every
    /// face closed both ways, and a face closed one way whose seam goes other than half a turn.
    QymShapeMap<SeamCut> faces;

    bool SplitSurface(const double area) override {
        const SeamCut* cut = faces.Seek(myFace);
        if (cut == nullptr) return ShapeUpgrade_ClosedFaceDivide::SplitSurface(area);
        const SeamAcross* wanted = &cut->across;
        if (myResult.IsNull() || myResult.ShapeType() != TopAbs_FACE) return false;
        const TopoDS_Face face = TopoDS::Face(myResult);
        double uf = 0.0;
        double ul = 0.0;
        double vf = 0.0;
        double vl = 0.0;
        ShapeAnalysis::GetFaceUVBounds(myFace, uf, ul, vf, vl);
        TopLoc_Location loc;
        const occ::handle<Geom_Surface> surf = BRep_Tool::Surface(face, loc);
        const std::optional<Gap> gap = gap_of(face, *wanted);
        if (!gap) return false;
        // the share of the period between the two traces the new seam stands at: half way for half a turn
        const double split = gap->low + cut->angle / (2.0 * HALF_TURN) * (gap->high - gap->low);
        const occ::handle<ShapeUpgrade_SplitSurface> tool = GetSplitSurfaceTool();
        occ::handle<NCollection_HSequence<double>> values = new NCollection_HSequence<double>;
        values->Append(split);
        tool->Init(surf, uf, ul, vf, vl);
        if (*wanted == SeamAcross::FirstParameter) {
            tool->SetUSplitValues(values);
        } else {
            tool->SetVSplitValues(values);
        }
        tool->Perform(mySegmentMode);
        if (!tool->Status(ShapeExtend_DONE)) return false;
        ShapeFix_ComposeShell compose;
        compose.Init(tool->ResSurfaces(), loc, face, Precision());
        compose.SetMaxTolerance(MaxTolerance());
        compose.SetContext(Context());
        compose.Perform();
        if (compose.Status(ShapeExtend_FAIL) || !compose.Status(ShapeExtend_DONE))
            myStatus |= ShapeExtend::EncodeStatus(ShapeExtend_FAIL2);
        myStatus |= ShapeExtend::EncodeStatus(ShapeExtend_DONE2);
        myResult = Context()->Apply(compose.Result());
        return true;
    }

private:
    /// Where the face runs across from the one trace of its seam to the other: the low trace's end, the high one's
    /// start.
    struct Gap {
        double low;
        double high;
    };

    /// The gap between the two traces of the seam of `face` across `wanted`, the face running across the gap from the
    /// one to the other.
    static std::optional<Gap> gap_of(const TopoDS_Face& face, SeamAcross wanted) {
        for (TopExp_Explorer ex(face, TopAbs_EDGE); ex.More(); ex.Next()) {
            const TopoDS_Edge edge = TopoDS::Edge(ex.Current());
            if (!BRepTools::IsReallyClosed(edge, face) || seam_across(face, edge) != wanted) continue;
            occ::handle<Geom2d_Curve> c1;
            occ::handle<Geom2d_Curve> c2;
            double f1 = 0.0;
            double l1 = 0.0;
            double f2 = 0.0;
            double l2 = 0.0;
            ShapeAnalysis_Edge sae;
            if (!sae.PCurve(edge, face, c1, f1, l1, false) ||
                !sae.PCurve(TopoDS::Edge(edge.Reversed()), face, c2, f2, l2, false) || c1 == c2)
                continue;
            ShapeAnalysis_Curve sac;
            Bnd_Box2d b1;
            Bnd_Box2d b2;
            sac.FillBndBox(c1, f1, l1, BOX_SAMPLES, true, b1);
            sac.FillBndBox(c2, f2, l2, BOX_SAMPLES, true, b2);
            double x1min = 0.0;
            double y1min = 0.0;
            double x1max = 0.0;
            double y1max = 0.0;
            double x2min = 0.0;
            double y2min = 0.0;
            double x2max = 0.0;
            double y2max = 0.0;
            b1.Get(x1min, y1min, x1max, y1max);
            b2.Get(x2min, y2min, x2max, y2max);
            const bool first = wanted == SeamAcross::FirstParameter;
            const double low_max = first ? (x1min < x2min ? x1max : x2max) : (y1min < y2min ? y1max : y2max);
            const double high_min = first ? (x1min < x2min ? x2min : x1min) : (y1min < y2min ? y2min : y1min);
            return Gap{low_max, high_min};
        }
        return std::nullopt;
    }
};

/// THE PIECES OF A ROUND FACE LAID ON THE TURNED SURFACE, their edges and vertices where they were: the lines on each
/// piece are the old ones moved by the shift of the parameters, exactly, the poles of a ball included - worked out
/// afresh by projection they come out a period off at a pole, and the piece is then wrong in the plane of its
/// parameters.
class TurnPieces : public BRepTools_Modification {
public:
    struct On {
        occ::handle<Geom_Surface> surface;
        double du;
        double dv;
    };
    std::vector<On> on;
    /// A piece -> its entry in `on`.
    QymPlaces face_to;

    bool NewSurface(const TopoDS_Face& F, occ::handle<Geom_Surface> & S, TopLoc_Location& L, double& Tol,
                                bool& RevWires, bool& RevFace) override {
        const uint32_t* at = face_to.Seek(F);
        if (at == nullptr) return false;
        S = on[*at].surface;
        L = TopLoc_Location();
        Tol = BRep_Tool::Tolerance(F);
        RevWires = false;
        RevFace = false;
        return true;
    }
    bool NewCurve(const TopoDS_Edge&, occ::handle<Geom_Curve> &, TopLoc_Location&, double&) override {
        return false;
    }
    bool NewPoint(const TopoDS_Vertex&, gp_Pnt&, double&) override { return false; }
    bool NewCurve2d(const TopoDS_Edge& E, const TopoDS_Face& F, const TopoDS_Edge&, const TopoDS_Face&,
                                occ::handle<Geom2d_Curve> & C, double& Tol) override {
        const uint32_t* at = face_to.Seek(F);
        if (at == nullptr) return false;
        const On& o = on[*at];
        double a = 0.0;
        double b = 0.0;
        const occ::handle<Geom2d_Curve> old = BRep_Tool::CurveOnSurface(E, F, a, b);
        if (old.IsNull()) return false;
        C = occ::down_cast<Geom2d_Curve>(old->Copy());
        C->Translate(gp_Vec2d(o.du, o.dv));
        Tol = BRep_Tool::Tolerance(E);
        return true;
    }
    bool NewParameter(const TopoDS_Vertex&, const TopoDS_Edge&, double&, double&) override {
        return false;
    }
    GeomAbs_Shape Continuity(const TopoDS_Edge& E, const TopoDS_Face& F1, const TopoDS_Face& F2, const TopoDS_Edge&,
                             const TopoDS_Face&, const TopoDS_Face&) override {
        return BRep_Tool::Continuity(E, F1, F2);
    }
};

/// THE LINES OF A FACE ALONG ITS PARAMETERS MADE EXACT: the cutting of a closed face lays its new lines as splines of
/// the eighth degree, a hair off the circle of a ball's meridian (1e-5), and a line like that turned into the seam
/// spoils the blend at the pole - the ball whose seam lies there exactly takes the same edge (the volume 454.364 either
/// way). A line whose trace on the face runs straight along one parameter is the iso line of the surface: given it, it
/// is exact. Only edges the turning made are written: the face is one the modifier rebuilt.
void exact_isos(const TopoDS_Face& f) {
    TopLoc_Location sl;
    const occ::handle<Geom_Surface> surf = BRep_Tool::Surface(f, sl);
    if (surf.IsNull() || !sl.IsIdentity()) return;
    BRep_Builder bb;
    for (TopExp_Explorer ex(f, TopAbs_EDGE); ex.More(); ex.Next()) {
        const TopoDS_Edge e = TopoDS::Edge(ex.Current());
        if (BRep_Tool::Degenerated(e)) continue;
        double c0 = 0.0;
        double c1 = 0.0;
        double p0 = 0.0;
        double p1 = 0.0;
        TopLoc_Location cl;
        const occ::handle<Geom_Curve> c3 = BRep_Tool::Curve(e, cl, c0, c1);
        if (c3.IsNull() || !cl.IsIdentity() || occ::down_cast<Geom_BSplineCurve>(c3).IsNull()) continue;
        occ::handle<Geom2d_Curve> pc = BRep_Tool::CurveOnSurface(e, f, p0, p1);
        if (auto tr = occ::down_cast<Geom2d_TrimmedCurve>(pc)) pc = tr->BasisCurve();
        const occ::handle<Geom2d_Line> ln = occ::down_cast<Geom2d_Line>(pc);
        if (ln.IsNull()) continue;
        const gp_Pnt2d o = ln->Location();
        const gp_Dir2d d = ln->Direction();
        const bool along_v = std::abs(d.X()) < ISO_STRAIGHT;
        const bool along_u = std::abs(d.Y()) < ISO_STRAIGHT;
        if (!along_v && !along_u) continue;
        // the iso line and where the trace starts on it: the edge at its parameter t lies at iso(at + sense * t)
        occ::handle<Geom_Curve> iso = along_v ? surf->UIso(o.X()) : surf->VIso(o.Y());
        // a meridian comes trimmed to the poles
        if (auto tr = occ::down_cast<Geom_TrimmedCurve>(iso)) iso = tr->BasisCurve();
        const double at = along_v ? o.Y() : o.X();
        const double sense = along_v ? d.Y() : d.X();
        occ::handle<Geom_Curve> exact;
        if (auto l = occ::down_cast<Geom_Line>(iso)) {
            exact = new Geom_Line(gp_Ax1(l->Value(at), sense > 0 ? l->Position().Direction()
                                                                 : l->Position().Direction().Reversed()));
        } else if (auto ci = occ::down_cast<Geom_Circle>(iso)) {
            gp_Pnt start;
            gp_Vec tangent;
            ci->D1(at, start, tangent);
            const gp_Dir x(gp_Vec(ci->Location(), start));
            const gp_Dir y(tangent * sense);
            exact = new Geom_Circle(gp_Ax2(ci->Location(), x.Crossed(y), x), ci->Radius());
        }
        if (exact.IsNull()) continue;
        // no worse than the spline it replaces, over its own range
        double off = 0.0;
        for (int k = 0; k <= 8; ++k) {
            const double t = c0 + (c1 - c0) * k / 8.0;
            off = std::max(off, exact->Value(t).Distance(c3->Value(t)));
        }
        if (off > 10.0 * BRep_Tool::Tolerance(e) + ISO_SLACK) continue;
        bb.UpdateEdge(e, exact, BRep_Tool::Tolerance(e));
    }
}

/// THE BODY WITH THE SEAMS AT THE ENDS OF THE EDGES NAMED MOVED AWAY, every label carried; null when no seam touches an
/// end of those edges or it could not be moved. A round face whose seam has a vertex on the end of an edge named is cut
/// where its seam goes - opposite it for half a turn - every piece laid on the same surface turned that far, and the
/// pieces glued back: the face takes its seam where the turned surface has it, and nothing goes straight on from the
/// end of the edge any more.
}  // namespace

/// How the edges of a blend lie along a seam (`build.hpp`).
QymOnSeam qym_along_a_seam(const QymShape& body, const std::vector<TopoDS_Edge>& edges) {
    QymShapeAncestors e2f;
    TopExp::MapShapesAndAncestors(body.shape, TopAbs_EDGE, TopAbs_FACE, e2f);
    QymOnSeam most = QymOnSeam::None;
    for (const TopoDS_Edge& edge : edges) {
        if (!e2f.Contains(edge)) continue;
        const QymShapeList& faces = e2f.FindFromKey(edge);
        if (faces.Extent() != 2 || faces.First().IsSame(faces.Last())) continue;
        for (const TopoDS_Shape& side : {faces.First(), faces.Last()}) {
            const TopoDS_Face face = TopoDS::Face(side);
            if (!BRep_Tool::IsClosed(edge, face)) continue;
            if (BRepTools::IsReallyClosed(edge, face)) return QymOnSeam::Wire;
            most = QymOnSeam::Curves;
        }
    }
    return most;
}

std::unique_ptr<QymShape> qym_blend_seams_moved_off(const QymContext& cx, const QymShape& body,
                                                     const std::vector<TopoDS_Edge>& edges, QymSeamTurn how,
                                                     QymSeamNear near_by) {
    // the vertices of the edges to blend, by where they stand: the seam and the edge may each carry their own vertex at
    // the one point; moved to the corners' farthest, the ends of the edges that run on from a point only - an edge
    // closed on itself, a circle, starts and ends where every seam of its faces does, and a seam is no such edge
    QymShapeAncestors e2f;
    if (how == QymSeamTurn::FarthestFromCorners)
        TopExp::MapShapesAndAncestors(body.shape, TopAbs_EDGE, TopAbs_FACE, e2f);
    const auto a_seam = [&](const TopoDS_Edge& edge) {
        if (!e2f.Contains(edge)) return false;
        for (QymShapeList::Iterator f(e2f.FindFromKey(edge)); f.More(); f.Next())
            if (BRep_Tool::IsClosed(edge, TopoDS::Face(f.Value()))) return true;
        return false;
    };
    std::vector<gp_Pnt> ends;
    for (const TopoDS_Edge& edge : edges) {
        if (how == QymSeamTurn::FarthestFromCorners &&
            (TopExp::FirstVertex(edge).IsSame(TopExp::LastVertex(edge)) || a_seam(edge)))
            continue;
        for (TopExp_Explorer vx(edge, TopAbs_VERTEX); vx.More(); vx.Next())
            ends.push_back(BRep_Tool::Pnt(TopoDS::Vertex(vx.Current())));
    }
    const auto within = [&](const gp_Pnt& p, double reach) {
        for (const gp_Pnt& e : ends)
            if (e.Distance(p) < reach) return true;
        return false;
    };
    const auto on_end_itself = [&](const gp_Pnt& p) { return within(p, QYM_SEAM_ON_END.within); };
    std::vector<RoundFace> to_turn;
    for (TopExp_Explorer fx(body.shape, TopAbs_FACE); fx.More(); fx.Next()) {
        const TopoDS_Face f = TopoDS::Face(fx.Current());
        for (TopExp_Explorer ex(f, TopAbs_EDGE); ex.More(); ex.Next()) {
            const TopoDS_Edge e = TopoDS::Edge(ex.Current());
            if (!BRep_Tool::IsClosed(e, f)) continue;
            // under the end of the stripe, a seam near the end and not on it, only where it is straight, the seam of
            // a cylinder or a cone: measured on the person's plate of three bosses, the seam of a boss 1.13 mm round
            // from the end of a side, moved, lets the side be rounded; a meridian of a ball cut partway, moved so,
            // built a bevel where the ball with its seam half a turn away refuses that bevel, and no measure says
            // which answer is the bevel
            const bool under = near_by.where == QymSeamWhere::UnderTheEnd;
            const bool straight = under && BRepAdaptor_Curve(e, f).GetType() == GeomAbs_Line;
            bool touches = false;
            for (TopExp_Explorer vx(e, TopAbs_VERTEX); vx.More() && !touches; vx.Next()) {
                const gp_Pnt p = BRep_Tool::Pnt(TopoDS::Vertex(vx.Current()));
                touches = under ? straight && within(p, near_by.within) && !on_end_itself(p) : on_end_itself(p);
            }
            // moved to the corners' farthest, a seam across the first parameter only
            if (touches && how == QymSeamTurn::FarthestFromCorners)
                touches = seam_across(f, e) == SeamAcross::FirstParameter;
            if (touches) {
                const double angle = how == QymSeamTurn::Half ? HALF_TURN : farthest_from_corners(f, e);
                // a face whose surface has no turned twin is left as it is, and not cut either
                const Turn t = turned_surface(f, e, angle);
                if (!t.surface.IsNull()) to_turn.push_back(RoundFace{f, e, closure_of(f), t, angle});
                break;
            }
        }
    }
    if (to_turn.empty()) return nullptr;
    // every closed face cut in two, opposite its seam: no half is closed that way any more, so each can be laid on the
    // turned surface, and the cut is where that surface's own seam lies; a face closed both ways is cut across the seam
    // that moves alone (`AcrossTheSeam`). Cut in thirds instead, the gluing put the seam on a third's line, 120 deg
    // off, and the blend at a ball's pole failed
    ShapeUpgrade_ShapeDivideClosed div(body.shape);
    occ::handle<AcrossTheSeam> across = new AcrossTheSeam();
    across->SetNbSplitPoints(1);
    across->SetWireDivideTool(occ::handle<ShapeUpgrade_WireDivide>());
    for (const RoundFace& to : to_turn)
        if (to.closure == Closure::BothWays || to.angle != HALF_TURN)
            across->faces.Bind(to.face, SeamCut{seam_across(to.face, to.seam), to.angle});
    div.SetSplitFaceTool(across);
    if (!div.Perform()) return nullptr;
    // asked of what the cutting rebuilt, not only of what it replaced: an edge of a cut face is rebuilt with the face
    // around it and recorded under its parts. Asked by `Value`, the upright edge under the seam of a cylinder had no
    // image and its rounding was refused
    QymRepairHistory divided(div.GetContext(), QymRepairAsk::Apply);
    const TopoDS_Shape cut = div.Result();
    // EVERY PIECE of such a face laid on the same round surface turned half a turn, not only the two either side of the
    // seam: a piece left on the old surface keeps a line between it and the turned ones, and that line - a meridian of
    // a ball - runs into the end of the edge at the pole just as the seam did
    occ::handle<TurnPieces> turn = new TurnPieces();
    for (const auto& to : to_turn) {
        const Turn& t = to.turn;
        // A FACE CLOSED BOTH WAYS has its pieces laid on one surface object and joined into one face below: the gluing
        // does not join the pieces of a torus back into a face closed both ways - measured on a torus R10 r3 with a
        // quarter cut out partway at its meridian seam, two pieces were left, and a rounding R0.5 of the edge on the
        // seam was refused where the same rounding turned half a turn from the seam was built (1461.40 mm^3)
        const occ::handle<Geom_Surface> shared =
            to.closure == Closure::BothWays ? occ::down_cast<Geom_Surface>(t.surface->Copy()) : nullptr;
        for (TopExp_Explorer px(divided.Image(to.face), TopAbs_FACE); px.More(); px.Next()) {
            const TopoDS_Face piece = TopoDS::Face(px.Current());
            // each piece on its own copy of the surface, its lines moved by the shift and by whole periods so that the
            // piece lies in one run of the parameters: two pieces sharing one surface would share one line between
            // them, a period apart on either side of the new seam
            double u0 = 0.0;
            double u1 = 0.0;
            double v0 = 0.0;
            double v1 = 0.0;
            BRepTools::UVBounds(piece, u0, u1, v0, v1);
            const occ::handle<Geom_Surface> own =
                shared.IsNull() ? occ::down_cast<Geom_Surface>(t.surface->Copy()) : shared;
            const auto into_period = [](double mid, double d, bool periodic, double period) {
                if (!periodic || d == 0.0) return d;
                return d - std::floor((mid + d) / period) * period;  // the piece's middle in [0, period)
            };
            const double du = into_period(0.5 * (u0 + u1), t.du, own->IsUPeriodic(),
                                          own->IsUPeriodic() ? own->UPeriod() : 0.0);
            const double dv = into_period(0.5 * (v0 + v1), t.dv, own->IsVPeriodic(),
                                          own->IsVPeriodic() ? own->VPeriod() : 0.0);
            if (turn->face_to.IsBound(piece)) continue;
            turn->face_to.Bind(piece, static_cast<uint32_t>(turn->on.size()));
            turn->on.push_back(TurnPieces::On{own, du, dv});
        }
    }
    if (turn->on.empty()) return nullptr;
    BRepTools_Modifier mod(cut, turn);
    if (!mod.IsDone()) return nullptr;
    const TopoDS_Shape laid_shape = mod.ModifiedShape(cut);
    for (QymShapeMap<uint32_t>::Iterator it(turn->face_to); it.More();
         it.Next())
        exact_isos(TopoDS::Face(mod.ModifiedShape(it.Key())));
    QymModifierHistory laid(mod);
    // the pieces of every face closed both ways joined into one, on the surface they share
    occ::handle<ShapeBuild_ReShape> joins = new ShapeBuild_ReShape();
    QymImagesHistory into_one;
    for (const RoundFace& to : to_turn) {
        if (to.closure != Closure::BothWays) continue;
        std::vector<TopoDS_Face> pieces;
        for (TopExp_Explorer px(divided.Image(to.face), TopAbs_FACE); px.More(); px.Next())
            pieces.push_back(TopoDS::Face(mod.ModifiedShape(px.Current())));
        const TopoDS_Face one = qym_pieces_joined(pieces, joins);
        if (one.IsNull()) continue;
        joins->Replace(pieces.front().Oriented(TopAbs_FORWARD), one);
        for (size_t i = 0; i < pieces.size(); ++i) {
            if (i > 0) joins->Remove(pieces[i]);
            into_one.Add(pieces[i], one);
        }
    }
    const TopoDS_Shape remade = into_one.images.IsEmpty() ? laid_shape : joins->Apply(laid_shape);
    // the edges and vertices the healing of a joined face remade, in the faces beside it too, followed as well
    QymRepairHistory reshaped(joins, QymRepairAsk::Apply);
    QymChainHistory joined_then(into_one, reshaped);
    QymChainHistory turned(laid, joined_then);
    // THE VERTICES THE BODY HAD are kept through the gluing: the lines meeting at one are then not joined into a line
    // made afresh - a circle joined so comes out running the other way (its axis -Z where it was +Z), and the bevel of
    // a cone and a plane is refused on it (the top of a cut cone: taken with its own circle, refused with the new one)
    QymShapeSet keep;
    for (TopExp_Explorer vx(body.shape, TopAbs_VERTEX); vx.More(); vx.Next()) {
        const TopoDS_Shape a = divided.Image(vx.Current());
        if (a.IsNull() || a.ShapeType() != TopAbs_VERTEX) continue;
        for (QymShapeList::Iterator it(turned.Modified(a)); it.More(); it.Next()) keep.Add(it.Value());
        if (turned.Modified(a).IsEmpty()) keep.Add(a);
    }
    // THE PIECES ARE GLUED AS A MONOLITH IS MERGED (`qym_merge_same_domain`): they lie on copies of one surface, so
    // only noise stands between them, and the released kernel glued them with the merging of a monolith
    const occ::handle<ShapeUpgrade_UnifySameDomain> glue = qym_merge_same_domain(remade, &keep);
    if (glue->Shape().IsNull()) return nullptr;
    QymChainHistory cut_and_turned(divided, turned);
    QymToolsHistory glued(glue->History());
    QymChainHistory history(cut_and_turned, glued);
    QymResultSpec spec;
    spec.operands.push_back(QymOperand{&body, QymCarry::Everything, "blend/seam"});
    // AN EDGE TO BLEND CUT IN PIECES by the cutting of a face closed both ways - the circle of a tube - hands its label
    // to every piece lying on it: the blend takes the chain, and the glue after it joins the pieces again
    spec.recipe = [&](QymShape& made, QymCounters&) {
        QymShapeIndex now;
        TopExp::MapShapes(made.shape, TopAbs_EDGE, now);
        for (const TopoDS_Edge& edge : edges) {
            const QymLabel* asked = body.edges.Seek(edge);
            if (asked == nullptr) continue;
            const QymLabel label = *asked;
            bool carried = false;
            for (int i = 1; i <= now.Extent() && !carried; ++i) {
                const QymLabel* has = made.edges.Seek(now(i));
                carried = has != nullptr && qym_same_label(*has, label);
            }
            if (carried) continue;
            double w0 = 0.0;
            double w1 = 0.0;
            const occ::handle<Geom_Curve> whole = BRep_Tool::Curve(edge, w0, w1);
            if (whole.IsNull()) continue;
            for (int i = 1; i <= now.Extent(); ++i) {
                if (made.edges.IsBound(now(i))) continue;
                BRepAdaptor_Curve c(TopoDS::Edge(now(i)));
                bool on = true;
                for (double t : {0.0, 0.5, 1.0}) {
                    const gp_Pnt p = c.Value(c.FirstParameter() + t * (c.LastParameter() - c.FirstParameter()));
                    ShapeAnalysis_Curve sac;
                    gp_Pnt proj;
                    double prm = 0.0;
                    on = on && sac.Project(whole, p, cx.tolerances.same_point, proj, prm) < cx.tolerances.same_point;
                }
                if (on) made.edges.Bind(now(i), label);
            }
        }
    };
    std::unique_ptr<QymShape> moved = qym_result(history, glue->Shape(), spec);
    if (!moved) return nullptr;
    // HEALED before the blend, on a copy of its own: the gluing leaves the faces of the ball all forward, a wire of one
    // against its face, and the blend at the pole then comes out with a face turned wrong
    // (BRepCheck_BadOrientationOfSubshape) and less taken off (455.673 of 458.129 left); healed first it takes what the
    // ball with its seam there takes (454.364)
    return qym_healed(cx, *moved, QymHealAsk{"blend/seam/heal", QymRepairAsk::Value, QymHealCheck::Nothing}).shape;
}

