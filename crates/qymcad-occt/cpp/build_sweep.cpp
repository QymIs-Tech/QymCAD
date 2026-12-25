// THE TOOLS FROM PROFILES, part two: the revolve, the sweep along a path, where a sweep will run (asked for its
// preview), and the loft through sections. Like the prism (`build.cpp`), each builds ONLY its tool; the boolean with
// the body is the separate call `qym_build_boolean`. The regions of a revolve and a sweep are read, fused and labelled
// by the one way of `build.cpp` (`qym_islands_swept`); a path and a section are read by its reader of chains.

#include <BRepAdaptor_CompCurve.hxx>
#include <BRepAlgoAPI_Cut.hxx>
#include <BRepGProp.hxx>
#include <BRep_Tool.hxx>
#include <GProp_GProps.hxx>
#include <BRepAdaptor_Curve.hxx>
#include <BRepBuilderAPI_Copy.hxx>
#include <BRepBuilderAPI_MakeVertex.hxx>
#include <BRepBuilderAPI_MakeWire.hxx>
#include <BRepOffsetAPI_MakePipe.hxx>
#include <BRepOffsetAPI_MakePipeShell.hxx>
#include <BRepTools.hxx>
#include <BRepOffsetAPI_ThruSections.hxx>
#include <BRepPrimAPI_MakeRevol.hxx>
#include <BRepPrimAPI_MakeSweep.hxx>
#include <BRepTools_WireExplorer.hxx>
#include <BRep_Builder.hxx>
#include <TopExp.hxx>
#include <TopTools_ShapeMapHasher.hxx>
#include <NCollection_IndexedMap.hxx>
#include <TopoDS.hxx>
#include <TopoDS_Compound.hxx>
#include <TopoDS_Face.hxx>
#include <algorithm>

#include "blend_tools.hpp"
#include "build.hpp"
#include "histories.hpp"
#include <NCollection_List.hxx>
#include <TopoDS_Shape.hxx>
#include "collections.hpp"

namespace {

/// How far off the plane of a profile its axis of revolution may lean and still lie in it, as the sine of the angle:
/// an axis taken from an edge of a body is a unit vector to rounding, 1e-12 off; one leaning by more crosses the plane.
constexpr double QYM_AXIS_IN_PLANE = 1e-7;
/// Points per edge where a profile is tested against its axis.
constexpr int QYM_SIDE_SAMPLES = 12;
/// An end of a path stands on the plane of a profile within 1e-4 mm.
constexpr double QYM_END_ON_PLANE = 1e-4;
/// The least angle between the path and the plane of the profile for the profile to stay where it is drawn (1 deg): a
/// tangent lying in the plane would run the profile along itself into a body of no thickness.
const double QYM_LEAVES_PLANE = std::sin(M_PI / 180.0);
/// A direction shorter than this has none: a path whose first piece is of zero length.
constexpr double QYM_NO_DIRECTION = 1e-9;
/// A whole turn written in degrees and turned into radians misses 2 pi by rounding: within this it is the whole turn.
constexpr double QYM_WHOLE_TURN_ROUNDING = 1e-12;
/// The precision a loft approximates its surface through the sections to.
constexpr double QYM_LOFT_PRECISION = 1.0e-6;

/// Two pieces of a path meet smoothly where their directions at the joint stand within this angle (radians); past it
/// the joint is a corner. A tangent joint a sketch solve lays stands within 1e-9 of it; a corner a person draws turns
/// by degrees. Between them, a path read from a file a few micro-radians off tangent is mitred: a mitre stands off the
/// smooth run by half the width of the profile times the angle, 5e-6 mm on a profile 10 mm across at 1e-6 rad.
constexpr double QYM_SMOOTH_JOINT = 1e-6;

QymStatus path_broken(QymPathFault fault, const char* what) {
    QymReasonFacts facts = qym_facts();
    facts.path_broken.fault = fault;
    return qym_refuse_with(QymReason::PathBroken, facts, "sweep/path", what);
}

// --- the revolve -----------------------------------------------------------------------------------------------------

/// Whether a face of the profile lies on both sides of the axis in its plane; touching it is allowed.
bool crosses_axis(const QymContext& cx, const TopoDS_Face& face, const gp_Ax1& axis, const gp_Dir& normal) {
    const gp_Vec side = gp_Vec(normal).Crossed(gp_Vec(axis.Direction()));
    double lo = 0.0;
    double hi = 0.0;
    for (TopExp_Explorer ex(face, TopAbs_EDGE); ex.More(); ex.Next()) {
        BRepAdaptor_Curve c(TopoDS::Edge(ex.Current()));
        for (int i = 0; i <= QYM_SIDE_SAMPLES; ++i) {
            const double t = c.FirstParameter() + (c.LastParameter() - c.FirstParameter()) * i / QYM_SIDE_SAMPLES;
            const double d = gp_Vec(axis.Location(), c.Value(t)).Dot(side);
            lo = std::min(lo, d);
            hi = std::max(hi, d);
        }
    }
    return lo < -cx.tolerances.same_point && hi > cx.tolerances.same_point;
}

}  // namespace

