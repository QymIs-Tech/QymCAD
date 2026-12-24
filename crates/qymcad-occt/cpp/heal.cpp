#include <ShapeFix_ShapeTolerance.hxx>
// THE CLEANING OF A RESULT: a face lying in two places taken apart into real ones (`qym_heal_pinched`, and the shared
// `qym_heal_pinched_faces`), faces narrower than a width taken out
// (`qym_heal_drop_slivers`), and a shape the check calls broken repaired (`qym_heal_fix`). Labels pass through the
// record of every repair, so a repair never costs a reference.

#include <BOPAlgo_Builder.hxx>
#include <BOPAlgo_BuilderFace.hxx>
#include <BRepAdaptor_Curve.hxx>
#include <BRepBndLib.hxx>
#include <BRepBuilderAPI_Copy.hxx>
#include <BRepCheck.hxx>
#include <BRepCheck_Analyzer.hxx>
#include <BRepCheck_Status.hxx>
#include <NCollection_List.hxx>
#include <NCollection_Shared.hxx>
#include <BRepCheck_Result.hxx>
#include <BRepExtrema_DistShapeShape.hxx>
#include <BRepGProp.hxx>
#include <BRepLib.hxx>
#include <BRepMesh_IncrementalMesh.hxx>
#include <gp_Vec.hxx>
#include <BRepAdaptor_Surface.hxx>
#include <Bnd_Box2d.hxx>
#include <Geom2d_Curve.hxx>
#include <gp_Vec2d.hxx>
#include <Poly_Triangulation.hxx>
#include <BRep_Builder.hxx>
#include <BRep_Tool.hxx>
#include <BSplCLib.hxx>
#include <GCPnts_QuasiUniformDeflection.hxx>
#include <GProp_GProps.hxx>
#include <Geom2dConvert.hxx>
#include <Geom2d_BSplineCurve.hxx>
#include <Geom2d_TrimmedCurve.hxx>
#include <GeomAPI_ProjectPointOnCurve.hxx>
#include <Geom_BSplineCurve.hxx>
#include <Geom_Line.hxx>
#include <NCollection_IncAllocator.hxx>
#include <OSD_Parallel.hxx>
#include <Precision.hxx>
#include <ShapeAnalysis_CheckSmallFace.hxx>
#include <ShapeBuild_ReShape.hxx>
#include <ShapeFix_FixSmallFace.hxx>
#include <ShapeFix_Shape.hxx>
#include <TopExp_Explorer.hxx>
#include <TopoDS_Solid.hxx>
#include <NCollection_Array1.hxx>
#include <TopExp.hxx>
#include <TopoDS_Shape.hxx>
#include <TopTools_ListOfShape.hxx>
#include <TopTools_ShapeMapHasher.hxx>
#include <NCollection_IndexedDataMap.hxx>
#include <NCollection_IndexedMap.hxx>
#include <TopoDS.hxx>
#include <TopoDS_Compound.hxx>

#include <algorithm>
#include <map>
#include <limits>
#include <optional>
#include <sstream>
#include <string>

#include "common.hpp"
#include <NCollection_Map.hxx>
#include "collections.hpp"

