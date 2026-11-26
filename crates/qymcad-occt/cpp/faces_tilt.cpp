// FACES TILTED AND MOVED: the draft of faces about a neutral plane, and the push or pull of one face along its normal.
// Both write into what they are handed, so both work on a copy of their own (`qym_own_copy`).

#include <BRepAdaptor_Surface.hxx>
#include <BRepAlgoAPI_Cut.hxx>
#include <BRepAlgoAPI_Fuse.hxx>
#include <BRepAlgo_Image.hxx>
#include <BRepBndLib.hxx>
#include <BRepPrimAPI_MakeBox.hxx>
#include <BRep_Tool.hxx>
#include <BRepBuilderAPI_MakeSolid.hxx>
#include <BRepGProp.hxx>
#include <BRepOffsetAPI_DraftAngle.hxx>
#include <BRepOffset_MakeOffset.hxx>
#include <BRepPrimAPI_MakePrism.hxx>
#include <GProp_GProps.hxx>
#include <TopExp.hxx>
#include <TopoDS_Shape.hxx>
#include <TopTools_ListOfShape.hxx>
#include <TopTools_ShapeMapHasher.hxx>
#include <NCollection_IndexedDataMap.hxx>
#include <NCollection_IndexedMap.hxx>
#include <TopoDS.hxx>
#include <TopoDS_Face.hxx>
#include <TopoDS_Shell.hxx>
#include <TopoDS_Solid.hxx>

#include "common.hpp"
#include <NCollection_List.hxx>
#include "collections.hpp"

// --- the draft -------------------------------------------------------------------------------------------------------

static QymStatus draft_refused(QymReason reason, double angle, const char* where, const char* what) {
    QymReasonFacts facts = qym_facts();
    if (reason == QymReason::DraftFaceCannotTilt)
        facts.draft_face_cannot_tilt.angle = angle;
    else
        facts.draft_failed.angle = angle;
    return qym_refuse_with(reason, facts, where, what);
}

/// How far a vertex of a face may stand below the line it is tilted about and still count as above it, mm.
constexpr double DRAFT_HINGE_SLACK = 1e-7;
/// The share of the body's diagonal the tilted face sets past the body: far enough that the cut it bounds takes
/// everything past the face, near enough that a box of it stays a box of numbers OCCT works in exactly.
constexpr double DRAFT_REACH = 4.0;