extern "C" QymStatus qym_build_revolve(const QymContext* cx, const QymRevolveAsk* ask, QymShape** out) noexcept {
    if (out != nullptr) *out = nullptr;
    return qym_guarded("revolve", [&]() -> QymStatus {
        const QymStatus need = qym_need("revolve", {{"null context", cx}, {"null request", ask}, {"null output", out}});
        if (!qym_is_ok(need)) return need;
        if (!(ask->angle > 0.0)) return qym_not_above_zero(QymSizeName::Angle, "revolve");
        // PAST A WHOLE TURN IS NO REVOLVE: the operation refuses such an angle in words before the kernel is asked, so
        // one arriving here is a broken contract, refused rather than taken silently as the whole turn
        if (ask->angle > 2.0 * M_PI + QYM_WHOLE_TURN_ROUNDING)
            return qym_fault("revolve", "an angle past a whole turn reached the kernel");
        const double angle = std::min(ask->angle, 2.0 * M_PI);
        gp_Ax3 plane;
        if (!qym_ax3(ask->profiles.plane, plane)) return qym_fault("revolve", "the sketch plane has no axes");
        gp_Ax1 axis;
        if (!qym_ax1(ask->axis, axis)) return qym_fault("revolve", "the axis has no direction");
        if (std::abs(axis.Direction().Dot(plane.Direction())) > QYM_AXIS_IN_PLANE)
            return qym_refuse(QymReason::AxisAcrossProfilePlane, "revolve",
                              "the axis does not lie in the sketch plane");
        gp_Ax3 from = plane;
        gp_Ax1 about = axis;
        switch (ask->way) {
            case QymWay::Forward:
                break;
            case QymWay::Backward:
                about.Reverse();
                break;
            // half each way: the profile is read onto its plane turned back by half the angle, and turned forward
            case QymWay::BothWays:
                from.Rotate(axis, -0.5 * angle);
                break;
            default:
                return qym_fault("revolve", "unknown way");
        }
        const QymIslandSweep sweep = [&](const TopoDS_Face& face, std::unique_ptr<BRepPrimAPI_MakeSweep>& made) {
            if (crosses_axis(*cx, face, axis, from.Direction()))
                return qym_refuse(QymReason::ProfileCrossesAxis, "revolve",
                                  "the profile lies on both sides of the axis");
            auto mk = std::make_unique<BRepPrimAPI_MakeRevol>(face, about, angle);
            if (!mk->IsDone()) return qym_refuse(QymReason::EmptyResult, "revolve/build", "the region did not revolve");
            made = std::move(mk);
            return qym_ok();
        };
        std::unique_ptr<QymShape> made;
        const QymStatus built =
            qym_islands_swept(*cx, from, ask->profiles.regions, QymFaceRole::Revolved, sweep, QymIslandFinish(), made);
        if (!qym_is_ok(built)) return built;
        return qym_hand_out(std::move(made), out, "revolve/result");
    });
}

// --- the path of a sweep ---------------------------------------------------------------------------------------------

