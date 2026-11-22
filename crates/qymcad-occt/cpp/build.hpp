#pragma once
// WHAT THE SPLIT FILES OF HALF A BUILD WITH beyond `common.hpp`: the reader of a chain of profile edges and the one way
// the regions of a profile are swept (both defined in `build.cpp`, read by `build_prism.cpp` and `build_sweep.cpp`),
// and the moving of seams off the ends of edges to blend (defined in `blend_seams.cpp`, read by `blend.cpp`). One
// declaration each, so a file that defines one and a file that calls it cannot drift apart.

#include "common.hpp"

#include <BRepFilletAPI_MakeFillet.hxx>
#include <BRepPrimAPI_MakeSweep.hxx>
#include <TopoDS_Face.hxx>

/// The outer loop of `wire` read onto `plane` as a chain that need not close (a sweep path, a section of a surface
/// loft), each edge labelled for `role` as `qym_wire_build` labels it with region 0; not oriented. `WireVersion`,
/// `NoProfile` for a loop with no edge, `ProfileNotClosed` where the edges do not join end to end. Defined in
/// `build.cpp`.
QymStatus qym_chain_build(const QymContext& cx, const gp_Ax3& plane, const QymWire& wire, QymFaceRole role,
                          QymBuiltLoop& out);

/// What sweeps one face of a profile into a solid: the builder, built; or the refusal of the step.
using QymIslandSweep = std::function<QymStatus(const TopoDS_Face& face, std::unique_ptr<BRepPrimAPI_MakeSweep>& made)>;

/// What is done to the swept solid of one region before the regions are joined (the prism trimmed by the face it
/// reaches); empty for none.
using QymIslandFinish = std::function<QymStatus(uint32_t region, std::unique_ptr<QymShape>& island)>;

/// THE ONE WAY A PROFILE OPERATION SWEEPS ITS REGIONS: the regions read onto `plane` (`qym_wire_build`, walls labelled
/// `role`), fused in their plane into faces, each face swept by `sweep`, its caps labelled `CapStart`/`CapEnd` with the
/// lowest region it holds and each wall after the profile edge it swept, finished by `finish`, and the solids of
/// regions apart joined into one compound. Defined in `build.cpp`.
QymStatus qym_islands_swept(const QymContext& cx, const gp_Ax3& plane, const QymSlice<QymWire>& regions,
                            QymFaceRole role, const QymIslandSweep& sweep, const QymIslandFinish& finish,
                            std::unique_ptr<QymShape>& out);

/// Whether edge `e` can carry a blend: not degenerate, and with a face on either side that are two faces. Defined in
/// `blend_edges.cpp`.
bool qym_bladeable(const TopoDS_Edge& e, const QymShapeAncestors& e2f);

/// The angle between the normals out of faces `a` and `b` of `edge` at the parameter `t` of its curve, radians; none
/// where a face has no normal there. Defined in `blend_edges.cpp`; read by the bevel by an angle and the rounding by
/// a chord.
std::optional<double> qym_faces_apart(const TopoDS_Edge& edge, const TopoDS_Face& a, const TopoDS_Face& b, double t);

/// How the law of a rounding by a chord was laid: laid, refused where the faces of an edge meet smoothly along it, or
/// not laid where a face of an edge has no normal at a point of its law.
enum class QymChordLaid { Laid, FacesTangent, NoNormals };

/// THE ROUNDING OF `mk` BY THE CHORD `chord`: `prepare` sets a maker of `body` up with its edges added and its reach,
/// and the radius of every edge of its contours is laid as a law that keeps the rounding `chord` wide across the edge,
/// corrected by measure where the angle between its faces changes along it. `FacesTangent` where the faces of an edge
/// meet smoothly somewhere along it. Defined in `blend_chord.cpp`.
QymChordLaid qym_chord_rounding(BRepFilletAPI_MakeFillet& mk, const QymShapeAncestors& e2f, double chord,
                                const std::function<void(BRepFilletAPI_MakeFillet&)>& prepare,
                                const TopoDS_Shape& body);

/// THE CHECK THAT A BLEND OF `source` STANDS WITHIN IT: `made` stands no further past the box of `source` than `reach`,
/// the size of the blend, and keeps a volume above zero and within that box; refused `BlendPastBody` or
/// `BlendVolumeWrong` otherwise. Defined in `blend_kept.cpp`.
QymStatus qym_kept_in(const QymContext& cx, const QymShape& source, const QymShape& made, double reach);

/// THE BODY WITH THE SEAMS AT THE ENDS OF `edges` MOVED HALF A TURN AWAY, every label carried and healed, a body of its
/// own; null when no seam touches an end of those edges or it could not be moved. Defined in `blend_seams.cpp`.
std::unique_ptr<QymShape> qym_blend_seams_moved_off(const QymContext& cx, const QymShape& body,
                                                     const std::vector<TopoDS_Edge>& edges);