/// THE FACE TILTED BY A CUT, where the draft refuses a face whose edges run smooth into the faces beside it - a flat
/// face between roundings: the kernel's draft tilts the faces smooth beside a face with it, and a rounding along a
/// level edge is no face a draft can tilt (an upright face of a block rounded R2 all round refused at 2 deg, its
/// rounded neighbours refused alike). The tilted plane through the line where the face meets the neutral plane cuts
/// away what stands past it: the face and the edges of the roundings beside it, as the draft trims the faces beside a
/// face it tilts. Only where the face stands wholly on the side of the neutral plane the pull points to, so the tilt
/// takes material and never adds it; and only where the cut touches nothing but the face and what meets it at an edge
/// or a corner. Null with `why` where it does not hold.
static std::unique_ptr<QymShape> tilted_by_cut(const QymContext& cx, const QymShape& body, const TopoDS_Face& face,
                                               const gp_Dir& pull, double angle, const gp_Pln& neutral,
                                               const char*& why) {
    why = "the face cannot be tilted by a cut";
    BRepAdaptor_Surface plane(face);
    if (plane.GetType() != GeomAbs_Plane) return nullptr;
    gp_Vec n(plane.Plane().Axis().Direction());
    if (face.Orientation() == TopAbs_REVERSED) n.Reverse();
    // the normal of the face square to the pull, and the tilted normal leaning toward the pull
    const gp_Vec d(pull);
    gp_Vec across = n - d * n.Dot(d);
    if (across.Magnitude() < gp::Resolution()) return nullptr;
    across.Normalize();
    const gp_Dir tilted(across * std::cos(angle) + d * std::sin(angle));
    // the line the face turns about: where its plane meets the neutral plane
    const gp_Pnt on_face = plane.Plane().Location();
    const gp_Vec m(neutral.Axis().Direction());
    const gp_Vec in_face = m - n * m.Dot(n);
    if (std::abs(m.Dot(in_face)) < gp::Resolution()) return nullptr;
    const double s = m.Dot(gp_Vec(on_face, neutral.Location())) / m.Dot(in_face);
    const gp_Pnt hinge = on_face.Translated(in_face * s);
    for (TopExp_Explorer vx(face, TopAbs_VERTEX); vx.More(); vx.Next())
        if (gp_Vec(hinge, BRep_Tool::Pnt(TopoDS::Vertex(vx.Current()))).Dot(d) < -DRAFT_HINGE_SLACK) {
            why = "the face stands on both sides of the neutral plane";
            return nullptr;
        }
    Bnd_Box box;
    BRepBndLib::Add(body.shape, box);
    const double reach = DRAFT_REACH * std::sqrt(box.SquareExtent()) + gp_Vec(hinge, on_face).Magnitude();
    const gp_Ax2 frame(hinge, tilted);
    const gp_Pnt corner = hinge.Translated(gp_Vec(frame.XDirection()) * -reach + gp_Vec(frame.YDirection()) * -reach);
    const TopoDS_Shape past =
        BRepPrimAPI_MakeBox(gp_Ax2(corner, tilted, frame.XDirection()), 2.0 * reach, 2.0 * reach, reach).Shape();
    // the face of the box on the tilted plane is the face tilted: it takes the face's label
    const QymLabel* label = body.faces.Seek(face);
    const std::unique_ptr<QymShape> tool = qym_born(past, [&](QymShape& q, QymCounters&) {
        if (label == nullptr) return;
        for (TopExp_Explorer fx(past, TopAbs_FACE); fx.More(); fx.Next()) {
            BRepAdaptor_Surface side(TopoDS::Face(fx.Current()));
            if (side.GetType() == GeomAbs_Plane && side.Plane().Distance(hinge) < DRAFT_HINGE_SLACK &&
                side.Plane().Axis().Direction().IsParallel(tilted, gp::Resolution()))
                q.faces.Bind(fx.Current(), *label);
        }
    });
    if (!tool) return nullptr;
    BRepAlgoAPI_Cut cut;
    if (!qym_boolean(cut, cx, body.shape, tool->shape, QymGaps::Kept) || qym_kind_of(cut.Shape()) != QymBodyKind::Solid)
        return nullptr;
    // the cut touches the face and what meets it, nothing farther
    QymShapeIndex near;
    near.Add(face);
    QymShapeAncestors v2f;
    TopExp::MapShapesAndAncestors(body.shape, TopAbs_VERTEX, TopAbs_FACE, v2f);
    for (TopExp_Explorer vx(face, TopAbs_VERTEX); vx.More(); vx.Next())
        for (QymShapeList::Iterator it(v2f.FindFromKey(vx.Current())); it.More(); it.Next())
            near.Add(it.Value());
    for (TopExp_Explorer fx(body.shape, TopAbs_FACE); fx.More(); fx.Next())
        if (!near.Contains(fx.Current()) && (cut.IsDeleted(fx.Current()) || !cut.Modified(fx.Current()).IsEmpty())) {
            why = "the tilted face would cut into faces away from it";
            return nullptr;
        }
    QymBuilderHistory history(cut);
    QymResultSpec spec;
    spec.operands.push_back(QymOperand{&body, QymCarry::Everything, "draft"});
    spec.operands.push_back(QymOperand{tool.get(), QymCarry::RecipeOnly, "draft/tilted"});
    spec.unify = QymUnify::Merge;
    std::unique_ptr<QymShape> made = qym_result(history, cut.Shape(), spec);
    if (made && qym_validity(*made, cx.parallel) == QymValidity::Broken) {
        why = "the face tilted by a cut is not a sound solid";
        return nullptr;
    }
    return made;
}

