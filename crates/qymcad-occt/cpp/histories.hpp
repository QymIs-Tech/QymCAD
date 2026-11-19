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
#include <TopTools_ListIteratorOfListOfShape.hxx>
#include <TopTools_ListOfShape.hxx>
#include <TopoDS_Shape.hxx>

/// WHAT BECAME OF AN ELEMENT: the one question the carrying of labels asks, answered by each kind of OCCT record.
struct QymHistory {
    virtual ~QymHistory() = default;
    virtual const TopTools_ListOfShape& Modified(const TopoDS_Shape& s) = 0;
    virtual const TopTools_ListOfShape& Generated(const TopoDS_Shape& s) = 0;
    /// The element left the result and nothing took its place.
    virtual bool Removed(const TopoDS_Shape& s) = 0;
};

/// The history of a builder of shapes (`BRepAlgoAPI`, `BRepFilletAPI`, `BRepOffsetAPI`, `BRepPrimAPI`,
/// `BRepBuilderAPI`).
struct QymBuilderHistory : QymHistory {
    explicit QymBuilderHistory(BRepBuilderAPI_MakeShape& a) : algo(a) {}
    const TopTools_ListOfShape& Modified(const TopoDS_Shape& s) override { return algo.Modified(s); }
    const TopTools_ListOfShape& Generated(const TopoDS_Shape& s) override { return algo.Generated(s); }
    bool Removed(const TopoDS_Shape& s) override { return algo.IsDeleted(s); }
    BRepBuilderAPI_MakeShape& algo;
};

/// The history a low-level algorithm hands over (`BRepTools_History`: `ShapeUpgrade_UnifySameDomain`, `BOPAlgo`). An
/// algorithm that kept no history changed nothing.
struct QymToolsHistory : QymHistory {
    explicit QymToolsHistory(const Handle(BRepTools_History) & h) : hist(h) {}
    const TopTools_ListOfShape& Modified(const TopoDS_Shape& s) override {
        return hist.IsNull() ? none : hist->Modified(s);
    }
    const TopTools_ListOfShape& Generated(const TopoDS_Shape& s) override {
        return hist.IsNull() ? none : hist->Generated(s);
    }
    bool Removed(const TopoDS_Shape& s) override { return !hist.IsNull() && hist->IsRemoved(s); }
    Handle(BRepTools_History) hist;
    TopTools_ListOfShape none;
};

/// What a repair is asked of an element: the replacement for it (`Value`), or it rebuilt from the replacements of
/// everything inside it (`Apply`).
enum class QymRepairAsk { Value, Apply };

/// The record a repair keeps (`ShapeBuild_ReShape`): the images of an element are the pieces of its type in what
/// replaced it; removed when nothing did. A repair generates nothing.
struct QymRepairHistory : QymHistory {
    QymRepairHistory(const Handle(BRepTools_ReShape) & c, QymRepairAsk a) : ctx(c), ask(a) {}
    TopoDS_Shape Image(const TopoDS_Shape& s) {
        if (ctx.IsNull()) return s;
        return ask == QymRepairAsk::Apply ? ctx->Apply(s) : ctx->Value(s);
    }
    const TopTools_ListOfShape& Modified(const TopoDS_Shape& s) override {
        images.Clear();
        const TopoDS_Shape now = Image(s);
        if (now.IsNull() || now.IsSame(s)) return images;
        for (TopExp_Explorer ex(now, s.ShapeType()); ex.More(); ex.Next()) images.Append(ex.Current());
        return images;
    }
    const TopTools_ListOfShape& Generated(const TopoDS_Shape&) override { return none; }
    bool Removed(const TopoDS_Shape& s) override { return Image(s).IsNull(); }
    Handle(BRepTools_ReShape) ctx;
    QymRepairAsk ask;
    TopTools_ListOfShape images;
    TopTools_ListOfShape none;
};

