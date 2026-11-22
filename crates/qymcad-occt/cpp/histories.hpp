#pragma once
// WHAT BECAME OF AN ELEMENT IN AN ALGORITHM: the one question the carrying of labels asks (`QymHistory`), answered by
// each kind of record OCCT keeps - a builder of shapes, a low-level history, a repair, a modifier, a sewing - and by
// two of them one after the other. Included by `common.hpp`, which every file of the bridge is written with; kept apart so
// that file stays under 800 lines.

#include <BRepBuilderAPI_MakeShape.hxx>
#include <BRepBuilderAPI_Sewing.hxx>
#include <BRepTools_History.hxx>
#include <BRepTools_Modifier.hxx>
#include <BRepTools_ReShape.hxx>
#include <NCollection_DataMap.hxx>
#include <TopTools_ShapeMapHasher.hxx>
#include <Standard_ErrorHandler.hxx>
#include <Standard_Failure.hxx>
#include <TopExp_Explorer.hxx>
#include <TopoDS_Shape.hxx>
#include <NCollection_List.hxx>
#include <TopoDS_Shape.hxx>
#include "collections.hpp"

/// WHAT BECAME OF AN ELEMENT: the one question the carrying of labels asks, answered by each kind of OCCT record.
struct QymHistory {
    virtual ~QymHistory() = default;
    virtual const QymShapeList& Modified(const TopoDS_Shape& s) = 0;
    virtual const QymShapeList& Generated(const TopoDS_Shape& s) = 0;
    /// The element left the result and nothing took its place.
    virtual bool Removed(const TopoDS_Shape& s) = 0;
};

/// The history of a builder of shapes (`BRepAlgoAPI`, `BRepFilletAPI`, `BRepOffsetAPI`, `BRepPrimAPI`,
/// `BRepBuilderAPI`).
struct QymBuilderHistory : QymHistory {
    explicit QymBuilderHistory(BRepBuilderAPI_MakeShape& a) : algo(a) {}
    const QymShapeList& Modified(const TopoDS_Shape& s) override { return algo.Modified(s); }
    const QymShapeList& Generated(const TopoDS_Shape& s) override { return algo.Generated(s); }
    bool Removed(const TopoDS_Shape& s) override { return algo.IsDeleted(s); }
    BRepBuilderAPI_MakeShape& algo;
};

/// The history a low-level algorithm hands over (`BRepTools_History`: `ShapeUpgrade_UnifySameDomain`, `BOPAlgo`). An
/// algorithm that kept no history changed nothing.
struct QymToolsHistory : QymHistory {
    explicit QymToolsHistory(const occ::handle<BRepTools_History> & h) : hist(h) {}
    const QymShapeList& Modified(const TopoDS_Shape& s) override {
        return hist.IsNull() ? none : hist->Modified(s);
    }
    const QymShapeList& Generated(const TopoDS_Shape& s) override {
        return hist.IsNull() ? none : hist->Generated(s);
    }
    bool Removed(const TopoDS_Shape& s) override { return !hist.IsNull() && hist->IsRemoved(s); }
    occ::handle<BRepTools_History> hist;
    QymShapeList none;
};

/// What a repair is asked of an element: the replacement for it (`Value`), or it rebuilt from the replacements of
/// everything inside it (`Apply`).
enum class QymRepairAsk { Value, Apply };

/// The record a repair keeps (`ShapeBuild_ReShape`): the images of an element are the pieces of its type in what
/// replaced it; removed when nothing did. A repair generates nothing.
struct QymRepairHistory : QymHistory {
    QymRepairHistory(const occ::handle<BRepTools_ReShape> & c, QymRepairAsk a) : ctx(c), ask(a) {}
    TopoDS_Shape Image(const TopoDS_Shape& s) {
        if (ctx.IsNull()) return s;
        return ask == QymRepairAsk::Apply ? ctx->Apply(s) : ctx->Value(s);
    }
    const QymShapeList& Modified(const TopoDS_Shape& s) override {
        images.Clear();
        const TopoDS_Shape now = Image(s);
        if (now.IsNull() || now.IsSame(s)) return images;
        for (TopExp_Explorer ex(now, s.ShapeType()); ex.More(); ex.Next()) images.Append(ex.Current());
        return images;
    }
    const QymShapeList& Generated(const TopoDS_Shape&) override { return none; }
    bool Removed(const TopoDS_Shape& s) override { return Image(s).IsNull(); }
    occ::handle<BRepTools_ReShape> ctx;
    QymRepairAsk ask;
    QymShapeList images;
    QymShapeList none;
};