namespace {

/// Two pieces of the boundary of a face this near touch: a touch is a touch, not "nearly adjacent" - the 1e-4 a
/// merging of faces works at would be coarse here.
constexpr double QYM_PINCH_TOUCH = 1e-6;
/// The sags curved edges are laid out by, one after another, before they are measured against each other: two edges
/// further apart than two sags are told apart by their polylines, and only what is nearer than the finest goes to the
/// general search. Of the 597 pairs of an imported engine of 255 bodies nearer than 0.1 mm the general search took
/// 7.1 s of thread time, one pair of fitted splines 0.004 mm apart 2.1 s of it.
constexpr double QYM_PINCH_SAGS[] = {0.05, 5e-3, 5e-4, 5e-5};
/// The most pairs of pieces of two polylines measured against each other: past it the general search is the cheaper.
/// Two circles of 1000 mm laid by the finest sag are ten thousand pieces each, a hundred million pairs.
constexpr size_t QYM_PINCH_PAIRS = 4'000'000;
/// The share of the area or the volume a repair may move: a repair of the topology keeps the geometry to the micron.
constexpr double QYM_REPAIR_DRIFT = 1e-6;

// --- a face is one connected piece of surface ------------------------------------------------------------------------
//
// A fillet or a chamfer can eat a face not all the way but down to ZERO WIDTH: the inner contour runs into the outer
// one, and what is left lies in two places of the part while the kernel holds ONE face with one label. A click then
// lights both places, a push raises both, a fillet cuts both, and no way picks one; on such a contour the tessellator
// gives up and the face vanishes from the screen while the volume is counted from the holed mesh. The cure repairs the
// topology: the face's edges are intersected with one another (coincident pieces become ONE edge) and its regions are
// assembled anew. As many regions as come out, so many faces: the first keeps the label, the rest are its pieces.

/// The corners of `e` where its curve is straight between them - a line, or a B-spline of degree 1 - in order.
bool straight_pieces(const TopoDS_Shape& e, std::vector<gp_Pnt>& at) {
    double t0 = 0.0;
    double t1 = 0.0;
    occ::handle<Geom_Curve> c = BRep_Tool::Curve(TopoDS::Edge(e), t0, t1);
    if (c.IsNull()) return false;
    at.clear();
    if (c->DynamicType() == STANDARD_TYPE(Geom_Line)) {
        at = {c->Value(t0), c->Value(t1)};
        return true;
    }
    occ::handle<Geom_BSplineCurve> bs = occ::down_cast<Geom_BSplineCurve>(c);
    if (bs.IsNull() || bs->Degree() != 1) return false;
    at.push_back(c->Value(t0));
    for (int k = 1; k <= bs->NbKnots(); ++k)
        if (bs->Knot(k) > t0 && bs->Knot(k) < t1) at.push_back(c->Value(bs->Knot(k)));
    at.push_back(c->Value(t1));
    return true;
}

/// The least distance between the pieces p0-p1 and q0-q1.
double piece_distance(const gp_Pnt& p0, const gp_Pnt& p1, const gp_Pnt& q0, const gp_Pnt& q1) {
    const gp_Vec d1(p0, p1);
    const gp_Vec d2(q0, q1);
    const gp_Vec r(q0, p0);
    const double a = d1.Dot(d1);
    const double e = d2.Dot(d2);
    const double f = d2.Dot(r);
    double s = 0.0;
    double t = 0.0;
    if (a <= 1e-300 && e <= 1e-300) return p0.Distance(q0);
    if (a <= 1e-300) {
        t = std::clamp(f / e, 0.0, 1.0);
    } else {
        const double c = d1.Dot(r);
        if (e <= 1e-300) {
            s = std::clamp(-c / a, 0.0, 1.0);
        } else {
            const double b = d1.Dot(d2);
            const double den = a * e - b * b;
            s = den > 1e-300 ? std::clamp((b * f - c * e) / den, 0.0, 1.0) : 0.0;
            t = (b * s + f) / e;
            if (t < 0.0) {
                t = 0.0;
                s = std::clamp(-c / a, 0.0, 1.0);
            } else if (t > 1.0) {
                t = 1.0;
                s = std::clamp((b - c) / a, 0.0, 1.0);
            }
        }
    }
    return p0.Translated(d1 * s).Distance(q0.Translated(d2 * t));
}

/// The polyline of a curved edge no piece of which strays from it by more than `sag`; false for an edge OCCT cannot
/// lay out, which is then measured by the general distance search instead.
bool polyline_of(const TopoDS_Shape& e, double sag, std::vector<gp_Pnt>& at) {
    at.clear();
    try {
        OCC_CATCH_SIGNALS
        BRepAdaptor_Curve c(TopoDS::Edge(e));
        GCPnts_QuasiUniformDeflection laid(c, sag);
        if (!laid.IsDone() || laid.NbPoints() < 2) return false;
        for (int k = 1; k <= laid.NbPoints(); ++k) at.push_back(laid.Value(k));
        return true;
    } catch (Standard_Failure const&) {
        // not a failure of the healing: the exact search below answers for an edge that does not lay out
        return false;
    }
}

/// Whether no piece of polyline `a` comes within `gap` of a piece of polyline `b`.
bool polylines_apart(const std::vector<gp_Pnt>& a, const std::vector<gp_Pnt>& b, double gap) {
    std::vector<Bnd_Box> boxes(b.size() > 0 ? b.size() - 1 : 0);
    for (size_t y = 0; y + 1 < b.size(); ++y) {
        boxes[y].Add(b[y]);
        boxes[y].Add(b[y + 1]);
        boxes[y].Enlarge(gap);
    }
    for (size_t x = 0; x + 1 < a.size(); ++x) {
        Bnd_Box sa;
        sa.Add(a[x]);
        sa.Add(a[x + 1]);
        for (size_t y = 0; y + 1 < b.size(); ++y)
            if (!sa.IsOut(boxes[y]) && piece_distance(a[x], a[x + 1], b[y], b[y + 1]) <= gap) return false;
    }
    return true;
}

/// Whether an end of one polyline lies within `tol` of an end of the other.
bool corners_touch(const std::vector<gp_Pnt>& a, const std::vector<gp_Pnt>& b, double tol) {
    return a.front().Distance(b.front()) <= tol || a.front().Distance(b.back()) <= tol ||
           a.back().Distance(b.front()) <= tol || a.back().Distance(b.back()) <= tol;
}

/// Whether the polylines of two edges, laid finer and finer, part by more than their sags and `tol`; false where they
/// do not or are too long to tell, and the general search answers.
bool edges_apart(const TopoDS_Shape& a, const TopoDS_Shape& b, double tol) {
    std::vector<gp_Pnt> pa;
    std::vector<gp_Pnt> pb;
    for (const double sag : QYM_PINCH_SAGS) {
        if (!polyline_of(a, sag, pa) || !polyline_of(b, sag, pb)) return false;
        if (pa.size() * pb.size() > QYM_PINCH_PAIRS) return false;
        if (polylines_apart(pa, pb, tol + 2.0 * sag)) return true;
        // the nearest corners already touch: no finer polyline can part them
        if (corners_touch(pa, pb, tol)) return false;
    }
    return false;
}

/// THE FACE IS PINCHED - a cheap check of whether the heavy repair is worth calling: two pieces of the boundary met
/// where they should not. Neighbours along the contour share a vertex, legitimately, and do not count; on an ordinary
/// face every other pair is separated by its bounding box. Looking at the contours ("a hole touched the edge") is not
/// enough: after the first repair there is one contour and the pinch is still there, inside it.
bool face_is_pinched(const TopoDS_Face& f, double tol) {
    std::vector<TopoDS_Shape> es;
    std::vector<Bnd_Box> bx;
    for (TopExp_Explorer e(f, TopAbs_EDGE); e.More(); e.Next()) {
        bool dup = false;
        for (const TopoDS_Shape& p : es)
            if (p.IsSame(e.Current())) dup = true;  // the seam of a periodic surface is legitimate
        if (dup) continue;
        es.push_back(e.Current());
        Bnd_Box b;
        BRepBndLib::Add(e.Current(), b);
        b.Enlarge(tol);
        bx.push_back(b);
    }
    for (size_t i = 0; i < es.size(); ++i) {
        for (size_t j = i + 1; j < es.size(); ++j) {
            if (bx[i].IsOut(bx[j])) continue;
            bool kin = false;
            for (TopExp_Explorer a(es[i], TopAbs_VERTEX); a.More() && !kin; a.Next())
                for (TopExp_Explorer b(es[j], TopAbs_VERTEX); b.More(); b.Next())
                    if (a.Current().IsSame(b.Current())) kin = true;
            if (kin) continue;
            // EDGES STRAIGHT BETWEEN THEIR CORNERS ARE MEASURED PIECE BY PIECE, by the formula: the general distance
            // search took 3.5 s of a 14.7 s node on the walls of a simplified handle bounded by the sides of its mesh
            std::vector<gp_Pnt> pa;
            std::vector<gp_Pnt> pb;
            if (straight_pieces(es[i], pa) && straight_pieces(es[j], pb)) {
                for (size_t x = 0; x + 1 < pa.size(); ++x) {
                    Bnd_Box sa;
                    sa.Add(pa[x]);
                    sa.Add(pa[x + 1]);
                    sa.Enlarge(tol);
                    if (sa.IsOut(bx[j])) continue;
                    for (size_t y = 0; y + 1 < pb.size(); ++y) {
                        Bnd_Box sb;
                        sb.Add(pb[y]);
                        sb.Add(pb[y + 1]);
                        if (!sa.IsOut(sb) && piece_distance(pa[x], pa[x + 1], pb[y], pb[y + 1]) <= tol) return true;
                    }
                }
                continue;
            }
            // CURVED EDGES ARE MEASURED BY THEIR POLYLINES FIRST, the general search only where those come near: the
            // general search took most of a rounding of a body of a closed spline and its offset
            if (edges_apart(es[i], es[j], tol)) continue;
            BRepExtrema_DistShapeShape dist(es[i], es[j]);
            if (dist.IsDone() && dist.NbSolution() > 0 && dist.Value() <= tol) return true;
        }
    }
    return false;
}

/// THE 2D CURVE OF A PIECE ON THE NEIGHBOURING FACE - exactly, not by projection. The edges are intersected without
/// faces, so the pieces have no curve on the neighbour's surface, and without one the face's area comes out zero. A
/// projection takes the wrong branch on a cylinder (a fillet's area grows by 2 pi, seen only after tessellation). A
/// piece lies on the source's curve, so its 2D curve is a piece of the source's, trimmed at its ends and stretched
/// onto the piece's own range: a merged edge carries the parametrisation of one of the two and the 2D curve of the
/// other, and without the stretch the face inflates. Null where it does not come out exactly.
occ::handle<Geom2d_Curve> pcurve_of_piece(const TopoDS_Edge& src, const TopoDS_Edge& part, const TopoDS_Face& host) {
    if (!BRep_Tool::SameRange(src)) return occ::handle<Geom2d_Curve>();
    double a2 = 0.0;
    double b2 = 0.0;
    occ::handle<Geom2d_Curve> pc = BRep_Tool::CurveOnSurface(src, host, a2, b2);
    if (pc.IsNull()) return occ::handle<Geom2d_Curve>();
    double s0 = 0.0;
    double s1 = 0.0;
    occ::handle<Geom_Curve> sc = BRep_Tool::Curve(src, s0, s1);
    if (sc.IsNull() || s1 - s0 < Precision::PConfusion()) return occ::handle<Geom2d_Curve>();
    const TopoDS_Vertex v0 = TopExp::FirstVertex(part, true);
    const TopoDS_Vertex v1 = TopExp::LastVertex(part, true);
    if (v0.IsNull() || v1.IsNull()) return occ::handle<Geom2d_Curve>();
    GeomAPI_ProjectPointOnCurve j0(BRep_Tool::Pnt(v0), sc, s0, s1);
    GeomAPI_ProjectPointOnCurve j1(BRep_Tool::Pnt(v1), sc, s0, s1);
    if (j0.NbPoints() < 1 || j1.NbPoints() < 1) return occ::handle<Geom2d_Curve>();
    const double ta = j0.LowerDistanceParameter();
    const double tb = j1.LowerDistanceParameter();
    if (std::abs(tb - ta) < Precision::PConfusion()) return occ::handle<Geom2d_Curve>();
    double p0 = 0.0;
    double p1 = 0.0;
    BRep_Tool::Range(part, p0, p1);
    if (p1 - p0 < Precision::PConfusion()) return occ::handle<Geom2d_Curve>();
    occ::handle<Geom2d_TrimmedCurve> cut = new Geom2d_TrimmedCurve(pc, std::min(ta, tb), std::max(ta, tb));
    occ::handle<Geom2d_BSplineCurve> bs = Geom2dConvert::CurveToBSplineCurve(cut);
    if (bs.IsNull()) return occ::handle<Geom2d_Curve>();
    if (tb < ta) bs->Reverse();  // the piece runs against the source, so its 2D curve runs that way too
    NCollection_Array1<double> knots = bs->Knots();
    BSplCLib::Reparametrize(p0, p1, knots);
    bs->SetKnots(knots);
    return bs;
}

/// The area of a shape's faces.
double area_of(const TopoDS_Shape& s) {
    GProp_GProps g;
    BRepGProp::SurfaceProperties(s, g);
    return g.Mass();
}

/// The volume of a shape, zero for a sheet.
double volume_of(const TopoDS_Shape& s) {
    GProp_GProps g;
    BRepGProp::VolumeProperties(s, g);
    return g.Mass();
}

/// Whether two measures agree within the drift a repair may move them by.
bool same_measure(double a, double b) {
    return std::abs(a - b) <= QYM_REPAIR_DRIFT * std::max(1.0, std::abs(a));
}

/// How far the area a face's triangles cover may stand from its own and the face still count as tessellated, a share:
/// the triangles of a plane face lie on it, short of it only by the chords of a curved boundary (a side of a cube of
/// 10 bounded by an arc of R5, laid at 0.1 mm and 0.3 rad, 0.24 % short); a ring whose two wires run along one line
/// covered 333 mm^2 of a face of 288, 16 % over.
constexpr double QYM_MESH_AREA_SHARE = 0.05;

/// The area the triangles of `tri` cover.
double triangulated_area(const occ::handle<Poly_Triangulation>& tri) {
    double sum = 0.0;
    for (int i = 1; i <= tri->NbTriangles(); ++i) {
        int a = 0;
        int b = 0;
        int c = 0;
        tri->Triangle(i).Get(a, b, c);
        const gp_Vec ab(tri->Node(a), tri->Node(b));
        const gp_Vec ac(tri->Node(a), tri->Node(c));
        sum += 0.5 * ab.Crossed(ac).Magnitude();
    }
    return sum;
}

/// The pinched face `f` of `work` taken apart: its pieces and the pieces of its edges laid into `rs`; false where it
/// stays as it is.
bool take_apart(const QymContext& cx, const TopoDS_Face& f, const QymShapeAncestors& owners,
                const occ::handle<BRepTools_ReShape> & rs) {
    BRep_Builder bb;
    QymShapeList raw;
    for (TopExp_Explorer e(f, TopAbs_EDGE); e.More(); e.Next()) raw.Append(e.Current());
    // SELF-INTERSECTING THE EDGES: coincident pieces become ONE edge, a long one is cut at the points of contact.
    // Without this the region builder reads the contours as "a hole inside" and returns one region over two places.
    // AN ALLOCATOR OF ITS OWN PER CALL: the low-level algorithms take OCCT's shared incremental allocator by default,
    // which threads at once share; with one of its own per call they lay the same faces on threads at once as one
    // after another (0 apart in 2400 runs).
    occ::handle<NCollection_IncAllocator> heap = new NCollection_IncAllocator();
    BOPAlgo_Builder gf(heap);
    for (QymShapeList::Iterator it(raw); it.More(); it.Next()) gf.AddArgument(it.Value());
    qym_configure(gf, cx);
    gf.Perform();
    if (gf.HasErrors()) return false;
    QymShapeList parts;
    QymShapeSet uniq;
    for (TopExp_Explorer e(gf.Shape(), TopAbs_EDGE); e.More(); e.Next())
        if (uniq.Add(e.Current())) parts.Append(e.Current());
    BOPAlgo_BuilderFace bf(heap);
    bf.SetFace(TopoDS::Face(f.Oriented(TopAbs_FORWARD)));
    bf.SetShapes(parts);
    qym_configure(bf, cx);
    bf.Perform();
    if (bf.HasErrors() || bf.Areas().IsEmpty()) return false;
    // ONE REGION IS A REASON ONLY WHEN THE FACE DOES NOT TESSELLATE: eaten from one side the piece stays connected,
    // but a contour so invalid the tessellator returns nothing makes the face vanish from the part. A healthy face
    // whose contours merely touched is left alone: rebuilding it for nothing shifts the geometry, and the next
    // operation (a chamfer fitted tight) stopped passing.
    // A FACE THE TESSELLATOR COVERS WRONG counts as one that does not tessellate: a rim of a frame eaten across
    // its front strip by two roundings meeting in its middle came back a ring of two wires along the line they met
    // on, its triangles laid across the roundings, 333 mm^2 for a face of 288
    if (bf.Areas().Extent() == 1) {
        const TopoDS_Shape probe = BRepBuilderAPI_Copy(f).Shape();
        const BRepMesh_IncrementalMesh laid(probe, 0.1, false, 0.3, false);
        TopLoc_Location loc;
        const occ::handle<Poly_Triangulation> tri = BRep_Tool::Triangulation(TopoDS::Face(probe), loc);
        if (tri.IsNull()) {
            // no triangles at all: taken apart below
        } else {
            // only a plane is measured so: the chords of a curved face stand off it by its sag
            const bool plane = BRepAdaptor_Surface(f, false).GetType() == GeomAbs_Plane;
            const double own = area_of(f);
            if (!plane || std::abs(triangulated_area(tri) - own) <= QYM_MESH_AREA_SHARE * own) return false;
        }
    }
    // A GUARD: the total area matches the face's, or this is a substitution of the geometry, not a repair
    double sum = 0.0;
    for (QymShapeList::Iterator it(bf.Areas()); it.More(); it.Next()) sum += area_of(it.Value());
    if (!same_measure(area_of(f), sum)) return false;
    for (QymShapeList::Iterator it(raw); it.More(); it.Next()) {
        const TopoDS_Edge& src = TopoDS::Edge(it.Value());
        const QymShapeList& im = gf.Modified(src);
        if (im.IsEmpty()) continue;
        // AN IMAGE EQUAL TO ITS SOURCE is not a replacement: an edge replaced by a wire holding that very edge
        // sends the rebuild into endless recursion
        if (im.Extent() == 1 && im.First().IsSame(src)) continue;
        // THE PIECES GET THEIR 2D CURVES FROM THE SOURCE EDGE on every face that holds it (a cut edge has a second
        // face, and that face needs the same pieces)
        if (owners.Contains(src)) {
            for (QymShapeList::Iterator of(owners.FindFromKey(src)); of.More(); of.Next()) {
                const TopoDS_Face& host = TopoDS::Face(of.Value());
                for (QymShapeList::Iterator k(im); k.More(); k.Next()) {
                    const TopoDS_Edge& part = TopoDS::Edge(k.Value());
                    double c2 = 0.0;
                    double d2 = 0.0;
                    if (!BRep_Tool::CurveOnSurface(part, host, c2, d2).IsNull()) continue;
                    occ::handle<Geom2d_Curve> pc = pcurve_of_piece(src, part, host);
                    if (pc.IsNull()) continue;  // not exact: the guards over the whole body decide
                    bb.UpdateEdge(part, pc, host, BRep_Tool::Tolerance(src));
                    bb.SameRange(part, true);
                    bb.SameParameter(part, false);  // `BRepLib::SameParameter` brings it together below
                }
            }
        }
        // THE PIECES ARE LAID IN ORDER ALONG THE SOURCE EDGE and face its way: out of order they give the
        // neighbouring face a contour that cannot be walked, and the body comes out invalid
        std::vector<TopoDS_Shape> ordered;
        for (QymShapeList::Iterator k(im); k.More(); k.Next()) ordered.push_back(k.Value().Oriented(TopAbs_FORWARD));
        std::sort(ordered.begin(), ordered.end(), [](const TopoDS_Shape& u, const TopoDS_Shape& v) {
            double u0 = 0.0;
            double u1 = 0.0;
            double v0 = 0.0;
            double v1 = 0.0;
            BRep_Tool::Range(TopoDS::Edge(u), u0, u1);
            BRep_Tool::Range(TopoDS::Edge(v), v0, v1);
            return u0 < v0;
        });
        TopoDS_Wire w;
        bb.MakeWire(w);
        for (const TopoDS_Shape& q : ordered) bb.Add(w, q);
        rs->Replace(src.Oriented(TopAbs_FORWARD), w);
    }
    TopoDS_Compound pieces;
    bb.MakeCompound(pieces);
    for (QymShapeList::Iterator it(bf.Areas()); it.More(); it.Next()) {
        TopoDS_Shape a = it.Value();
        if (f.Orientation() == TopAbs_REVERSED) a.Reverse();  // the piece faces the way the source did
        bb.Add(pieces, a);
    }
    rs->Replace(f, pieces);
    return true;
}

/// `made` written into `s` in place, the labels `s` had absorbed before kept in front of those the repair absorbed,
/// and everything remembered of `s` forgotten.
void land_in_place(QymShape& s, std::unique_ptr<QymShape> made) {
    std::vector<QymAbsorbedRow> absorbed = s.absorbed;
    absorbed.insert(absorbed.end(), made->absorbed.begin(), made->absorbed.end());
    s = *made;
    s.absorbed = absorbed;
    qym_forget_memos(s);
}

/// The even steps a side of a face is read at for the area its outline encloses.
constexpr int QYM_OUTLINE_STEPS = 8;

/// ROUGHLY THE AREA OF A FACE, WITH NO INTEGRATION: what its outline encloses in the parameters by the least stretch of
/// its surface at nine places, so it tells a face that is plainly large; 0 where a side has no curve on the surface.
double area_by_outline(const TopoDS_Face& given) {
    const TopoDS_Face face = TopoDS::Face(given.Oriented(TopAbs_FORWARD));
    double twice = 0.0;
    Bnd_Box2d box;
    std::optional<gp_Pnt2d> from;
    for (TopExp_Explorer e(face, TopAbs_EDGE); e.More(); e.Next()) {
        const TopoDS_Edge& side = TopoDS::Edge(e.Current());
        double a = 0.0, b = 0.0;
        const occ::handle<Geom2d_Curve> curve = BRep_Tool::CurveOnSurface(side, face, a, b);
        if (curve.IsNull() || Precision::IsInfinite(a) || Precision::IsInfinite(b)) return 0.0;
        if (side.Orientation() == TopAbs_REVERSED) std::swap(a, b);
        gp_Pnt2d last = curve->Value(a);
        if (!from) from = last;
        box.Add(last);
        for (int i = 1; i <= QYM_OUTLINE_STEPS; ++i) {
            const gp_Pnt2d next = curve->Value(a + (b - a) * i / QYM_OUTLINE_STEPS);
            twice += gp_Vec2d(*from, last).Crossed(gp_Vec2d(*from, next));
            box.Add(next);
            last = next;
        }
    }
    if (box.IsVoid()) return 0.0;
    double u0 = 0.0, v0 = 0.0, u1 = 0.0, v1 = 0.0;
    box.Get(u0, v0, u1, v1);
    const BRepAdaptor_Surface surface(face, false);
    double least = std::numeric_limits<double>::infinity();
    for (const double i : {1.0, 3.0, 5.0}) {
        for (const double j : {1.0, 3.0, 5.0}) {
            gp_Pnt at;
            gp_Vec along_u, along_v;
            surface.D1(u0 + (u1 - u0) * i / 6.0, v0 + (v1 - v0) * j / 6.0, at, along_u, along_v);
            least = std::min(least, along_u.Crossed(along_v).Magnitude());
        }
    }
    return std::abs(twice) / 2.0 * least;
}

/// Whether the fixing of small faces would take the face: a spot, or a strip between two of its sides, `width` wide.
bool fixing_takes(const TopoDS_Face& face, double width) {
    ShapeAnalysis_CheckSmallFace ask;
    if (ask.CheckSpotFace(face, width)) return true;
    TopoDS_Edge one;
    TopoDS_Edge other;
    return ask.CheckStripFace(face, one, other, width);
}

}  // namespace

