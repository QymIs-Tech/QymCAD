// THE FACES OF A RECOGNITION: a surface per face, and the face bounded by wires of the edges `recognised.cpp` made,
// their curves on the surface laid by the surface's own parameters where it is a cylinder, a cone, a sphere or a torus,
// on a fitted wall by the rule it was fitted with, filled from the border on a free form, and added by `ShapeFix_Face`
// otherwise. The faces are put together into a body in `recognised.cpp`.

#include "recognised.hpp"

#include <BRepAdaptor_Surface.hxx>
#include <Geom_ElementarySurface.hxx>
#include <TopExp_Explorer.hxx>
#include <TopoDS_Iterator.hxx>
#include <BRepBuilderAPI_MakeEdge.hxx>
#include <BRepBuilderAPI_MakeFace.hxx>
#include <BRepBuilderAPI_MakeWire.hxx>
#include <BRepCheck_Wire.hxx>
#include <BRepClass_FaceClassifier.hxx>
#include <BRepLib.hxx>
#include <BRepOffsetAPI_MakeFilling.hxx>
#include <BRepTools.hxx>
#include <BRep_Builder.hxx>
#include <BRep_Tool.hxx>
#include <ElSLib.hxx>
#include <GeomAPI_ProjectPointOnSurf.hxx>
#include <GeomAdaptor_Surface.hxx>
#include <Geom2dAPI_Interpolate.hxx>
#include <Geom2d_BSplineCurve.hxx>
#include <Geom2d_Line.hxx>
#include <Geom_BSplineCurve.hxx>
#include <ShapeFix_Face.hxx>
#include <Standard_Integer.hxx>
#include <NCollection_Array1.hxx>
#include <TColStd_Array1OfReal.hxx>
#include <NCollection_HArray1.hxx>
#include <gp_Pnt2d.hxx>
#include <TColgp_Array1OfPnt2d.hxx>
#include <TopExp.hxx>
#include <TopoDS.hxx>
#include <TopoDS_Vertex.hxx>
#include <gp_Pnt2d.hxx>
#include <gp_Vec2d.hxx>

#include <algorithm>

namespace {

/// A corner's tolerance is half again over the most an end of a curve that ends there stands off it; an edge's
/// tolerance half again over the most it parts from its surface: the kernel's own check samples the edge elsewhere, and
/// at a tenth over it found edges of a smooth handle off by their tolerance to the last digit.
constexpr double QYM_HALF_AGAIN = 1.5;
/// An edge that parts from its surface by this many steps has swung off it, and the face is not built.
constexpr double QYM_SWUNG_OFF = 100.0;
/// A face holds the point amid its region within this many steps.
constexpr double QYM_HOLD_STEPS = 10.0;
/// A sphere's face laid within this of a pole (rad of latitude) is left to the mending, which adds the pole.
constexpr double QYM_POLE_MARGIN = 1.0e-3;
/// The tolerance an interpolated curve on a surface is fitted to.
constexpr double QYM_FIT_2D = 1.0e-12;
/// The points an edge is laid on a surface by: two per point of it, 8 to 200; checked at four times as many.
constexpr size_t QYM_LAY_LEAST = 8;
constexpr size_t QYM_LAY_MOST = 200;
/// A polyline on a fitted wall is checked at a point each half millimetre of a piece, 16 to 256 a piece: the wall bends
/// between the points it was fitted to, and a side of 33 mm of a simplified handle measured at 17 points showed 0.004
/// where it stood 0.027 off.
constexpr double QYM_WALL_CHECK = 0.5;
constexpr double QYM_WALL_CHECK_LEAST = 16.0;
constexpr double QYM_WALL_CHECK_MOST = 256.0;
/// A seam of a band is checked at this many pieces.
constexpr int QYM_SEAM_CHECKS = 32;
/// The halvings that find where a loop crosses the turn of a band's seam: 2^-60 of a step of the curve's parameter.
constexpr int QYM_CUT_HALVINGS = 60;
/// A free form fills its border: degree 3, 15 points a curve, 2 iterations, its own tolerances (2D, 3D in steps,
/// angle, curvature), at most degree 8 and 9 segments.
constexpr double QYM_FILL_TOL_2D = 1.0e-5;
constexpr double QYM_FILL_TOL_ANGLE = 0.01;
constexpr double QYM_FILL_TOL_CURVATURE = 0.1;

/// Whether a loop of `face` crosses itself on the face. Only this one question is asked of a face alone: the whole
/// check of a face out of its body refuses sound rings and helices. A face the check cannot read is taken for crossed.
bool qym_crosses_itself(const TopoDS_Face& face) {
    bool crossed = false;
    const QymStatus asked = qym_guarded("recognised/loop", [&]() -> QymStatus {
        for (TopExp_Explorer wx(face, TopAbs_WIRE); wx.More() && !crossed; wx.Next()) {
            BRepCheck_Wire loop(TopoDS::Wire(wx.Current()));
            loop.InContext(face);
            TopoDS_Edge e1;
            TopoDS_Edge e2;
            crossed = loop.SelfIntersect(face, e1, e2, true) == BRepCheck_SelfIntersectingWire;
        }
        return qym_ok();
    });
    return crossed || !qym_is_ok(asked);
}

}  // namespace

namespace {

/// An edge whose tolerance was measured, to stand after all the faces.
struct QymToleranceNeeded {
    TopoDS_Edge edge;
    double tolerance;
};

/// An edge of a loop laid on a surface: its parameters, its points on the surface unwrapped along the loop, and the
/// parameters it is checked at.
struct QymLaid {
    uint32_t edge;
    QymRunWay way;
    std::vector<double> t;
    std::vector<gp_Pnt2d> uv;
    std::vector<double> check;
    /// A piece of the edge cut where the seam of a band meets it, laid in its stead; null for the edge itself.
    TopoDS_Edge piece;
};

/// An edge cut in two where the seam of a band meets it: the edge, and its two pieces in the order of its parameter.
struct QymCut {
    TopoDS_Edge whole;
    TopoDS_Edge first;
    TopoDS_Edge second;
    /// The corner between the pieces.
    TopoDS_Vertex corner;
};

/// One step of a walk round a loop: an edge of the loop as it is used, or a piece of one cut, laid in its stead.
struct QymWalkStep {
    QymEdgeUse use;
    TopoDS_Edge piece;
};

/// A loop laid on a surface: its edges, where it starts and ends in the parameters, and its first corner.
struct QymLaidLoop {
    std::vector<QymLaid> edges;
    gp_Pnt2d start;
    gp_Pnt2d end;
    TopoDS_Vertex first;
};

/// Who decides which piece of a closed surface a loop bounds: the mending, by the loop's turn, or the loop as laid.
enum class QymTurnDecided { ByMending, AsLaid };
/// Whether the loops go in as given or turned round.
enum class QymLoopsTurned { AsGiven, Reversed };

/// One way of building a face by the mending.
struct QymFaceTry {
    QymTurnDecided decided;
    QymLoopsTurned loops;
};

/// THE BUILDING OF THE FACES of one recognition on the edges made for it.
class QymFaceBuilder {
public:
    QymFaceBuilder(const QymRecognisedAsk& ask, QymRecognisedFaces& built) : ask_(ask), built_(built) {}