/// The record of a modifier of shapes (`BRepTools_Modifier`): one image per element, itself where left as it was.
struct QymModifierHistory : QymHistory {
    explicit QymModifierHistory(BRepTools_Modifier& m) : mod(m) {}
    const QymShapeList& Modified(const TopoDS_Shape& s) override {
        images.Clear();
        TopoDS_Shape now;
        try {
            OCC_CATCH_SIGNALS
            now = mod.ModifiedShape(s);
        } catch (Standard_Failure const&) {
            // an element the modifier never met has no image of its own: `ModifiedShape` throws for it
            return images;
        }
        if (!now.IsNull() && !now.IsSame(s)) images.Append(now);
        return images;
    }
    const QymShapeList& Generated(const TopoDS_Shape&) override { return none; }
    bool Removed(const TopoDS_Shape&) override { return false; }
    BRepTools_Modifier& mod;
    QymShapeList images;
    QymShapeList none;
};

/// The record of a sewing (`BRepBuilderAPI_Sewing`): a face or edge it replaced has that one image; one it found
/// degenerate is removed. A sewing generates nothing.
struct QymSewingHistory : QymHistory {
    explicit QymSewingHistory(BRepBuilderAPI_Sewing& s) : sew(s) {}
    const QymShapeList& Modified(const TopoDS_Shape& s) override {
        images.Clear();
        if (sew.IsModified(s))
            images.Append(sew.Modified(s));
        else if (sew.IsModifiedSubShape(s))
            images.Append(sew.ModifiedSubShape(s));
        return images;
    }
    const QymShapeList& Generated(const TopoDS_Shape&) override { return none; }
    bool Removed(const TopoDS_Shape& s) override { return sew.IsDegenerated(s); }
    BRepBuilderAPI_Sewing& sew;
    QymShapeList images;
    QymShapeList none;
};

/// A HISTORY WRITTEN OUT element by element, for work no OCCT record follows (the pieces of a split set apart, faces
/// joined by hand): the images of an element are those bound to it, none where none is; it generates and removes
/// nothing.
struct QymImagesHistory : QymHistory {
    const QymShapeList& Modified(const TopoDS_Shape& s) override {
        const QymShapeList* found = images.Seek(s);
        return found != nullptr ? *found : none;
    }
    const QymShapeList& Generated(const TopoDS_Shape&) override { return none; }
    bool Removed(const TopoDS_Shape&) override { return false; }
    /// The image of `s` added after those it has.
    void Add(const TopoDS_Shape& s, const TopoDS_Shape& image) {
        QymShapeList* list = images.ChangeSeek(s);
        if (list == nullptr) list = images.Bound(s, QymShapeList());
        list->Append(image);
    }
    QymShapeMap<QymShapeList> images;
    QymShapeList none;
};

/// Two histories one after the other: what the first made of an element, then what the second made of that.
struct QymChainHistory : QymHistory {
    QymChainHistory(QymHistory& a, QymHistory& b) : first(a), then(b) {}
    QymShapeList Middle(const TopoDS_Shape& s) {
        QymShapeList mid;
        for (QymShapeList::Iterator it(first.Modified(s)); it.More(); it.Next()) mid.Append(it.Value());
        if (mid.IsEmpty() && !first.Removed(s)) mid.Append(s);
        return mid;
    }
    void Then(const TopoDS_Shape& m, QymShapeList& into) {
        QymShapeList now;
        for (QymShapeList::Iterator it(then.Modified(m)); it.More(); it.Next()) now.Append(it.Value());
        if (now.IsEmpty() && !then.Removed(m)) now.Append(m);
        into.Append(now);
    }
    const QymShapeList& Modified(const TopoDS_Shape& s) override {
        images.Clear();
        QymShapeList mid = Middle(s);
        for (QymShapeList::Iterator it(mid); it.More(); it.Next()) Then(it.Value(), images);
        if (images.Extent() == 1 && images.First().IsSame(s)) images.Clear();
        return images;
    }
    const QymShapeList& Generated(const TopoDS_Shape& s) override {
        made.Clear();
        QymShapeList born;
        for (QymShapeList::Iterator it(first.Generated(s)); it.More(); it.Next()) born.Append(it.Value());
        for (QymShapeList::Iterator it(born); it.More(); it.Next()) Then(it.Value(), made);
        QymShapeList mid = Middle(s);
        for (QymShapeList::Iterator it(mid); it.More(); it.Next())
            for (QymShapeList::Iterator g(then.Generated(it.Value())); g.More(); g.Next())
                made.Append(g.Value());
        return made;
    }
    bool Removed(const TopoDS_Shape& s) override {
        QymShapeList mid = Middle(s);
        for (QymShapeList::Iterator it(mid); it.More(); it.Next())
            if (!then.Removed(it.Value())) return false;
        return true;
    }
    QymHistory& first;
    QymHistory& then;
    QymShapeList images;
    QymShapeList made;
};
