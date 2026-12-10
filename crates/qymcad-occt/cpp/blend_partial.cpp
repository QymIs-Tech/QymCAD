// THE SPAN OF AN EDGE A PARTIAL FILLET ROUNDS: `qym_spans_cut`, the body with each edge asked cut at two vertices, at
// shares of its length along its parameter (a share of 0 or 1 cuts nothing: the span runs to the vertex), so that a
// fillet of the middle piece alone - stopped at both vertices, where the pieces run on tangentially - rounds the span
// between them and leaves the rest sharp, each end cut square by the fork's flat cap. The middle piece carries the
// label of the edge, so the edge is found by its name on the cut body; the end pieces are left unlabelled, named by the
// faces beside them as any new edge is.

#include "build.hpp"

#include <BRepAdaptor_Curve.hxx>
#include <BRepAlgoAPI_Splitter.hxx>
#include <BRepBuilderAPI_MakeVertex.hxx>
#include <BRep_Builder.hxx>
#include <GCPnts_AbscissaPoint.hxx>
#include <GeomAPI_ProjectPointOnCurve.hxx>
#include <TopoDS.hxx>
#include <TopoDS_Compound.hxx>

#include <algorithm>
#include <optional>
#include <vector>

namespace {

/// An edge asked and where its span runs along its 3D curve.
struct SpanOn {
    TopoDS_Edge edge;
    QymLabel label;
    double from;
    double to;
};

/// How near an end of its edge a share stands to be that end: a span from 0 or to 1 runs to the vertex and cuts
/// nothing there, so no sliver of the edge is left beside it.
constexpr double AT_END = 1e-9;

/// Whether `share` stands strictly inside its edge: a place to cut.
bool inside(double share) { return share > AT_END && share < 1.0 - AT_END; }

/// The parameter of `curve` at `share` of its length from its first parameter.
double at_share(const BRepAdaptor_Curve& curve, double share) {
    const double length = GCPnts_AbscissaPoint::Length(curve);
    const GCPnts_AbscissaPoint along(curve, share * length, curve.FirstParameter());
    return along.IsDone() ? along.Parameter()
                          : curve.FirstParameter() + share * (curve.LastParameter() - curve.FirstParameter());
}

/// The parameter on the 3D curve of `whole` nearest the middle of `piece`; none where it projects nowhere.
std::optional<double> middle_on(const TopoDS_Edge& piece, const TopoDS_Edge& whole) {
    const BRepAdaptor_Curve part(piece);
    const gp_Pnt mid = part.Value(0.5 * (part.FirstParameter() + part.LastParameter()));
    double first = 0.0;
    double last = 0.0;
    const occ::handle<Geom_Curve> curve = BRep_Tool::Curve(whole, first, last);
    GeomAPI_ProjectPointOnCurve nearest(mid, curve, first, last);
    if (nearest.NbPoints() == 0) return std::nullopt;
    return nearest.LowerDistanceParameter();
}

}  // namespace

std::unique_ptr<QymShape> qym_spans_cut(const QymContext& cx, const QymShape& body, const std::vector<QymName>& names,
                                        const QymSpans& asked, std::vector<QymSpanWindow>& windows) {
    BRep_Builder builder;
    TopoDS_Compound cuts;
    builder.MakeCompound(cuts);
    std::vector<SpanOn> spans;
    for (const QymName& name : names) {
        for (const QymFoundByName& one : qym_find_by_name(body, TopAbs_EDGE, name).found) {
            const TopoDS_Edge edge = TopoDS::Edge(one.element);
            const QymLabel* label = body.edges.Seek(edge);
            if (label == nullptr) continue;
            const BRepAdaptor_Curve curve(edge);
            const auto own = asked.own.find(name.bits);
            const QymSpanShares shares = own != asked.own.end() ? own->second : asked.shares;
            const double from = at_share(curve, shares.start);
            const double to = at_share(curve, shares.end);
            spans.push_back(SpanOn{edge, *label, from, to});
            windows.push_back(QymSpanWindow{name, curve.FirstParameter(), curve.LastParameter(),
                                            curve.Value(curve.FirstParameter()), curve.Value(curve.LastParameter())});
            if (inside(shares.start)) builder.Add(cuts, BRepBuilderAPI_MakeVertex(curve.Value(from)).Vertex());
            if (inside(shares.end)) builder.Add(cuts, BRepBuilderAPI_MakeVertex(curve.Value(to)).Vertex());
        }
    }
    if (spans.empty()) return nullptr;
    BRepAlgoAPI_Splitter splitter;
    QymShapeList args;
    QymShapeList tools;
    args.Append(body.shape);
    tools.Append(cuts);
    if (!qym_boolean_many(splitter, cx, args, tools, QymGaps::Kept) || splitter.HasErrors()) return nullptr;
    QymBuilderHistory history(splitter);
    QymResultSpec spec;
    spec.operands.push_back(QymOperand{&body, QymCarry::Everything, "fillet/span"});
    // the label of each edge on its middle piece, and on no other: the carrying hands it to one piece of the edge,
    // whichever the history lists first
    spec.recipe = [&](QymShape& made, QymCounters&) {
        for (const SpanOn& span : spans) {
            for (QymShapeList::Iterator it(splitter.Modified(span.edge)); it.More(); it.Next()) {
                if (it.Value().ShapeType() != TopAbs_EDGE) continue;
                const TopoDS_Edge piece = TopoDS::Edge(it.Value());
                const std::optional<double> t = middle_on(piece, span.edge);
                made.edges.UnBind(piece);
                if (t && *t > std::min(span.from, span.to) && *t < std::max(span.from, span.to))
                    made.edges.Bind(piece, span.label);
            }
        }
    };
    return qym_result(history, splitter.Shape(), spec);
}