    /// Every face of the ask that lies on a surface, in its order; a face that could not be built is counted refused.
    void build() {
        for (size_t place = 0; place < ask_.faces.len; ++place) {
            const QymRecFace& f = ask_.faces.ptr[place];
            if (f.tag != QymRecFaceTag::Surface) continue;
            const TopoDS_Face face = face_of(f.surface);
            if (face.IsNull()) {
                ++built_.refused;
                continue;
            }
            built_.faces.push_back(face);
            built_.places.push_back(static_cast<uint32_t>(place));
        }
        // THE TOLERANCES MEASURED STAND: the mending of a plane face beside a wall measures the shared edge on the
        // plane alone and brought its tolerance back down - a 33 mm side of a simplified handle stood 0.027 off its
        // wall under a tolerance of 0.010, and the body was refused
        for (const QymToleranceNeeded& n : needed_)
            if (BRep_Tool::Tolerance(n.edge) < n.tolerance) b_.UpdateEdge(n.edge, n.tolerance);
        // an edge a band cut stands on its pieces in every face, each piece and the corner between them at least as
        // loose as the whole edge and each other
        for (const QymCut& cut : cuts_) {
            for (TopoDS_Face& face : built_.faces) face = cut_into(face, cut);
            const double loose = std::max(BRep_Tool::Tolerance(cut.first), BRep_Tool::Tolerance(cut.second));
            if (BRep_Tool::Tolerance(cut.corner) < loose) b_.UpdateVertex(cut.corner, loose);
        }
    }

private:
    const QymRecognisedAsk& ask_;
    QymRecognisedFaces& built_;
    BRep_Builder b_;
    std::vector<QymToleranceNeeded> needed_;
    /// The cut a band laid now asks, kept once its face is taken.
    std::vector<QymCut> pending_;
    /// The cuts of the faces taken: every other face holding the edge holds its pieces once all faces stand.
    std::vector<QymCut> cuts_;

    double step() const { return built_.step; }
    const TopoDS_Edge& edge_of(const QymEdgeUse& u) const { return built_.edges[u.edge]; }
    size_t points_of(const QymEdgeUse& u) const { return ask_.edges.ptr[u.edge].points.len; }
    bool polyline(const QymEdgeUse& u) const { return ask_.edges.ptr[u.edge].curve.tag == QymRecCurveTag::Polyline; }

    /// HOW FAR AN EDGE AND ITS CURVE ON A SURFACE PART, measured at `at_t` and made its tolerance. The two run at the
    /// same parameters by construction, so the distance at each is all there is to know. Left to the kernel's
    /// SameParameter it was not measured at all - an edge given a curve on a surface keeps its flag that the two agree,
    /// and 250 edges of a vaulted box stood off their walls past their tolerance - and measured by it, it took 300 of
    /// 370 s on a smooth handle, approximating every curve anew. An edge that parts from the surface by a hundred steps
    /// has swung off it, and the face is not built.
    bool held(const TopoDS_Edge& edge, const occ::handle<Geom_Curve> & c3, const occ::handle<Geom2d_Curve> & c2,
              const occ::handle<Geom_Surface> & on, const std::vector<double>& at_t) {
        double apart = 0.0;
        for (const double t : at_t) {
            const gp_Pnt2d uv = c2->Value(t);
            apart = std::max(apart, c3->Value(t).Distance(on->Value(uv.X(), uv.Y())));
        }
        if (apart > QYM_SWUNG_OFF * step()) return false;
        if (QYM_HALF_AGAIN * apart > BRep_Tool::Tolerance(edge)) b_.UpdateEdge(edge, QYM_HALF_AGAIN * apart);
        needed_.push_back(QymToleranceNeeded{edge, QYM_HALF_AGAIN * apart});
        return true;
    }

    /// The parameters an edge is laid at and checked at: a polyline at its corners and the middles between them,
    /// checked at quarters of every piece; any other curve at two points a point of it, 8 to 200, checked at four times
    /// as many.
    void lay_points(const QymEdgeUse& u, const occ::handle<Geom_Curve> & c, double a, double z, QymLaid& one) const {
        const occ::handle<Geom_BSplineCurve> broken = occ::down_cast<Geom_BSplineCurve>(c);
        if (polyline(u) && !broken.IsNull() && broken->Degree() == 1) {
            for (int j = 1; j <= broken->NbKnots(); ++j) {
                one.t.push_back(broken->Knot(j));
                if (j < broken->NbKnots()) one.t.push_back(0.5 * (broken->Knot(j) + broken->Knot(j + 1)));
            }
            for (size_t j = 0; j + 1 < one.t.size(); ++j)
                for (int q = 0; q < 4; ++q) one.check.push_back(one.t[j] + (one.t[j + 1] - one.t[j]) * q / 4.0);
            one.check.push_back(one.t.back());
            return;
        }
        const int n = static_cast<int>(std::clamp<size_t>(2 * points_of(u), QYM_LAY_LEAST, QYM_LAY_MOST));
        for (int j = 0; j < n; ++j) one.t.push_back(a + (z - a) * j / (n - 1));
        for (int j = 0; j <= 4 * n; ++j) one.check.push_back(a + (z - a) * j / (4 * n));
    }