namespace {

/// THE PATH OF A SWEEP ALONG EDGES OF A BODY: the chain the named edges join into, end to end, in the body's own place.
/// The body is only read: the chain is joined from a copy of the edges taken, which keeps their shared ends shared.
QymStatus chain_of_edges(const QymEdgesPath& path, TopoDS_Wire& spine) {
    if (!qym_alive(path.body)) return qym_not_held(QymInput::PathBody, "sweep/edges");
    if (!qym_slice_ok(path.edges)) return qym_fault("sweep/edges", "null edge list");
    if (path.edges.len == 0) return qym_nothing_named(QymNamed::PathEdges, "sweep/edges");
    const QymByName by = qym_find_by_name(*path.body, TopAbs_EDGE, path.edges);
    if (by.lost.missing > 0) {
        QymReasonFacts facts = qym_facts();
        facts.path_edges_lost.missing = by.lost.missing;
        return qym_refuse_with(QymReason::PathEdgesLost, facts, "sweep/edges",
                               "an edge named as the path is not on the body");
    }
    BRep_Builder bb;
    TopoDS_Compound taken;
    bb.MakeCompound(taken);
    for (const QymFoundByName& one : by.found) bb.Add(taken, one.element);
    const uint32_t found = static_cast<uint32_t>(by.found.size());
    BRepBuilderAPI_Copy copied(taken);
    QymShapeList edges;
    for (TopExp_Explorer ex(copied.Shape(), TopAbs_EDGE); ex.More(); ex.Next()) edges.Append(ex.Current());
    BRepBuilderAPI_MakeWire mw;
    mw.Add(edges);
    if (!mw.IsDone())
        return qym_refuse(QymReason::PathEdgesApart, "sweep/edges", "the edges of the path do not join end to end");
    uint32_t joined = 0;
    for (TopExp_Explorer ex(mw.Wire(), TopAbs_EDGE); ex.More(); ex.Next()) ++joined;
    // a kernel handed edges that branch or stand apart sweeps a part of them
    if (joined != found)
        return qym_refuse(QymReason::PathEdgesApart, "sweep/edges", "the edges of the path branch or stand apart");
    spine = mw.Wire();
    return qym_ok();
}

/// The path of a sweep in the world, from a sketch or from edges of a body.
QymStatus path_of(const QymContext& cx, const QymSweepPath& path, TopoDS_Wire& spine) {
    if (path.tag == QymSweepPathTag::Edges) return chain_of_edges(path.edges, spine);
    if (path.tag != QymSweepPathTag::Sketch) return qym_fault("sweep/path", "unknown path");
    gp_Ax3 plane;
    if (!qym_ax3(path.sketch.plane, plane)) return qym_fault("sweep/path", "the path's plane has no axes");
    QymBuiltLoop chain;
    const QymStatus read = qym_chain_build(cx, plane, path.sketch.wire, QymFaceRole::Swept, chain);
    if (read.reason == QymReason::NoProfile) return path_broken(QymPathFault::TooShort, "the path has no edge");
    if (read.reason == QymReason::ProfileNotClosed)
        return path_broken(QymPathFault::NotJoined, "the curves do not join");
    if (!qym_is_ok(read)) return read;
    spine = chain.wire;
    return qym_ok();
}

/// The same wire run from its other end: its edges in the opposite order, each turned round.
TopoDS_Wire reversed_wire(const TopoDS_Wire& w) {
    std::vector<TopoDS_Edge> edges;
    for (BRepTools_WireExplorer ex(w); ex.More(); ex.Next()) edges.push_back(ex.Current());
    BRepBuilderAPI_MakeWire mk;
    for (auto it = edges.rbegin(); it != edges.rend(); ++it) mk.Add(TopoDS::Edge(it->Reversed()));
    return mk.IsDone() ? mk.Wire() : TopoDS_Wire();
}

/// WHERE THE PROFILE OF A SWEEP STANDS AND WHICH END THE PATH RUNS FROM: `move` carries the profile, drawn on `drawn`,
/// to where the body starts, and `spine` comes back run from that end.
///
/// THE PROFILE STAYS WHERE IT IS DRAWN when an end of the path lies on its plane and leaves the plane across it: the
/// body starts at the profile and follows the path from that end. Reported behaviour: a triangle drawn on a face at the
/// start of an arc was carried by its sketch's origin to the start of the path, 32 mm off, and turned about the tangent
/// by a basis taken from the world axes - the body stood elsewhere and turned over. A profile drawn away from the path
/// - its plane meets neither end, or holds the tangent there - is carried to the start of the path, its sketch's origin
/// onto it, by the smallest turn from its normal to the tangent, so it keeps the way it was drawn about the path. The
/// sweep and the preview of it ask this one rule.
QymStatus sweep_start(const gp_Ax3& drawn, TopoDS_Wire& spine, gp_Trsf& move) {
    const gp_Pnt o = drawn.Location();
    const gp_Dir n = drawn.Direction();
    BRepAdaptor_CompCurve cc(spine);
    gp_Pnt p0;
    gp_Pnt p1;
    gp_Vec t0;
    gp_Vec t1;
    cc.D1(cc.FirstParameter(), p0, t0);
    cc.D1(cc.LastParameter(), p1, t1);
    if (t0.Magnitude() < QYM_NO_DIRECTION)
        return path_broken(QymPathFault::NoStartDirection, "the first piece of the path is of zero length");
    const auto meets = [&](const gp_Pnt& p, const gp_Vec& t) {
        return std::abs(gp_Vec(o, p).Dot(gp_Vec(n))) <= QYM_END_ON_PLANE && t.Magnitude() > QYM_NO_DIRECTION &&
               std::abs(gp_Dir(t).Dot(n)) > QYM_LEAVES_PLANE;
    };
    move = gp_Trsf();
    if (meets(p0, t0)) return qym_ok();
    if (meets(p1, t1)) {
        spine = reversed_wire(spine);
        if (spine.IsNull()) return path_broken(QymPathFault::NotJoined, "the path could not be run from its other end");
        return qym_ok();
    }
    const gp_Dir z(t0);
    gp_Trsf turn;
    const gp_Vec about = gp_Vec(n).Crossed(gp_Vec(z));
    if (about.Magnitude() > QYM_NO_DIRECTION) {
        turn.SetRotation(gp_Ax1(o, gp_Dir(about)), gp_Vec(n).Angle(gp_Vec(z)));
    } else if (n.Dot(z) < 0.0) {
        // the normal against the tangent: half a turn about the profile's own X keeps it drawn the same way
        turn.SetRotation(gp_Ax1(o, drawn.XDirection()), M_PI);
    }
    gp_Trsf shift;
    shift.SetTranslation(o, p0);
    move = shift * turn;
    return qym_ok();
}

/// The direction of `edge` at its start or end as it runs along the wire (its orientation taken into account).
gp_Vec way_at(const TopoDS_Edge& edge, bool at_end) {
    BRepAdaptor_Curve c(edge);
    const bool reversed = edge.Orientation() == TopAbs_REVERSED;
    const bool last = at_end != reversed;
    gp_Pnt p;
    gp_Vec t;
    c.D1(last ? c.LastParameter() : c.FirstParameter(), p, t);
    return reversed ? -t : t;
}

/// Whether the end of `before` and the start of `after` turn there rather than run on smoothly.
bool turns(const TopoDS_Edge& before, const TopoDS_Edge& after) {
    const gp_Vec out = way_at(before, true);
    const gp_Vec in = way_at(after, false);
    return out.Magnitude() > QYM_NO_DIRECTION && in.Magnitude() > QYM_NO_DIRECTION && out.Angle(in) > QYM_SMOOTH_JOINT;
}

/// Whether two pieces of `spine` meet at a corner rather than smoothly: one end's direction off the next start's, the
/// last piece of a closed path and the first among them.
bool cornered(const TopoDS_Wire& spine) {
    TopoDS_Edge first;
    TopoDS_Edge before;
    for (BRepTools_WireExplorer ex(spine); ex.More(); ex.Next()) {
        const TopoDS_Edge& edge = ex.Current();
        if (first.IsNull()) first = edge;
        if (!before.IsNull() && turns(before, edge)) return true;
        before = edge;
    }
    return BRep_Tool::IsClosed(spine) && !first.IsNull() && !first.IsSame(before) && turns(before, first);
}

/// One loop of a profile run round the corners of `spine`, mitred, and closed into a solid; null where it does not.
std::unique_ptr<BRepOffsetAPI_MakePipeShell> mitred_run(const TopoDS_Wire& spine, const TopoDS_Wire& loop) {
    auto run = std::make_unique<BRepOffsetAPI_MakePipeShell>(spine);
    run->SetTransitionMode(BRepBuilderAPI_RightCorner);
    run->Add(loop);
    run->Build();
    if (!run->IsDone() || !run->MakeSolid() || run->Shape().IsNull()) return nullptr;
    if (qym_kind_of(run->Shape()) != QymBodyKind::Solid) return nullptr;
    // a loop run the wrong way round closes a solid turned inside out, which a cut would add rather than take away:
    // such a run refuses the whole sweep rather than build a wrong one
    GProp_GProps props;
    BRepGProp::VolumeProperties(run->Shape(), props);
    if (!(props.Mass() > 0.0)) return nullptr;
    return run;
}

/// A PROFILE WITH HOLES RUN ROUND CORNERS: the outer loop and each hole run alone, mitred, the holes cut out of the
/// outer one. It answers as one sweep - the caps and the walls of every loop are found through the cut - so the faces
/// take their names as a run of the whole face does.
class MitredWithHoles : public BRepPrimAPI_MakeSweep {
public:
    MitredWithHoles(std::vector<std::unique_ptr<BRepOffsetAPI_MakePipeShell>> runs,
                    std::unique_ptr<BRepAlgoAPI_Cut> cut)
        : runs_(std::move(runs)), cut_(std::move(cut)) {
        myShape = cut_->Shape();
        Done();
    }
    TopoDS_Shape FirstShape() override { return first_image(runs_.front()->FirstShape()); }
    TopoDS_Shape LastShape() override { return first_image(runs_.front()->LastShape()); }
    const QymShapeList& Generated(const TopoDS_Shape& s) override {
        myGenerated.Clear();
        for (const auto& run : runs_)
            for (QymShapeList::Iterator it(run->Generated(s)); it.More(); it.Next())
                images(it.Value(), myGenerated);
        return myGenerated;
    }

private:
    /// What `f` became in the cut, appended to `into`: itself where the cut left it as it was.
    void images(const TopoDS_Shape& f, QymShapeList& into) {
        if (f.IsNull() || cut_->IsDeleted(f)) return;
        const QymShapeList& mods = cut_->Modified(f);
        if (mods.IsEmpty()) {
            into.Append(f);
            return;
        }
        for (QymShapeList::Iterator it(mods); it.More(); it.Next()) into.Append(it.Value());
    }
    /// The first face `f` became in the cut, in a list of its own: a list `Generated` handed out stays as it was.
    TopoDS_Shape first_image(const TopoDS_Shape& f) {
        QymShapeList found;
        images(f, found);
        return found.IsEmpty() ? TopoDS_Shape() : found.First();
    }
    std::vector<std::unique_ptr<BRepOffsetAPI_MakePipeShell>> runs_;
    std::unique_ptr<BRepAlgoAPI_Cut> cut_;
};

}  // namespace

