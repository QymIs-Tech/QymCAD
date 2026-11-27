// FACES TAKEN OFF A BODY: `qym_taken_off`, all at once or group by group, and what became of each element of the body
// through the steps (`QymTakenOff::images`) - the one job owned here. Declared in `taken_off.hpp`.

#include <BOPAlgo_Alerts.hxx>
#include <TopExp.hxx>
#include <TopExp_Explorer.hxx>

#include "taken_off.hpp"

namespace {

/// THE DEFEATURING OF `faces` FROM `shape`, run; null where it failed. A shape handed back as it was is a step that
/// took nothing (the top of a block): its faces are all still there. A stop asked of the call is heard inside it: a
/// corner patch it projects on for minutes ends there.
std::unique_ptr<BRepAlgoAPI_Defeaturing> step_of(const QymContext& cx, const TopoDS_Shape& shape,
                                                 const QymShapeList& faces) {
    auto step = std::make_unique<BRepAlgoAPI_Defeaturing>();
    qym_configure(*step, cx);
    step->SetShape(shape);
    step->AddFacesToRemove(faces);
    occ::handle<QymProgress> progress = new QymProgress(cx.stop);
    step->Build(progress->Start());
    if (step->HasError(STANDARD_TYPE(BOPAlgo_AlertUserBreak))) throw QymStopped();
    if (!step->IsDone() || step->HasErrors() || step->Shape().IsNull()) return nullptr;
    return step;
}

/// The faces `faces` of `shape` in groups, the faces sharing an edge one group, in the order of `faces`.
std::vector<QymShapeList> groups_of(const TopoDS_Shape& shape, const QymShapeList& faces) {
    QymShapeAncestors faces_of;
    TopExp::MapShapesAndAncestors(shape, TopAbs_EDGE, TopAbs_FACE, faces_of);
    std::vector<QymShapeList> groups;
    QymShapeSet placed;
    for (QymShapeList::Iterator it(faces); it.More(); it.Next()) {
        if (placed.Contains(it.Value())) continue;
        QymShapeList group;
        std::vector<TopoDS_Shape> wave{it.Value()};
        placed.Add(it.Value());
        while (!wave.empty()) {
            const TopoDS_Shape face = wave.back();
            wave.pop_back();
            group.Append(face);
            for (TopExp_Explorer ex(face, TopAbs_EDGE); ex.More(); ex.Next()) {
                if (!faces_of.Contains(ex.Current())) continue;
                for (QymShapeList::Iterator f(faces_of.FindFromKey(ex.Current())); f.More(); f.Next())
                    if (qym_listed(faces, f.Value()) && placed.Add(f.Value())) wave.push_back(f.Value());
            }
        }
        groups.push_back(group);
    }
    return groups;
}

}  // namespace

QymShapeList QymTakenOff::images(const TopoDS_Shape& part) const {
    QymShapeList now;
    now.Append(part);
    for (const std::unique_ptr<BRepAlgoAPI_Defeaturing>& step : steps) {
        QymShapeList next;
        for (QymShapeList::Iterator it(now); it.More(); it.Next()) {
            const QymShapeList& modified = step->Modified(it.Value());
            if (!modified.IsEmpty()) {
                for (QymShapeList::Iterator m(modified); m.More(); m.Next()) next.Append(m.Value());
            } else if (!step->IsDeleted(it.Value())) {
                next.Append(it.Value());
            }
        }
        now = next;
    }
    return now;
}

QymShapeList QymTakenOff::left_of(const QymShapeList& faces) const {
    QymShapeList left;
    for (QymShapeList::Iterator it(faces); it.More(); it.Next()) {
        const QymShapeList now = images(it.Value());
        for (QymShapeList::Iterator i(now); i.More(); i.Next()) left.Append(i.Value());
    }
    return left;
}

QymTakenOff qym_taken_off(const QymContext& cx, const TopoDS_Shape& body, const QymShapeList& faces) {
    QymTakenOff out;
    out.shape = body;
    if (faces.IsEmpty()) return out;
    std::unique_ptr<BRepAlgoAPI_Defeaturing> all = step_of(cx, body, faces);
    const bool built = all != nullptr;
    if (all) {
        out.shape = all->Shape();
        out.steps.push_back(std::move(all));
    }
    // what is left group by group: the outline of a plate rounded R1 at its corners and bevelled 1 at its foot, its
    // twelve faces at once, left one corner in place, warned; corner by corner each came off, the body sound each time
    const QymShapeList left = out.left_of(faces);
    if (left.IsEmpty()) return out;
    const std::vector<QymShapeList> groups = groups_of(out.shape, left);
    // one group of them all where all at once built nothing is that build again
    if (!built && groups.size() == 1) return out;
    for (const QymShapeList& group : groups) {
        const QymShapeList on_now = out.left_of(group);
        if (on_now.IsEmpty()) continue;
        if (std::unique_ptr<BRepAlgoAPI_Defeaturing> step = step_of(cx, out.shape, on_now)) {
            out.shape = step->Shape();
            out.steps.push_back(std::move(step));
        }
    }
    return out;
}