    /// THE FACE ON AN ANALYTIC SURFACE, its loops' curves on it found by the surface's own parameters and unwrapped
    /// along each loop; a band between two loops that go round the surface opposite ways gets a seam of its own. False
    /// where the surface is not one of those, a loop goes round it otherwise or passes by a pole, an edge parts from
    /// it, or the face does not hold the point amid its region; `face` is then what was begun, its curves to be taken
    /// off.
    ///
    /// A BAND ROUND THE TURN IS LAID CANONICALLY: its surface re-seated about its axis so the zero of the turn stands
    /// at the first loop's first corner, the second loop cut by a corner at that turn where none stands there
    /// ([`cut_at_turn`]), and the seam laid straight along the other parameter between the two, so the band spans one
    /// period from zero. Measured on a cylinder R8 h20 whose zero of turn stood 0.83 rad off its corner and whose top
    /// corner stood up to 2 rad round from the bottom one: laid slanted, the common of the body
    /// with its own copy came out 0 and a box of 8 mm^3 cut from it left 3749.37 instead of 4017.45 mm^3; laid
    /// canonically, both right, the body three faces as before.
    bool laid_on_primitive(const QymRecSurfaceFace& f, const occ::handle<Geom_Surface>& surf,
                           std::vector<TopoDS_Edge>& touched, TopoDS_Face& face) {
        pending_.clear();
        GeomAdaptor_Surface ad(surf);
        occ::handle<Geom_Surface> on = surf;
        const GeomAbs_SurfaceType ty = ad.GetType();
        if (ty != GeomAbs_Cylinder && ty != GeomAbs_Cone && ty != GeomAbs_Sphere && ty != GeomAbs_Torus) return false;
        if (f.loops.len == 0) return false;
        const bool out = f.facing == QymFacing::Out;
        const double up = surf->IsUPeriodic() ? surf->UPeriod() : 0.0;
        const double vp = surf->IsVPeriodic() ? surf->VPeriod() : 0.0;
        const auto uv_of = [&](const gp_Pnt& p) { return uv_on(ad, p); };
        // brought within half a turn of `ref`
        const auto turned_to = [&](gp_Pnt2d q, const gp_Pnt2d& ref) {
            if (up > 0.0) q.SetX(q.X() + up * std::round((ref.X() - q.X()) / up));
            if (vp > 0.0) q.SetY(q.Y() + vp * std::round((ref.Y() - q.Y()) / vp));
            return q;
        };
        const double pole = ty == GeomAbs_Sphere ? 0.5 * M_PI - QYM_POLE_MARGIN : HUGE_VAL;
        bool laid = false;
        const QymStatus tried = qym_guarded("recognised/lay", [&]() -> QymStatus {
            // one step of a walk round a loop, sampled at its own parameters and unwrapped from the step before it
            const auto lay_step = [&](const QymWalkStep& w, QymLaidLoop& loop, bool& first, gp_Pnt2d& prev) {
                const TopoDS_Edge& e = w.piece.IsNull() ? edge_of(w.use) : w.piece;
                if (e.IsNull()) return false;
                double a = 0.0, z = 0.0;
                const occ::handle<Geom_Curve> c = BRep_Tool::Curve(e, a, z);
                if (c.IsNull() || z <= a) return false;
                QymLaid one{w.use.edge, w.use.way, {}, {}, {}, w.piece};
                lay_points(w.use, c, a, z, one);
                const bool along = w.use.way == QymRunWay::Along;
                one.uv.resize(one.t.size());
                for (size_t j = 0; j < one.t.size(); ++j) {
                    const size_t at = along ? j : one.t.size() - 1 - j;
                    gp_Pnt2d q = uv_of(c->Value(one.t[at]));
                    if (std::abs(q.Y()) > pole) return false;
                    if (first) {
                        loop.start = q;
                        loop.first = TopExp::FirstVertex(TopoDS::Edge(along ? TopoDS_Shape(e) : e.Reversed()), true);
                        first = false;
                    } else {
                        q = turned_to(q, prev);
                    }
                    one.uv[at] = q;
                    prev = q;
                }
                loop.edges.push_back(std::move(one));
                return true;
            };
            const auto lay_walk = [&](const std::vector<QymWalkStep>& walk, QymLaidLoop& loop) {
                bool first = true;
                gp_Pnt2d prev;
                for (const QymWalkStep& w : walk)
                    if (!lay_step(w, loop, first, prev)) return false;
                if (first) return false;
                loop.end = prev;
                return true;
            };
            const auto walk_of = [](const QymRecLoop& l) {
                std::vector<QymWalkStep> walk;
                for (const QymEdgeUse& u : qym_items(l.uses)) walk.push_back(QymWalkStep{u, TopoDS_Edge()});
                return walk;
            };
            // every loop's edges laid on the surface as it stands now
            const auto lay_all = [&](std::vector<QymLaidLoop>& loops) {
                loops.clear();
                for (const QymRecLoop& l : qym_items(f.loops)) {
                    QymLaidLoop loop;
                    if (!lay_walk(walk_of(l), loop)) return false;
                    loops.push_back(std::move(loop));
                }
                return true;
            };
            std::vector<QymLaidLoop> loops;
            if (!lay_all(loops)) return qym_ok();
            const auto middle = [](const QymLaidLoop& loop) {
                double su = 0.0, sv = 0.0;
                size_t n = 0;
                for (const QymLaid& one : loop.edges)
                    for (const gp_Pnt2d& q : one.uv) {
                        su += q.X();
                        sv += q.Y();
                        ++n;
                    }
                const double k = static_cast<double>(std::max<size_t>(n, 1));
                return gp_Pnt2d(su / k, sv / k);
            };
            const auto move = [](QymLaidLoop& loop, const gp_Vec2d& by) {
                for (QymLaid& one : loop.edges)
                    for (gp_Pnt2d& q : one.uv) q.Translate(by);
                loop.start.Translate(by);
                loop.end.Translate(by);
            };
            // how many turns a loop makes round the surface, along U and along V
            const auto turns_u = [&](const QymLaidLoop& loop) {
                return up > 0.0 ? std::lround((loop.end.X() - loop.start.X()) / up) : 0L;
            };
            const auto turns_v = [&](const QymLaidLoop& loop) {
                return vp > 0.0 ? std::lround((loop.end.Y() - loop.start.Y()) / vp) : 0L;
            };
            bool round = false;
            for (const QymLaidLoop& loop : loops) round = round || turns_u(loop) != 0 || turns_v(loop) != 0;
            gp_Vec2d shift(0.0, 0.0);
            gp_Vec2d turn(0.0, 0.0);
            if (!round) {
                // A HOLE LIES ON THE TURN OF THE LOOP AROUND IT: every loop after the first is moved by whole turns to
                // stand nearest the first loop's middle - taken near its first corner instead, a hole could fall a turn
                // aside of a loop reaching over half the surface
                const gp_Pnt2d m0 = middle(loops.front());
                for (size_t i = 1; i < loops.size(); ++i) {
                    const gp_Pnt2d mi = middle(loops[i]);
                    move(loops[i], gp_Vec2d(mi, turned_to(mi, m0)));
                }
            } else {
                // A BAND: two loops, each once round one way of the surface and back opposite ways. The seam runs from
                // the first loop's first corner to the second's, laid straight in the parameters, and holds two curves
                // on the surface a turn apart.
                if (loops.size() != 2) return qym_ok();
                const long u0 = turns_u(loops[0]), u1 = turns_u(loops[1]);
                const long v0 = turns_v(loops[0]), v1 = turns_v(loops[1]);
                if (std::abs(u0) + std::abs(v0) != 1 || u0 != -u1 || v0 != -v1) return qym_ok();
                const occ::handle<Geom_ElementarySurface> seat = occ::down_cast<Geom_ElementarySurface>(surf);
                if (u0 != 0 && !seat.IsNull()) {
                    // the surface turned about its axis to put the zero of its turn at the first corner: a frame laid
                    // the other way round runs its turn the other way
                    const double by = (seat->Position().Direct() ? 1.0 : -1.0) * loops[0].start.X();
                    const occ::handle<Geom_Surface> seated =
                        occ::down_cast<Geom_Surface>(surf->Rotated(seat->Position().Axis(), by));
                    if (seated.IsNull()) return qym_ok();
                    on = seated;
                    ad.Load(on);
                    if (!lay_all(loops)) return qym_ok();
                    move(loops[0], gp_Vec2d(-up * std::round(loops[0].start.X() / up), 0.0));
                    std::vector<QymWalkStep> walk = walk_of(f.loops.ptr[1]);
                    if (cut_at_turn(CutAsk{loops[1], loops[0].start.X(), up, ad}, walk)) {
                        QymLaidLoop cut;
                        if (!lay_walk(walk, cut)) return qym_ok();
                        loops[1] = std::move(cut);
                    }
                }
                turn = gp_Vec2d(loops[0].start, loops[0].end);
                // the second loop begins where the seam from the end of the first reaches it
                shift = gp_Vec2d(loops[1].start, turned_to(loops[1].start, loops[0].end));
            }
            b_.MakeFace(face, on, step());
            const auto lay_edges = [&](const QymLaidLoop& loop, const gp_Vec2d& by, TopoDS_Wire& w) {
                for (const QymLaid& one : loop.edges) {
                    const TopoDS_Edge& edge = one.piece.IsNull() ? built_.edges[one.edge] : one.piece;
                    double a = 0.0, z = 0.0;
                    const occ::handle<Geom_Curve> c = BRep_Tool::Curve(edge, a, z);
                    const int n = static_cast<int>(one.t.size());
                    occ::handle<NCollection_HArray1<gp_Pnt2d>> pts = new NCollection_HArray1<gp_Pnt2d>(1, n);
                    occ::handle<NCollection_HArray1<double>> prm = new NCollection_HArray1<double>(1, n);
                    for (int j = 0; j < n; ++j) {
                        pts->SetValue(j + 1, one.uv[static_cast<size_t>(j)].Translated(by));
                        prm->SetValue(j + 1, one.t[static_cast<size_t>(j)]);
                    }
                    Geom2dAPI_Interpolate lay(pts, prm, false, QYM_FIT_2D);
                    lay.Perform();
                    if (!lay.IsDone()) return false;
                    // its own type: OCCT 7.8 does not copy it into a base handle
                    const occ::handle<Geom2d_BSplineCurve> curve2d = lay.Curve();
                    b_.UpdateEdge(edge, curve2d, face, step());
                    touched.push_back(edge);
                    if (!held(edge, c, curve2d, on, one.check)) return false;
                    b_.Add(w, one.way == QymRunWay::Along ? edge : TopoDS::Edge(edge.Reversed()));
                }
                return true;
            };
            if (!round) {
                for (const QymLaidLoop& loop : loops) {
                    TopoDS_Wire w;
                    b_.MakeWire(w);
                    if (!lay_edges(loop, gp_Vec2d(0.0, 0.0), w)) return qym_ok();
                    w.Closed(true);
                    b_.Add(face, out ? w : TopoDS::Wire(w.Reversed()));
                }
            } else {
                const gp_Pnt2d p = loops[0].end;
                const gp_Pnt2d q = loops[1].start.Translated(shift);
                if (p.Distance(q) <= QYM_FIT_2D || loops[0].first.IsSame(loops[1].first)) return qym_ok();
                const occ::handle<Geom2d_Line> there = new Geom2d_Line(p, gp_Dir2d(gp_Vec2d(p, q)));
                const double length = p.Distance(q);
                BRepBuilderAPI_MakeEdge mk(there, on, loops[0].first, loops[1].first, 0.0, length);
                if (!mk.IsDone()) return qym_ok();
                TopoDS_Edge seam = mk.Edge();
                if (!BRepLib::BuildCurve3d(seam, step())) return qym_ok();
                const occ::handle<Geom2d_Curve> back = occ::down_cast<Geom2d_Curve>(there->Translated(-turn));
                // the seam walked forwards lies on `there`: in a wire turned round for a face looking in, that walk is
                // the reversed one
                if (out)
                    b_.UpdateEdge(seam, there, back, face, step());
                else
                    b_.UpdateEdge(seam, back, there, face, step());
                b_.Range(seam, 0.0, length);
                b_.SameRange(seam, false);
                b_.SameParameter(seam, false);
                BRepLib::SameParameter(seam, step());
                if (!BRep_Tool::SameParameter(seam)) return qym_ok();
                double a = 0.0, z = 0.0;
                const occ::handle<Geom_Curve> c3 = BRep_Tool::Curve(seam, a, z);
                if (c3.IsNull()) return qym_ok();
                std::vector<double> at_t;
                for (int j = 0; j <= QYM_SEAM_CHECKS; ++j) at_t.push_back(a + (z - a) * j / QYM_SEAM_CHECKS);
                if (!held(seam, c3, there, on, at_t)) return qym_ok();
                TopoDS_Wire w;
                b_.MakeWire(w);
                if (!lay_edges(loops[0], gp_Vec2d(0.0, 0.0), w)) return qym_ok();
                b_.Add(w, seam);
                if (!lay_edges(loops[1], shift, w)) return qym_ok();
                b_.Add(w, TopoDS::Edge(seam.Reversed()));
                w.Closed(true);
                b_.Add(face, out ? w : TopoDS::Wire(w.Reversed()));
            }
            // the face holds the point amid its region, brought to the face's own turn
            double u0 = 0.0, u1 = 0.0, v0 = 0.0, v1 = 0.0;
            BRepTools::UVBounds(face, u0, u1, v0, v1);
            const gp_Pnt2d amid = turned_to(uv_of(qym_pnt(f.inside)), gp_Pnt2d(0.5 * (u0 + u1), 0.5 * (v0 + v1)));
            BRepClass_FaceClassifier inside(face, amid, QYM_HOLD_STEPS * step());
            laid = inside.State() != TopAbs_OUT;
            return qym_ok();
        });
        return qym_is_ok(tried) && laid;
    }

