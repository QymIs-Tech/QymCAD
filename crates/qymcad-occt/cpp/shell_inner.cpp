// THE INNER EDGES OF A WALL BY HAND ROUNDED: where a rounding the wall swallowed was thicker than the wall along its
// edge, the inner edge between the walls of the two faces it joined is rounded by the radius left, r - t, at each
// station along it, so the wall keeps its thickness round the inner edge. The one job owned here: that inner rounding.

#include <gp_Pln.hxx>
#include <Geom_Plane.hxx>
#include <BRepAdaptor_Curve.hxx>
#include <TopoDS_Compound.hxx>
#include <BRep_Builder.hxx>
#include <BRepBuilderAPI_MakeVertex.hxx>
#include <BRepAlgoAPI_Splitter.hxx>
#include <BRepFilletAPI_MakeFillet.hxx>
#include <BRep_Tool.hxx>
#include <GeomAPI_ProjectPointOnCurve.hxx>
#include <Geom_Curve.hxx>
#include <NCollection_Array1.hxx>
#include <TopExp.hxx>
#include <TopExp_Explorer.hxx>
#include <TopoDS.hxx>
#include <TopoDS_Solid.hxx>
#include <gp_Pnt2d.hxx>

#include <map>
#include <optional>
#include <vector>

#include "common.hpp"
#include "build.hpp"
#include "shell.hpp"

