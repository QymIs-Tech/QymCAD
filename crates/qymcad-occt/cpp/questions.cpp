// THE QUESTIONS ASKED OF HELD SHAPES: what a shape is, its volume, its validity, its box, its solids and faces, the
// axis and edges of a face, the volume two placed shapes share, what a plane does to it, which
// names it carries, whether edges join into a path, whether a sheet closes an opening, whether two shapes share an
// element. A question never changes the shape it is asked of: what it remembers of it (volumes, validity, the exact
// box) is kept in the shape's memos, and a question an algorithm answers is answered on copies, by the entry that
// builds it.

#include "common.hpp"

#include <BOPTools_AlgoTools.hxx>
#include <ShapeAnalysis_ShapeTolerance.hxx>

#include <BRepAdaptor_Curve.hxx>
#include <BRepAdaptor_Surface.hxx>
#include <BRepAlgoAPI_Common.hxx>
#include <BRepBndLib.hxx>
#include <BRepBuilderAPI_Transform.hxx>
#include <BRepCheck_Analyzer.hxx>
#include <BRepGProp.hxx>
#include <BRepGProp_Domain.hxx>
#include <BRepGProp_Face.hxx>
#include <BRepGProp_Vinert.hxx>
#include <BRepGProp_VinertGK.hxx>
#include <BRepTools.hxx>
#include <BRepLProp_SLProps.hxx>
#include <BRep_Builder.hxx>
#include <BRep_Tool.hxx>
#include <GProp_GProps.hxx>
#include <Geom_ConicalSurface.hxx>
#include <Geom_CylindricalSurface.hxx>
#include <Geom_ToroidalSurface.hxx>
#include <OSD_Parallel.hxx>
#include <Poly_Triangulation.hxx>
#include <TopExp.hxx>
#include <TopExp_Explorer.hxx>
#include <TopTools_ShapeMapHasher.hxx>
#include <NCollection_IndexedMap.hxx>
#include <TopoDS.hxx>
#include <TopoDS_Compound.hxx>

#include <algorithm>
#include <optional>
#include <unordered_map>
#include <unordered_set>
#include <vector>
#include <NCollection_Map.hxx>
#include <TopoDS_Shape.hxx>
#include "collections.hpp"