    /// What a loop is cut at: the loop as laid, the turn its walk is to start at, and the period of the turn.
    struct CutAsk {
        const QymLaidLoop& loop;
        double zero;
        double period;
        const GeomAdaptor_Surface& surface;
    };

    /// The parameters of a point on a cylinder, a cone, a sphere or a torus.
    static gp_Pnt2d uv_on(const GeomAdaptor_Surface& ad, const gp_Pnt& p) {
        double u = 0.0, v = 0.0;
        switch (ad.GetType()) {
            case GeomAbs_Cylinder: ElSLib::Parameters(ad.Cylinder(), p, u, v); break;
            case GeomAbs_Cone: ElSLib::Parameters(ad.Cone(), p, u, v); break;
            case GeomAbs_Sphere: ElSLib::Parameters(ad.Sphere(), p, u, v); break;
            default: ElSLib::Parameters(ad.Torus(), p, u, v); break;
        }
        return gp_Pnt2d(u, v);
    }

    /// THE WALK OF A LOOP STARTED AT A CORNER AT THE TURN `ask.zero`: where the loop crosses that turn amid one of its
    /// edges, the edge is cut there by a new corner ([`QymCut`], kept with the face that asks it), and `walk` starts
    /// with the piece after that corner and ends with the piece before it; where a corner of the loop stands at that
    /// turn already (within a step of it), the walk is started there with nothing cut. False, and `walk` as it was,
    /// where the loop starts at that turn already, no crossing is found, the edge is a polyline (its pieces stand on
    /// the mesh's own corners), or the edge was cut by another band.
    bool cut_at_turn(const CutAsk& ask, std::vector<QymWalkStep>& walk) {
        const QymLaidLoop& loop = ask.loop;
        const gp_Pnt there = ask.surface.Value(ask.zero, loop.start.Y());
        if (there.Distance(BRep_Tool::Pnt(loop.first)) <= step()) return false;
        if (loop.edges.size() != walk.size()) return false;
        for (size_t k = 0; k < loop.edges.size(); ++k) {
            const QymLaid& one = loop.edges[k];
            for (size_t i = 0; i + 1 < one.uv.size(); ++i) {
                const double lo = std::min(one.uv[i].X(), one.uv[i + 1].X());
                const double hi = std::max(one.uv[i].X(), one.uv[i + 1].X());
                const double at = ask.zero + ask.period * std::ceil((lo - ask.zero) / ask.period);
                if (at > hi) continue;
                return cut_edge(CutEdge{walk, k, one, i, at, ask.period, ask.surface});
            }
        }
        return false;
    }