namespace {

/// A rounding the wall swallowed, the sides it joined, its inner edge in the wall, and the label the face of that
/// edge's rounding takes; none where the rounding had no name.
struct InnerEdge {
    TopoDS_Face face;
    QymShapeList sides;
    TopoDS_Edge edge;
    std::optional<QymLabel> label;
};

/// An inner edge rounded and the label its face takes.
struct InnerLabel {
    TopoDS_Edge edge;
    QymLabel label;
};

/// The least radius left (r - t) an inner edge is rounded at, mm: the edge is cut where the radius left comes down to
/// it, and the piece under it stays sharp. The walk of the kernel rounds the top edge of a block of 10 by a straight
/// law from f at one end to 1 at the other, sound, down to f = 1e-4 (999.284573 mm^3 against 999.284660 at nought); at
/// 1e-3 the rounding left out where it vanishes is under 1e-9 mm^3.
constexpr double QYM_INNER_FLOOR = 1e-3;

/// Where a rolling ball touches a side of a rounding: the point, and the side's normal out of the body there.
struct Contact {
    gp_Pnt at;
    gp_Dir out;
};

/// Where the section of the inner edge at a station stands: the station on the inner edge, and the plane through it
/// across the edge.
struct Section {
    gp_Pnt at;
    gp_Pln across;
};

/// The point of `face` along its edge `edge` in the section `cut` - the crossing of the edge with the plane across the
/// inner edge nearest the station, or the point of the edge nearest the station where it crosses no such plane within
/// its ends - and the normal of `face` out of the body there; none where no point is found or the face has no normal
/// there.
std::optional<Contact> contact_on(const TopoDS_Edge& edge, const TopoDS_Face& face, const Section& cut) {
    double t0 = 0.0, t1 = 0.0;
    const occ::handle<Geom_Curve> curve = BRep_Tool::Curve(edge, t0, t1);
    if (curve.IsNull()) return std::nullopt;
    const gp_Pnt& p = cut.at;
    std::optional<double> t;
    for (const double w : qym_crossings_of(edge, new Geom_Plane(cut.across)))
        if (!t || curve->Value(w).Distance(p) < curve->Value(*t).Distance(p)) t = w;
    if (!t) {
        // the nearest point within the edge, an end where the nearest of the curve lies past it
        GeomAPI_ProjectPointOnCurve onto(p, curve, t0, t1);
        t = curve->Value(t0).Distance(p) <= curve->Value(t1).Distance(p) ? t0 : t1;
        if (onto.NbPoints() > 0 && onto.LowerDistance() < curve->Value(*t).Distance(p))
            t = onto.LowerDistanceParameter();
    }
    Contact c{curve->Value(*t), gp_Dir()};
    if (!qym_normal_at(edge, face, *t, c.at, c.out)) return std::nullopt;
    return c;
}

/// THE RADIUS OF THE ROUNDING `face` IN THE SECTION `cut` ACROSS THE INNER EDGE: the ball rolling between its sides
/// `sides` touches each along the edge it shares with it, and the chord d between the two points it touches and the
/// angle a between the sides' normals there give r = d / (2 sin(a / 2)). The curvature of the face across it is no
/// measure of r where the radius varies: the face twists, and read so a rounding of R1 to R3 by a smooth law reads
/// 0.07 short at z 15.5. The contacts are read in the plane across the inner edge, where the ball whose offset the
/// inner rounding is stands: the points of the sides' edges nearest the station stand at the ball (r - t) r' lower
/// on a straight law of slope r', and the radius left there reads (r - t)(1 - r'^2) for r - t - the cavity of R1 to R3
/// walled 2 comes 4607.2987 read so, 4607.2847 in the section. Exact where the section holds the one ball - sides flat
/// along the edge, or turned about its axis. None where a side meets it along no edge or the sides stand within
/// `parallel` radians.
std::optional<double> radius_at(const TopoDS_Face& face, const QymShapeList& sides, const Section& cut,
                                double parallel) {
    std::vector<Contact> touched;
    for (QymShapeList::Iterator it(sides); it.More(); it.Next()) {
        std::optional<Contact> best;
        for (TopExp_Explorer ex(face, TopAbs_EDGE); ex.More(); ex.Next()) {
            const TopoDS_Edge edge = TopoDS::Edge(ex.Current());
            bool shared = false;
            for (TopExp_Explorer other(it.Value(), TopAbs_EDGE); other.More() && !shared; other.Next())
                shared = other.Current().IsSame(edge);
            if (!shared) continue;
            const std::optional<Contact> c = contact_on(edge, TopoDS::Face(it.Value()), cut);
            if (c && (!best || c->at.Distance(cut.at) < best->at.Distance(cut.at))) best = c;
        }
        if (!best) return std::nullopt;
        touched.push_back(*best);
    }
    if (touched.size() != 2) return std::nullopt;
    const double turn = touched[0].out.Angle(touched[1].out);
    if (turn < parallel) return std::nullopt;
    return touched[0].at.Distance(touched[1].at) / (2.0 * std::sin(0.5 * turn));
}

/// Where a piece of an inner edge stands in the rounding asked: its contour, its place along it, and the edge as the
/// contour's spine runs it.
struct PieceInContour {
    int contour;
    int index;
    TopoDS_Edge on_spine;
};

/// The place of `piece` in `fillet`. The pieces of one inner edge cut where its rounding vanishes run on tangent and
/// make one contour, so each piece's law goes on its own edge of it: set on the contour's first edge for each, the
/// points of every piece stand at that edge's parameters, the last piece's over the first's - measured on a rounding
/// of R1 to R3 by a smooth law walled 2, the cavity stands 4608.0000, sharp, so, and 4607.1158 with each law on its
/// own edge. None where the piece is in no contour.
std::optional<PieceInContour> in_contour(BRepFilletAPI_MakeFillet& fillet, const TopoDS_Edge& piece) {
    const int contour = fillet.Contour(piece);
    if (contour <= 0) return std::nullopt;
    for (int k = 1; k <= fillet.NbEdges(contour); ++k) {
        const TopoDS_Edge& on = fillet.Edge(contour, k);
        if (on.IsSame(piece)) return PieceInContour{contour, k, on};
    }
    return std::nullopt;
}

/// The section of the inner edge `curve` at `along`: its point there and the plane across its tangent; none where the
/// edge has no tangent there.
std::optional<Section> section_at(const BRepAdaptor_Curve& curve, double along) {
    gp_Pnt at;
    gp_Vec d1;
    curve.D1(along, at, d1);
    if (d1.Magnitude() <= gp::Resolution()) return std::nullopt;
    return Section{at, gp_Pln(at, gp_Dir(d1))};
}

/// The edge of `walled` between the walls named after the faces `a` and `b` of the body, as the wall generator names
/// them (`qym_role_after(ShellWall, 0, 0, name)`); null where there is none.
TopoDS_Edge inner_edge(const QymShape& walled, const QymLabel& a, const QymLabel& b) {
    const QymLabel wall_a = qym_role_after(QymFaceRole::ShellWall, 0, 0, a.name);
    const QymLabel wall_b = qym_role_after(QymFaceRole::ShellWall, 0, 0, b.name);
    QymShapeAncestors faces_of;
    TopExp::MapShapesAndAncestors(walled.shape, TopAbs_EDGE, TopAbs_FACE, faces_of);
    for (int i = 1; i <= faces_of.Extent(); ++i) {
        if (faces_of(i).Extent() != 2) continue;
        const QymLabel* first = walled.faces.Seek(faces_of(i).First());
        const QymLabel* last = walled.faces.Seek(faces_of(i).Last());
        if (first == nullptr || last == nullptr) continue;
        if ((qym_same_label(*first, wall_a) && qym_same_label(*last, wall_b)) ||
            (qym_same_label(*first, wall_b) && qym_same_label(*last, wall_a)))
            return TopoDS::Edge(faces_of.FindKey(i));
    }
    return TopoDS_Edge();
}

}  // namespace

