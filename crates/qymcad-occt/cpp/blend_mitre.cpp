// THE BEVELS OF A CHAMFER WITH THEIR CORNERS MITRED: `qym_mitre_bevels`. The kernel lays a patch in every corner where
// three bevels meet; a mitre lays none - each bevel runs on until another's cuts it, along the mitre lines. Built as the
// tools the bevels take off and lay on, each the section of its bevel swept along its edge: a straight edge's carried
// along it (a prism), an arc's turned about the arc's axis (a revolution). Each alone takes off exactly what the
// kernel's bevel of its edge does (measured on a block of 20 cut by a cylinder R25: the top edge 7.71489, the rim
// 3.95312, the upright edge 6.22547 mm^3 at a leg of 1, to 1e-5 of the kernel's).
//
// A convex edge's tool is cut from the body; a concave edge's - its bevel fills the corner - is laid on it. At a
// corner of edges all going one way the tools are carried past the vertex and meet there by themselves. At a corner of
// three edges, two going one way and the third the other, the third keeps its length - its tool ends on the face the
// other two share - and the tools of the two end on the plane of its bevel. Two straight bevels meeting at a corner of
// two end on the plane through the line their planes cross along, two edges going on tangent on the plane square to
// them; a tool is cut back only near the corner, by a block past the plane there (measured against stands built by hand: the
// inside corner of an L, 2 convex and 1 concave, keeps d^3 more than the kernel's corner; a step, 2 concave and 1
// convex, d^3 less; the floor of a pocket, 3 concave, d^3 / 12 less).

#include "blend_tools.hpp"

#include <BRepAdaptor_Curve.hxx>
#include <GCPnts_AbscissaPoint.hxx>
#include <BRepAdaptor_Surface.hxx>
#include <BRepAlgoAPI_Cut.hxx>
#include <BRepBuilderAPI_MakeEdge.hxx>
#include <BRepBuilderAPI_MakeFace.hxx>
#include <BRepBuilderAPI_MakeWire.hxx>
#include <BRepPrimAPI_MakePrism.hxx>
#include <BRepPrimAPI_MakeRevol.hxx>
#include <BRep_Builder.hxx>
#include <BRep_Tool.hxx>
#include <TopExp.hxx>
#include <TopExp_Explorer.hxx>
#include <TopoDS.hxx>
#include <TopoDS_Vertex.hxx>
#include <gp_Circ.hxx>
#include <gp_Lin.hxx>
#include <gp_Pln.hxx>
#include <gp_Torus.hxx>

#include <algorithm>
#include <cmath>
#include <vector>

#include "collections.hpp"

