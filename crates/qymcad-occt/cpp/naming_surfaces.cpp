// ROUND FACES OF ONE SURFACE LAID ON ONE before faces are merged (`qym_round_faces_laid`). The merging of faces joins
// two neighbours on one round surface only when they lie on one surface object and their lines run on across the edge
// between them; three ways a result left them apart, each measured on a row of the cross matrix:
// - the two lie on two objects of one cylinder, one of them with its frame turned the other way (the bore of a
//   revolved ring and the bore its face pushed out added: the cylinder of the revolution has its axis down and its
//   frame left-handed, the pushed one up and right-handed) - left as two faces on one cylinder;
// - the two lie on one object, their lines a period apart across the edge between them (a recognised cylinder cut by
//   its copy: one piece at u 1.263..3.341, the next at -2.942..-1.163, the edge between with two traces) - left apart;
// - the merging itself lays a face crossing the start of the period on a trimmed piece of the surface (a quarter cut
//   out of a ball beside its seam: u 3.142..7.854 on a trimmed ball), and a blend on that face took 392.245137 mm^3 of
//   the body where the same blend of the same face laid from 0 takes 392.234354 (every edge rounded R0.3).
// Each group of such faces is laid on one copy of the surface with a right-handed frame, turned about its axis so the
// lines of the group start at 0, every face's lines moved by the map between the two parametrizations of the surface
// and by whole periods so they run on across the edges between the faces.

#include "naming.hpp"

#include <BRepCheck_Analyzer.hxx>
#include <BRepLib.hxx>
#include <BRepTools.hxx>
#include <BRepTools_Modification.hxx>
#include <BRepTools_Modifier.hxx>
#include <BRepTools_ReShape.hxx>
#include <BRep_Builder.hxx>
#include <BRep_Tool.hxx>
#include <ElSLib.hxx>
#include <Geom2d_Curve.hxx>
#include <Geom_ConicalSurface.hxx>
#include <Geom_CylindricalSurface.hxx>
#include <Geom_ElementarySurface.hxx>
#include <Geom_RectangularTrimmedSurface.hxx>
#include <Geom_SphericalSurface.hxx>
#include <Geom_ToroidalSurface.hxx>
#include <ShapeFix_Face.hxx>
#include <TopExp.hxx>
#include <TopTools_IndexedDataMapOfShapeListOfShape.hxx>
#include <TopTools_IndexedMapOfShape.hxx>
#include <TopoDS_Wire.hxx>
#include <gp_Trsf2d.hxx>
#include <gp_Vec2d.hxx>

#include <algorithm>
#include <cmath>
#include <vector>