// --- the sweep -------------------------------------------------------------------------------------------------------

extern "C" QymStatus qym_build_sweep(const QymContext* cx, const QymSweepAsk* ask, QymShape** out) noexcept {
    if (out != nullptr) *out = nullptr;
    return qym_guarded("sweep", [&]() -> QymStatus {
        const QymStatus need = qym_need("sweep", {{"null context", cx}, {"null request", ask}, {"null output", out}});
        if (!qym_is_ok(need)) return need;
        gp_Ax3 drawn;
        if (!qym_ax3(ask->profiles.plane, drawn)) return qym_fault("sweep", "the sketch plane has no axes");
        TopoDS_Wire spine;
        QymStatus step = path_of(*cx, ask->path, spine);
        if (!qym_is_ok(step)) return step;
        gp_Trsf move;
        step = sweep_start(drawn, spine, move);
        if (!qym_is_ok(step)) return step;
        const bool corners = cornered(spine);
        const QymIslandSweep sweep = [&](const TopoDS_Face& face, std::unique_ptr<BRepPrimAPI_MakeSweep>& made) {
            // A PATH WITH CORNERS IS MITRED: the profile runs along each piece and meets the next on the plane halving
            // the corner, as a sweep in another CAD turns a corner. Run whole through a corner, the face of a square
            // swept up 10 and on 5 crossed itself there and the solid could not be oriented. The shell of a mitred
            // run takes one loop: a profile with holes runs each loop alone and the holes are cut out.
            if (corners) {
                const TopoDS_Wire outer = BRepTools::OuterWire(face);
                std::vector<std::unique_ptr<BRepOffsetAPI_MakePipeShell>> runs;
                runs.push_back(mitred_run(spine, outer));
                QymShapeList holes;
                for (TopExp_Explorer ex(face, TopAbs_WIRE); ex.More(); ex.Next()) {
                    const TopoDS_Wire& loop = TopoDS::Wire(ex.Current());
                    if (loop.IsSame(outer)) continue;
                    runs.push_back(mitred_run(spine, loop));
                    if (runs.back()) holes.Append(runs.back()->Shape());
                }
                if (std::any_of(runs.begin(), runs.end(), [](const auto& run) { return !run; }))
                    return qym_refuse(QymReason::SweepNotBuilt, "sweep/pipe",
                                      "the profile could not be run round the corners of the path");
                if (holes.IsEmpty()) {
                    made = std::move(runs.front());
                    return qym_ok();
                }
                auto cut = std::make_unique<BRepAlgoAPI_Cut>();
                QymShapeList args;
                args.Append(runs.front()->Shape());
                if (!qym_boolean_many(*cut, *cx, args, holes, QymGaps::Kept) ||
                    qym_kind_of(cut->Shape()) != QymBodyKind::Solid)
                    return qym_refuse(QymReason::SweepProfileLost, "sweep/pipe",
                                      "the holes of the profile could not be cut round the corners of the path");
                made = std::make_unique<MitredWithHoles>(std::move(runs), std::move(cut));
                return qym_ok();
            }
            auto mk = std::make_unique<BRepOffsetAPI_MakePipe>(spine, face);
            mk->Build();
            if (!mk->IsDone() || mk->Shape().IsNull())
                return qym_refuse(QymReason::SweepNotBuilt, "sweep/pipe",
                                  "the profile could not be run along the path");
            // a face run along a path gives a solid, its holes cavities; anything less lost the profile on the way
            if (qym_kind_of(mk->Shape()) != QymBodyKind::Solid)
                return qym_refuse(QymReason::SweepProfileLost, "sweep/pipe",
                                  "the profile did not stay a face along the path");
            made = std::move(mk);
            return qym_ok();
        };
        std::unique_ptr<QymShape> made;
        const QymStatus built = qym_islands_swept(*cx, drawn.Transformed(move), ask->profiles.regions,
                                                  QymFaceRole::Swept, sweep, QymIslandFinish(), made);
        if (!qym_is_ok(built)) return built;
        return qym_hand_out(std::move(made), out, "sweep/result");
    });
}