extern "C" QymStatus qym_build_draft(const QymContext* cx, const QymDraftAsk* ask, QymShape** out) noexcept {
    if (out != nullptr) *out = nullptr;
    return qym_guarded("draft", [&]() -> QymStatus {
        const QymStatus need = qym_need("draft", {{"null context", cx}, {"null request", ask}, {"null output", out}});
        if (!qym_is_ok(need)) return need;
        if (!qym_alive(ask->source)) return qym_not_held(QymInput::Source, "draft");
        if (!qym_slice_ok(ask->faces)) return qym_fault("draft", "null list of faces");
        if (ask->faces.len == 0) return qym_nothing_named(QymNamed::Faces, "draft");
        if (!(ask->angle > 0.0)) return qym_not_above_zero(QymSizeName::Angle, "draft");
        gp_Dir pull;
        if (!qym_dir(ask->pull, pull)) return qym_fault("draft", "the pull direction has no length");
        gp_Pln neutral;
        if (!qym_pln(ask->neutral, neutral)) return qym_fault("draft", "the neutral plane has no normal");
        const QymShape body = qym_own_copy(*cx, *ask->source);
        const QymByName by = qym_find_by_name(body, TopAbs_FACE, ask->faces);
        const QymLostFacts lost = by.lost;
        const std::vector<TopoDS_Shape> found = qym_elements_of(by);
        if (found.empty()) return qym_names_lost(QymReason::FacesNotFound, lost, "draft/faces");
        // the line where a face meets the neutral plane stays put; the face opens up along the pull
        BRepOffsetAPI_DraftAngle draft(body.shape);
        for (const TopoDS_Shape& f : found) {
            draft.Add(TopoDS::Face(f), pull, ask->angle, neutral);
            if (draft.AddDone()) continue;
            const char* why = "a named face cannot be tilted at this angle from this neutral plane";
            if (found.size() == 1) {
                std::unique_ptr<QymShape> made =
                    tilted_by_cut(*cx, body, TopoDS::Face(f), pull, ask->angle, neutral, why);
                if (made) return qym_hand_out(std::move(made), out, "draft/result");
            }
            return draft_refused(QymReason::DraftFaceCannotTilt, ask->angle, "draft/face", why);
        }
        draft.Build();
        if (!draft.IsDone() || draft.Shape().IsNull())
            return draft_refused(QymReason::DraftFailed, ask->angle, "draft/build", "the faces could not be tilted");
        // A FACE A DRAFT GENERATES IS NOT THE FACE IT TILTED: a tilted face arrives in the result as `Modified`
        // (itself, keeping its label) and as `Generated` (a new face at the side). The second took the label of its
        // source and was numbered when that was taken - measured: 7 such faces on a document, one per draft, which
        // patterns then multiplied into dozens. It is the draft side after the face.
        QymResultSpec spec;
        spec.operands.push_back(QymOperand{&body, QymCarry::Everything, "draft"});
        spec.generated = [](const QymLabel& from, QymLabel& made) {
            if (from.kind != QymLabelKind::Named) return false;
            made = qym_role_after(QymFaceRole::DraftSide, 0, 0, from.name);
            return true;
        };
        QymBuilderHistory history(draft);
        std::unique_ptr<QymShape> made = qym_result(history, draft.Shape(), spec);
        // A TILT THAT RUNS THROUGH THE BODY is refused, not repaired: a wall of a box hollowed to 2 mm, 10 high, tilted
        // 18 deg about its foot leans 3.25 mm at its top, through the wall behind it; the kernel hands back a solid its
        // check refuses (2347 mm^3 of 2672), and the repair of the result made of it 9003 mm^3. A flaw the heal mends
        // without moving the volume is mended.
        if (made && qym_validity(*made, cx->parallel) == QymValidity::Broken) {
            QymHealed heal =
                qym_healed(*cx, *made, QymHealAsk{"draft/heal", QymRepairAsk::Value, QymHealCheck::KeepingVolume});
            if (heal.fault == QymHealFault::OverCeiling) return qym_over_ceiling(heal, "draft/heal");
            made = std::move(heal.shape);
            if (!made)
                return draft_refused(QymReason::DraftFailed, ask->angle, "draft/check",
                                     "the tilted faces run through the body");
        }
        return qym_hand_out(std::move(made), out, "draft/result");
    });
}

// --- the push of a face ----------------------------------------------------------------------------------------------