    /// Where an edge of a walk is cut: the walk, the place of the edge in it, the edge as laid, the piece of its
    /// samples the turn `at` falls in.
    struct CutEdge {
        std::vector<QymWalkStep>& walk;
        size_t step;
        const QymLaid& one;
        size_t sample;
        double at;
        double period;
        const GeomAdaptor_Surface& surface;
    };

    /// The edge of `cut.walk` at `cut.step` cut where its curve reaches the turn `cut.at`, found by halving between
    /// the two samples around it; the walk turned to start at the new corner.
    bool cut_edge(const CutEdge& cut) {
        const double period = cut.period;
        const QymWalkStep at_step = cut.walk[cut.step];
        if (!at_step.piece.IsNull() || polyline(at_step.use)) return false;
        const TopoDS_Edge whole = TopoDS::Edge(edge_of(at_step.use).Oriented(TopAbs_FORWARD));
        for (const QymCut& done : cuts_)
            if (done.whole.IsSame(whole)) return false;
        double a = 0.0, z = 0.0;
        const occ::handle<Geom_Curve> c = BRep_Tool::Curve(whole, a, z);
        if (c.IsNull()) return false;
        const QymLaid& one = cut.one;
        // the turn of the curve at `t`, brought next to the sample it starts from
        const gp_Pnt2d near = one.uv[cut.sample];
        const auto turn_at = [&](double t) {
            const gp_Pnt2d q = uv_on(cut.surface, c->Value(t));
            return q.X() + period * std::round((near.X() - q.X()) / period);
        };
        double lo = one.t[cut.sample], hi = one.t[cut.sample + 1];
        const bool rising = turn_at(hi) > turn_at(lo);
        for (int h = 0; h < QYM_CUT_HALVINGS; ++h) {
            const double mid = 0.5 * (lo + hi);
            if ((turn_at(mid) < cut.at) == rising)
                lo = mid;
            else
                hi = mid;
        }
        const double t = 0.5 * (lo + hi);
        // a corner of the edge within a step of the turn is the corner the walk starts at: walked along, the start of
        // the edge starts its own step and its end the next; walked back, the other way round
        const bool along = at_step.use.way == QymRunWay::Along;
        const size_t n = cut.walk.size();
        const auto start_at = [&](size_t from) {
            std::vector<QymWalkStep> turned;
            for (size_t j = 0; j < n; ++j) turned.push_back(cut.walk[(from + j) % n]);
            cut.walk = std::move(turned);
            return true;
        };
        if (c->Value(t).Distance(c->Value(a)) <= step()) return start_at(along ? cut.step : cut.step + 1);
        if (c->Value(t).Distance(c->Value(z)) <= step()) return start_at(along ? cut.step + 1 : cut.step);
        TopoDS_Vertex first, last, corner;
        TopExp::Vertices(whole, first, last);
        b_.MakeVertex(corner, c->Value(t), BRep_Tool::Tolerance(whole));
        BRepBuilderAPI_MakeEdge before(c, first, corner, a, t);
        BRepBuilderAPI_MakeEdge after(c, corner, last, t, z);
        if (!before.IsDone() || !after.IsDone()) return false;
        const QymCut made{whole, held_at(before.Edge(), a, t), held_at(after.Edge(), t, z), corner};
        // walked along, the walk starts with the piece after the corner; walked back, with the piece before it
        std::vector<QymWalkStep> turned;
        turned.push_back(QymWalkStep{at_step.use, along ? made.second : made.first});
        for (size_t j = 1; j < cut.walk.size(); ++j) turned.push_back(cut.walk[(cut.step + j) % cut.walk.size()]);
        turned.push_back(QymWalkStep{at_step.use, along ? made.first : made.second});
        cut.walk = std::move(turned);
        pending_.push_back(made);
        return true;
    }