namespace {

/// How finely the share of a face of a spline in a volume is measured: by Gauss-Kronrod, span by span, to a millionth.
/// The fixed rule is exact on planes and quadrics and not on a spline: a prism of a closed spline of 60 mm came out
/// 0.16 per cent short (452042 of 452784 mm^3, the area of its profile summed over 20000 points times its height); the
/// adaptive rule asked a precision without spans came out 2 per cent over. By spans every face takes three times the
/// work (the cross matrix of the contract: 46 s -> 154 s with every volume so), so only the faces of splines take them
/// ([`qym_face_share`]).
constexpr double QYM_MEASURED_VOLUME = 1e-6;
/// The distance of `origin` from the plane of a face under which the face's share of a volume is left out: the share of
/// a face d off its plane is d times its area over three, so a face of 10^4 mm^2 at 1e-7 mm weighs under 3.4e-4 mm^3,
/// under the millionth Gauss-Kronrod measures a share to on a body of 340 mm^3 and more.
constexpr double QYM_SHARE_LEFT_OUT = 1e-7;

/// The face of `s` carrying the name `name`; the refusal naming it lost when none does.
QymStatus qym_face_named(const QymShape& s, QymName name, const char* where, TopoDS_Face& out) {
    const QymByName by = qym_find_by_name(s, TopAbs_FACE, name);
    if (by.found.empty()) return qym_names_lost(QymReason::FacesNotFound, by.lost, where);
    out = TopoDS::Face(by.found.front().element);
    return qym_ok();
}

/// The kind of surface a face lies on.
QymSurfaceKind qym_surface_kind(const TopoDS_Face& f) {
    switch (BRepAdaptor_Surface(f, false).GetType()) {
        case GeomAbs_Plane: return QymSurfaceKind::Plane;
        case GeomAbs_Cylinder: return QymSurfaceKind::Cylinder;
        case GeomAbs_Cone: return QymSurfaceKind::Cone;
        case GeomAbs_Sphere: return QymSurfaceKind::Sphere;
        case GeomAbs_Torus: return QymSurfaceKind::Torus;
        case GeomAbs_BezierSurface:
        case GeomAbs_BSplineSurface:
        case GeomAbs_SurfaceOfRevolution:
        case GeomAbs_SurfaceOfExtrusion:
        case GeomAbs_OffsetSurface:
        case GeomAbs_OtherSurface: return QymSurfaceKind::Free;
    }
    return QymSurfaceKind::Free;
}

/// The axis of a CYLINDRICAL or CONICAL face, for picking the axis of a circular pattern by a click and for the axes
/// the rebuild keeps of every round face; a plane and a free surface have none. Carried by every row of the faces, so
/// the axes of a body are read in one walk: asked face by face, each found by its name in a walk of its own, a body of
/// 2000 holes took 6.2 s for its axes, 18 times the 0.34 s of 500.
QymFaceAxisOut qym_face_axis_of(const TopoDS_Face& face) {
    const BRepAdaptor_Surface surf(face);
    gp_Ax1 axis;
    if (surf.GetType() == GeomAbs_Cylinder)
        axis = surf.Cylinder().Axis();
    else if (surf.GetType() == GeomAbs_Cone)
        axis = surf.Cone().Axis();
    else
        return QymFaceAxisOut{QymRoundness::NotRound, QymAxis{QymPoint3{0.0, 0.0, 0.0}, QymVec3{0.0, 0.0, 0.0}}};
    return QymFaceAxisOut{QymRoundness::Round, QymAxis{qym_point_of(axis.Location()), qym_vec_of(axis.Direction())}};
}

/// A row of `qym_ask_faces`: where the face lies (`qym_face_middle`), the kind of its surface and the normal of the
/// surface at the middle of its own bounds (`qym_surface_normal`).
QymFaceRow qym_face_row(const TopoDS_Face& f, const QymLabel& label) {
    const QymFaceMiddle middle = qym_face_middle(f);
    return QymFaceRow{label, qym_surface_kind(f), qym_point_of(middle.point), qym_vec_of(middle.normal),
                      qym_vec_of(qym_surface_normal(f)), qym_face_axis_of(f)};
}

/// A shape placed on a copy of its own: the transformation copies the geometry, so the boolean that follows writes into
/// nothing another thread reads (never `SetNonDestructive`).
bool qym_placed_copy(const QymPlacedShape& placed, TopoDS_Shape& out) {
    gp_Trsf place;
    if (!qym_trsf(placed.place, place)) return false;
    BRepBuilderAPI_Transform moved(placed.shape->shape, place, true);
    if (!moved.IsDone()) return false;
    out = moved.Shape();
    return true;
}

/// The exact volume of one solid and its centre (defined below).
GProp_GProps qym_solid_props(const TopoDS_Shape& solid, QymParallel lanes);

/// THE VOLUME OF THE COMMON PART of two placed shapes, or `Unmeasured`. A quick rejection by their boxes comes first:
/// boxes apart mean no interference, a measured nothing, and no costly boolean. Face-to-face contact gives about 0,
/// which is not interference. A MEASURED ZERO AND A FAILURE ARE DIFFERENT ANSWERS: both used to be the same zero, and
/// an assembly reading that zero calls the parts clear of each other - the one mistake this question exists to prevent.
QymInterferenceOut qym_interference(const QymContext& cx, const QymClashAsk& ask) {
    const QymInterferenceOut unmeasured{QymMeasure::Unmeasured, 0.0};
    TopoDS_Shape a;
    TopoDS_Shape b;
    if (!qym_placed_copy(ask.first, a) || !qym_placed_copy(ask.second, b)) return unmeasured;
    Bnd_Box box_a;
    Bnd_Box box_b;
    BRepBndLib::Add(a, box_a);
    BRepBndLib::Add(b, box_b);
    if (box_a.IsVoid() || box_b.IsVoid()) return unmeasured;
    if (box_a.IsOut(box_b)) return QymInterferenceOut{QymMeasure::Measured, 0.0};
    BRepAlgoAPI_Common common;
    if (!qym_boolean(common, cx, a, b, QymGaps::Kept)) return unmeasured;
    // the common measured as every volume is, face by face (`qym_solid_props`)
    double v = 0.0;
    for (TopExp_Explorer ex(common.Shape(), TopAbs_SOLID); ex.More(); ex.Next())
        v += qym_solid_props(ex.Current(), QymParallel::OneThread).Mass();
    return QymInterferenceOut{QymMeasure::Measured, std::max(0.0, v)};
}

/// The point the integral of a solid's volume is taken about, as `BRepGProp::VolumeProperties` of OCCT 7.9 takes it
/// (its `roughBaryCenter`): the mean of the vertices met walking the solid, or the first node of a triangulation for a
/// solid of no vertex.
gp_Pnt qym_volume_origin(const TopoDS_Shape& solid) {
    gp_XYZ xyz(0, 0, 0);
    int count = 0;
    for (TopExp_Explorer ex(solid, TopAbs_VERTEX); ex.More(); ex.Next(), ++count)
        xyz += BRep_Tool::Pnt(TopoDS::Vertex(ex.Current())).XYZ();
    if (count > 0) {
        xyz /= count;
        return gp_Pnt(xyz);
    }
    for (TopExp_Explorer ex(solid, TopAbs_FACE); ex.More(); ex.Next()) {
        TopLoc_Location at;
        const occ::handle<Poly_Triangulation>& tri = BRep_Tool::Triangulation(TopoDS::Face(ex.Current()), at);
        if (!tri.IsNull() && tri->NbNodes() > 0) {
            xyz = tri->Node(1).XYZ();
            if (!at.IsIdentity()) at.Transformation().Transforms(xyz);
            break;
        }
    }
    return gp_Pnt(xyz);
}

/// Whether the fixed rule of `BRepGProp_Vinert` integrates `face` exactly: a plane or a quadric bounded by lines and
/// conics. Over a spline - a surface, or an edge bounding a plane - it lays one rule over the whole curve, not span by
/// span: a block of a closed spline of 12 nodes came out 0.04 per cent off, of 100 to 690 nodes 0.24 per cent, and on a
/// sample whose wall was a spline of 690 poles the block of 1 078 706.8 mm^3 weighed 1 842 103.7 and the ring around it
/// -4 016 683.4, and their union was refused as turned inside out.
bool qym_fixed_rule_holds(const TopoDS_Face& face) {
    switch (BRepAdaptor_Surface(face, false).GetType()) {
        case GeomAbs_Plane:
        case GeomAbs_Cylinder:
        case GeomAbs_Cone:
        case GeomAbs_Sphere:
        case GeomAbs_Torus: break;
        default: return false;
    }
    for (TopExp_Explorer ex(face, TopAbs_EDGE); ex.More(); ex.Next()) {
        const TopoDS_Edge& edge = TopoDS::Edge(ex.Current());
        if (BRep_Tool::Degenerated(edge)) continue;
        switch (BRepAdaptor_Curve(edge).GetType()) {
            case GeomAbs_Line:
            case GeomAbs_Circle:
            case GeomAbs_Ellipse: break;
            default: return false;
        }
    }
    return true;
}

/// The share of `face` in the volume of its solid about `origin`: by the fixed rule where it is exact, nothing for a
/// plane through `origin`, else by Gauss-Kronrod span by span to a millionth. The spans cost: the block of 690 poles
/// took 66 ms where the fixed rule took 1, so only the faces that need them take them.
GProp_GProps qym_face_share(const TopoDS_Face& face, const gp_Pnt& origin) {
    const bool fixed = qym_fixed_rule_holds(face);
    // A PLANE THROUGH `origin` HAS NO SHARE: every point of it stands square to its normal from `origin`, so its share
    // of the volume and every moment of it are zero exactly. Gauss-Kronrod, asked for a share of its value, does not
    // reach a share of zero and runs on without end (measured: a piece of a cut cylinder rounded R1 and split through
    // its axis, the mean of its vertices on the plane of the split)
    if (!fixed) {
        const BRepAdaptor_Surface surface(face, false);
        if (surface.GetType() == GeomAbs_Plane && surface.Plane().Distance(origin) <= QYM_SHARE_LEFT_OUT)
            return GProp_GProps(origin);
    }
    if (!fixed) {
        BRepGProp_Face spans(face, true);
        if (face.NbChildren() == 0) return BRepGProp_VinertGK(spans, origin, QYM_MEASURED_VOLUME);
        BRepGProp_Domain domain(face);
        return BRepGProp_VinertGK(spans, domain, origin, QYM_MEASURED_VOLUME);
    }
    BRepGProp_Face surface(face);
    BRepGProp_Vinert share;
    share.SetLocation(origin);
    if (face.NbChildren() == 0) {
        share.Perform(surface);
    } else {
        BRepGProp_Domain domain(face);
        share.Perform(surface, domain);
    }
    return share;
}

/// THE EXACT VOLUME OF ONE SOLID AND ITS CENTRE, ITS FACES ON THE POOL: `BRepGProp::VolumeProperties` integrates face
/// after face about one point and adds each face's share in the order of the walk; here every face is integrated about
/// the same point, on a thread of its own when the pool is asked, and the shares added in that order, so a solid of
/// planes and quadrics weighs what OCCT gives it to the last bit, and a face of a spline is measured by its spans
/// ([`qym_face_share`]). Measured on the shipped propeller: the body after its five fillets (34 faces of fillet
/// splines, 40 ms each) took 2.0 s on one thread, every cut of it asking it twice. A face OCCT integrates otherwise -
/// no surface, an orientation neither forward nor reversed - sends the solid back to OCCT's own walk, by spans when a
/// face needs them; that walk does not leave out the share of a plane through its point, and no body built or read so
/// far has had such a face.
GProp_GProps qym_solid_props(const TopoDS_Shape& solid, QymParallel lanes) {
    std::vector<TopoDS_Face> faces;
    bool spans = false;
    bool odd = false;
    for (TopExp_Explorer ex(solid, TopAbs_FACE); ex.More(); ex.Next()) {
        const TopoDS_Face& face = TopoDS::Face(ex.Current());
        TopLoc_Location at;
        const TopAbs_Orientation side = face.Orientation();
        odd = odd || BRep_Tool::Surface(face, at).IsNull() || (side != TopAbs_FORWARD && side != TopAbs_REVERSED);
        spans = spans || !qym_fixed_rule_holds(face);
        faces.push_back(face);
    }
    if (odd || faces.size() < 2) {
        GProp_GProps g;
        if (spans) {
            BRepGProp::VolumePropertiesGK(solid, g, QYM_MEASURED_VOLUME, false, true);
        } else {
            BRepGProp::VolumeProperties(solid, g);
        }
        return g;
    }
    const gp_Pnt origin = qym_volume_origin(solid);
    std::vector<GProp_GProps> shares(faces.size());
    const auto share_of = [&](int i) {
        shares[static_cast<size_t>(i)] = qym_face_share(faces[static_cast<size_t>(i)], origin);
    };
    if (lanes == QymParallel::Pool) {
        OSD_Parallel::For(0, static_cast<int>(faces.size()), share_of);
    } else {
        for (int i = 0; i < static_cast<int>(faces.size()); ++i) share_of(i);
    }
    gp_Pnt at(0, 0, 0);
    at.Transform(solid.Location());
    GProp_GProps sum(at);
    for (const GProp_GProps& share : shares) sum.Add(share);
    return sum;
}

/// THE EXACT BOX OF A SHAPE, ITS FACES ON THE POOL: `BRepBndLib::AddOptimal` boxes face after face (a search over each
/// surface) and widens the box by each face's box in the order of the walk; here every face is boxed by the same call
/// on a thread of its own - alone in a compound, so the call meets that face as the walk of the whole shape meets it
/// and nothing else - and the boxes widen the box in that order, so the box is the one OCCT gives to the last bit.
/// Measured on the shelled body of the private sample korobochka (53 faces): 285 ms on one thread, 95 ms of it one
/// offset face and 27-37 ms each of four tori, asked by a one-sided cut whose end met the far side. A shape with an
/// edge outside its faces or a vertex outside its edges, which OCCT boxes after its faces, goes to OCCT's own walk.
Bnd_Box qym_exact_box_of(const TopoDS_Shape& shape, QymParallel lanes) {
    const auto whole = [&shape]() {
        Bnd_Box box;
        BRepBndLib::AddOptimal(shape, box, false, false);
        return box;
    };
    if (lanes != QymParallel::Pool) return whole();
    if (TopExp_Explorer(shape, TopAbs_EDGE, TopAbs_FACE).More() ||
        TopExp_Explorer(shape, TopAbs_VERTEX, TopAbs_EDGE).More())
        return whole();
    BRep_Builder builder;
    std::vector<TopoDS_Compound> alone;
    for (TopExp_Explorer ex(shape, TopAbs_FACE); ex.More(); ex.Next()) {
        TopoDS_Compound one;
        builder.MakeCompound(one);
        builder.Add(one, ex.Current());
        alone.push_back(one);
    }
    if (alone.size() < 2) return whole();
    std::vector<Bnd_Box> boxes(alone.size());
    OSD_Parallel::For(0, static_cast<int>(alone.size()), [&](int i) {
        BRepBndLib::AddOptimal(alone[static_cast<size_t>(i)], boxes[static_cast<size_t>(i)], false,
                               false);
    });
    Bnd_Box box;
    for (const Bnd_Box& face : boxes) {
        if (face.IsVoid()) continue;
        double x0 = 0.0, y0 = 0.0, z0 = 0.0, x1 = 0.0, y1 = 0.0, z1 = 0.0;
        face.Get(x0, y0, z0, x1, y1, z1);
        box.Update(x0, y0, z0, x1, y1, z1);
    }
    return box;
}

}  // namespace