// --- the loft --------------------------------------------------------------------------------------------------------

namespace {

/// The centre of a loop of a section, by the length of its edges: what a hole is matched to the hole of the next
/// section by.
gp_Pnt loop_centre(const TopoDS_Wire& wire) {
    GProp_GProps props;
    BRepGProp::LinearProperties(wire, props);
    return props.CentreOfMass();
}

/// A HOLE RUN THROUGH THE SECTIONS OF A SOLID LOFT: its loops in order, one a section, from the section `first`.
struct HoleChain {
    size_t first = 0;
    std::vector<const QymBuiltLoop*> loops;
};

/// One hole of a section and one chain it may carry on, the distance between their centres.
struct HolePair {
    double far_off = 0.0;
    size_t chain = 0;
    size_t hole = 0;
};

/// THE CHAINS THE HOLES OF A SOLID LOFT RUN ALONG: each hole of the first section starts a chain; in each next section
/// the holes and the chains of the section before are paired nearest centre first, each taken once - a hole left
/// unpaired starts a chain of its own, a chain left unpaired ends. Sections of different counts of holes are lofted:
/// a ring lofted onto a disc closes its hole on the way.
std::vector<HoleChain> hole_chains(const std::vector<QymBuiltWire>& sections) {
    std::vector<HoleChain> chains;
    std::vector<size_t> open;
    for (size_t at = 0; at < sections.size(); ++at) {
        const std::vector<QymBuiltLoop>& holes = sections[at].holes;
        std::vector<HolePair> pairs;
        for (size_t c = 0; c < open.size(); ++c) {
            const gp_Pnt from = loop_centre(chains[open[c]].loops.back()->wire);
            for (size_t k = 0; k < holes.size(); ++k)
                pairs.push_back(HolePair{from.Distance(loop_centre(holes[k].wire)), c, k});
        }
        std::stable_sort(pairs.begin(), pairs.end(),
                         [](const HolePair& a, const HolePair& b) { return a.far_off < b.far_off; });
        std::vector<bool> chain_taken(open.size(), false);
        std::vector<bool> hole_taken(holes.size(), false);
        std::vector<size_t> next;
        for (const HolePair& pair : pairs) {
            if (chain_taken[pair.chain] || hole_taken[pair.hole]) continue;
            chain_taken[pair.chain] = true;
            hole_taken[pair.hole] = true;
            chains[open[pair.chain]].loops.push_back(&holes[pair.hole]);
            next.push_back(open[pair.chain]);
        }
        for (size_t k = 0; k < holes.size(); ++k) {
            if (hole_taken[k]) continue;
            chains.push_back(HoleChain{at, {&holes[k]}});
            next.push_back(chains.size() - 1);
        }
        open = std::move(next);
    }
    return chains;
}

/// The point where a hole closes on the plane of a section beside it: the centre of its loop dropped onto that plane.
TopoDS_Vertex closing_point(const QymBuiltLoop& loop, const gp_Ax3& plane) {
    const gp_Pnt centre = loop_centre(loop.wire);
    const gp_Vec normal(plane.Direction());
    const double depth = gp_Vec(plane.Location(), centre).Dot(normal);
    return BRepBuilderAPI_MakeVertex(centre.Translated(-depth * normal)).Vertex();
}

/// ONE RUN OF A LOFT THROUGH LOOPS IN ORDER: through the sections alone (`ThruSections`, smooth or ruled), or along a
/// path (`MakePipeShell`, each loop where it stands on the path). Both are asked alike - a loop or a point added, the
/// run built, the faces an edge of a loop generated - so the outer run and the runs of the holes are one code.
class LoftRun {
public:
    /// A run along `spine` (null: through the sections alone), making `result`; its walls as `walls` say through the
    /// sections alone - along a path the walls follow the path, smooth or ruled alike.
    LoftRun(const TopoDS_Wire* spine, QymLoftResult result, QymLoftWalls walls)
        : solid_(result == QymLoftResult::Solid) {
        if (spine != nullptr) {
            pipe_ = std::make_unique<BRepOffsetAPI_MakePipeShell>(*spine);
        } else {
            thru_ = std::make_unique<BRepOffsetAPI_ThruSections>(solid_, walls == QymLoftWalls::Ruled,
                                                                 QYM_LOFT_PRECISION);
        }
    }
    void add(const TopoDS_Wire& loop) {
        if (pipe_) {
            pipe_->Add(loop, false, false);
        } else {
            thru_->AddWire(loop);
        }
    }
    void add(const TopoDS_Vertex& point) {
        if (pipe_) {
            pipe_->Add(point, false, false);
        } else {
            thru_->AddVertex(point);
        }
    }
    /// Whether the run built: a solid closed where one was asked.
    bool build() {
        if (thru_) {
            thru_->Build();
            return thru_->IsDone() && !thru_->Shape().IsNull();
        }
        pipe_->Build();
        if (!pipe_->IsDone() || pipe_->Shape().IsNull()) return false;
        if (!solid_) return true;
        if (!pipe_->MakeSolid() || qym_kind_of(pipe_->Shape()) != QymBodyKind::Solid) return false;
        // a loop run the wrong way round along the path - a hole, run against its outline, or one that opens from a
        // point - closes a solid turned inside out, which a cut would add rather than take away: it is turned the
        // right way out; one that closes no volume is no run
        GProp_GProps props;
        BRepGProp::VolumeProperties(pipe_->Shape(), props);
        if (props.Mass() < 0.0) turned_ = pipe_->Shape().Reversed();
        return props.Mass() != 0.0;
    }
    TopoDS_Shape shape() const {
        if (thru_) return thru_->Shape();
        return turned_.IsNull() ? pipe_->Shape() : turned_;
    }
    TopoDS_Shape first() { return thru_ ? thru_->FirstShape() : pipe_->FirstShape(); }
    TopoDS_Shape last() { return thru_ ? thru_->LastShape() : pipe_->LastShape(); }
    /// The faces `edge` of a loop generated, appended to `into`.
    void generated(const TopoDS_Edge& edge, QymShapeList& into) {
        if (thru_) {
            const TopoDS_Shape face = thru_->GeneratedFace(edge);
            if (!face.IsNull()) into.Append(face);
            return;
        }
        for (QymShapeList::Iterator it(pipe_->Generated(edge)); it.More(); it.Next()) into.Append(it.Value());
    }

private:
    bool solid_;
    std::unique_ptr<BRepOffsetAPI_ThruSections> thru_;
    std::unique_ptr<BRepOffsetAPI_MakePipeShell> pipe_;
    TopoDS_Shape turned_;
};

}  // namespace