    /// `piece` run over `lo`..`hi` of its curve, its ends at those parameters as the range gives them: the edge maker
    /// brings the range of a piece of a periodic curve into the curve's first period, and the curve the whole edge
    /// already has on a face laid before the cut runs over the whole edge's own range. Measured on a washer chamfered
    /// at a rim, meshed at a sag of 0.01: the circle shared by the cone and the cylinder runs over 4.71..11.00, its
    /// second piece comes out over 2.51..4.71 instead of 8.80..11.00, off the curve the cone holds it by, and BRepCheck
    /// refuses the cone's face (InvalidRange).
    TopoDS_Edge held_at(const TopoDS_Edge& piece, double lo, double hi) {
        double f = 0.0, l = 0.0;
        BRep_Tool::Range(piece, f, l);
        if (std::abs(f - lo) <= Precision::PConfusion() && std::abs(l - hi) <= Precision::PConfusion()) return piece;
        b_.Range(piece, lo, hi);
        return piece;
    }

    /// `face` with the edge `cut` cut put on its two pieces where it holds it whole, each piece given the curve the
    /// whole edge has on the face: what every other face on that edge is turned into once the band that cut it
    /// stands. `face` itself where it does not hold the edge.
    TopoDS_Face cut_into(const TopoDS_Face& face, const QymCut& cut) {
        bool holds = false;
        for (TopExp_Explorer ex(face, TopAbs_EDGE); ex.More() && !holds; ex.Next())
            holds = ex.Current().IsSame(cut.whole);
        if (!holds) return face;
        double pa = 0.0, pz = 0.0;
        const occ::handle<Geom2d_Curve> pc = BRep_Tool::CurveOnSurface(cut.whole, face, pa, pz);
        const double tol = BRep_Tool::Tolerance(cut.whole);
        // built facing forward, every wire forward, and each put in with the orientation it was stored with: the
        // builder turns what it adds into a shape facing back, so a face and a wire facing opposite ways would turn
        // every edge of the wire over
        const TopoDS_Face ahead = TopoDS::Face(face.Oriented(TopAbs_FORWARD));
        TopoDS_Face into = TopoDS::Face(ahead.EmptyCopied());
        for (const TopoDS_Edge& piece : {cut.first, cut.second}) {
            if (!pc.IsNull()) b_.UpdateEdge(piece, pc, into, tol);
            b_.UpdateEdge(piece, tol);
        }
        for (TopoDS_Iterator wi(ahead, false, false); wi.More(); wi.Next()) {
            if (wi.Value().ShapeType() != TopAbs_WIRE) {
                b_.Add(into, wi.Value());
                continue;
            }
            const TopoDS_Shape stored = wi.Value().Oriented(TopAbs_FORWARD);
            TopoDS_Wire w = TopoDS::Wire(stored.EmptyCopied());
            for (TopoDS_Iterator ei(stored, false, false); ei.More(); ei.Next()) {
                const TopoDS_Shape& e = ei.Value();
                if (!e.IsSame(cut.whole)) {
                    b_.Add(w, e);
                } else if (e.Orientation() == TopAbs_REVERSED) {
                    b_.Add(w, cut.second.Reversed());
                    b_.Add(w, cut.first.Reversed());
                } else {
                    b_.Add(w, cut.first);
                    b_.Add(w, cut.second);
                }
            }
            w.Closed(wi.Value().Closed());
            b_.Add(into, w.Oriented(wi.Value().Orientation()));
        }
        return TopoDS::Face(into.Oriented(face.Orientation()));
    }

    /// A FACE OF A CYLINDER, A CONE, A SPHERE OR A TORUS IS LAID ON ITS EDGES BY ITS SURFACE'S OWN PARAMETERS,
    /// unwrapped along each loop: its edges stay the edges its neighbours hold. Mended by ShapeFix instead, such faces
    /// came out with copies of their edges - measured on a smooth handle, 33 sides no second face held, 18 of them
    /// still free after sewing. THE CURVES A FAILED TRY LAID ON THE EDGES ARE TAKEN OFF AGAIN: they are kept by the
    /// surface, and the mending that builds the face next on the same surface took them for its own.
    TopoDS_Face on_primitive(const QymRecSurfaceFace& f, const occ::handle<Geom_Surface> & surf) {
        std::vector<TopoDS_Edge> touched;
        TopoDS_Face face;
        if (laid_on_primitive(f, surf, touched, face)) return face;
        if (!face.IsNull())
            for (const TopoDS_Edge& edge : touched)
                b_.UpdateEdge(edge, occ::handle<Geom2d_Curve>(), face, BRep_Tool::Tolerance(edge));
        return TopoDS_Face();
    }

    /// A FREE FORM FILLS ITS BORDER, running through the points amid it; one border only - a hole in such a face is
    /// left to the mesh. Turned to face out: its normal at the point amid it against the mean normal of its region.
    TopoDS_Face free_form(const QymRecSurfaceFace& f) {
        const QymFreeFace& free = f.surface.free_form;
        if (f.loops.len != 1 || !qym_slice_ok(free.samples)) return TopoDS_Face();
        BRepOffsetAPI_MakeFilling fill(3, 15, 2, false, QYM_FILL_TOL_2D, QYM_HOLD_STEPS * step(),
                                       QYM_FILL_TOL_ANGLE, QYM_FILL_TOL_CURVATURE, 8, 9);
        for (const QymEdgeUse& u : qym_items(f.loops.ptr[0].uses)) {
            if (edge_of(u).IsNull()) return TopoDS_Face();
            fill.Add(edge_of(u), GeomAbs_C0);
        }
        for (const QymPoint3& p : qym_items(free.samples)) fill.Add(qym_pnt(p));
        const QymStatus filled = qym_guarded("recognised/fill", [&]() -> QymStatus {
            fill.Build();
            return qym_ok();
        });
        if (!qym_is_ok(filled) || !fill.IsDone()) return TopoDS_Face();
        TopExp_Explorer first(fill.Shape(), TopAbs_FACE);
        if (!first.More()) return TopoDS_Face();
        TopoDS_Face face = TopoDS::Face(first.Current());
        const BRepAdaptor_Surface on(face);
        GeomAPI_ProjectPointOnSurf onto(qym_pnt(f.inside), BRep_Tool::Surface(face));
        if (onto.IsDone() && onto.NbPoints() > 0) {
            double u = 0.0, v = 0.0;
            onto.LowerDistanceParameters(u, v);
            gp_Pnt at;
            gp_Vec du, dv;
            on.D1(u, v, at, du, dv);
            gp_Vec normal = du.Crossed(dv);
            if (face.Orientation() == TopAbs_REVERSED) normal.Reverse();
            if (normal.Dot(qym_vec(free.normal)) < 0.0) face.Reverse();
        }
        return face;
    }