/// A box as an answer: `Empty` with zeroed corners, or the corners.
QymBoundsOut qym_bounds_of(const Bnd_Box& box) {
    QymBoundsOut out{QymBoxState::Empty, QymPoint3{0.0, 0.0, 0.0}, QymPoint3{0.0, 0.0, 0.0}};
    if (box.IsVoid()) return out;
    double x0 = 0.0, y0 = 0.0, z0 = 0.0, x1 = 0.0, y1 = 0.0, z1 = 0.0;
    box.Get(x0, y0, z0, x1, y1, z1);
    out.state = QymBoxState::Spanned;
    out.min = QymPoint3{x0, y0, z0};
    out.max = QymPoint3{x1, y1, z1};
    return out;
}

double qym_solid_volume(const TopoDS_Shape& solid, QymParallel lanes) { return qym_solid_props(solid, lanes).Mass(); }

// ONLY SOLIDS HOLD VOLUME: the volume of an open shell is taken as if it were closed - two faces of a block 40 x 30 x
// 10 stitched along their shared edge weighed 2000 mm^3. A sheet, or the sheet part of a compound, weighs 0.
double qym_solids_volume(const TopoDS_Shape& shape, QymParallel lanes) {
    double v = 0.0;
    for (TopExp_Explorer ex(shape, TopAbs_SOLID); ex.More(); ex.Next()) v += qym_solid_volume(ex.Current(), lanes);
    return v;
}