/// The precision the offset that moves one face is built within.
constexpr double PUSH_OFFSET_TOLERANCE = 1.0e-6;
/// How far the volume of a body may change for a face of area A moved by d: about A x d, three times that is no push
/// but a run-off.
constexpr double PUSH_RUN_OFF = 3.0;

static QymStatus push_not_built(QymPushStage stage, const char* where, const char* what) {
    QymReasonFacts facts = qym_facts();
    facts.push_not_built.stage = stage;
    return qym_refuse_with(QymReason::PushNotBuilt, facts, where, what);
}

/// THE HISTORY OF AN OFFSET OF ONE FACE. The faces an offset leaves in place are rebuilt too, and `Modified` says
/// nothing of them (10 labels of 10 lost on a pushed wall of a shell): their images are asked of the offset's own image
/// of faces and edges, and only what stands in the result counts.
struct OffsetMoved : QymHistory {
    OffsetMoved(BRepOffset_MakeOffset& m, const TopoDS_Shape& result) : mk(m) {
        TopExp::MapShapes(result, TopAbs_FACE, in_result);
        TopExp::MapShapes(result, TopAbs_EDGE, in_result);
    }
    const QymShapeList& Modified(const TopoDS_Shape& s) override {
        const QymShapeList& own = mk.Modified(s);
        if (!own.IsEmpty()) return own;
        images.Clear();
        const BRepAlgo_Image& image =
            s.ShapeType() == TopAbs_FACE ? mk.OffsetFacesFromShapes() : mk.OffsetEdgesFromShapes();
        if (!image.HasImage(s)) return images;
        QymShapeList last;
        image.LastImage(s, last);
        for (QymShapeList::Iterator it(last); it.More(); it.Next())
            if (!it.Value().IsSame(s) && in_result.Contains(it.Value())) images.Append(it.Value());
        return images;
    }
    const QymShapeList& Generated(const TopoDS_Shape& s) override { return mk.Generated(s); }
    bool Removed(const TopoDS_Shape& s) override { return mk.IsDeleted(s); }
    BRepOffset_MakeOffset& mk;
    QymShapeIndex in_result;
    QymShapeList images;
};

/// The solid inside what the offset of a solid hands back (its skin), or null when it is not one solid.
static TopoDS_Shape solid_of(const TopoDS_Shape& got) {
    if (got.IsNull() || got.ShapeType() == TopAbs_SOLID) return got;
    TopoDS_Shape skin;
    int solids = 0;
    int shells = 0;
    for (TopExp_Explorer x(got, TopAbs_SOLID); x.More(); x.Next()) {
        skin = x.Current();
        ++solids;
    }
    if (solids == 1) return skin;
    if (solids != 0) return TopoDS_Shape();
    for (TopExp_Explorer x(got, TopAbs_SHELL); x.More(); x.Next()) {
        skin = x.Current();
        ++shells;
    }
    if (shells != 1) return TopoDS_Shape();
    BRepBuilderAPI_MakeSolid closed(TopoDS::Shell(skin));
    if (!closed.IsDone()) return TopoDS_Shape();
    TopoDS_Solid solid = closed.Solid();
    qym_face_out(solid);
    return solid;
}

/// Whether every face beside `face` in `body` is flat: curved neighbours extended by intersection run off (a rim
/// between two roundings pushed 5 gained 19178 mm^3 for a strip of 2 x 36).
static bool flat_ring(const TopoDS_Shape& body, const TopoDS_Face& face) {
    QymShapeAncestors e2f;
    TopExp::MapShapesAndAncestors(body, TopAbs_EDGE, TopAbs_FACE, e2f);
    for (TopExp_Explorer ee(face, TopAbs_EDGE); ee.More(); ee.Next()) {
        const int k = e2f.FindIndex(ee.Current());
        if (k < 1) continue;
        for (QymShapeList::Iterator it(e2f.FindFromIndex(k)); it.More(); it.Next())
            if (!it.Value().IsSame(face) && BRepAdaptor_Surface(TopoDS::Face(it.Value())).GetType() != GeomAbs_Plane)
                return false;
    }
    return true;
}