namespace {

/// A whole turn, radians: the period of every round surface.
constexpr double FULL_TURN = 6.28318530717958647692;
/// How far a point of a face laid on the shared surface may stand from where it stood, mm: two objects of one surface
/// give one point to 1e-12 on the bodies measured; anything farther is another surface, and its face is left alone.
constexpr double SAME_POINT = 1e-7;
/// The step along each parameter the map between two parametrizations is read over, radians or mm: the map is exact
/// at any step, so the step only keeps the points read apart.
constexpr double STEP = 0.1;
/// How far a step read on the other parametrization may differ from the step taken: the map moves each parameter by
/// one or by minus one, and the parameters of a point are found to 1e-15.
constexpr double STEP_SLACK = 1e-7;
/// How far the lines of two faces may stand apart at an edge between them and still run on across it, in parameters.
constexpr double LINES_MEET = 1e-7;

/// The round surface a face lies on, a trimmed piece taken whole: null for any other face, and for a face placed by a
/// location.
Handle(Geom_ElementarySurface) round_of(const TopoDS_Face& f, bool& trimmed) {
    TopLoc_Location at;
    Handle(Geom_Surface) s = BRep_Tool::Surface(f, at);
    trimmed = false;
    if (s.IsNull() || !at.IsIdentity()) return nullptr;
    if (auto t = Handle(Geom_RectangularTrimmedSurface)::DownCast(s)) {
        s = t->BasisSurface();
        trimmed = true;
    }
    if (s->IsKind(STANDARD_TYPE(Geom_CylindricalSurface)) || s->IsKind(STANDARD_TYPE(Geom_ConicalSurface)) ||
        s->IsKind(STANDARD_TYPE(Geom_SphericalSurface)) || s->IsKind(STANDARD_TYPE(Geom_ToroidalSurface)))
        return Handle(Geom_ElementarySurface)::DownCast(s);
    return nullptr;
}

/// The parameters of `p` on the round surface `s`.
gp_Pnt2d params_on(const Handle(Geom_ElementarySurface)& s, const gp_Pnt& p) {
    double u = 0.0;
    double v = 0.0;
    if (auto c = Handle(Geom_CylindricalSurface)::DownCast(s)) ElSLib::Parameters(c->Cylinder(), p, u, v);
    if (auto c = Handle(Geom_ConicalSurface)::DownCast(s)) ElSLib::Parameters(c->Cone(), p, u, v);
    if (auto c = Handle(Geom_SphericalSurface)::DownCast(s)) ElSLib::Parameters(c->Sphere(), p, u, v);
    if (auto c = Handle(Geom_ToroidalSurface)::DownCast(s)) ElSLib::Parameters(c->Torus(), p, u, v);
    return gp_Pnt2d(u, v);
}

/// THE MAP between two parametrizations of one round surface: u -> su u + cu, v -> sv v + cv, each of `su`, `sv` one or
/// minus one.
struct UvMap {
    double su;
    double cu;
    double sv;
    double cv;
};

gp_Pnt2d mapped(const UvMap& m, const gp_Pnt2d& p) { return gp_Pnt2d(m.su * p.X() + m.cu, m.sv * p.Y() + m.cv); }

/// A difference of parameters within half a period of zero where the parameter is periodic.
double wrapped(double d, bool periodic) { return periodic ? std::remainder(d, FULL_TURN) : d; }

/// The map from the parameters of `from` to those of `to` over the face `f`, read at the middle of the face and checked
/// at its corners; false where the two are not one surface.
bool map_between(const Handle(Geom_ElementarySurface)& from, const Handle(Geom_ElementarySurface)& to,
                 const TopoDS_Face& f, UvMap& m) {
    if (from->DynamicType() != to->DynamicType()) return false;
    double u0 = 0.0;
    double u1 = 0.0;
    double v0 = 0.0;
    double v1 = 0.0;
    BRepTools::UVBounds(f, u0, u1, v0, v1);
    const double um = 0.5 * (u0 + u1);
    const double vm = 0.5 * (v0 + v1);
    // the step along v toward zero: a ball's v ends at its poles
    const double hv = vm > 0.0 ? -STEP : STEP;
    const gp_Pnt2d a = params_on(to, from->Value(um, vm));
    const gp_Pnt2d b = params_on(to, from->Value(um + STEP, vm));
    const gp_Pnt2d c = params_on(to, from->Value(um, vm + hv));
    const bool pu = to->IsUPeriodic();
    const bool pv = to->IsVPeriodic();
    const double du = wrapped(b.X() - a.X(), pu);
    const double dv = wrapped(c.Y() - a.Y(), pv);
    if (std::abs(std::abs(du) - STEP) > STEP_SLACK || std::abs(wrapped(b.Y() - a.Y(), pv)) > STEP_SLACK ||
        std::abs(wrapped(c.X() - a.X(), pu)) > STEP_SLACK || std::abs(std::abs(dv) - STEP) > STEP_SLACK)
        return false;
    m.su = du > 0.0 ? 1.0 : -1.0;
    m.sv = (dv > 0.0) == (hv > 0.0) ? 1.0 : -1.0;
    m.cu = a.X() - m.su * um;
    m.cv = a.Y() - m.sv * vm;
    for (const double u : {u0, um, u1})
        for (const double v : {v0, vm, v1}) {
            const gp_Pnt2d there = mapped(m, gp_Pnt2d(u, v));
            if (from->Value(u, v).Distance(to->Value(there.X(), there.Y())) > SAME_POINT) return false;
        }
    return true;
}

/// A round face and how it is laid.
struct Member {
    TopoDS_Face face;
    Handle(Geom_ElementarySurface) surface;
    bool trimmed;
    size_t group;
    UvMap map;
    bool placed;
};

/// An edge between two round faces of one group, and the two.
struct Between {
    TopoDS_Edge edge;
    size_t a;
    size_t b;
};

/// The point of the lines of `edge` on `face` at the middle of its range, as the face runs along it.
gp_Pnt2d middle_on(const TopoDS_Edge& edge, const TopoDS_Face& face) {
    TopoDS_Edge as_in = edge;
    for (TopExp_Explorer ex(face, TopAbs_EDGE); ex.More(); ex.Next())
        if (ex.Current().IsSame(edge)) {
            as_in = TopoDS::Edge(ex.Current());
            break;
        }
    double a = 0.0;
    double b = 0.0;
    const Handle(Geom2d_Curve) c = BRep_Tool::CurveOnSurface(as_in, face, a, b);
    return c.IsNull() ? gp_Pnt2d(0.0, 0.0) : c->Value(0.5 * (a + b));
}

/// The lines of `edge` as `face` sees it, moved by `m`; null where the face has none.
Handle(Geom2d_Curve) laid_curve(const TopoDS_Edge& edge, const TopoDS_Face& face, const UvMap& m) {
    Standard_Real a = 0.0;
    Standard_Real b = 0.0;
    const Handle(Geom2d_Curve) old = BRep_Tool::CurveOnSurface(edge, face, a, b);
    if (old.IsNull()) return old;
    gp_Trsf2d turn;
    if (m.su < 0.0 && m.sv < 0.0)
        turn.SetMirror(gp::Origin2d());
    else if (m.su < 0.0)
        turn.SetMirror(gp::OY2d());
    else if (m.sv < 0.0)
        turn.SetMirror(gp::OX2d());
    Handle(Geom2d_Curve) c = Handle(Geom2d_Curve)::DownCast(old->Transformed(turn));
    c->Translate(gp_Vec2d(m.cu, m.cv));
    return c;
}

/// `edge` as `face` runs along it.
TopoDS_Edge as_in(const TopoDS_Edge& edge, const TopoDS_Face& face) {
    for (TopExp_Explorer ex(face, TopAbs_EDGE); ex.More(); ex.Next())
        if (ex.Current().IsSame(edge)) return TopoDS::Edge(ex.Current());
    return edge;
}

size_t root(std::vector<size_t>& up, size_t i) {
    while (up[i] != i) i = up[i] = up[up[i]];
    return i;
}

/// THE LAYING: each face of a group on the group's surface, its lines moved by its map; a map that turns the surface
/// over turns its wires and the face.
class Laying : public BRepTools_Modification {
public:
    struct Laid {
        Handle(Geom_Surface) surface;
        UvMap map;
    };
    std::vector<Laid> laid;
    QymPlaces face_to;