double qym_exact_volume(const QymShape& s, QymParallel lanes) {
    if (s.exact_volume) return *s.exact_volume;
    const double v = qym_solids_volume(s.shape, lanes);
    if (v >= 0.0) s.exact_volume = v;
    return v;
}


// A READING TO A PERCENT NEVER STANDS FURTHER OFF THAN THE SHARE ASKED: the adaptive rule answers its own estimate of
// the relative error it reached, and on a spline face it can come out above the share asked; such a solid, or one of
// no volume, is taken exactly instead, so a cut judged on the rough volumes is judged on what they claim to be. A solid
// of flat faces of straight edges is measured by its corners: the rule went over the 20 645 faces of a solid of a mesh
// one after another, 3 s.
double qym_rough_volume(const QymShape& s, const QymContext& cx) {
    if (s.rough_volume) return *s.rough_volume;
    const double share = cx.tolerances.rough_volume;
    double v = 0.0;
    for (TopExp_Explorer ex(s.shape, TopAbs_SOLID); ex.More(); ex.Next()) {
        const std::optional<double> flat = qym_flat_volume(ex.Current(), qym_volume_origin(ex.Current()));
        if (flat && *flat > 0.0) {
            v += *flat;
            continue;
        }
        if (cx.tally != nullptr) {
            uint64_t faces = 0;
            for (TopExp_Explorer face(ex.Current(), TopAbs_FACE); face.More(); face.Next()) ++faces;
            cx.tally->faces_integrated.fetch_add(faces, std::memory_order_relaxed);
        }
        GProp_GProps g;
        const double reached = BRepGProp::VolumeProperties(ex.Current(), g, share);
        v += (reached >= 0.0 && reached <= share && g.Mass() > 0.0) ? g.Mass()
                                                                     : qym_solid_volume(ex.Current(), cx.parallel);
    }
    if (v >= 0.0) s.rough_volume = v;
    return v;
}

// B-rep validity with the geometric checks (`BRepCheck_Analyzer`): it lets an operation refuse when the kernel "builds"
// it but the result is broken - a fillet with a radius larger than the thickness of a thin wall, a shell on unsuitable
// geometry. An empty shape counts as broken. ON THE POOL the analyzer checks the sub-shapes on threads of their own and
// answers the same - sound is every check passed, in whatever order. Measured on the private sample korobochka, the
// checks of the eight results of a rebuild: 166-263 ms on one thread, 114-186 ms on the pool (load 15-150).
// AN OPEN SHELL IN A SOLID IS BROKEN: the analyzer passes a solid whose shell has free edges - a block read from STEP
// with one face taken out of its closed shell landed as a sound body of 1000 mm^3.
bool qym_solids_closed(const TopoDS_Shape& s) {
    for (TopExp_Explorer so(s, TopAbs_SOLID); so.More(); so.Next())
        for (TopExp_Explorer sh(so.Current(), TopAbs_SHELL); sh.More(); sh.Next())
            if (!BRep_Tool::IsClosed(sh.Current())) return false;
    return true;
}

bool qym_sound(const TopoDS_Shape& s, QymParallel lanes) {
    if (s.IsNull()) return false;
    BRepCheck_Analyzer an(s, true, lanes == QymParallel::Pool);
    return an.IsValid() && qym_solids_closed(s);
}

QymValidity qym_validity(const QymShape& s, QymParallel lanes) {
    if (s.validity) return *s.validity;
    const QymValidity v = qym_sound(s.shape, lanes) ? QymValidity::Sound : QymValidity::Broken;
    s.validity = v;
    return v;
}