/// IS THE FACE A CRACK? Under 1e-3 mm^2 of area (or a thousand widths) AND narrow: its width - twice the area over
/// the length of its border - under `width`. The strip a limiting rounding leaves is 1.6e-7 mm^2 along millimetres,
/// 4e-8 wide; a triangle of a mesh as small as 2e-4 mm^2 is 1e-2 wide, and the area alone took thousands of those for
/// cracks over a body made of a mesh (800 of 800 faces of a 0.2 mm ball). A crack wider than 1e-5 is told by the step
/// back that left it: a strip as wide as the step, along a side of up to a metre.
bool qym_crack_face(const QymContext& cx, const TopoDS_Shape& f, double width) {
    const double most = std::max(1e-3, width * 1e3);
    // a flat face of straight edges is cleared by its corners: a body made of a mesh has thousands too small for the
    // outline below to clear (20 645 of a handle, 1.5 s of every landing of it on the pool). A corner may stand off its
    // edges by its tolerance, so a face the corners do not show clearly wider than that is measured as any other
    if (const std::optional<QymFlatFace> flat = qym_flat_face(TopoDS::Face(f))) {
        const double area = flat->area.Modulus();
        if (area >= 10.0 * most || 2.0 * area >= (width + 10.0 * flat->off) * flat->border) return false;
    }
    // the outline first: every face of an imported engine, 39159 of them, was integrated over its whole surface to be
    // told no crack, a fifth of all the work of the import
    if (area_by_outline(TopoDS::Face(f)) >= 100.0 * most) return false;
    // then a rough area: the full integration over the fitted walls of a simplified handle took 1.4 s of an 11.6 s
    // node for 162 faces none of which was a crack
    if (cx.tally != nullptr) cx.tally->faces_integrated.fetch_add(1, std::memory_order_relaxed);
    GProp_GProps rough;
    BRepGProp::SurfaceProperties(f, rough, 0.1);
    if (rough.Mass() >= 10.0 * most) return false;
    const double area = area_of(f);
    if (area >= most) return false;
    GProp_GProps border;
    BRepGProp::LinearProperties(f, border);
    return border.Mass() > 0.0 && 2.0 * area / border.Mass() < width;
}