    Standard_Boolean NewSurface(const TopoDS_Face& F, Handle(Geom_Surface) & S, TopLoc_Location& L, Standard_Real& Tol,
                                Standard_Boolean& RevWires, Standard_Boolean& RevFace) override {
        const uint32_t* at = face_to.Seek(F);
        if (at == nullptr) return Standard_False;
        const Laid& l = laid[*at];
        S = l.surface;
        L = TopLoc_Location();
        Tol = BRep_Tool::Tolerance(F);
        const bool over = l.map.su * l.map.sv < 0.0;
        RevWires = over ? Standard_True : Standard_False;
        RevFace = over ? Standard_True : Standard_False;
        return Standard_True;
    }
    Standard_Boolean NewCurve(const TopoDS_Edge&, Handle(Geom_Curve) &, TopLoc_Location&, Standard_Real&) override {
        return Standard_False;
    }
    Standard_Boolean NewPoint(const TopoDS_Vertex&, gp_Pnt&, Standard_Real&) override { return Standard_False; }
    Standard_Boolean NewCurve2d(const TopoDS_Edge& E, const TopoDS_Face& F, const TopoDS_Edge&, const TopoDS_Face&,
                                Handle(Geom2d_Curve) & C, Standard_Real& Tol) override {
        const uint32_t* at = face_to.Seek(F);
        if (at == nullptr) return Standard_False;
        C = laid_curve(E, F, laid[*at].map);
        if (C.IsNull()) return Standard_False;
        Tol = BRep_Tool::Tolerance(E);
        return Standard_True;
    }
    Standard_Boolean NewParameter(const TopoDS_Vertex&, const TopoDS_Edge&, Standard_Real&, Standard_Real&) override {
        return Standard_False;
    }
    GeomAbs_Shape Continuity(const TopoDS_Edge& E, const TopoDS_Face& F1, const TopoDS_Face& F2, const TopoDS_Edge&,
                             const TopoDS_Face&, const TopoDS_Face&) override {
        return BRep_Tool::Continuity(E, F1, F2);
    }
};

/// A history that changed nothing.
struct Unchanged : QymHistory {
    const TopTools_ListOfShape& Modified(const TopoDS_Shape&) override { return none; }
    const TopTools_ListOfShape& Generated(const TopoDS_Shape&) override { return none; }
    bool Removed(const TopoDS_Shape&) override { return false; }
    TopTools_ListOfShape none;
};

/// Whether a group needs laying: a face on a trimmed piece, two surface objects, or an edge between two of its faces
/// with two traces on their one surface.
bool needs_laying(const std::vector<Member>& members, const std::vector<size_t>& group,
                  const std::vector<Between>& between) {
    for (const size_t i : group)
        if (members[i].trimmed || members[i].surface != members[group.front()].surface) return true;
    for (const Between& e : between)
        if (members[e.a].group == members[group.front()].group &&
            BRep_Tool::IsClosed(e.edge, members[e.a].face) && !BRepTools::IsReallyClosed(e.edge, members[e.a].face))
            return true;
    return false;
}

/// THE GROUP LAID OUT: one right-handed copy of its first surface, each face's map onto it, the faces placed across
/// the edges between them by whole periods, the copy turned so the lines start at 0. An edge of two faces of the group
/// whose lines stand whole periods apart is where the group goes round and meets itself: it is told in `closing`, to
/// carry both lines as a seam does. False where a face is not on that surface or two lines meet otherwise.
bool lay_out(std::vector<Member>& members, const std::vector<size_t>& group, const std::vector<Between>& between,
             const std::vector<Between>& touching, Handle(Geom_ElementarySurface)& surface,
             std::vector<Between>& closing) {
    surface = Handle(Geom_ElementarySurface)::DownCast(members[group.front()].surface->Copy());
    gp_Ax3 frame = surface->Position();
    if (!frame.Direct()) {
        frame.YReverse();
        surface->SetPosition(frame);
    }
    for (const size_t i : group)
        if (!map_between(members[i].surface, surface, members[i].face, members[i].map)) return false;
    const bool pu = surface->IsUPeriodic();
    const bool pv = surface->IsVPeriodic();
    members[group.front()].placed = true;
    for (bool more = true; more;) {
        more = false;
        for (const Between& e : between) {
            Member& a = members[e.a];
            Member& b = members[e.b];
            if (a.group != members[group.front()].group || a.placed == b.placed) continue;
            Member& from = a.placed ? a : b;
            Member& to = a.placed ? b : a;
            const gp_Pnt2d p = mapped(from.map, middle_on(e.edge, from.face));
            const gp_Pnt2d q = mapped(to.map, middle_on(e.edge, to.face));
            if (pu) to.map.cu += FULL_TURN * std::round((p.X() - q.X()) / FULL_TURN);
            if (pv) to.map.cv += FULL_TURN * std::round((p.Y() - q.Y()) / FULL_TURN);
            to.placed = true;
            more = true;
        }
    }
    for (const Between& e : touching) {
        if (members[e.a].group != members[group.front()].group) continue;
        const gp_Pnt2d p = mapped(members[e.a].map, middle_on(e.edge, members[e.a].face));
        const gp_Pnt2d q = mapped(members[e.b].map, middle_on(e.edge, members[e.b].face));
        if (p.Distance(q) <= LINES_MEET) continue;
        const double turns_u = pu ? std::round((p.X() - q.X()) / FULL_TURN) : 0.0;
        const double turns_v = pv ? std::round((p.Y() - q.Y()) / FULL_TURN) : 0.0;
        if (p.Distance(q.Translated(gp_Vec2d(FULL_TURN * turns_u, FULL_TURN * turns_v))) > LINES_MEET) return false;
        closing.push_back(e);
    }
    // the lines of the group start at 0: the surface turned about its axis by where they start
    double lowest_u = 0.0;
    double lowest_v = 0.0;
    bool first = true;
    for (const size_t i : group) {
        double u0 = 0.0;
        double u1 = 0.0;
        double v0 = 0.0;
        double v1 = 0.0;
        BRepTools::UVBounds(members[i].face, u0, u1, v0, v1);
        const gp_Pnt2d a = mapped(members[i].map, gp_Pnt2d(u0, v0));
        const gp_Pnt2d b = mapped(members[i].map, gp_Pnt2d(u1, v1));
        lowest_u = first ? std::min(a.X(), b.X()) : std::min({lowest_u, a.X(), b.X()});
        lowest_v = first ? std::min(a.Y(), b.Y()) : std::min({lowest_v, a.Y(), b.Y()});
        first = false;
    }
    frame.Rotate(frame.Axis(), lowest_u);
    surface->SetPosition(frame);
    const double v_back = pv ? FULL_TURN * std::floor(lowest_v / FULL_TURN) : 0.0;
    for (const size_t i : group) {
        members[i].map.cu -= lowest_u;
        members[i].map.cv -= v_back;
    }
    return true;
}

/// An edge between two faces laid on one surface keeps two traces where it had two: one trace, where they are one line.
void one_trace(const TopoDS_Face& face) {
    BRep_Builder bb;
    for (TopExp_Explorer ex(face, TopAbs_EDGE); ex.More(); ex.Next()) {
        const TopoDS_Edge e = TopoDS::Edge(ex.Current());
        if (!BRep_Tool::IsClosed(e, face) || BRepTools::IsReallyClosed(e, face)) continue;
        double a = 0.0;
        double b = 0.0;
        const TopoDS_Edge ahead = TopoDS::Edge(e.Oriented(TopAbs_FORWARD));
        const TopoDS_Edge back = TopoDS::Edge(e.Oriented(TopAbs_REVERSED));
        const Handle(Geom2d_Curve) one = BRep_Tool::CurveOnSurface(ahead, face, a, b);
        const Handle(Geom2d_Curve) two = BRep_Tool::CurveOnSurface(back, face, a, b);
        if (one.IsNull() || two.IsNull()) continue;
        const double t = 0.5 * (a + b);
        if (one->Value(t).Distance(two->Value(t)) > LINES_MEET) continue;
        bb.UpdateEdge(e, ex.Current().Orientation() == TopAbs_FORWARD ? one : two, face, BRep_Tool::Tolerance(e));
    }
}

/// An edge as a face runs along it, and where its lines start and end on the face's surface.
struct Run {
    TopoDS_Edge edge;
    gp_Pnt2d from;
    gp_Pnt2d to;
};

/// The periods of a surface, zero along a parameter it does not come round along.
struct Periods {
    double u;
    double v;
};

/// Whether the lines of two runs meet at `a` and `b`: at one point, or - where `periods` are given - a whole number of
/// periods apart, where a face closed round both of its parameters steps from the end of one period to the start of the
/// next (a torus cut partway at its meridian: the edge along the meridian runs to v 6.623, the next edge starts at
/// 0.340).
bool lines_meet(const gp_Pnt2d& a, const gp_Pnt2d& b, const Periods& periods) {
    const auto apart = [](double d, double period) {
        if (period <= 0.0) return std::abs(d);
        return std::abs(d - period * std::round(d / period));
    };
    return std::hypot(apart(a.X() - b.X(), periods.u), apart(a.Y() - b.Y(), periods.v)) < LINES_MEET;
}

/// Whether a face joined is checked as it stands, or healed first: a face closed round both of its parameters steps a
/// period at a vertex of its seam, which only the healing of a wire lays on one run (`ShapeFix_Wire::FixShifted`).
enum class Joined { AsItStands, Healed };

/// THE FACES OF A GROUP THAT GOES ROUND JOINED INTO ONE, laid on one surface already: their edges as they run along
/// them, an edge two of them run along the opposite ways on one line dropped, and the rest chained into loops by where
/// their lines meet - an edge the group goes round through is run twice, on its two lines, as a seam is. Null where the
/// faces are not turned alike or the edges do not chain.
TopoDS_Face joined(const std::vector<TopoDS_Face>& faces, const Periods& periods, Joined check,
                   const Handle(ShapeBuild_ReShape)& context) {
    std::vector<Run> runs;
    for (const TopoDS_Face& face : faces) {
        if (face.Orientation() != faces.front().Orientation()) return TopoDS_Face();
        const TopoDS_Face ahead = TopoDS::Face(face.Oriented(TopAbs_FORWARD));
        for (TopExp_Explorer ex(ahead, TopAbs_EDGE); ex.More(); ex.Next()) {
            const TopoDS_Edge e = TopoDS::Edge(ex.Current());
            double a = 0.0;
            double b = 0.0;
            const Handle(Geom2d_Curve) c = BRep_Tool::CurveOnSurface(e, ahead, a, b);
            if (c.IsNull()) return TopoDS_Face();
            const bool along = e.Orientation() != TopAbs_REVERSED;
            runs.push_back(Run{e, c->Value(along ? a : b), c->Value(along ? b : a)});
        }
    }
    std::vector<bool> used(runs.size(), false);
    for (size_t i = 0; i < runs.size(); ++i)
        for (size_t j = i + 1; j < runs.size() && !used[i]; ++j)
            if (!used[j] && runs[i].edge.IsSame(runs[j].edge) && runs[i].from.Distance(runs[j].to) < LINES_MEET &&
                runs[i].to.Distance(runs[j].from) < LINES_MEET)
                used[i] = used[j] = true;
    BRep_Builder bb;
    TopoDS_Face face;
    TopLoc_Location at;
    bb.MakeFace(face, BRep_Tool::Surface(faces.front(), at), at, BRep_Tool::Tolerance(faces.front()));
    for (size_t start = 0; start < runs.size(); ++start) {
        if (used[start]) continue;
        TopoDS_Wire wire;
        bb.MakeWire(wire);
        size_t now = start;
        for (bool more = true; more;) {
            used[now] = true;
            bb.Add(wire, runs[now].edge);
            // the loop closed where it began, or a run starting where this one ends; only where neither is, the same
            // a whole number of periods off: a seam running a whole period would close a loop on itself
            const Periods none{0.0, 0.0};
            const bool periodic = periods.u > 0.0 || periods.v > 0.0;
            if (lines_meet(runs[now].to, runs[start].from, none)) break;
            more = false;
            for (size_t next = 0; next < runs.size() && !more; ++next)
                if (!used[next] && lines_meet(runs[next].from, runs[now].to, none)) {
                    now = next;
                    more = true;
                }
            if (!more && periodic && lines_meet(runs[now].to, runs[start].from, periods)) break;
            for (size_t next = 0; next < runs.size() && !more && periodic; ++next)
                if (!used[next] && lines_meet(runs[next].from, runs[now].to, periods)) {
                    now = next;
                    more = true;
                }
            if (!more) return TopoDS_Face();
        }
        wire.Closed(Standard_True);
        bb.Add(face, wire);
    }
    if (check == Joined::Healed) {
        // healed as one face: neither cut nor given a natural bound
        ShapeFix_Face fix(face);
        if (!context.IsNull()) fix.SetContext(context);
        fix.FixSplitFaceMode() = 0;
        fix.FixAddNaturalBoundMode() = 0;
        fix.Perform();
        const TopoDS_Shape healed = fix.Result();
        if (healed.IsNull() || healed.ShapeType() != TopAbs_FACE) return TopoDS_Face();
        face = TopoDS::Face(healed);
        BRepLib::SameParameter(face, BRep_Tool::Tolerance(faces.front()));
    }
    if (!BRepCheck_Analyzer(face).IsValid()) return TopoDS_Face();
    return face;
}

}  // namespace