QymBodyKind qym_kind_of(const TopoDS_Shape& s) {
    if (s.IsNull()) return QymBodyKind::Empty;
    if (TopExp_Explorer(s, TopAbs_SOLID).More()) return QymBodyKind::Solid;
    if (TopExp_Explorer(s, TopAbs_FACE).More()) return QymBodyKind::Sheet;
    return QymBodyKind::Empty;
}

extern "C" {

QymStatus qym_ask_kind(const QymContext* cx, const QymShape* shape, QymKindOut* out) noexcept {
    return qym_guarded("ask/kind", [&]() -> QymStatus {
        const QymStatus need = qym_need("ask/kind", {{"null context", cx}, {"null output", out}});
        if (!qym_is_ok(need)) return need;
        if (!qym_alive(shape)) return qym_not_held(QymInput::Asked, "ask/kind");
        const TopoDS_Shape& s = shape->shape;
        // a free edge bounds one face only; a seam bounds its face twice and is no free edge
        QymShapeAncestors faces_of;
        TopExp::MapShapesAndAncestors(s, TopAbs_EDGE, TopAbs_FACE, faces_of);
        uint32_t free_edges = 0;
        uint32_t degenerated = 0;
        for (int i = 1; i <= faces_of.Extent(); ++i) {
            const TopoDS_Edge& edge = TopoDS::Edge(faces_of.FindKey(i));
            if (BRep_Tool::Degenerated(edge)) {
                ++degenerated;
                continue;
            }
            if (faces_of(i).Extent() != 1) continue;
            if (!BRep_Tool::IsClosed(edge, TopoDS::Face(faces_of(i).First()))) ++free_edges;
        }
        // the loops of the faces: what Euler-Poincare counts beside the faces (an inner loop is a ring of a face)
        uint32_t wires = 0;
        QymShapeIndex faces;
        TopExp::MapShapes(s, TopAbs_FACE, faces);
        for (int i = 1; i <= faces.Extent(); ++i)
            for (TopExp_Explorer w(faces(i), TopAbs_WIRE); w.More(); w.Next()) ++wires;
        *out = QymKindOut{qym_kind_of(s),
                          qym_count(s, TopAbs_SOLID),
                          qym_count(s, TopAbs_SHELL),
                          qym_count(s, TopAbs_FACE),
                          qym_count(s, TopAbs_EDGE),
                          qym_count(s, TopAbs_VERTEX),
                          free_edges,
                          degenerated,
                          wires};
        return qym_ok();
    });
}

QymStatus qym_ask_tolerance(const QymContext* cx, const QymShape* shape, QymToleranceOut* out) noexcept {
    return qym_guarded("ask/tolerance", [&]() -> QymStatus {
        const QymStatus need = qym_need("ask/tolerance", {{"null context", cx}, {"null output", out}});
        if (!qym_is_ok(need)) return need;
        if (!qym_alive(shape)) return qym_not_held(QymInput::Asked, "ask/tolerance");
        // the tolerances, and how far a curve of an edge stands off its face where that is farther: a blend left a
        // curve 3e-4 mm off its face under a tolerance within the ceiling
        const TopoDS_Shape& s = shape->shape;
        out->largest = s.IsNull() ? 0.0 : std::max(qym_largest_tolerance(s), qym_largest_curve_off(s, cx->parallel));
        return qym_ok();
    });
}

QymStatus qym_ask_volume(const QymContext* cx, const QymVolumeAsk* ask, QymVolumeOut* out) noexcept {
    return qym_guarded("ask/volume", [&]() -> QymStatus {
        const QymStatus need =
            qym_need("ask/volume", {{"null context", cx}, {"null request", ask}, {"null output", out}});
        if (!qym_is_ok(need)) return need;
        if (!qym_alive(ask->shape)) return qym_not_held(QymInput::Asked, "ask/volume");
        // a body that does not close (brought in as it came with a face missing) weighs 0 to whoever asks, as a sheet
        // does: its faces summed as if they closed it give a number that means nothing. The checks inside the kernel
        // (the drift of a heal, the wall of a shell) read the volume as the faces give it, before and after alike.
        if (!qym_solids_closed(ask->shape->shape)) {
            *out = QymVolumeOut{0.0};
            return qym_ok();
        }
        switch (ask->precision) {
            case QymPrecision::Exact:
                *out = QymVolumeOut{qym_exact_volume(*ask->shape, cx->parallel)};
                return qym_ok();
            case QymPrecision::Rough: *out = QymVolumeOut{qym_rough_volume(*ask->shape, *cx)}; return qym_ok();
        }
        return qym_fault("ask/volume", "a precision of no known code");
    });
}

// WHAT A SHAPE HOLDS OF WHAT WAS LEARNT OF IT: the check of a sound solid once made, and the faces the operation that
// made it made or trimmed. A body reshaped after an operation (a blend glued back after its seams were moved) holds
// neither of the shape before, so a later box of its made faces is not read off faces it no longer has.
QymStatus qym_ask_marks(const QymContext* cx, const QymShape* shape, QymMarksOut* out) noexcept {
    return qym_guarded("ask/marks", [&]() -> QymStatus {
        const QymStatus need = qym_need("ask/marks", {{"null context", cx}, {"null output", out}});
        if (!qym_is_ok(need)) return need;
        if (!qym_alive(shape)) return qym_not_held(QymInput::Asked, "ask/marks");
        const bool checked = shape->validity.has_value();
        *out = QymMarksOut{checked ? QymMark::Known : QymMark::Unknown,
                           checked ? *shape->validity : QymValidity::Sound,
                           shape->fresh ? QymMark::Known : QymMark::Unknown};
        return qym_ok();
    });
}

QymStatus qym_ask_validity(const QymContext* cx, const QymShape* shape, QymValidityOut* out) noexcept {
    return qym_guarded("ask/validity", [&]() -> QymStatus {
        const QymStatus need = qym_need("ask/validity", {{"null context", cx}, {"null output", out}});
        if (!qym_is_ok(need)) return need;
        if (!qym_alive(shape)) return qym_not_held(QymInput::Asked, "ask/validity");
        *out = QymValidityOut{qym_validity(*shape, cx->parallel)};
        return qym_ok();
    });
}

// THE EXACT BOX OF A SHAPE TOLD, as a box asked of it before gave it (`QymBoxMethod::Exact`, the box the bounds report
// with its gap): what the session remembered of a body of the same blob, so the search over every surface is not
// made again. Read back through `qym_ask_bounds` it gives the very numbers it was told.
QymStatus qym_keep_exact_box(const QymContext* cx, const QymShape* shape, const QymBoundsOut* box) noexcept {
    return qym_guarded("keep/exact-box", [&]() -> QymStatus {
        const QymStatus need =
            qym_need("keep/exact-box", {{"null context", cx}, {"null shape", shape}, {"null box", box}});
        if (!qym_is_ok(need)) return need;
        if (!qym_alive(shape)) return qym_not_held(QymInput::Asked, "keep/exact-box");
        Bnd_Box exact;
        if (box->state == QymBoxState::Spanned) {
            exact.Update(box->min.x, box->min.y, box->min.z, box->max.x, box->max.y, box->max.z);
        }
        shape->exact_box = exact;
        return qym_ok();
    });
}

// THE BOX BY THE METHOD ASKED. Loose: the box of the triangulation where there is one, which the deflection of a
// drawing is taken from. Poles: the box of the poles of the curves and surfaces, the triangulation left aside, so a
// body meshed and one not are boxed alike (the box of the triangulation is tighter by what the poles stand out: 2.9 mm
// on a variable fillet of a plate, 14 mm on a chamfer on a loft). Exact: the geometry itself, a search over every
// surface, 0.6 s on a body of 80 faces, so remembered and its faces boxed on the pool (`qym_exact_box_of`). NewFaces:
// the exact box of the faces the operation made or trimmed - a face it kept stands where it stood, so a result past the
// box of its source comes from them; every face counts where they are not known.
namespace {

/// THE BOX OF A SHAPE PIECE BY PIECE, when the box of the whole throws: each face boxed alone, each edge alone, and an
/// edge whose curve throws stands by its two vertices. An offset curve whose basis starts degenerate throws when a
/// point of it is asked for (`GeomEvaluator_OffsetCurve: Undefined normal vector`), and the box of a body holding it
/// refused the whole body: nothing of it was drawn. `use_triangulation` as `BRepBndLib::Add` takes it.
void qym_box_by_pieces(const TopoDS_Shape& shape, bool use_triangulation, Bnd_Box& box) {
    try {
        OCC_CATCH_SIGNALS
        BRepBndLib::Add(shape, box, use_triangulation);
        return;
    } catch (Standard_Failure const&) {
        box.SetVoid();
    }
    for (TopExp_Explorer ex(shape, TopAbs_FACE); ex.More(); ex.Next()) {
        try {
            OCC_CATCH_SIGNALS
            BRepBndLib::Add(ex.Current(), box, use_triangulation);
        } catch (Standard_Failure const&) {
            for (TopExp_Explorer v(ex.Current(), TopAbs_VERTEX); v.More(); v.Next())
                box.Add(BRep_Tool::Pnt(TopoDS::Vertex(v.Current())));
        }
    }
    for (TopExp_Explorer ex(shape, TopAbs_EDGE, TopAbs_FACE); ex.More(); ex.Next()) {
        try {
            OCC_CATCH_SIGNALS
            BRepBndLib::Add(ex.Current(), box, use_triangulation);
        } catch (Standard_Failure const&) {
            for (TopExp_Explorer v(ex.Current(), TopAbs_VERTEX); v.More(); v.Next())
                box.Add(BRep_Tool::Pnt(TopoDS::Vertex(v.Current())));
        }
    }
    for (TopExp_Explorer ex(shape, TopAbs_VERTEX, TopAbs_EDGE); ex.More(); ex.Next())
        box.Add(BRep_Tool::Pnt(TopoDS::Vertex(ex.Current())));
}

}  // namespace

QymStatus qym_ask_bounds(const QymContext* cx, const QymBoundsAsk* ask, QymBoundsOut* out) noexcept {
    return qym_guarded("ask/bounds", [&]() -> QymStatus {
        const QymStatus need =
            qym_need("ask/bounds", {{"null context", cx}, {"null request", ask}, {"null output", out}});
        if (!qym_is_ok(need)) return need;
        if (!qym_alive(ask->shape)) return qym_not_held(QymInput::Asked, "ask/bounds");
        const QymShape& s = *ask->shape;
        Bnd_Box box;
        switch (ask->method) {
            case QymBoxMethod::Loose: qym_box_by_pieces(s.shape, true, box); break;
            case QymBoxMethod::Poles: qym_box_by_pieces(s.shape, false, box); break;
            case QymBoxMethod::Exact:
                if (!s.exact_box) {
                    s.exact_box = qym_exact_box_of(s.shape, cx->parallel);
                }
                box = *s.exact_box;
                break;
            case QymBoxMethod::NewFaces:
                for (TopExp_Explorer ex(s.shape, TopAbs_FACE); ex.More(); ex.Next())
                    if (!s.fresh || s.fresh->Contains(ex.Current()))
                        BRepBndLib::AddOptimal(ex.Current(), box, false, false);
                break;
            default: return qym_fault("ask/bounds", "a box method of no known code");
        }
        *out = qym_bounds_of(box);
        return qym_ok();
    });
}

QymStatus qym_ask_solids(const QymContext* cx, const QymShape* shape, QymRows** rows) noexcept {
    return qym_guarded("ask/solids", [&]() -> QymStatus {
        const QymStatus need = qym_need("ask/solids", {{"null context", cx}, {"null rows", rows}});
        if (!qym_is_ok(need)) return need;
        *rows = nullptr;
        if (!qym_alive(shape)) return qym_not_held(QymInput::Asked, "ask/solids");
        std::vector<QymSolidRow> out;
        // face by face, as the exact volume is (`qym_solid_props`)
        for (TopExp_Explorer ex(shape->shape, TopAbs_SOLID); ex.More(); ex.Next()) {
            const GProp_GProps g = qym_solid_props(ex.Current(), QymParallel::OneThread);
            // the mark of the solid: its face of the least name, by which a piece of a body keeps its slot
            QymLabel mark;
            std::memset(&mark, 0, sizeof mark);
            for (TopExp_Explorer f(ex.Current(), TopAbs_FACE); f.More(); f.Next()) {
                const QymLabel* label = shape->faces.Seek(f.Current());
                if (label == nullptr || label->kind != QymLabelKind::Named) continue;
                if (mark.kind != QymLabelKind::Named || label->name.bits < mark.name.bits) mark = *label;
            }
            out.push_back(QymSolidRow{qym_point_of(g.CentreOfMass()), g.Mass(), mark});
        }
        return qym_hand_out(qym_rows_of(std::move(out)), rows, "ask/solids");
    });
}

QymStatus qym_ask_faces(const QymContext* cx, const QymShape* shape, QymRows** rows) noexcept {
    return qym_guarded("ask/faces", [&]() -> QymStatus {
        const QymStatus need = qym_need("ask/faces", {{"null context", cx}, {"null rows", rows}});
        if (!qym_is_ok(need)) return need;
        *rows = nullptr;
        if (!qym_alive(shape)) return qym_not_held(QymInput::Asked, "ask/faces");
        QymShapeIndex faces;
        TopExp::MapShapes(shape->shape, TopAbs_FACE, faces);
        std::vector<QymFaceRow> out;
        out.reserve(static_cast<size_t>(faces.Extent()));
        for (int i = 1; i <= faces.Extent(); ++i) {
            const QymLabel* label = shape->faces.Seek(faces(i));
            if (label == nullptr) return qym_fault("ask/faces", "a face of the shape carries no label");
            out.push_back(qym_face_row(TopoDS::Face(faces(i)), *label));
        }
        return qym_hand_out(qym_rows_of(std::move(out)), rows, "ask/faces");
    });
}

QymStatus qym_ask_face_axis(const QymContext* cx, const QymFaceAsk* ask, QymFaceAxisOut* out) noexcept {
    return qym_guarded("ask/face-axis", [&]() -> QymStatus {
        const QymStatus need =
            qym_need("ask/face-axis", {{"null context", cx}, {"null request", ask}, {"null output", out}});
        if (!qym_is_ok(need)) return need;
        if (!qym_alive(ask->shape)) return qym_not_held(QymInput::Asked, "ask/face-axis");
        TopoDS_Face face;
        const QymStatus named = qym_face_named(*ask->shape, ask->face, "ask/face-axis", face);
        if (!qym_is_ok(named)) return named;
        const QymFaceAxisOut answer = qym_face_axis_of(face);
        *out = answer;
        return qym_ok();
    });
}

QymStatus qym_ask_face_edges(const QymContext* cx, const QymFaceAsk* ask, QymRows** rows) noexcept {
    return qym_guarded("ask/face-edges", [&]() -> QymStatus {
        const QymStatus need =
            qym_need("ask/face-edges", {{"null context", cx}, {"null request", ask}, {"null rows", rows}});
        if (!qym_is_ok(need)) return need;
        *rows = nullptr;
        if (!qym_alive(ask->shape)) return qym_not_held(QymInput::Asked, "ask/face-edges");
        TopoDS_Face face;
        const QymStatus named = qym_face_named(*ask->shape, ask->face, "ask/face-edges", face);
        if (!qym_is_ok(named)) return named;
        // the edges of the face, to select all of them for a fillet or a chamfer: a face walks a seam twice, taken once
        QymShapeSet seen;
        std::vector<QymLabel> out;
        for (TopExp_Explorer ex(face, TopAbs_EDGE); ex.More(); ex.Next()) {
            const QymLabel* label = ask->shape->edges.Seek(ex.Current());
            if (!seen.Add(ex.Current()) || label == nullptr) continue;
            out.push_back(*label);
        }
        return qym_hand_out(qym_rows_of(std::move(out)), rows, "ask/face-edges");
    });
}

namespace {

/// The stations across a face its curvature is read at, each way, at the middles of five equal shares of its UV range:
/// a rounding of a constant radius reads it at any station; one of a varying radius is read within a tenth of its
/// length of its tightest place, the radius there off its least by what it changes over that tenth. Not measured yet:
/// the count is the least that puts a station in the middle of the face and two each side of it.
constexpr int QYM_CURVATURE_STATIONS = 5;

}  // namespace

// the measure of the shell of how tight a face bends, of C++ linkage among the entries
extern "C++" {
std::optional<double> qym_tightest_toward(const TopoDS_Face& face, double offset) {
    double u1 = 0.0, u2 = 0.0, v1 = 0.0, v2 = 0.0;
    BRepTools::UVBounds(face, u1, u2, v1, v2);
    const BRepAdaptor_Surface surface(face);
    // the surface's curvature is along its own normal; turned to the face's outward normal, a convex face bends
    // positive, and an inward wall degenerates on positive curvature, an outward on negative
    const double out_sign = face.Orientation() == TopAbs_REVERSED ? 1.0 : -1.0;
    const double side = offset < 0.0 ? 1.0 : -1.0;
    double most = 0.0;
    for (int i = 0; i < QYM_CURVATURE_STATIONS; ++i) {
        for (int j = 0; j < QYM_CURVATURE_STATIONS; ++j) {
            const double u = u1 + (u2 - u1) * (i + 0.5) / QYM_CURVATURE_STATIONS;
            const double v = v1 + (v2 - v1) * (j + 0.5) / QYM_CURVATURE_STATIONS;
            BRepLProp_SLProps props(surface, u, v, 2, QYM_NORMAL_TOLERANCE);
            if (!props.IsCurvatureDefined()) continue;
            for (const double k : {props.MaxCurvature(), props.MinCurvature()})
                most = std::max(most, side * out_sign * k);
        }
    }
    if (!(most > 0.0)) return std::nullopt;
    return 1.0 / most;
}
}

QymStatus qym_ask_interference(const QymContext* cx, const QymClashAsk* ask, QymInterferenceOut* out) noexcept {
    return qym_guarded("ask/interference", [&]() -> QymStatus {
        const QymStatus need =
            qym_need("ask/interference", {{"null context", cx}, {"null request", ask}, {"null output", out}});
        if (!qym_is_ok(need)) return need;
        if (!qym_alive(ask->first.shape) || !qym_alive(ask->second.shape))
            return qym_not_held(QymInput::Asked, "ask/interference");
        // a failure inside the measuring is an answer, "could not measure", never "clear of each other"
        QymInterferenceOut answer{QymMeasure::Unmeasured, 0.0};
        const QymStatus measured = qym_guarded("ask/interference/common", [&]() -> QymStatus {
            answer = qym_interference(*cx, *ask);
            return qym_ok();
        });
        *out = qym_is_ok(measured) ? answer : QymInterferenceOut{QymMeasure::Unmeasured, 0.0};
        return qym_ok();
    });
}

QymStatus qym_ask_names_held(const QymContext* cx, const QymNamesAsk* ask, QymNamesHeldOut* out,
                             QymRows** missing) noexcept {
    return qym_guarded("ask/names-held", [&]() -> QymStatus {
        const QymStatus need =
            qym_need("ask/names-held",
                     {{"null context", cx}, {"null request", ask}, {"null output", out}, {"null rows", missing}});
        if (!qym_is_ok(need)) return need;
        *missing = nullptr;
        if (!qym_alive(ask->shape)) return qym_not_held(QymInput::Asked, "ask/names-held");
        if (!qym_slice_ok(ask->names)) return qym_fault("ask/names-held", "null list of names");
        const QymShape& s = *ask->shape;
        TopAbs_ShapeEnum type = TopAbs_FACE;
        switch (ask->element) {
            case QymElement::Face: break;
            case QymElement::Edge: type = TopAbs_EDGE; break;
            default: return qym_fault("ask/names-held", "an element of no known code");
        }
        const QymByName by = qym_find_by_name(s, type, ask->names);
        std::unordered_set<uint64_t> carried;
        for (const QymFoundByName& one : by.found) carried.insert(one.name.bits);
        std::vector<QymName> lost;
        for (const QymName& n : qym_items(ask->names))
            if (carried.count(n.bits) == 0) lost.push_back(n);
        const uint32_t held = by.lost.held;
        const QymStatus handed = qym_hand_out(qym_rows_of(std::move(lost)), missing, "ask/names-held");
        if (qym_is_ok(handed)) *out = QymNamesHeldOut{held};
        return handed;
    });
}

// WHICH SHAPES SHARE AN ELEMENT - a face, an edge or a vertex that is one kernel sub-shape (`TShape`) in both, wherever
// each places it - closed over that: for every shape the place of the first of its group. Two bodies that share one
// cannot be worked on two threads at once: meshing writes the triangulation of a shared face, and an algorithm writes
// the tolerances of a shared edge or vertex. By the element and not by its place: a sub-shape under two locations
// (`IsSame` false) is still one sub-shape, and a check by `IsSame` let such bodies go to two threads. Every shape is
// walked once: asked of every two bodies, an engine of 254 took some 40 s on one thread before its rebuild began.
QymStatus qym_ask_shares(const QymContext* cx, const QymSharesAsk* ask, QymRows** firsts) noexcept {
    return qym_guarded("ask/shares", [&]() -> QymStatus {
        const QymStatus need =
            qym_need("ask/shares", {{"null context", cx}, {"null request", ask}, {"null rows", firsts}});
        if (!qym_is_ok(need)) return need;
        *firsts = nullptr;
        if (!qym_slice_ok(ask->shapes)) return qym_fault("ask/shares", "null list of shapes");
        std::vector<uint32_t> first;
        const auto top = [&first](uint32_t at) {
            while (first[at] != at) at = first[at] = first[first[at]];
            return at;
        };
        std::unordered_map<const TopoDS_TShape*, uint32_t> holder;
        for (const QymShape* shape : qym_items(ask->shapes)) {
            if (!qym_alive(shape)) return qym_not_held(QymInput::Asked, "ask/shares");
            const auto own = static_cast<uint32_t>(first.size());
            first.push_back(own);
            for (const TopAbs_ShapeEnum type : {TopAbs_FACE, TopAbs_EDGE, TopAbs_VERTEX}) {
                for (TopExp_Explorer ex(shape->shape, type); ex.More(); ex.Next()) {
                    const uint32_t before = holder.emplace(ex.Current().TShape().get(), own).first->second;
                    if (before == own) continue;
                    const uint32_t one = top(before);
                    const uint32_t other = top(own);
                    first[std::max(one, other)] = std::min(one, other);
                }
            }
        }
        for (uint32_t at = 0; at < first.size(); ++at) first[at] = top(at);
        return qym_hand_out(qym_rows_of(std::move(first)), firsts, "ask/shares");
    });
}

}  // extern "C"
