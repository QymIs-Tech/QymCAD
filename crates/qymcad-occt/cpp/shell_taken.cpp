// THE ROUNDINGS A WALL SWALLOWS TAKEN OFF THE BODY: `qym_taken_off`, all at once or group by group, and what became of
// each face of the body through the steps - the one job owned here.

#include <BOPAlgo_Alerts.hxx>
#include <TopExp.hxx>
#include <TopExp_Explorer.hxx>

#include "common.hpp"
#include "shell.hpp"

namespace {

/// THE DEFEATURING OF `faces` FROM `shape`, run; null where it failed, took nothing, or left one of them in place (the
/// kernel's warning that a feature could not be removed: the body comes back done with that group still on it). A stop
/// asked of the call is heard inside it: a corner patch it projects on for minutes ends there.
std::unique_ptr<BRepAlgoAPI_Defeaturing> taken(const QymContext& cx, const TopoDS_Shape& shape,
                                               const QymShapeList& faces) {
    auto step = std::make_unique<BRepAlgoAPI_Defeaturing>();
    qym_configure(*step, cx);
    step->SetShape(shape);
    step->AddFacesToRemove(faces);
    occ::handle<QymProgress> progress = new QymProgress(cx.stop);
    step->Build(progress->Start());
    if (step->HasError(STANDARD_TYPE(BOPAlgo_AlertUserBreak))) throw QymStopped();
    if (!step->IsDone() || step->HasErrors() || step->Shape().IsNull() || step->Shape().IsSame(shape)) return nullptr;
    if (step->HasWarning(STANDARD_TYPE(BOPAlgo_AlertUnableToRemoveTheFeature))) return nullptr;
    return step;
}

/// The faces of `rounds` in groups, the faces sharing an edge of `body` one group, in the order of `rounds`.
std::vector<QymShapeList> groups_of(const TopoDS_Shape& body, const QymShapeList& rounds) {
    QymShapeAncestors faces_of;
    TopExp::MapShapesAndAncestors(body, TopAbs_EDGE, TopAbs_FACE, faces_of);
    std::vector<QymShapeList> groups;
    QymShapeSet placed;
    for (QymShapeList::Iterator it(rounds); it.More(); it.Next()) {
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
                    if (qym_listed(rounds, f.Value()) && placed.Add(f.Value())) wave.push_back(f.Value());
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

QymTakenOff qym_taken_off(const QymContext& cx, const TopoDS_Shape& body, const QymShapeList& rounds) {
    QymTakenOff out;
    out.shape = body;
    if (rounds.IsEmpty()) return out;
    if (std::unique_ptr<BRepAlgoAPI_Defeaturing> all = taken(cx, body, rounds)) {
        out.shape = all->Shape();
        out.steps.push_back(std::move(all));
        return out;
    }
    // group by group: the outline of a plate rounded R1 at its corners and bevelled 1 at its foot, all twelve faces at
    // once, left one corner in place; corner by corner each of the six came off, the body sound each time
    for (const QymShapeList& group : groups_of(body, rounds)) {
        QymShapeList on_now;
        for (QymShapeList::Iterator it(group); it.More(); it.Next()) {
            const QymShapeList images = out.images(it.Value());
            for (QymShapeList::Iterator i(images); i.More(); i.Next()) on_now.Append(i.Value());
        }
        if (on_now.IsEmpty()) continue;
        if (std::unique_ptr<BRepAlgoAPI_Defeaturing> step = taken(cx, out.shape, on_now)) {
            out.shape = step->Shape();
            out.steps.push_back(std::move(step));
        }
    }
    return out;
}