TopoDS_Face qym_pieces_joined(const std::vector<TopoDS_Face>& pieces, const Handle(ShapeBuild_ReShape)& context) {
    if (pieces.empty()) return TopoDS_Face();
    for (const TopoDS_Face& piece : pieces) one_trace(piece);
    const Handle(Geom_Surface) surface = BRep_Tool::Surface(pieces.front());
    if (surface.IsNull()) return TopoDS_Face();
    return joined(pieces, Periods{surface->IsUPeriodic() ? surface->UPeriod() : 0.0,
                                  surface->IsVPeriodic() ? surface->VPeriod() : 0.0},
                  Joined::Healed, context);
}

void qym_round_faces_laid(const TopoDS_Shape& s, const QymLaidWork& work) {
    Unchanged unchanged;
    std::vector<Member> members;
    QymPlaces member_of;
    for (TopExp_Explorer ex(s, TopAbs_FACE); ex.More(); ex.Next()) {
        const TopoDS_Face f = TopoDS::Face(ex.Current());
        bool trimmed = false;
        const Handle(Geom_ElementarySurface) round = round_of(f, trimmed);
        if (round.IsNull() || member_of.IsBound(f)) continue;
        member_of.Bind(f, static_cast<uint32_t>(members.size()));
        members.push_back(Member{f, round, trimmed, members.size(), UvMap{1.0, 0.0, 1.0, 0.0}, false});
    }
    if (members.empty()) return work(s, unchanged);
    std::vector<size_t> up(members.size());
    for (size_t i = 0; i < up.size(); ++i) up[i] = i;
    std::vector<Between> between;
    TopTools_IndexedDataMapOfShapeListOfShape e2f;
    TopExp::MapShapesAndUniqueAncestors(s, TopAbs_EDGE, TopAbs_FACE, e2f);
    for (int i = 1; i <= e2f.Extent(); ++i) {
        const TopTools_ListOfShape& faces = e2f.FindFromIndex(i);
        if (faces.Extent() != 2) continue;
        const uint32_t* a = member_of.Seek(faces.First());
        const uint32_t* b = member_of.Seek(faces.Last());
        if (a == nullptr || b == nullptr) continue;
        UvMap probe{1.0, 0.0, 1.0, 0.0};
        if (!map_between(members[*b].surface, members[*a].surface, members[*b].face, probe)) continue;
        between.push_back(Between{TopoDS::Edge(e2f.FindKey(i)), *a, *b});
        up[root(up, *a)] = root(up, *b);
    }
    std::vector<std::vector<size_t>> groups(members.size());
    for (size_t i = 0; i < members.size(); ++i) {
        members[i].group = root(up, i);
        groups[members[i].group].push_back(i);
    }
    // every edge two faces of one group meet at, a third face beside them or not
    std::vector<Between> touching;
    for (int i = 1; i <= e2f.Extent(); ++i) {
        std::vector<size_t> on;
        for (TopTools_ListIteratorOfListOfShape it(e2f.FindFromIndex(i)); it.More(); it.Next())
            if (const uint32_t* m = member_of.Seek(it.Value())) on.push_back(*m);
        for (size_t x = 0; x < on.size(); ++x)
            for (size_t y = x + 1; y < on.size(); ++y)
                if (members[on[x]].group == members[on[y]].group)
                    touching.push_back(Between{TopoDS::Edge(e2f.FindKey(i)), on[x], on[y]});
    }
    std::vector<Between> closing;
    auto laying = new Laying();
    const Handle(Laying) keep(laying);
    for (const std::vector<size_t>& group : groups) {
        if (group.empty() || !needs_laying(members, group, between)) continue;
        Handle(Geom_ElementarySurface) surface;
        std::vector<Between> round_trip;
        if (!lay_out(members, group, between, touching, surface, round_trip)) continue;
        closing.insert(closing.end(), round_trip.begin(), round_trip.end());
        for (const size_t i : group) {
            laying->face_to.Bind(members[i].face, static_cast<uint32_t>(laying->laid.size()));
            laying->laid.push_back(Laying::Laid{surface, members[i].map});
        }
    }
    if (laying->laid.empty()) return work(s, unchanged);
    BRepTools_Modifier mod(s, keep);
    if (!mod.IsDone()) return work(s, unchanged);
    const TopoDS_Shape laid = mod.ModifiedShape(s);
    // every face laid, and every face beside one, checked: a face the laying spoilt leaves the shape as it was
    TopTools_IndexedDataMapOfShapeListOfShape now_e2f;
    TopExp::MapShapesAndUniqueAncestors(laid, TopAbs_EDGE, TopAbs_FACE, now_e2f);
    for (QymPlaces::Iterator it(laying->face_to); it.More(); it.Next())
        one_trace(TopoDS::Face(mod.ModifiedShape(it.Key())));
    // where a group goes round and meets itself the edge carries the lines of both faces, as a seam does: the laying
    // wrote one of them only
    BRep_Builder bb;
    for (const Between& e : closing) {
        const Member& a = members[e.a];
        const Member& b = members[e.b];
        const Handle(Geom2d_Curve) on_a = laid_curve(as_in(e.edge, a.face), a.face, a.map);
        const Handle(Geom2d_Curve) on_b = laid_curve(as_in(e.edge, b.face), b.face, b.map);
        if (on_a.IsNull() || on_b.IsNull()) return work(s, unchanged);
        const TopoDS_Face now_a = TopoDS::Face(mod.ModifiedShape(a.face).Oriented(TopAbs_FORWARD));
        const TopoDS_Edge now = as_in(TopoDS::Edge(mod.ModifiedShape(e.edge)), now_a);
        const TopoDS_Edge plain = TopoDS::Edge(now.Oriented(TopAbs_FORWARD));
        if (now.Orientation() == TopAbs_FORWARD)
            bb.UpdateEdge(plain, on_a, on_b, now_a, BRep_Tool::Tolerance(plain));
        else
            bb.UpdateEdge(plain, on_b, on_a, now_a, BRep_Tool::Tolerance(plain));
    }
    TopTools_MapOfShape checked;
    for (QymPlaces::Iterator it(laying->face_to); it.More(); it.Next()) {
        const TopoDS_Face now = TopoDS::Face(mod.ModifiedShape(it.Key()));
        for (TopExp_Explorer ex(now, TopAbs_EDGE); ex.More(); ex.Next()) {
            const int k = now_e2f.FindIndex(ex.Current());
            if (k < 1) continue;
            for (TopTools_ListIteratorOfListOfShape f(now_e2f.FindFromIndex(k)); f.More(); f.Next()) {
                if (!checked.Add(f.Value())) continue;
                if (!BRepCheck_Analyzer(f.Value()).IsValid()) return work(s, unchanged);
            }
        }
    }
    QymModifierHistory history(mod);
    // A GROUP THAT GOES ROUND THROUGH AN EDGE OTHER FACES MEET AT TOO is joined here: the merging of faces keeps every
    // face beside an edge of more than two faces as it is. Measured: a recognised cylinder joined with its image along
    // the line where the two touch kept its round face in two (u 3.191..3.341 and the rest), the seam beside the line;
    // a cylinder whose seam lies on that line has one.
    Handle(BRepTools_ReShape) joins = new BRepTools_ReShape();
    QymImagesHistory into_one;
    std::vector<size_t> joined_groups;
    for (const Between& e : closing) {
        const size_t g = members[e.a].group;
        const int k = now_e2f.FindIndex(mod.ModifiedShape(e.edge));
        if (k < 1 || now_e2f.FindFromIndex(k).Extent() <= 2) continue;
        if (std::find(joined_groups.begin(), joined_groups.end(), g) != joined_groups.end()) continue;
        joined_groups.push_back(g);
        std::vector<TopoDS_Face> faces;
        for (const size_t i : groups[g]) faces.push_back(TopoDS::Face(mod.ModifiedShape(members[i].face)));
        const TopoDS_Face one = joined(faces, Periods{0.0, 0.0}, Joined::AsItStands, nullptr);
        if (one.IsNull()) continue;
        joins->Replace(faces.front().Oriented(TopAbs_FORWARD), one);
        for (size_t i = 0; i < faces.size(); ++i) {
            if (i > 0) joins->Remove(faces[i]);
            into_one.Add(faces[i], one);
        }
    }
    if (into_one.images.IsEmpty()) return work(laid, history);
    QymChainHistory both(history, into_one);
    work(joins->Apply(laid), both);
}