InnerRounded qym_inner_rounded(const QymContext& cx, const InnerAsk& ask) {
    const QymShape& body = ask.walls.body;
    const double t = std::abs(ask.walls.offset);
    QymShapeAncestors faces_of;
    TopExp::MapShapesAndAncestors(body.shape, TopAbs_EDGE, TopAbs_FACE, faces_of);
    // THE INNER EDGES AND WHERE THEIR ROUNDING VANISHES: the edge between the walls of the two faces each rounding
    // joined, and the points along it where the radius left, r - t, comes down to the floor
    std::vector<InnerEdge> inner;
    BRep_Builder builder;
    TopoDS_Compound cuts;
    builder.MakeCompound(cuts);
    bool cut = false;
    for (QymShapeList::Iterator it(ask.rounds); it.More(); it.Next()) {
        const TopoDS_Face face = TopoDS::Face(it.Value());
        // the two faces the rounding joined, by their labels: its sides, not its ends; the pieces of a chain of
        // roundings running on into each other are roundings taken off too, no sides
        std::vector<QymLabel> beside;
        QymShapeList sides;
        const QymShapeList touching = qym_rounding_sides(cx, faces_of, face);
        for (QymShapeList::Iterator f(touching); f.More(); f.Next())
            if (!qym_listed(ask.rounds, f.Value())) sides.Append(f.Value());
        for (QymShapeList::Iterator f(sides); f.More(); f.Next()) {
            const QymLabel* label = body.faces.Seek(f.Value());
            if (label == nullptr || label->kind != QymLabelKind::Named) continue;
            bool known = false;
            for (const QymLabel& seen : beside) known = known || qym_same_label(seen, *label);
            if (!known) beside.push_back(*label);
        }
        if (beside.size() != 2) continue;
        const TopoDS_Edge edge = inner_edge(ask.walled, beside[0], beside[1]);
        if (edge.IsNull()) continue;
        const BRepAdaptor_Curve curve(edge);
        std::optional<double> before;
        double at_before = curve.FirstParameter();
        for (int i = 0; i < QYM_LAW_POINTS; ++i) {
            const double along = curve.FirstParameter() + static_cast<double>(i) / (QYM_LAW_POINTS - 1) *
                                                              (curve.LastParameter() - curve.FirstParameter());
            const std::optional<Section> cut_there = section_at(curve, along);
            const std::optional<double> r =
                cut_there ? radius_at(face, sides, *cut_there, cx.tolerances.parallel) : std::nullopt;
            if (!r) break;
            const double left = *r - t;
            // a station past the floor beside one under it: the edge is cut where the radius left crosses it
            if (before && (*before - QYM_INNER_FLOOR) * (left - QYM_INNER_FLOOR) < 0.0) {
                const double share = (QYM_INNER_FLOOR - *before) / (left - *before);
                builder.Add(cuts,
                            BRepBuilderAPI_MakeVertex(curve.Value(at_before + share * (along - at_before))).Vertex());
                cut = true;
            }
            before = left;
            at_before = along;
        }
        const QymLabel* rounding = body.faces.Seek(face);
        const std::optional<QymLabel> label =
            rounding != nullptr && rounding->kind == QymLabelKind::Named
                ? std::optional<QymLabel>(qym_role_after(QymFaceRole::ShellWall, 0, 0, rounding->name))
                : std::nullopt;
        inner.push_back(InnerEdge{face, sides, edge, label});
    }
    InnerRounded out;
    if (inner.empty()) return out;
    // THE WALL CUT AT THOSE POINTS, its labels carried: the piece of an inner edge where the rounding was no thicker
    // than the wall stays sharp, as a pro-CAD's inner rounding vanishes there
    BRepAlgoAPI_Splitter split;
    std::unique_ptr<QymShape> cut_wall;
    if (cut) {
        QymShapeList arguments;
        arguments.Append(ask.walled.shape);
        QymShapeList tools;
        tools.Append(cuts);
        qym_configure(split, cx);
        split.SetArguments(arguments);
        split.SetTools(tools);
        split.Build();
        if (split.IsDone() && !split.HasErrors() && !split.Shape().IsNull()) {
            QymBuilderHistory history(split);
            QymResultSpec spec;
            spec.operands.push_back(QymOperand{&ask.walled, QymCarry::Everything, "shell/inner cut"});
            cut_wall = qym_result(history, split.Shape(), spec);
        }
    }
    const QymShape& base = cut_wall ? *cut_wall : ask.walled;
    BRepFilletAPI_MakeFillet fillet(base.shape);
    uint32_t laid = 0;
    // each piece rounded with the label its face takes: the wall of the rounding taken off, after its name
    std::vector<InnerLabel> labels;
    for (const InnerEdge& one : inner) {
        QymShapeList pieces;
        if (cut_wall) pieces = split.Modified(one.edge);
        if (pieces.IsEmpty()) pieces.Append(one.edge);
        for (QymShapeList::Iterator p(pieces); p.More(); p.Next()) {
            const TopoDS_Edge piece = TopoDS::Edge(p.Value());
            // the radius left at each station along the piece
            const BRepAdaptor_Curve curve(piece);
            NCollection_Array1<gp_Pnt2d> law(1, QYM_LAW_POINTS);
            double most = 0.0;
            bool read = true;
            for (int i = 0; i < QYM_LAW_POINTS && read; ++i) {
                const double share = static_cast<double>(i) / (QYM_LAW_POINTS - 1);
                // a share of its length along the piece as its curve runs: the share a law of a spine is read by
                const double along = qym_spine_parameter_at(curve, TopoDS::Edge(piece.Oriented(TopAbs_FORWARD)), share);
                const std::optional<Section> cut_there = section_at(curve, along);
                const std::optional<double> r =
                    cut_there ? radius_at(one.face, one.sides, *cut_there, cx.tolerances.parallel) : std::nullopt;
                read = r.has_value();
                const double left = r ? std::max(*r - t, QYM_INNER_FLOOR) : QYM_INNER_FLOOR;
                most = std::max(most, left);
                law(i + 1) = gp_Pnt2d(share, left);
            }
            // rounded where the piece keeps a radius of its own past the floor; a piece under it stays sharp
            if (!read || most <= QYM_INNER_FLOOR + cx.tolerances.same_point) continue;
            fillet.Add(piece);
            const std::optional<PieceInContour> place = in_contour(fillet, piece);
            if (!place) continue;
            // a spine that runs against the piece reads its shares from the piece's far end: the radii turned end
            // for end, the shares kept rising, as the maker rescales them between the first and the last. The pieces
            // of one split edge share its curve and all stand forward on the spine of the first one added, so this
            // guards an inner edge whose pieces come from two edges running opposite ways
            if (place->on_spine.Orientation() == TopAbs_REVERSED)
                for (int i = law.Lower(), j = law.Upper(); i < j; ++i, --j) {
                    const double r = law(i).Y();
                    law(i).SetY(law(j).Y());
                    law(j).SetY(r);
                }
            fillet.SetRadius(law, place->contour, place->index);
            ++laid;
            if (one.label) labels.push_back(InnerLabel{piece, *one.label});
        }
    }
    out.asked = laid;
    if (laid == 0) return out;
    try {
        OCC_CATCH_SIGNALS
        fillet.Build();
    } catch (Standard_Failure const&) {
        return out;
    }
    if (!fillet.IsDone() || fillet.Shape().IsNull()) return out;
    QymBuilderHistory history(fillet);
    QymResultSpec spec = ask.spec;
    spec.operands.clear();
    spec.operands.push_back(QymOperand{&base, QymCarry::Everything, "shell/inner rounding"});
    // the face of an inner rounding is the wall of the rounding the wall swallowed: named after it, as a wall is named
    // after its outer face, so it is told apart and picked by its name; the recipe of the wall goes on before it
    const QymRecipe walls = ask.spec.recipe;
    spec.recipe = [&](QymShape& made, QymCounters& next) {
        if (walls) walls(made, next);
        // the pieces of one inner edge rounded apart are pieces of one face, numbered on across them
        std::map<uint64_t, uint32_t> pieces;
        for (const InnerLabel& one : labels) {
            uint32_t& piece = pieces[one.label.name.bits];
            for (QymShapeList::Iterator f(fillet.Generated(one.edge)); f.More(); f.Next())
                if (!f.Value().IsNull() && f.Value().ShapeType() == TopAbs_FACE)
                    qym_give_piece(made, f.Value(), one.label, piece);
        }
    };
    out.made = qym_result(history, fillet.Shape(), spec);
    return out;
}