uint32_t qym_heal_pinched_faces(const QymContext& cx, QymShape& s) {
    if (s.shape.IsNull()) return 0;
    bool any = false;
    for (TopExp_Explorer e(s.shape, TopAbs_FACE); e.More() && !any; e.Next())
        any = face_is_pinched(TopoDS::Face(e.Current()), QYM_PINCH_TOUCH);
    if (!any) return 0;
    // THE WORK IS DONE ON A COPY: a boolean may nudge its arguments, and a pass that in the end changed nothing had
    // still moved the body by 2e-5, so the next operation missed a contact - "every other time", depending on what a
    // neighbouring thread did. The copy is thrown away when there is nothing to repair.
    BRepBuilderAPI_Copy cp(s.shape);
    const TopoDS_Shape work = cp.Shape();
    if (work.IsNull()) return 0;
    QymShapeIndex faces;
    TopExp::MapShapes(work, TopAbs_FACE, faces);
    QymShapeAncestors owners;
    TopExp::MapShapesAndAncestors(work, TopAbs_EDGE, TopAbs_FACE, owners);
    occ::handle<BRepTools_ReShape> rs = new BRepTools_ReShape();
    uint32_t healed = 0;
    for (int i = 1; i <= faces.Extent(); ++i) {
        const TopoDS_Face& f = TopoDS::Face(faces(i));
        if (face_is_pinched(f, QYM_PINCH_TOUCH) && take_apart(cx, f, owners, rs)) ++healed;
    }
    if (healed == 0) return 0;
    const TopoDS_Shape out = rs->Apply(work);
    if (out.IsNull()) return 0;
    // BRING THE PARAMETRISATION TOGETHER BEFORE MEASURING: a wrong-branch 2D curve on a cylinder is otherwise invisible
    // to both the check and the area, and surfaces only after tessellation
    BRepLib::SameParameter(out, Precision::Confusion(), true);
    // A GUARD OVER THE WHOLE BODY: the topology changes, the geometry stays to the micron. On a cylindrical neighbour a
    // carried 2D curve can miss by a branch and that face's area grows fivefold; area and volume catch it together.
    if (!same_measure(area_of(work), area_of(out)) || !same_measure(volume_of(work), volume_of(out))) return 0;
    // THE REPAIR HAS NO RIGHT TO SPOIL ANYTHING: a face lying in two places is better than a corpse
    if (!qym_sound(out, cx.parallel)) return 0;
    // THE LABELS THROUGH THE DOOR OF THE RESULT: the copy, then what the repair put in place of each face and edge -
    // rebuilding the contours makes new shapes even of a neighbour that was not split. A face cut in pieces keeps its
    // label on the first and records the others as its pieces.
    const QymShape before = s;
    QymBuilderHistory copied(cp);
    QymRepairHistory reshaped(rs, QymRepairAsk::Apply);
    QymChainHistory history(copied, reshaped);
    QymResultSpec spec;
    spec.operands.push_back(QymOperand{&before, QymCarry::Everything, "pinched"});
    // the pieces the operation before this repair recorded stay recorded on what they became: the pieces are told after
    // the whole operation, this repair included
    spec.recipe = [&](QymShape& q, QymCounters&) {
        for (QymLabels::Iterator it(before.split_of); it.More(); it.Next()) {
            QymShapeList images;
            for (QymShapeList::Iterator m(history.Modified(it.Key())); m.More(); m.Next())
                images.Append(m.Value());
            if (images.IsEmpty() && !history.Removed(it.Key())) images.Append(it.Key());
            for (QymShapeList::Iterator m(images); m.More(); m.Next()) {
                if (q.split_of.IsBound(m.Value())) continue;
                q.split_of.Bind(m.Value(), it.Value());
                const uint32_t* place = before.split_index.Seek(it.Key());
                if (place != nullptr) q.split_index.Bind(m.Value(), *place);
            }
        }
    };
    std::unique_ptr<QymShape> named = qym_result(history, out, spec);
    if (!named) return 0;
    land_in_place(s, std::move(named));
    return healed;
}