    /// A FITTED WALL IS LAID ON ITS EDGES BY THE RULE IT WAS FITTED WITH, not by a search: every point of its region
    /// sits on the surface at the coordinates the region was laid flat to, so each edge's curve on the surface is those
    /// coordinates of the edge's own points, at the edge's own parameters. The search the mending of a face makes found
    /// them on the far side of the surface where it runs on past the region: measured on a smooth handle, faces took 5
    /// to 20 % more or less than their regions, and 70 of 120 walls went back to the mesh.
    TopoDS_Face fitted_wall(const QymRecSurfaceFace& f, const occ::handle<Geom_Surface> & surf) {
        const QymSplineFrame& fr = f.surface.spline.frame;
        if (!(std::abs(fr.u.length) > 0.0) || !(std::abs(fr.v.length) > 0.0)) return TopoDS_Face();
        const gp_XYZ e1(fr.first.x, fr.first.y, fr.first.z);
        const gp_XYZ e2(fr.second.x, fr.second.y, fr.second.z);
        const auto flat = [&](const gp_Pnt& p3) {
            return gp_Pnt2d((p3.XYZ().Dot(e1) - fr.u.start) / fr.u.length,
                            (p3.XYZ().Dot(e2) - fr.v.start) / fr.v.length);
        };
        TopoDS_Face face;
        bool whole = false;
        const QymStatus tried = qym_guarded("recognised/wall", [&]() -> QymStatus {
            b_.MakeFace(face, surf, step());
            for (const QymRecLoop& l : qym_items(f.loops)) {
                TopoDS_Wire w;
                b_.MakeWire(w);
                for (const QymEdgeUse& u : qym_items(l.uses)) {
                    const TopoDS_Edge& edge = edge_of(u);
                    if (edge.IsNull()) return qym_ok();
                    double a = 0.0, z = 0.0;
                    const occ::handle<Geom_Curve> c = BRep_Tool::Curve(edge, a, z);
                    if (c.IsNull() || z <= a) return qym_ok();
                    occ::handle<Geom2d_Curve> on;
                    std::vector<double> at_t;
                    const occ::handle<Geom_BSplineCurve> broken = occ::down_cast<Geom_BSplineCurve>(c);
                    if (polyline(u) && !broken.IsNull() && broken->Degree() == 1) {
                        // A POLYLINE LIES ON THE WALL AS A POLYLINE: the wall was laid flat by a linear map, so the
                        // image of each straight piece is straight, at the same knots. A cubic through samples of it
                        // swung off between the corners, past the edge's tolerance: measured on a vaulted box, 8 edges
                        // of two walls.
                        NCollection_Array1<gp_Pnt2d> poles2(1, broken->NbPoles());
                        for (int j = 1; j <= broken->NbPoles(); ++j) poles2.SetValue(j, flat(broken->Pole(j)));
                        const NCollection_Array1<double>& knots2 = broken->Knots();
                        const NCollection_Array1<int>& mults2 = broken->Multiplicities();
                        on = new Geom2d_BSplineCurve(poles2, knots2, mults2, 1);
                        for (int j = 1; j <= knots2.Length(); ++j) {
                            if (j == knots2.Length()) {
                                at_t.push_back(knots2(j));
                                break;
                            }
                            const double len = knots2(j + 1) - knots2(j);
                            const int per = static_cast<int>(
                                std::clamp(std::ceil(len / QYM_WALL_CHECK), QYM_WALL_CHECK_LEAST, QYM_WALL_CHECK_MOST));
                            for (int q = 0; q < per; ++q) at_t.push_back(knots2(j) + len * q / per);
                        }
                    } else {
                        const int n =
                            static_cast<int>(std::clamp<size_t>(2 * points_of(u), QYM_LAY_LEAST, QYM_LAY_MOST));
                        occ::handle<NCollection_HArray1<gp_Pnt2d>> pts = new NCollection_HArray1<gp_Pnt2d>(1, n);
                        occ::handle<NCollection_HArray1<double>> prm = new NCollection_HArray1<double>(1, n);
                        for (int j = 0; j < n; ++j) {
                            const double t = a + (z - a) * j / (n - 1);
                            pts->SetValue(j + 1, flat(c->Value(t)));
                            prm->SetValue(j + 1, t);
                        }
                        Geom2dAPI_Interpolate lay(pts, prm, false, QYM_FIT_2D);
                        lay.Perform();
                        if (!lay.IsDone()) return qym_ok();
                        const occ::handle<Geom2d_BSplineCurve> fitted = lay.Curve();
                        on = fitted;
                        for (int j = 0; j <= 4 * n; ++j) at_t.push_back(a + (z - a) * j / (4 * n));
                    }
                    b_.UpdateEdge(edge, on, face, step());
                    if (!held(edge, c, on, surf, at_t)) return qym_ok();
                    b_.Add(w, u.way == QymRunWay::Along ? edge : TopoDS::Edge(edge.Reversed()));
                }
                w.Closed(true);
                b_.Add(face, w);
            }
            whole = true;
            return qym_ok();
        });
        if (!qym_is_ok(tried) || !whole || qym_crosses_itself(face)) return TopoDS_Face();
        if (f.facing != QymFacing::Out) face.Reverse();
        return face;
    }

