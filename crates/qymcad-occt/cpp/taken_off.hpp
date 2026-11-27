#pragma once
// FACES TAKEN OFF A BODY: the defeaturing all at once, or group by group where all at once leaves a group in place, and
// what became of each element of the body through its steps - read by the wall that swallows roundings (`shell.cpp`)
// and by the removal of faces a person asks (`faces_cut.cpp`). Defined in `taken_off.cpp`.

#include <BRepAlgoAPI_Defeaturing.hxx>
#include <TopoDS_Shape.hxx>

#include <memory>
#include <vector>

#include "common.hpp"

/// THE FACES TAKEN OFF A BODY: what is left, and each defeaturing that built, in turn; the body as handed and no step
/// where none built.
struct QymTakenOff {
    TopoDS_Shape shape;
    std::vector<std::unique_ptr<BRepAlgoAPI_Defeaturing>> steps;
    /// What the steps made of `part` of the body: its images, itself where no step touched it, none where one took
    /// it off.
    QymShapeList images(const TopoDS_Shape& part) const;
    /// The faces of `faces` still on what is left.
    QymShapeList left_of(const QymShapeList& faces) const;
};

/// THE FACES `faces` OF `body` TAKEN OFF: all at once; what the defeaturing left of them in place (warned unable to
/// remove a group), or all of them where it built nothing, group by group - the faces sharing edges one group - each
/// on what the step before left. A stop asked of the call is heard inside every step.
QymTakenOff qym_taken_off(const QymContext& cx, const TopoDS_Shape& body, const QymShapeList& faces);

/// THE HISTORY OF FACES TAKEN OFF (`QymTakenOff`): an element's images through every step; removed where a step took it
/// off; nothing generated - the neighbours a defeaturing extends are its images.
struct QymTakenOffHistory : QymHistory {
    explicit QymTakenOffHistory(const QymTakenOff& t) : taken(t) {}
    const QymShapeList& Modified(const TopoDS_Shape& s) override {
        images = taken.images(s);
        if (images.Extent() == 1 && images.First().IsSame(s)) images.Clear();
        return images;
    }
    const QymShapeList& Generated(const TopoDS_Shape&) override { return none; }
    bool Removed(const TopoDS_Shape& s) override { return taken.images(s).IsEmpty(); }
    const QymTakenOff& taken;
    QymShapeList images;
    QymShapeList none;
};