extern "C" QymStatus qym_build_loft(const QymContext* cx, const QymLoftAsk* ask, QymShape** out) noexcept {
    if (out != nullptr) *out = nullptr;
    return qym_guarded("loft", [&]() -> QymStatus {
        const QymStatus need = qym_need("loft", {{"null context", cx}, {"null request", ask}, {"null output", out}});
        if (!qym_is_ok(need)) return need;
        if (!qym_slice_ok(ask->sections)) return qym_fault("loft", "null section list");
        const uint32_t given = static_cast<uint32_t>(ask->sections.len);
        if (given < 2) {
            QymReasonFacts facts = qym_facts();
            facts.loft_needs_two_sections.given = given;
            return qym_refuse_with(QymReason::LoftNeedsTwoSections, facts, "loft", "a loft needs two sections or more");
        }
        if (ask->walls != QymLoftWalls::Smooth && ask->walls != QymLoftWalls::Ruled)
            return qym_fault("loft", "unknown walls");
        if (ask->result != QymLoftResult::Solid && ask->result != QymLoftResult::Surface)
            return qym_fault("loft", "unknown result");
        const bool solid = ask->result == QymLoftResult::Solid;
        // ALONG A PATH: the sections run along it, each where it stands, as a sweep through several profiles
        TopoDS_Wire spine;
        if (ask->path != nullptr) {
            const QymStatus read = path_of(*cx, *ask->path, spine);
            if (!qym_is_ok(read)) return read;
        }
        const TopoDS_Wire* along = ask->path != nullptr ? &spine : nullptr;
        LoftRun gen(along, ask->result, ask->walls);
        // A face between sections is labelled after the edge of THE FIRST section that generated it (`GeneratedFace`):
        // it has no other source in the recipe, and a number in the walk would drift with any edit. A solid reads each
        // section whole, its holes too, by the one reader of a profile (`qym_wire_build`, as an extrusion reads a
        // region); a surface runs through the outer loops alone.
        std::vector<QymBuiltWire> read;
        std::vector<gp_Ax3> planes;
        uint32_t at = 0;
        for (const QymPlacedWire& section : qym_items(ask->sections)) {
            ++at;
            QymReasonFacts facts = qym_facts();
            facts.section_not_closed.section = at;
            facts.section_not_closed.of = given;
            gp_Ax3 plane;
            if (!qym_ax3(section.plane, plane)) return qym_fault("loft/section", "a section's plane has no axes");
            QymBuiltWire built;
            const QymStatus status = solid
                ? qym_wire_build(*cx, plane, section.wire, QymFaceRole::Lofted, 0, built)
                : qym_chain_build(*cx, plane, section.wire, QymFaceRole::Lofted, built.outer);
            if (status.reason == QymReason::NoProfile || status.reason == QymReason::ProfileNotClosed)
                return qym_refuse_with(QymReason::SectionNotClosed, facts, "loft/section", "the section did not join");
            if (!qym_is_ok(status)) return status;
            // a solid is closed by its sections: each loop has to close
            if (solid && !BRep_Tool::IsClosed(built.outer.wire))
                return qym_refuse_with(QymReason::SectionNotClosed, facts, "loft/section",
                                       "the section does not close");
            gen.add(built.outer.wire);
            read.push_back(std::move(built));
            planes.push_back(plane);
        }
        if (!gen.build())
            return qym_refuse(QymReason::LoftNotBuilt, "loft/build", "no surface could be run through these sections");
        // each hole of the sections lofted along its chain, as a solid of its own, and cut out of the outer loft; a
        // chain that starts after the first section or ends before the last closes to a point on the section beside it
        const std::vector<HoleChain> chains = hole_chains(read);
        std::vector<std::unique_ptr<LoftRun>> holes;
        QymShapeList tools;
        // along a path a run cannot start from a point (measured: a disc onto a ring along an arc, the pipe of the
        // hole not built): a hole that opens from a point runs the path backwards, its point last
        const TopoDS_Wire backwards = along != nullptr ? reversed_wire(spine) : TopoDS_Wire();
        for (const HoleChain& chain : chains) {
            const size_t last = chain.first + chain.loops.size() - 1;
            const bool opens = chain.first > 0;
            const bool closes = last + 1 < planes.size();
            const bool back = along != nullptr && opens && !closes;
            auto hole = std::make_unique<LoftRun>(back ? &backwards : along, QymLoftResult::Solid, ask->walls);
            if (back) {
                for (auto it = chain.loops.rbegin(); it != chain.loops.rend(); ++it) hole->add((*it)->wire);
                hole->add(closing_point(*chain.loops.front(), planes[chain.first - 1]));
            } else {
                if (opens) hole->add(closing_point(*chain.loops.front(), planes[chain.first - 1]));
                for (const QymBuiltLoop* loop : chain.loops) hole->add(loop->wire);
                if (closes) hole->add(closing_point(*chain.loops.back(), planes[last + 1]));
            }
            if (!hole->build())
                return qym_refuse(QymReason::LoftNotBuilt, "loft/hole", "no surface could be run through the holes");
            tools.Append(hole->shape());
            holes.push_back(std::move(hole));
        }
        TopoDS_Shape res = gen.shape();
        std::unique_ptr<BRepAlgoAPI_Cut> cut;
        if (!tools.IsEmpty()) {
            QymShapeList args;
            args.Append(res);
            cut = std::make_unique<BRepAlgoAPI_Cut>();
            if (!qym_boolean_many(*cut, *cx, args, tools, QymGaps::Kept))
                return qym_refuse(QymReason::LoftNotBuilt, "loft/holes", "the holes could not be cut through the loft");
            res = cut->Shape();
        }
        // the faces of the lofts as the cut left them (`qym_left_in`): the face itself, or the pieces it was cut into
        std::unique_ptr<QymBuilderHistory> history = cut ? std::make_unique<QymBuilderHistory>(*cut) : nullptr;
        std::unique_ptr<QymShape> made = qym_born(res, [&](QymShape& q, QymCounters&) {
            QymShapeIndex held;
            TopExp::MapShapes(res, TopAbs_FACE, held);
            const auto bind = [&](const TopoDS_Shape& source, const QymLabel& label) {
                if (source.IsNull()) return;
                QymShapeList kept;
                if (history) {
                    qym_left_in(held, *history, source, kept);
                } else if (held.Contains(source)) {
                    kept.Append(source);
                }
                for (QymShapeList::Iterator it(kept); it.More(); it.Next()) {
                    const TopoDS_Shape& f = it.Value();
                    if (f.ShapeType() == TopAbs_FACE && held.Contains(f) && !q.faces.IsBound(f)) q.faces.Bind(f, label);
                }
            };
            if (solid) {
                bind(gen.first(), qym_role(QymFaceRole::CapStart, 0, 0));
                bind(gen.last(), qym_role(QymFaceRole::CapEnd, 0, 0));
            }
            const auto bind_walls = [&](LoftRun& run, const QymBuiltLoop& loop) {
                for (const QymBuiltEdge& e : loop.edges) {
                    QymShapeList walls;
                    run.generated(e.edge, walls);
                    for (QymShapeList::Iterator it(walls); it.More(); it.Next()) bind(it.Value(), e.label);
                }
            };
            bind_walls(gen, read.front().outer);
            for (size_t k = 0; k < chains.size(); ++k) bind_walls(*holes[k], *chains[k].loops.front());
        });
        return qym_hand_out(std::move(made), out, "loft/result");
    });
}