extern "C" QymStatus qym_heal_pinched(const QymContext* cx, QymShape* shape, QymHealOut* out) noexcept {
    return qym_guarded("heal/pinched", [&]() -> QymStatus {
        const QymStatus need = qym_need("heal/pinched", {{"null context", cx}, {"null output", out}});
        if (!qym_is_ok(need)) return need;
        if (!qym_alive(shape)) return qym_not_held(QymInput::Source, "heal/pinched");
        out->changed = qym_heal_pinched_faces(*cx, *shape);
        return qym_ok();
    });
}

// A FACE NARROWER THAN THE WIDTH IS A CRACK, NOT A FACE: taken out, its neighbours meeting across where it lay. A
// rounding of a radius equal to the width of the wall it runs into takes on the step back of 2e-8 (the limiting case)
// and leaves 4e-8 of that wall standing - a strip of 1.6e-7 mm^2 beside the next corner - and a rounding of that corner
// afterwards fails: of four corners of two 2 mm pockets rounded R2 after R2 on their far corners, the two with the
// strip beside them refused, and with the strips taken out all four took. The result is kept only if it is sound, has
// fewer faces and the same volume.
std::optional<uint32_t> qym_drop_slivers(const QymContext& cx, QymShape& s, double asked) {
    if (s.shape.IsNull()) return 0U;
    const double width = std::max(asked, QYM_CRACK_WIDTH_FLOOR);
    // EVERY FACE ASKED ON THE POOL, each read alone and nothing written. Measured on the private sample korobochka,
    // the faces of the eight results of a rebuild, none a crack: 79-92 ms one after another, 16-23 ms on the pool
    // (load 15-150).
    std::vector<TopoDS_Shape> faces;
    for (TopExp_Explorer fx(s.shape, TopAbs_FACE); fx.More(); fx.Next()) faces.push_back(fx.Current());
    const uint32_t before = static_cast<uint32_t>(faces.size());
    std::vector<char> crack(faces.size(), 0);
    const auto ask_one = [&](int i) {
        crack[static_cast<size_t>(i)] = qym_crack_face(cx, faces[static_cast<size_t>(i)], width) ? 1 : 0;
    };
    if (cx.parallel == QymParallel::Pool && faces.size() > 1)
        OSD_Parallel::For(0, static_cast<int>(faces.size()), ask_one);
    else
        for (int i = 0; i < static_cast<int>(faces.size()); ++i) ask_one(i);
    if (std::find(crack.begin(), crack.end(), 1) == crack.end()) return 0U;
    // THE FIXING IS ASKED ONLY WHERE IT HAS SOMETHING TO TAKE: it goes over the whole body, copied for it, and its
    // own two questions decide what it takes. Of a body of 1779 faces with four cracks, none of them a spot or a
    // strip to the fixing, 4.4 s went into a copy fixed, checked and thrown away.
    bool takes = false;
    for (size_t i = 0; i < faces.size() && !takes; ++i)
        takes = crack[i] != 0 && fixing_takes(TopoDS::Face(faces[i]), width);
    if (!takes) return 0U;
    // ON A COPY: the fixing edits the edges and faces it is handed in place, kept or not - run on the body itself it
    // took labels off a threaded shaft it then left as it was (88 faces, 86 labels)
    BRepBuilderAPI_Copy copier(s.shape);
    const TopoDS_Shape copy = copier.Shape();
    occ::handle<ShapeFix_FixSmallFace> fix = new ShapeFix_FixSmallFace();
    fix->Init(copy);
    // the precision is the width a crack is told by: at 1e-6 the fixing left a strip exactly 1e-6 wide (a blend of
    // 3.999999 on a face 4 wide, 20 long) standing, on all five ways of blending
    fix->SetPrecision(width);
    fix->SetMaxTolerance(width);
    fix->Perform();
    const TopoDS_Shape fixed = fix->FixShape();
    // the faces counted before the check: a body the fixing took nothing from is not worth checking
    uint32_t after = 0;
    for (TopExp_Explorer fx(fixed, TopAbs_FACE); fx.More(); fx.Next()) ++after;
    if (after >= before) return 0U;
    if (!qym_sound(fixed, cx.parallel)) return 0U;
    // a strip of `width` taken out moves its neighbours by about that much over the area they span
    Bnd_Box box;
    BRepBndLib::Add(s.shape, box);
    const double spread = box.IsVoid() ? 0.0 : box.SquareExtent();
    const double v0 = volume_of(s.shape);
    if (std::abs(volume_of(fixed) - v0) > std::max(QYM_REPAIR_DRIFT * std::max(1.0, std::abs(v0)), width * spread))
        return 0U;
    // THE LABELS THROUGH THE RECORD OF THE FIXING: carried by where things lay to 1e-6, the end walls of a staircase
    // whose chamfer stepped back moved 2e-7 at a corner and lost their labels. The two long sides of a strip become
    // one edge, its label chosen by the rule of every merge.
    QymBuilderHistory copied(copier);
    QymRepairHistory repaired(fix->Context(), QymRepairAsk::Apply);
    QymChainHistory history(copied, repaired);
    QymResultSpec spec;
    spec.operands.push_back(QymOperand{&s, QymCarry::Everything, "slivers"});
    std::unique_ptr<QymShape> named = qym_result(history, fixed, spec);
    if (!named) return std::nullopt;
    land_in_place(s, std::move(named));
    return before - after;
}