/// THE PULLED FACE STAYS ITSELF: it moved, it is the same face in a new place. Without its label it took a number,
/// could not be picked a second time, and everything standing on it fell off.
static std::unique_ptr<QymShape> pushed(QymHistory& history, const TopoDS_Shape& res, const QymShape& body,
                                        const TopoDS_Shape& moved, const QymLabel& label) {
    QymResultSpec spec;
    spec.operands.push_back(QymOperand{&body, QymCarry::Everything, "push face"});
    spec.unify = QymUnify::Merge;
    spec.recipe = [&](QymShape& q, QymCounters&) {
        if (moved.IsNull()) return;
        bool bound = false;
        for (QymShapeList::Iterator it(history.Modified(moved)); it.More(); it.Next()) {
            if (q.faces.IsBound(it.Value())) continue;
            q.faces.Bind(it.Value(), label);
            bound = true;
        }
        if (!bound && !q.faces.IsBound(moved)) q.faces.Bind(moved, label);
    };
    return qym_result(history, res, spec);
}

/// THE FACE MOVES AND ITS NEIGHBOURS FOLLOW: an offset of this one face, the others at zero, joined by intersection, so
/// the faces beside it extend or trim to meet it - a flat face or a curved one alike (the side of a cylinder of 10
/// pushed 2 is a cylinder of 12). The face of a 2 x 2 chamfer on a 40 long edge pushed 1 out leaves legs of 0.586
/// (+73.1 mm^3), 1 in legs of 3.414 (-153.1); a prism raised from the face instead stands on it as a slab (+113.1).
/// Null when the offset does not close into one sound solid or runs off.
static std::unique_ptr<QymShape> push_by_offset(const QymShape& body, const TopoDS_Face& face, double dist,
                                                const QymLabel& label) {
    BRepOffset_MakeOffset mk;
    mk.Initialize(body.shape, 0.0, PUSH_OFFSET_TOLERANCE, BRepOffset_Skin, true, false,
                  GeomAbs_Intersection, false);
    mk.SetOffsetOnFace(face, dist);
    mk.MakeOffsetShape();
    // the offset of a solid comes back as its skin; the part is the solid inside it
    const TopoDS_Shape got = solid_of(mk.IsDone() ? mk.Shape() : TopoDS_Shape());
    if (got.IsNull()) return nullptr;
    GProp_GProps was;
    GProp_GProps now;
    GProp_GProps area;
    BRepGProp::VolumeProperties(body.shape, was);
    BRepGProp::VolumeProperties(got, now);
    BRepGProp::SurfaceProperties(face, area);
    if (std::abs(now.Mass() - was.Mass()) > PUSH_RUN_OFF * area.Mass() * std::abs(dist) + 1e-6) return nullptr;
    if (!qym_sound(got, QymParallel::OneThread)) return nullptr;
    OffsetMoved history(mk, got);
    TopoDS_Shape moved;
    if (!mk.Modified(face).IsEmpty())
        moved = mk.Modified(face).First();
    else if (!mk.Generated(face).IsEmpty())
        moved = mk.Generated(face).First();
    return pushed(history, got, body, moved, label);
}