namespace {

/// The arc of a circle at least this short of a whole turn is taken for the whole circle.
constexpr double WHOLE_TURN_GAP = 1e-9;

/// How the section of a bevel is swept along its edge: along a straight edge, or about the axis of an arc.
enum class Run { Straight, Round };

/// Whether an arc ends: an open arc, or a whole circle.
enum class Ends { Two, None };

/// What a face leaves in the plane of a section across its edge: a straight line, or a circle about `centre`.
enum class TraceKind { Line, Circle };

/// The trace of a face in the section of its edge.
struct Trace {
    TraceKind kind;
    gp_Pnt centre;
};

/// A face beside an edge, at the start of the edge: its normal out of the body, the direction into it across the edge,
/// and its trace in the section there.
struct Side {
    TopoDS_Face face;
    gp_Vec out;
    gp_Vec into;
    Trace trace;
};

/// Where a bevel touches a face in the section at the start of its edge: the point and the face's normal out of the
/// body there.
struct Leg {
    gp_Pnt at;
    gp_Vec normal;
};

/// AN EDGE AND ITS BEVEL AS ITS TOOL IS SWEPT: how and about what (`axis`: the start and direction of a straight
/// edge, the axis of an arc), how far (`span`: a length, an angle), its start and its direction there, its faces, which
/// way it goes, and the two legs of its bevel in the section at the start.
struct Swept {
    QymLimitEdge asked;
    Run run;
    gp_Ax1 axis;
    double span;
    Ends ends;
    double radius;
    gp_Pnt start;
    gp_Dir along;
    Side first;
    Side second;
    QymLean lean;
    Leg a;
    Leg b;
};

/// Whether the axes `a` and `b` lie along one line.
bool coaxial(const gp_Ax1& a, const gp_Ax1& b, double same_point) {
    return a.Direction().IsParallel(b.Direction(), QYM_ALONG_SINE) && gp_Lin(a).Distance(b.Location()) <= same_point;
}

/// THE TRACE OF `face` in the section at `p` of an edge swept by `run` about `axis`, or false where the bevel's section
/// does not stay the same along the edge on that face. Along a straight edge: a plane gives a line, a cylinder whose axis
/// runs with the edge a circle. About an arc: a plane square to the axis, a cylinder and a cone on the axis give a line,
/// a ball centred on the axis and a torus on the axis a circle.
bool trace_of(const TopoDS_Face& face, Run run, const gp_Ax1& axis, const gp_Pnt& p, double same_point, Trace& t) {
    const BRepAdaptor_Surface s(face, false);
    t = Trace{TraceKind::Line, gp_Pnt()};
    switch (s.GetType()) {
        case GeomAbs_Plane:
            return run == Run::Straight || s.Plane().Axis().Direction().IsParallel(axis.Direction(), QYM_ALONG_SINE);
        case GeomAbs_Cylinder: {
            const gp_Ax1 own = s.Cylinder().Axis();
            if (run == Run::Round) return coaxial(own, axis, same_point);
            if (!own.Direction().IsParallel(axis.Direction(), QYM_ALONG_SINE)) return false;
            const gp_Vec to(own.Location(), p);
            t = Trace{TraceKind::Circle,
                      own.Location().Translated(gp_Vec(own.Direction()) * to.Dot(gp_Vec(own.Direction())))};
            return true;
        }
        case GeomAbs_Cone:
            return run == Run::Round && coaxial(s.Cone().Axis(), axis, same_point);
        case GeomAbs_Sphere: {
            const gp_Pnt centre = s.Sphere().Location();
            t = Trace{TraceKind::Circle, centre};
            return run == Run::Round && gp_Lin(axis).Distance(centre) <= same_point;
        }
        case GeomAbs_Torus: {
            const gp_Torus torus = s.Torus();
            if (run != Run::Round || !coaxial(torus.Axis(), axis, same_point)) return false;
            const gp_Vec z(torus.Axis().Direction());
            gp_Vec radial(torus.Location(), p);
            radial -= z * radial.Dot(z);
            if (radial.Magnitude() <= same_point) return false;
            t = Trace{TraceKind::Circle, torus.Location().Translated(radial.Normalized() * torus.MajorRadius())};
            return true;
        }
        default:
            return false;
    }
}

/// The move from the start of `w` to the share `share` of its span.
gp_Trsf station(const Swept& w, double share) {
    gp_Trsf t;
    if (w.run == Run::Straight)
        t.SetTranslation(gp_Vec(w.along) * (w.span * share));
    else
        t.SetRotation(w.axis, w.span * share);
    return t;
}

/// The face `face` beside the edge of `w` at its start, or false where it has no normal there, no side to go into, or
/// no trace its bevel keeps. Which side the face lies on is told at the middle of the edge, `mid` at parameter `t`, and
/// carried back to the start: at the start the probe stands on the corner of the face.
bool side_of(const Swept& w, const TopoDS_Face& face, double t, const gp_Pnt& mid, double same_point, Side& side) {
    gp_Dir n;
    if (!qym_normal_at(w.asked.edge, face, t, mid, n)) return false;
    const gp_Trsf there = station(w, 0.5);
    const gp_Trsf back = there.Inverted();
    const gp_Vec out_mid(n);
    const double length = w.run == Run::Straight ? w.span : w.span * w.radius;
    gp_Vec into_mid;
    if (!qym_into_face(face, out_mid, gp_Dir(gp_Vec(w.along).Transformed(there)), mid, length, into_mid)) return false;
    side.face = face;
    side.out = out_mid.Transformed(back);
    side.into = into_mid.Transformed(back);
    return trace_of(face, w.run, w.axis, w.start, same_point, side.trace);
}

/// THE LEG OF `d` ON A FACE: the point of its trace `d` from the edge, going into it - along a line, or round a circle at
/// the chord `d`, as the kernel measures a bevel (the distance from the edge to where it lands); false where the circle
/// is too small to hold the chord.
bool leg_on(const Side& s, const Swept& w, double d, Leg& leg) {
    if (s.trace.kind == TraceKind::Line) {
        leg = Leg{w.start.Translated(s.into * d), s.out};
        return true;
    }
    const double r = w.start.Distance(s.trace.centre);
    if (!(d < 2.0 * r)) return false;
    const double turn = 2.0 * std::asin(d / (2.0 * r));
    const gp_Ax1 about(s.trace.centre, w.along);
    const double way = gp_Vec(w.along).Crossed(gp_Vec(s.trace.centre, w.start)).Dot(s.into) > 0.0 ? 1.0 : -1.0;
    gp_Trsf rot;
    rot.SetRotation(about, way * turn);
    leg = Leg{w.start.Transformed(rot), s.out.Transformed(rot)};
    return true;
}

/// THE SECOND LEG OF A BEVEL ASKED BY A LEG AND AN ANGLE, as the kernel lays it: from the first leg, at `angle` to the
/// first face's tangent at the edge, to where the line meets the second face's trace (measured on the upright edge of a
/// block within a cylinder R25, the round face first, a leg of 1 at 20 and 30 deg: the kernel's bevel by the angle and
/// its bevel by the two legs this gives took off the same to 1e-12; the angle read at the first leg instead was 1.59
/// and 7.96 mm^3 off). Between two lines it is
/// `qym_second_leg`; false where the line meets no trace on the side of the edge.
bool second_leg_of(const Swept& w, double first, double angle, double& second) {
    const Side& f = w.first;
    const Side& s = w.second;
    if (f.trace.kind == TraceKind::Line && s.trace.kind == TraceKind::Line) {
        const std::optional<double> b = qym_second_leg(first, angle, f.out.Angle(s.out));
        if (!b) return false;
        second = *b;
        return true;
    }
    // toward the second face: under the first face where the edge is convex, over it where concave
    const double toward = s.into.Dot(f.out) < 0.0 ? -1.0 : 1.0;
    const gp_Vec dir = f.into * -std::cos(angle) + f.out * (toward * std::sin(angle));
    const gp_Vec n(w.along);
    const gp_Pnt& p = w.start;
    const gp_Pnt& a = w.a.at;
    std::vector<double> runs;
    if (s.trace.kind == TraceKind::Line) {
        const double across = dir.Crossed(s.into).Dot(n);
        if (std::abs(across) <= QYM_ALONG_SINE) return false;
        runs.push_back(-gp_Vec(p, a).Crossed(s.into).Dot(n) / across);
    } else {
        const gp_Vec from(s.trace.centre, a);
        const double r = p.Distance(s.trace.centre);
        const double half = from.Dot(dir) / dir.SquareMagnitude();
        const double rest = (from.SquareMagnitude() - r * r) / dir.SquareMagnitude();
        const double disc = half * half - rest;
        if (disc < 0.0) return false;
        runs.push_back(-half - std::sqrt(disc));
        runs.push_back(-half + std::sqrt(disc));
    }
    for (double t : runs) {
        const gp_Pnt b = a.Translated(dir * t);
        if (t > 0.0 && gp_Vec(p, b).Dot(s.into) > 0.0) {
            second = p.Distance(b);
            return true;
        }
    }
    return false;
}

/// Which way an edge of the body goes, asked or not, told at its middle; none where it has not two faces of its own,
/// or they meet smoothly there.
std::optional<QymLean> lean_of_edge(const TopoDS_Edge& edge, const QymShapeAncestors& faces_of) {
    if (!qym_bladeable(edge, faces_of)) return std::nullopt;
    const QymShapeList& faces = faces_of.FindFromKey(edge);
    const BRepAdaptor_Curve curve(edge);
    const double t = 0.5 * (curve.FirstParameter() + curve.LastParameter());
    gp_Pnt mid;
    gp_Vec d1;
    curve.D1(t, mid, d1);
    if (d1.Magnitude() <= gp::Resolution()) return std::nullopt;
    const double length = GCPnts_AbscissaPoint::Length(curve);
    // a face beside the edge at its middle: its normal out of the body and the direction into it
    struct Beside {
        gp_Vec out;
        gp_Vec into;
    };
    const auto beside = [&](const TopoDS_Face& face) -> std::optional<Beside> {
        gp_Dir n;
        if (!qym_normal_at(edge, face, t, mid, n)) return std::nullopt;
        Beside b{gp_Vec(n), gp_Vec()};
        if (!qym_into_face(face, b.out, gp_Dir(d1), mid, length, b.into)) return std::nullopt;
        return b;
    };
    const std::optional<Beside> first = beside(TopoDS::Face(faces.First()));
    const std::optional<Beside> second = beside(TopoDS::Face(faces.Last()));
    if (!first || !second) return std::nullopt;
    return qym_lean_between(first->out, first->into, second->out, second->into);
}

/// THE EDGE ASKED AS ITS TOOL IS SWEPT, or the words of why its bevel is not built so.
const char* swept_of(const QymMitreAsk& ask, const QymLimitEdge& one, double same_point, Swept& w) {
    const BRepAdaptor_Curve curve(one.edge);
    const double t0 = curve.FirstParameter();
    const double t1 = curve.LastParameter();
    w.asked = one;
    w.start = curve.Value(t0);
    if (curve.GetType() == GeomAbs_Line) {
        const gp_Pnt end = curve.Value(t1);
        if (w.start.Distance(end) < QYM_SHORTEST_EDGE) return "an edge too short to bevel";
        w.run = Run::Straight;
        w.along = gp_Dir(gp_Vec(w.start, end));
        w.axis = gp_Ax1(w.start, w.along);
        w.span = w.start.Distance(end);
        w.ends = Ends::Two;
        w.radius = 0.0;
    } else if (curve.GetType() == GeomAbs_Circle) {
        const gp_Circ circle = curve.Circle();
        gp_Pnt at;
        gp_Vec d1;
        curve.D1(t0, at, d1);
        w.run = Run::Round;
        w.along = gp_Dir(d1);
        w.axis = circle.Axis();
        w.span = t1 - t0;
        w.ends = BRep_Tool::IsClosed(one.edge) || w.span >= 2.0 * M_PI - WHOLE_TURN_GAP ? Ends::None : Ends::Two;
        w.radius = circle.Radius();
    } else {
        return "an edge is neither straight nor an arc of a circle";
    }
    if (!ask.faces_of->Contains(one.edge) || ask.faces_of->FindFromKey(one.edge).Extent() != 2)
        return "an edge does not lie between two faces";
    const QymLegFaces legs = qym_legs_of(ask.faces_of->FindFromKey(one.edge), ask.side, ask.reference);
    const double tm = 0.5 * (t0 + t1);
    const gp_Pnt mid = curve.Value(tm);
    if (!side_of(w, legs.first, tm, mid, same_point, w.first) || !side_of(w, legs.second, tm, mid, same_point, w.second))
        return "a face beside an edge does not keep its bevel's section along it";
    const std::optional<QymLean> lean = qym_lean_between(w.first.out, w.first.into, w.second.out, w.second.into);
    if (!lean) return "the faces of an edge meet smoothly";
    w.lean = *lean;
    if (!leg_on(w.first, w, ask.first, w.a)) return "a leg reaches round a curved face";
    double second = ask.second;
    if (ask.angle && !second_leg_of(w, ask.first, *ask.angle, second))
        return "the angle runs the bevel past the other face of an edge";
    if (!leg_on(w.second, w, second, w.b)) return "a leg reaches round a curved face";
    return nullptr;
}

/// Whether the bevel lands on its faces: each leg, at the start, the middle and the end of the edge, is on its face.
bool lands_on(const Swept& w, double same_point) {
    const auto at = [&](const gp_Pnt& p, double share) { return p.Transformed(station(w, share)); };
    return qym_all_on_face(w.first.face, {at(w.a.at, 0.0), at(w.a.at, 0.5), at(w.a.at, 1.0)}, same_point) &&
           qym_all_on_face(w.second.face, {at(w.b.at, 0.0), at(w.b.at, 0.5), at(w.b.at, 1.0)}, same_point);
}

/// THE PART OF SPACE A TOOL IS CUT BACK BY: a block past a plane, about a corner, as wide and as deep as the tools
/// carried past the corner reach - so a tool loses only what lies past the plane near the corner, and an arc curving
/// back over the plane far from it keeps its tool there - and its face in the plane.
struct Beyond {
    TopoDS_Shape solid;
    TopoDS_Face plane;
};

/// The block of `size` past the plane through `on` square to `keep`, on the side away from `keep`, about `corner`.
Beyond beyond_of(const gp_Pnt& on, const gp_Dir& keep, const gp_Pnt& corner, double size) {
    const TopoDS_Face base = qym_plane_face(gp_Pln(on, keep), corner, size);
    BRepPrimAPI_MakePrism prism(base, gp_Vec(keep) * -size);
    return Beyond{prism.Shape(), TopoDS::Face(prism.FirstShape())};
}

/// What a plane a tool is cut back to bounds: the end of its edge - a face of the body lies there; the bevel of another
/// edge at a corner, whose label the faces there take; or the mitre between two bevels, where the tool of the other
/// lies against it and no face of either is left.
enum class Bound { End, Bevel, Mitre };

/// A plane a tool is cut back to: the block past it, what it bounds, and the label the faces on a bevel take.
struct Back {
    Beyond beyond;
    Bound bound;
    QymLabel label;
};

/// A face of a tool with the label of the blend it is.
struct LabelledFace {
    TopoDS_Shape face;
    QymLabel label;
};

/// THE TOOL OF AN EDGE: the solid, the faces of it that are its bevel or another's (labelled), and the faces lying on
/// the end of its edge.
struct Tool {
    TopoDS_Shape solid;
    std::vector<LabelledFace> blends;
    QymShapeList ends;
};

/// The tool of `w`: its section at the start - the bevel's chord between the legs, closed out of the body for a convex
/// edge and into it for a concave one as far as the longer leg, short of halfway to the axis of an arc (the hole R8 of a
/// block, bevelled 2, its section closed 9 in crossed the axis and the turn was not built) - carried `past` beyond the
/// ends of a straight edge, turned as far beyond those of an arc (a whole turn where that closes it), and swept. Its
/// bevel face takes `label`; null where not built.
Tool tool_of(const Swept& w, double past, const QymLabel& label) {
    const double way = w.lean == QymLean::Out ? 1.0 : -1.0;
    double reach = std::max(w.start.Distance(w.a.at), w.start.Distance(w.b.at));
    if (w.run == Run::Round) {
        const gp_Lin axis(w.axis);
        reach = std::min({reach, 0.5 * axis.Distance(w.start), 0.5 * axis.Distance(w.a.at), 0.5 * axis.Distance(w.b.at)});
    }
    gp_Trsf back;
    double sweep = 0.0;
    if (w.run == Run::Straight) {
        back.SetTranslation(gp_Vec(w.along) * -past);
        sweep = w.span + 2.0 * past;
    } else {
        const double turn = std::min(past / w.radius, M_PI);
        sweep = w.ends == Ends::None ? 2.0 * M_PI : std::min(w.span + 2.0 * turn, 2.0 * M_PI);
        if (sweep < 2.0 * M_PI) back.SetRotation(w.axis, -turn);
    }
    const auto at = [&](const gp_Pnt& p) { return p.Transformed(back); };
    const gp_Pnt p1 = w.a.at;
    const gp_Pnt p2 = w.a.at.Translated(w.a.normal * (way * reach));
    const gp_Pnt p3 = w.start.Translated((w.a.normal + w.b.normal) * (way * reach));
    const gp_Pnt p4 = w.b.at.Translated(w.b.normal * (way * reach));
    const gp_Pnt p5 = w.b.at;
    BRepBuilderAPI_MakeWire wire;
    wire.Add(BRepBuilderAPI_MakeEdge(at(p1), at(p2)).Edge());
    wire.Add(BRepBuilderAPI_MakeEdge(at(p2), at(p3)).Edge());
    wire.Add(BRepBuilderAPI_MakeEdge(at(p3), at(p4)).Edge());
    wire.Add(BRepBuilderAPI_MakeEdge(at(p4), at(p5)).Edge());
    wire.Add(BRepBuilderAPI_MakeEdge(at(p5), at(p1)).Edge());
    if (!wire.IsDone()) return Tool{};
    // the wire joins the edges at shared vertices and may hold a copy of the one added: the sweep sweeps the copy
    const TopoDS_Edge chord = wire.Edge();
    BRepBuilderAPI_MakeFace face(wire.Wire(), true);
    if (!face.IsDone()) return Tool{};
    Tool tool;
    QymShapeList swept;
    if (w.run == Run::Straight) {
        BRepPrimAPI_MakePrism prism(face.Face(), gp_Vec(w.along) * sweep);
        if (!prism.IsDone()) return Tool{};
        tool.solid = prism.Shape();
        swept = prism.Generated(chord);
    } else {
        BRepPrimAPI_MakeRevol revol(face.Face(), w.axis, sweep);
        if (!revol.IsDone()) return Tool{};
        tool.solid = revol.Shape();
        swept = revol.Generated(chord);
    }
    if (swept.Extent() != 1) return Tool{};
    tool.blends.push_back(LabelledFace{swept.First(), label});
    return tool;
}

/// The tool `tool` cut back by `b`: its faces carried to their images, the faces it gains on the plane labelled where
/// they lie on a bevel, kept apart where they lie on an end; false where the boolean did not build.
bool cut_back(const QymContext& cx, const Back& b, Tool& tool) {
    BRepAlgoAPI_Cut algo;
    if (!qym_boolean(algo, cx, tool.solid, b.beyond.solid, QymGaps::Kept)) return false;
    QymBuilderHistory history(algo);
    QymShapeIndex result;
    TopExp::MapShapes(algo.Shape(), TopAbs_FACE, result);
    Tool kept;
    kept.solid = algo.Shape();
    for (const LabelledFace& f : tool.blends) {
        QymShapeList images;
        qym_left_in(result, history, f.face, images);
        for (QymShapeList::Iterator i(images); i.More(); i.Next()) kept.blends.push_back(LabelledFace{i.Value(), f.label});
    }
    for (QymShapeList::Iterator e(tool.ends); e.More(); e.Next()) qym_left_in(result, history, e.Value(), kept.ends);
    QymShapeList on_plane;
    qym_left_in(result, history, b.beyond.plane, on_plane);
    for (QymShapeList::Iterator i(on_plane); i.More(); i.Next()) {
        if (b.bound == Bound::End)
            kept.ends.Append(i.Value());
        else if (b.bound == Bound::Bevel)
            kept.blends.push_back(LabelledFace{i.Value(), b.label});
    }
    tool = kept;
    return true;
}

/// WHAT THE CORNERS ARE TOLD BY: the faces and the edges of the body at each of its vertices, the faces of each of its
/// edges, how far a tool is cut back about a corner, and the tolerance of points.
struct Around {
    QymShapeAncestors faces_at;
    QymShapeAncestors edges_at;
    const QymShapeAncestors* faces_of;
    double size;
    double same_point;
};

/// A vertex where edges asked meet, and the places of those edges among the swept.
struct Meet {
    TopoDS_Vertex vertex;
    std::vector<size_t> edges;
};

/// The direction the edge of `w` leaves `vertex` by: along it from its start, back along it from its end.
gp_Vec away_from(const Swept& w, const TopoDS_Vertex& vertex, double same_point) {
    if (BRep_Tool::Pnt(vertex).Distance(w.start) <= same_point) return gp_Vec(w.along);
    return gp_Vec(w.along).Transformed(station(w, 1.0)).Reversed();
}

/// Whether an edge of the body at `vertex` goes on from the edge of `w` tangent to it: the direction it leaves the
/// vertex by is opposite the one `w` leaves it by, to `QYM_SMOOTH_COSINE`.
bool goes_on(const Swept& w, const TopoDS_Vertex& vertex, const QymShapeAncestors& edges_at, double same_point) {
    if (!edges_at.Contains(vertex)) return false;
    const gp_Vec leaves = away_from(w, vertex, same_point);
    for (const TopoDS_Shape& e : edges_at.FindFromKey(vertex)) {
        const TopoDS_Edge& edge = TopoDS::Edge(e);
        if (edge.IsSame(w.asked.edge) || BRep_Tool::Degenerated(edge)) continue;
        const BRepAdaptor_Curve curve(edge);
        const double t = BRep_Tool::Parameter(vertex, edge);
        gp_Pnt at;
        gp_Vec d1;
        curve.D1(t, at, d1);
        if (d1.Magnitude() <= gp::Resolution()) continue;
        // the direction away from the vertex: forward from the first end, backward from the last
        const bool first = std::abs(t - curve.FirstParameter()) <= std::abs(t - curve.LastParameter());
        const gp_Vec away = (first ? d1 : d1.Reversed()).Normalized();
        if (away.Dot(leaves) < -QYM_SMOOTH_COSINE) return true;
    }
    return false;
}

/// The plane of the one face at `vertex` that is neither face of `w`, as the block past it away from the edge of `w`;
/// false where there is not one such face, or it is not a plane.
bool end_of(const Swept& w, const TopoDS_Vertex& vertex, const QymShapeAncestors& faces_at, double size, Back& back) {
    if (!faces_at.Contains(vertex)) return false;
    TopoDS_Face end;
    int found = 0;
    for (const TopoDS_Shape& f : faces_at.FindFromKey(vertex)) {
        if (f.IsSame(w.first.face) || f.IsSame(w.second.face)) continue;
        if (found > 0 && f.IsSame(end)) continue;
        end = TopoDS::Face(f);
        ++found;
    }
    if (found != 1) return false;
    const BRepAdaptor_Surface s(end, false);
    if (s.GetType() != GeomAbs_Plane) return false;
    // the side the edge runs on from the vertex: where the middle of the edge stands
    const gp_Pnt corner = BRep_Tool::Pnt(vertex);
    gp_Dir n = s.Plane().Axis().Direction();
    if (gp_Vec(corner, w.start.Transformed(station(w, 0.5))).Dot(gp_Vec(n)) < 0.0) n.Reverse();
    back.beyond = beyond_of(corner, n, corner, size);
    back.bound = Bound::End;
    return true;
}

/// The unit normal of the plane of the bevel of the straight edge `w`.
gp_Vec bevel_normal(const Swept& w) {
    return gp_Vec(w.a.at, w.b.at).Crossed(gp_Vec(w.along)).Normalized();
}

/// The plane of the bevel of the straight edge `w`, as the block past it on the side of the edge, about `corner`.
Beyond past_bevel(const Swept& w, const gp_Pnt& corner, double size) {
    gp_Vec normal = bevel_normal(w);
    if (gp_Vec(w.a.at, w.start).Dot(normal) > 0.0) normal.Reverse();
    return beyond_of(w.a.at, gp_Dir(normal), corner, size);
}

/// The plane through `vertex` where the bevels of the straight edges `w` and `v` meet - through the line their planes
/// cross along - as the block past it on the side of `v`; false where the bevels are parallel or the line runs through
/// the vertex.
bool mitre_of(const Swept& w, const Swept& v, const TopoDS_Vertex& vertex, double size, double same_point, Beyond& out) {
    const gp_Vec n1 = bevel_normal(w);
    const gp_Vec n2 = bevel_normal(v);
    const gp_Vec line = n1.Crossed(n2);
    const double square = line.SquareMagnitude();
    if (square <= QYM_ALONG_SINE * QYM_ALONG_SINE) return false;
    const double d1 = n1.Dot(gp_Vec(w.a.at.XYZ()));
    const double d2 = n2.Dot(gp_Vec(v.a.at.XYZ()));
    const double cross = n1.Dot(n2);
    const gp_Vec on = (n1 * (d1 - d2 * cross) + n2 * (d2 - d1 * cross)) / square;
    const gp_Pnt corner = BRep_Tool::Pnt(vertex);
    // square to the plane through the line and the vertex: as long as the vertex stands off the line
    gp_Vec normal = line.Normalized().Crossed(gp_Vec(corner, gp_Pnt(on.XYZ())));
    if (normal.Magnitude() <= same_point) return false;
    normal.Normalize();
    // the side of `w`: where the middle of its edge stands
    const gp_Pnt middle = w.start.Transformed(station(w, 0.5));
    if (gp_Vec(corner, middle).Dot(normal) < 0.0) normal.Reverse();
    out = beyond_of(corner, gp_Dir(normal), corner, size);
    return true;
}

/// THE CORNERS OF THE EDGES ASKED: for every vertex, what each tool there is cut back by - nothing where it is carried
/// past, the end face where it keeps its length, the bevel of another edge where it ends on it, the mitre where two
/// meet - or the words of why the corner is not mitred. `label` gives the label of a piece of an edge's bevel.
template <class Label>
const char* corners_of(const std::vector<Swept>& swept, const Label& label, const Around& body,
                       std::vector<std::vector<Back>>& backs) {
    const QymShapeAncestors& faces_at = body.faces_at;
    const double size = body.size;
    const double same_point = body.same_point;
    std::vector<Meet> meets;
    for (size_t i = 0; i < swept.size(); ++i) {
        // a whole circle has no corner: its one vertex is where it closes on itself
        if (swept[i].ends == Ends::None) continue;
        for (TopExp_Explorer v(swept[i].asked.edge, TopAbs_VERTEX); v.More(); v.Next()) {
            const TopoDS_Vertex vertex = TopoDS::Vertex(v.Current());
            const auto at = std::find_if(meets.begin(), meets.end(), [&](const Meet& m) { return m.vertex.IsSame(vertex); });
            if (at == meets.end())
                meets.push_back(Meet{vertex, {i}});
            else if (std::find(at->edges.begin(), at->edges.end(), i) == at->edges.end())
                at->edges.push_back(i);
        }
    }
    for (const Meet& m : meets) {
        std::vector<size_t> out;
        std::vector<size_t> in;
        for (size_t i : m.edges) (swept[i].lean == QymLean::Out ? out : in).push_back(i);
        const gp_Pnt corner = BRep_Tool::Pnt(m.vertex);
        if (m.edges.size() == 1) {
            // a free end where an edge of the body goes on tangent: the bevel ends square to its edge there (a block of
            // 20, its upright edge rounded R5, a top edge going on into the arc bevelled 1 alone took 0.55 mm^3 more off
            // the rounding past its end)
            const size_t i = m.edges.front();
            if (goes_on(swept[i], m.vertex, body.edges_at, same_point)) {
                const gp_Vec leaves = away_from(swept[i], m.vertex, same_point);
                backs[i].push_back(Back{beyond_of(corner, gp_Dir(leaves), corner, size), Bound::End, label(i, 0)});
                continue;
            }
            // else: a convex edge's tool carried past it meets nothing; a concave edge's bevel ends on the face there
            if (swept[i].lean == QymLean::Out) continue;
            Back end{};
            if (!end_of(swept[i], m.vertex, faces_at, size, end)) return "a concave edge ends where no flat face closes it";
            backs[i].push_back(end);
        } else if (out.empty() || in.empty()) {
            // one way, three or more: the tools carried past meet by themselves
            if (m.edges.size() != 2) continue;
            const size_t i = m.edges[0];
            const size_t j = m.edges[1];
            const gp_Vec leaves_i = away_from(swept[i], m.vertex, same_point);
            const gp_Vec leaves_j = away_from(swept[j], m.vertex, same_point);
            if (leaves_i.Dot(leaves_j) < -QYM_SMOOTH_COSINE) {
                // two edges going on from one another: each tool ends on the plane square to them at the vertex
                backs[i].push_back(Back{beyond_of(corner, gp_Dir(leaves_i), corner, size), Bound::Mitre, label(i, 0)});
                backs[j].push_back(Back{beyond_of(corner, gp_Dir(leaves_j), corner, size), Bound::Mitre, label(j, 0)});
            } else if (swept[i].run == Run::Straight && swept[j].run == Run::Straight) {
                // two straight bevels at an angle meet on the plane through their crossing
                Back first{{}, Bound::Mitre, label(i, 0)};
                Back second{{}, Bound::Mitre, label(j, 0)};
                if (!mitre_of(swept[i], swept[j], m.vertex, size, same_point, first.beyond) ||
                    !mitre_of(swept[j], swept[i], m.vertex, size, same_point, second.beyond))
                    return "two bevels at a corner do not cross";
                backs[i].push_back(first);
                backs[j].push_back(second);
            }
            // an arc at an angle to another edge: both carried past, met where they cross; a tool reaching past its
            // bevel there is refused when landed
        } else if (m.edges.size() <= 3) {
            // two one way and one the other, told by every sharp edge of the body at the vertex, asked or not: the one
            // keeps its length, the two end on its bevel - an edge not asked is a bevel of nothing (a convex and a
            // concave edge alone at the foot of the inside corner of an L, d 1: +0.6667 mm^3, as the two bevelled one
            // after the other, the lone one first)
            int outs = 0;
            int ins = 0;
            // the map lists an edge once for each face it bounds: each is counted once
            QymShapeSet counted;
            for (const TopoDS_Shape& e : body.edges_at.FindFromKey(m.vertex)) {
                if (!counted.Add(e)) continue;
                const std::optional<QymLean> lean = lean_of_edge(TopoDS::Edge(e), *body.faces_of);
                if (lean) ++(*lean == QymLean::Out ? outs : ins);
            }
            if (outs + ins != 3 || std::min(outs, ins) != 1) return "bevels at a corner go both ways, not two and one";
            const std::vector<size_t>& few = outs == 1 ? out : in;
            const std::vector<size_t>& many = outs == 1 ? in : out;
            if (few.size() != 1) return "bevels at a corner go both ways, not two and one";
            const size_t lone = few.front();
            if (swept[lone].run != Run::Straight) return "the edge going the other way at a corner is an arc";
            Back end{};
            if (!end_of(swept[lone], m.vertex, faces_at, size, end)) return "a face at a corner is not flat";
            backs[lone].push_back(end);
            const Beyond bevel = past_bevel(swept[lone], corner, size);
            uint32_t piece = 0;
            for (size_t i : many) backs[i].push_back(Back{bevel, Bound::Bevel, label(lone, ++piece)});
        } else {
            return "bevels at a corner go both ways, not two and one";
        }
    }
    return nullptr;
}

}  // namespace