    /// The face on a surface whose loops the mending lays on it (`ShapeFix_Face`), built the way `how` says.
    TopoDS_Face mended_once(const occ::handle<Geom_Surface> & surf, const std::vector<TopoDS_Wire>& wires,
                            QymFaceTry how) const {
        const auto turned = [&](const TopoDS_Wire& w) {
            return how.loops == QymLoopsTurned::Reversed ? TopoDS::Wire(w.Reversed()) : w;
        };
        BRepBuilderAPI_MakeFace mf(surf, turned(wires[0]), true);
        for (size_t i = 1; i < wires.size() && mf.IsDone(); ++i) mf.Add(turned(wires[i]));
        if (!mf.IsDone()) return TopoDS_Face();
        ShapeFix_Face fix(mf.Face());
        fix.SetPrecision(step());
        fix.FixOrientationMode() = how.decided == QymTurnDecided::ByMending ? 1 : 0;
        // not the mending of degenerate edges on a periodic surface: OCCT 7.9 falls over inside it - measured, SIGSEGV
        // in ShapeFix_Face::FixPeriodicDegenerated on a duck of 2 091 regions, 43 of them spheres
        fix.FixPeriodicDegeneratedMode() = 0;
        fix.Perform();
        return fix.Face();
    }

    /// Whether a face holds the point amid its region; the projection's angle may stand a whole turn off the face's own
    /// range, brought into it, or the point of the right piece reads as out and the wrong piece is kept.
    bool holds(const TopoDS_Face& face, const occ::handle<Geom_Surface>& surf, GeomAPI_ProjectPointOnSurf& onto) const {
        if (face.IsNull()) return false;
        if (!onto.IsDone() || onto.NbPoints() == 0) return true;
        double u = 0.0, v = 0.0;
        onto.LowerDistanceParameters(u, v);
        double u0 = 0.0, u1 = 0.0, v0 = 0.0, v1 = 0.0;
        BRepTools::UVBounds(face, u0, u1, v0, v1);
        const auto into = [](double x, double lo, double period) {
            const double y = lo + std::fmod(x - lo, period);
            return y < lo ? y + period : y;
        };
        if (surf->IsUPeriodic()) u = into(u, u0, surf->UPeriod());
        if (surf->IsVPeriodic()) v = into(v, v0, surf->VPeriod());
        BRepClass_FaceClassifier inside(face, gp_Pnt2d(u, v), QYM_HOLD_STEPS * step());
        return inside.State() != TopAbs_OUT;
    }

    /// A LOOP ON A CLOSED SURFACE BOUNDS TWO PIECES OF IT, and the mending keeps the one the loop's turn in the
    /// surface's parameters points to - where a pole or the seam folds those parameters, it keeps the other. Measured
    /// on the bar rounded by 2 mm: every corner's sphere came back as the rest of the sphere, 43.66 mm^2 of its 50.27
    /// instead of 6.24, and the bar 268 mm^3 short. So the face has to hold the point amid its region; it is built
    /// again without the mending deciding the turn, then on its loops turned round, until it does.
    TopoDS_Face mended(const QymRecSurfaceFace& f, const occ::handle<Geom_Surface> & surf) {
        const bool out = f.facing == QymFacing::Out;
        std::vector<TopoDS_Wire> wires;
        for (const QymRecLoop& l : qym_items(f.loops)) {
            BRepBuilderAPI_MakeWire mw;
            for (const QymEdgeUse& u : qym_items(l.uses)) {
                if (edge_of(u).IsNull()) return TopoDS_Face();
                mw.Add(u.way == QymRunWay::Along ? edge_of(u) : TopoDS::Edge(edge_of(u).Reversed()));
                if (!mw.IsDone()) return TopoDS_Face();
            }
            wires.push_back(out ? mw.Wire() : TopoDS::Wire(mw.Wire().Reversed()));
        }
        if (wires.empty()) return TopoDS_Face();
        GeomAPI_ProjectPointOnSurf onto(qym_pnt(f.inside), surf);
        const QymFaceTry tries[] = {{QymTurnDecided::ByMending, QymLoopsTurned::AsGiven},
                                    {QymTurnDecided::AsLaid, QymLoopsTurned::AsGiven},
                                    {QymTurnDecided::AsLaid, QymLoopsTurned::Reversed}};
        TopoDS_Face face;
        for (const QymFaceTry& how : tries) {
            const TopoDS_Face tried = mended_once(surf, wires, how);
            if (face.IsNull()) face = tried;
            if (holds(tried, surf, onto)) {
                face = tried;
                break;
            }
        }
        // A LOOP THAT CROSSES ITSELF ON ITS FACE MAKES NO FACE: the face's region goes back to the mesh in the rounds
        // of the recognition, instead of the body it would go into being refused at the end - measured on a smooth
        // handle, 20 faces (17 of them strips of cylinders) with such loops
        if (face.IsNull() || qym_crosses_itself(face)) return TopoDS_Face();
        if (!out) face.Reverse();
        return face;
    }

    /// THE FACE OF ONE SURFACE FACE, every face ending looking out of the body: a face whose surface faces inwards is
    /// built on its wires turned round and then turned over.
    TopoDS_Face face_of(const QymRecSurfaceFace& f) {
        if (f.surface.tag == QymRecSurfaceTag::Free) return free_form(f);
        const occ::handle<Geom_Surface> surf = qym_recognised_surface(f.surface, qym_pnt(f.inside));
        if (surf.IsNull()) return TopoDS_Face();
        if (f.surface.tag == QymRecSurfaceTag::Spline) return fitted_wall(f, surf);
        if (f.loops.len == 0) {
            // A FACE WITH NO LOOP is its whole surface: a sphere or a torus that is the body by itself
            BRepBuilderAPI_MakeFace whole(surf, Precision::Confusion());
            if (!whole.IsDone()) return TopoDS_Face();
            TopoDS_Face face = whole.Face();
            if (f.facing != QymFacing::Out) face.Reverse();
            return face;
        }
        TopoDS_Face laid = on_primitive(f, surf);
        if (!laid.IsNull()) {
            if (qym_crosses_itself(laid)) return TopoDS_Face();
            if (f.facing != QymFacing::Out) laid.Reverse();
            // the edge the band cut is put on its pieces in every other face once all faces stand
            cuts_.insert(cuts_.end(), pending_.begin(), pending_.end());
            pending_.clear();
            return laid;
        }
        return mended(f, surf);
    }
};

}  // namespace

void qym_recognised_faces(const QymRecognisedAsk& ask, QymRecognisedFaces& built) {
    QymFaceBuilder builder(ask, built);
    builder.build();
}