extern "C" QymStatus qym_heal_drop_slivers(const QymContext* cx, const QymSliverAsk* ask, QymHealOut* out) noexcept {
    return qym_guarded("heal/slivers", [&]() -> QymStatus {
        const QymStatus need =
            qym_need("heal/slivers", {{"null context", cx}, {"null request", ask}, {"null output", out}});
        if (!qym_is_ok(need)) return need;
        if (!qym_alive(ask->shape)) return qym_not_held(QymInput::Source, "heal/slivers");
        if (!(ask->width > 0.0)) return qym_not_above_zero(QymSizeName::Distance, "heal/slivers");
        out->changed = 0;
        QymShape& s = *ask->shape;
        const std::optional<uint32_t> taken = qym_drop_slivers(*cx, s, ask->width);
        if (!taken) return qym_fault("heal/slivers", "the repaired shape came back with no result");
        out->changed = *taken;
        return qym_ok();
    });
}

namespace {

/// The words `BRepCheck::Print` gives a status of the check (`InvalidCurveOnSurface`).
std::string qym_check_word(BRepCheck_Status status) {
    std::ostringstream os;
    BRepCheck::Print(status, os);
    std::string word = os.str();
    while (!word.empty() && (word.back() == '\n' || word.back() == ' ')) word.pop_back();
    return word;
}

/// WHY THE CHECK CALLS A SHAPE BROKEN: every status it holds against the shape and its elements, in every context an
/// element is checked in (an edge is checked as seen from each of its faces), counted by the kind of element, in a
/// fixed order: what the released kernel printed under a switch of the environment, which this bridge has none of,
/// so the words go with the refusal to the diagnostics. An element the analyzer holds no record of is passed over.
std::string qym_broken_words(const BRepCheck_Analyzer& check, const TopoDS_Shape& shape) {
    std::map<std::string, int> counts;
    const auto count = [&](const char* kind, const NCollection_List<BRepCheck_Status>& statuses) {
        for (NCollection_List<BRepCheck_Status>::Iterator it(statuses); it.More(); it.Next())
            if (it.Value() != BRepCheck_NoError) ++counts[std::string(kind) + " " + qym_check_word(it.Value())];
    };
    const auto of = [&](const char* kind, const TopoDS_Shape& element) {
        try {
            OCC_CATCH_SIGNALS
            const occ::handle<BRepCheck_Result> result = check.Result(element);
            if (result.IsNull()) return;
            count(kind, result->Status());
            for (result->InitContextIterator(); result->MoreShapeInContext(); result->NextShapeInContext())
                count(kind, result->StatusOnShape());
        } catch (Standard_Failure const&) {
        }
    };
    of("shape", shape);
    const TopAbs_ShapeEnum kinds[] = {TopAbs_SOLID, TopAbs_SHELL, TopAbs_FACE, TopAbs_WIRE, TopAbs_EDGE, TopAbs_VERTEX};
    const char* words[] = {"solid", "shell", "face", "wire", "edge", "vertex"};
    for (size_t k = 0; k < std::size(kinds); ++k) {
        QymShapeIndex elements;
        TopExp::MapShapes(shape, kinds[k], elements);
        for (int i = 1; i <= elements.Extent(); ++i) of(words[k], elements(i));
    }
    std::ostringstream os;
    os << "the shape is still broken after the repair";
    const char* between = ": ";
    for (const auto& [what, times] : counts) {
        os << between << what << " x" << times;
        between = ", ";
    }
    return os.str();
}

}  // namespace