// THE MITRED BEVELS OF THE EDGES ASKED, built as their tools. Refused in words where an edge is neither straight nor an
// arc, where a face beside it does not keep the bevel's section along it (a cone or a ball along a straight edge, a
// cylinder not running with it, a face of revolution off the arc's axis), where a bevel reaches past a face it lies on,
// where two bevels of edges apart cross on a face they share, where a bevel ends on a face that is not flat, where the
// one edge going the other way at a corner is an arc, where the edges at a corner go both ways other than two and one,
// or where a tool takes off or lays on more than its bevel.
QymStatus qym_mitre_bevels(const QymContext& cx, const QymShape& body, const QymMitreAsk& ask, QymShape** out) {
    const auto refused = [](const char* what) { return qym_blend_not_built(what, "blend/mitre"); };
    const double same_point = cx.tolerances.same_point;
    std::vector<Swept> swept(ask.edges.size());
    std::vector<QymName> names;
    // carried past a corner as far as the bevels of the edges there reach across, and more
    double past = 1.0;
    for (size_t i = 0; i < ask.edges.size(); ++i) {
        if (const char* why = swept_of(ask, ask.edges[i], same_point, swept[i])) return refused(why);
        if (!lands_on(swept[i], same_point)) return refused("the bevel reaches past a face it lies on");
        const QymLabel* label = body.edges.Seek(ask.edges[i].edge);
        if (label == nullptr) return qym_fault("blend/mitre", "an edge asked carries no label");
        names.push_back(label->name);
        past = std::max(past, 2.0 * (swept[i].start.Distance(swept[i].a.at) + swept[i].start.Distance(swept[i].b.at)) + 1.0);
    }
    // the bevel of an edge labelled after it, a piece of it the tool of another edge lays at a corner by its number
    const auto label = [&](size_t i, uint32_t piece) {
        return qym_role_after(QymFaceRole::Blend, ask.edges[i].place, piece, names[i]);
    };
    // two straight bevels of edges apart must not cross on a face they share
    for (size_t i = 0; i < swept.size(); ++i) {
        for (size_t j = 0; j < swept.size(); ++j) {
            TopoDS_Vertex shared;
            if (i == j || swept[i].run != Run::Straight || swept[j].run != Run::Straight ||
                TopExp::CommonVertex(swept[i].asked.edge, swept[j].asked.edge, shared))
                continue;
            const auto strip = [](const Swept& w) {
                return QymStrip{w.start, w.along, w.span, w.first.face, w.second.face,
                                gp_Vec(w.start, w.a.at), gp_Vec(w.start, w.b.at)};
            };
            if (qym_strips_cross(strip(swept[i]), strip(swept[j]), same_point))
                return refused("two blends cross on a face they share");
        }
    }
    const double size = 2.0 * past;
    Around around{{}, {}, ask.faces_of, size, same_point};
    TopExp::MapShapesAndAncestors(body.shape, TopAbs_VERTEX, TopAbs_FACE, around.faces_at);
    TopExp::MapShapesAndAncestors(body.shape, TopAbs_VERTEX, TopAbs_EDGE, around.edges_at);
    std::vector<std::vector<Back>> backs(swept.size());
    if (const char* why = corners_of(swept, label, around, backs)) return refused(why);
    QymBlendTools tools;
    BRep_Builder bld;
    bld.MakeCompound(tools.all);
    for (size_t i = 0; i < swept.size(); ++i) {
        Tool tool = tool_of(swept[i], past, label(i, 0));
        if (tool.solid.IsNull()) return refused("the tool of a bevel was not built");
        for (const Back& b : backs[i])
            if (!cut_back(cx, b, tool)) return refused("the tool of a bevel was not cut back at its corner");
        QymShapeSet own;
        for (const LabelledFace& f : tool.blends) {
            tools.surfaces.push_back(TopoDS::Face(f.face));
            tools.labels.push_back(f.label);
            own.Add(f.face);
        }
        for (QymShapeList::Iterator e(tool.ends); e.More(); e.Next()) own.Add(e.Value());
        for (TopExp_Explorer f(tool.solid, TopAbs_FACE); f.More(); f.Next())
            if (!own.Contains(f.Current())) tools.sides.Append(f.Current());
        (swept[i].lean == QymLean::Out ? tools.removals : tools.fills).Append(tool.solid);
        bld.Add(tools.all, tool.solid);
    }
    return qym_land_blend_tools(cx, body, tools, out, "blend/mitre");
}