extern "C" QymStatus qym_build_push_face(const QymContext* cx, const QymPushAsk* ask, QymShape** out) noexcept {
    if (out != nullptr) *out = nullptr;
    return qym_guarded("push face", [&]() -> QymStatus {
        const QymStatus need =
            qym_need("push face", {{"null context", cx}, {"null request", ask}, {"null output", out}});
        if (!qym_is_ok(need)) return need;
        if (!qym_alive(ask->source)) return qym_not_held(QymInput::Source, "push face");
        const double dist = ask->distance;
        if (!(std::abs(dist) > 0.0)) return qym_not_above_zero(QymSizeName::Distance, "push face");
        const QymShape body = qym_own_copy(*cx, *ask->source);
        const QymByName by = qym_find_by_name(body, TopAbs_FACE, ask->face);
        const QymLostFacts lost = by.lost;
        const std::vector<TopoDS_Shape> found = qym_elements_of(by);
        if (found.empty()) return qym_names_lost(QymReason::FacesNotFound, lost, "push face/face");
        const TopoDS_Face target = TopoDS::Face(found.front());
        // the label the face wears, its order with it (`qym_named_order`)
        const QymLabel* worn = body.faces.Seek(target);
        const QymLabel label = worn != nullptr ? *worn : qym_named(ask->face);
        BRepAdaptor_Surface surface(target);
        const bool flat = surface.GetType() == GeomAbs_Plane;
        const bool ring = flat_ring(body.shape, target);
        if (ring) {
            if (std::unique_ptr<QymShape> made = push_by_offset(body, target, dist, label))
                return qym_hand_out(std::move(made), out, "push face/result");
        }
        // a curved face moves only as an offset of itself: a prism along one direction is no offset of a cylinder; a
        // curved face with a curved neighbour is refused, since extending a rounding along the way gives a silently
        // wrong result on the first filleted part
        if (!flat) {
            if (!ring)
                return qym_refuse(QymReason::PushCurvedFace, "push face",
                                  "a curved face moves only between flat neighbours");
            return push_not_built(QymPushStage::Offset, "push face/offset",
                                  "the offset of this curved face did not close into a body");
        }
        // the normal of a plane is XDir ^ YDir, which is the axis only for a right-handed frame: the plane of a chamfer
        // comes left-handed, its axis points into the body, and a push of +1 or -1 left the body as it was
        const gp_Ax3 frame = surface.Plane().Position();
        gp_Dir n = frame.XDirection().Crossed(frame.YDirection());
        if (target.Orientation() == TopAbs_REVERSED) n.Reverse();
        BRepPrimAPI_MakePrism prism(target, gp_Vec(n) * dist);
        prism.Build();
        if (!prism.IsDone() || prism.Shape().IsNull())
            return push_not_built(QymPushStage::Tool, "push face/tool", "the face could not be extruded into the tool");
        const TopoDS_Shape tool = prism.Shape();
        // the image of the pulled face itself is the cap of the prism: that is what stands in the new place
        const TopoDS_Shape moved = prism.LastShape();
        if (dist > 0.0) {
            // THE ORDER OF THE OPERANDS CHANGES THE RESULT. On a part shelled, rounded and chamfered, the rim pulled,
            // `Fuse(solid, prism)` gave faces of inconsistent orientation: the area right to a square millimetre, the
            // solid invalid, a hole on screen, the volume 160,767 where a box of 50 x 50 x 55 holds at most 137,500.
            // `Fuse(prism, solid)` on the same inputs gave a sound solid of 20,019.4. Neither gluing, a larger
            // tolerance, a fix nor the local offset cured it; swapping the operands does. The labels are kept by
            // sub-shape, not by the place of an argument.
            BRepAlgoAPI_Fuse direct;
            if (qym_boolean(direct, *cx, body.shape, tool, QymGaps::Kept) && qym_sound(direct.Shape(), cx->parallel)) {
                QymBuilderHistory history(direct);
                return qym_hand_out(pushed(history, direct.Shape(), body, moved, label), out, "push face/result");
            }
            BRepAlgoAPI_Fuse swapped;
            if (qym_boolean(swapped, *cx, tool, body.shape, QymGaps::Kept) && qym_sound(swapped.Shape(), cx->parallel)) {
                QymBuilderHistory history(swapped);
                return qym_hand_out(pushed(history, swapped.Shape(), body, moved, label), out, "push face/result");
            }
            // neither way is sound: the result goes on, and the door heals it or refuses it as broken
            if (!direct.IsDone() || direct.Shape().IsNull())
                return push_not_built(QymPushStage::Result, "push face/result", "the body came back empty");
            QymBuilderHistory history(direct);
            return qym_hand_out(pushed(history, direct.Shape(), body, moved, label), out, "push face/result");
        }
        // a cut is asymmetric by meaning: solid minus prism is not prism minus solid
        BRepAlgoAPI_Cut cut;
        if (!qym_boolean(cut, *cx, body.shape, tool, QymGaps::Kept))
            return push_not_built(QymPushStage::Result, "push face/result", "the body came back empty");
        QymBuilderHistory history(cut);
        return qym_hand_out(pushed(history, cut.Shape(), body, moved, label), out, "push face/result");
    });
}