/// The record of a modifier of shapes (`BRepTools_Modifier`): one image per element, itself where left as it was.
struct QymModifierHistory : QymHistory {
    explicit QymModifierHistory(BRepTools_Modifier& m) : mod(m) {}
    const TopTools_ListOfShape& Modified(const TopoDS_Shape& s) override {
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
    const TopTools_ListOfShape& Generated(const TopoDS_Shape&) override { return none; }
    bool Removed(const TopoDS_Shape&) override { return false; }
    BRepTools_Modifier& mod;
    TopTools_ListOfShape images;
    TopTools_ListOfShape none;
};

/// The record of a sewing (`BRepBuilderAPI_Sewing`): a face or edge it replaced has that one image; one it found
/// degenerate is removed. A sewing generates nothing.
struct QymSewingHistory : QymHistory {
    explicit QymSewingHistory(BRepBuilderAPI_Sewing& s) : sew(s) {}
    const TopTools_ListOfShape& Modified(const TopoDS_Shape& s) override {
        images.Clear();
        if (sew.IsModified(s))
            images.Append(sew.Modified(s));
        else if (sew.IsModifiedSubShape(s))
            images.Append(sew.ModifiedSubShape(s));
        return images;
    }
    const TopTools_ListOfShape& Generated(const TopoDS_Shape&) override { return none; }
    bool Removed(const TopoDS_Shape& s) override { return sew.IsDegenerated(s); }
    BRepBuilderAPI_Sewing& sew;
    TopTools_ListOfShape images;
    TopTools_ListOfShape none;
};

/// A HISTORY WRITTEN OUT element by element, for work no OCCT record follows (the pieces of a split set apart, faces
/// joined by hand): the images of an element are those bound to it, none where none is; it generates and removes
/// nothing.
struct QymImagesHistory : QymHistory {
    const TopTools_ListOfShape& Modified(const TopoDS_Shape& s) override {
        const TopTools_ListOfShape* found = images.Seek(s);
        return found != nullptr ? *found : none;
    }
    const TopTools_ListOfShape& Generated(const TopoDS_Shape&) override { return none; }
    bool Removed(const TopoDS_Shape&) override { return false; }
    /// The image of `s` added after those it has.
    void Add(const TopoDS_Shape& s, const TopoDS_Shape& image) {
        TopTools_ListOfShape* list = images.ChangeSeek(s);
        if (list == nullptr) list = images.Bound(s, TopTools_ListOfShape());
        list->Append(image);
    }
    NCollection_DataMap<TopoDS_Shape, TopTools_ListOfShape, TopTools_ShapeMapHasher> images;
    TopTools_ListOfShape none;
};

/// Two histories one after the other: what the first made of an element, then what the second made of that.
struct QymChainHistory : QymHistory {
    QymChainHistory(QymHistory& a, QymHistory& b) : first(a), then(b) {}
    TopTools_ListOfShape Middle(const TopoDS_Shape& s) {
        TopTools_ListOfShape mid;
        for (TopTools_ListIteratorOfListOfShape it(first.Modified(s)); it.More(); it.Next()) mid.Append(it.Value());
        if (mid.IsEmpty() && !first.Removed(s)) mid.Append(s);
        return mid;
    }
    void Then(const TopoDS_Shape& m, TopTools_ListOfShape& into) {
        TopTools_ListOfShape now;
        for (TopTools_ListIteratorOfListOfShape it(then.Modified(m)); it.More(); it.Next()) now.Append(it.Value());
        if (now.IsEmpty() && !then.Removed(m)) now.Append(m);
        into.Append(now);
    }
    const TopTools_ListOfShape& Modified(const TopoDS_Shape& s) override {
        images.Clear();
        TopTools_ListOfShape mid = Middle(s);
        for (TopTools_ListIteratorOfListOfShape it(mid); it.More(); it.Next()) Then(it.Value(), images);
        if (images.Extent() == 1 && images.First().IsSame(s)) images.Clear();
        return images;
    }
    const TopTools_ListOfShape& Generated(const TopoDS_Shape& s) override {
        made.Clear();
        TopTools_ListOfShape born;
        for (TopTools_ListIteratorOfListOfShape it(first.Generated(s)); it.More(); it.Next()) born.Append(it.Value());
        for (TopTools_ListIteratorOfListOfShape it(born); it.More(); it.Next()) Then(it.Value(), made);
        TopTools_ListOfShape mid = Middle(s);
        for (TopTools_ListIteratorOfListOfShape it(mid); it.More(); it.Next())
            for (TopTools_ListIteratorOfListOfShape g(then.Generated(it.Value())); g.More(); g.Next())
                made.Append(g.Value());
        return made;
    }
    bool Removed(const TopoDS_Shape& s) override {
        TopTools_ListOfShape mid = Middle(s);
        for (TopTools_ListIteratorOfListOfShape it(mid); it.More(); it.Next())
            if (!then.Removed(it.Value())) return false;
        return true;
    }
    QymHistory& first;
    QymHistory& then;
    TopTools_ListOfShape images;
    TopTools_ListOfShape made;
};