void qym_face_out(TopoDS_Solid& solid) { BRepLib::OrientClosedSolid(solid); }

void qym_store_plane_curves(const QymContext& cx, const TopoDS_Shape& s) {
    for (TopExp_Explorer f(s, TopAbs_FACE); f.More(); f.Next()) {
        qym_hear(cx);
        NCollection_List<TopoDS_Shape> edges;
        for (TopExp_Explorer e(f.Current(), TopAbs_EDGE); e.More(); e.Next()) edges.Append(e.Current());
        BRepLib::BuildPCurveForEdgesOnPlane(edges, TopoDS::Face(f.Current()));
    }
}

QymHealed qym_healed(const QymContext& cx, const QymShape& made, const QymHealAsk& ask) {
    QymHealed healed;
    const QymShape own = qym_own_copy(cx, made);
    ShapeFix_Shape heal(own.shape);
    // the fix ends at its next sub-shape when the stop of the call is asked: what it left is no repair
    const occ::handle<QymProgress> heard = new QymProgress(cx.stop);
    heal.Perform(heard->Start());
    qym_hear(cx);
    const TopoDS_Shape res = heal.Shape();
    if (res.IsNull() || qym_kind_of(res) == QymBodyKind::Empty) {
        healed.fault = QymHealFault::Empty;
        return healed;
    }
    if (ask.check == QymHealCheck::Sound) {
        const BRepCheck_Analyzer check(res, true, cx.parallel == QymParallel::Pool);
        if (!check.IsValid()) {
            healed.fault = QymHealFault::Broken;
            healed.words = qym_broken_words(check, res);
            return healed;
        }
        if (!qym_solids_closed(res)) {
            healed.fault = QymHealFault::Open;
            return healed;
        }
    }
    // A HEAL DOES NOT BUY SOUNDNESS WITH A WIDER TOLERANCE: past the ceiling of a result, or past what the shape held
    // when it was handed, where that was wider already (a body read from a file). The heal sets no ceiling of its own
    // that holds - asked a largest tolerance of 1e-6 it left an edge at 5.5e-6 - so what it left is measured.
    if (ask.check != QymHealCheck::Nothing) {
        healed.tolerance = qym_largest_tolerance(res);
        healed.ceiling = qym_tolerance_ceiling(cx, made.shape);
        if (healed.tolerance > healed.ceiling) {
            healed.fault = QymHealFault::OverCeiling;
            return healed;
        }
    }
    QymRepairHistory history(heal.Context(), ask.history);
    QymResultSpec spec;
    spec.operands.push_back(QymOperand{&own, QymCarry::Everything, ask.tag});
    // the pieces a recipe recorded are not labels, and are carried apart where the record is read for the image of
    // each face (a heal inside an operation); the heal of the door reads it applied and keeps no pieces
    if (ask.history == QymRepairAsk::Value) spec.recipe = [&](QymShape& out, QymCounters&) {
        for (QymLabels::Iterator it(own.split_of); it.More(); it.Next()) {
            const TopoDS_Shape now = history.Image(it.Key());
            if (now.IsNull() || now.ShapeType() != TopAbs_FACE) continue;
            out.split_of.Bind(now, it.Value());
            if (const uint32_t* at = own.split_index.Seek(it.Key())) out.split_index.Bind(now, *at);
        }
    };
    std::unique_ptr<QymShape> out = qym_result(history, res, spec);
    if (!out) {
        healed.fault = QymHealFault::Empty;
        return healed;
    }
    if (ask.check == QymHealCheck::KeepingVolume) {
        if (qym_validity(*out, cx.parallel) == QymValidity::Broken) {
            healed.fault = QymHealFault::Broken;
            return healed;
        }
        const double before = qym_exact_volume(made, cx.parallel);
        if (std::abs(qym_exact_volume(*out, cx.parallel) - before) > QYM_REPAIR_DRIFT * std::abs(before)) {
            healed.fault = QymHealFault::Moved;
            return healed;
        }
        // the faces the operation made are not known through the copy: every face counts as made where a check asks
        out->fresh.reset();
    }
    healed.shape = std::move(out);
    return healed;
}

QymShape qym_held_copy(const QymContext& cx, const QymShape& source) {
    QymShape held = qym_own_copy(cx, source);
    ShapeFix_ShapeTolerance limit;
    limit.LimitTolerance(held.shape, Precision::Confusion(), cx.tolerances.held);
    return held;
}

QymStatus qym_refuse_past_ceiling(const QymPastCeiling& past, const char* step, const char* what) {
    QymReasonFacts facts = qym_facts();
    facts.tolerance_over_ceiling.tolerance = past.tolerance;
    facts.tolerance_over_ceiling.ceiling = past.ceiling;
    const QymReason reason =
        past.whose == QymPastWhose::Result ? QymReason::ToleranceOverCeiling : QymReason::BodyTooLoose;
    return qym_refuse_with(reason, facts, step, what);
}

QymStatus qym_refuse_over_ceiling(double tolerance, double ceiling, const char* step, const char* what) {
    return qym_refuse_past_ceiling(QymPastCeiling{QymPastWhose::Result, tolerance, ceiling}, step, what);
}

QymStatus qym_over_ceiling(const QymHealed& healed, const char* step) {
    return qym_refuse_over_ceiling(healed.tolerance, healed.ceiling, step,
                                   "the repair left a tolerance past the ceiling");
}

double qym_tolerance_ceiling(const QymContext& cx, const TopoDS_Shape& source) {
    return std::max(cx.tolerances.held, qym_largest_tolerance(source));
}

// REPAIR A SHAPE THE CHECK CALLS BROKEN. An operation sometimes hands back a solid with a small defect: the check
// rejects it and a person sees "broken solid" where the part is essentially right. `ShapeFix_Shape` straightens such
// defects out; the labels pass through the repair's record, or the part would lose all its references at once.
extern "C" QymStatus qym_heal_fix(const QymContext* cx, const QymShape* shape, QymShape** out) noexcept {
    return qym_guarded("heal/fix", [&]() -> QymStatus {
        if (out != nullptr) *out = nullptr;
        const QymStatus need = qym_need("heal/fix", {{"null context", cx}, {"null output", out}});
        if (!qym_is_ok(need)) return need;
        if (!qym_alive(shape)) return qym_not_held(QymInput::Source, "heal/fix");
        if (shape->shape.IsNull() || qym_kind_of(shape->shape) == QymBodyKind::Empty)
            return qym_refuse(QymReason::EmptyResult, "heal/fix", "the shape holds no face");
        // a face the repair cut in pieces keeps its label on the first and records the rest as its pieces: all of them
        // under the one label made two faces a reference could not tell apart
        QymHealed healed = qym_healed(*cx, *shape, QymHealAsk{"heal", QymRepairAsk::Apply, QymHealCheck::Sound});
        switch (healed.fault) {
            case QymHealFault::None: return qym_hand_out(std::move(healed.shape), out, "heal/fix");
            case QymHealFault::Empty:
                return qym_refuse(QymReason::EmptyResult, "heal/fix", "nothing was left after the repair");
            case QymHealFault::Broken: return qym_refuse(QymReason::BrokenSolid, "heal/fix", healed.words.c_str());
            case QymHealFault::Open:
                return qym_refuse(QymReason::BrokenSolid, "heal/fix", "a shell of the solid is left open");
            case QymHealFault::OverCeiling: return qym_over_ceiling(healed, "heal/fix");
            case QymHealFault::Moved: break;
        }
        return qym_fault("heal/fix", "a heal of the door refused on its volume, which it does not check");
    });
}
