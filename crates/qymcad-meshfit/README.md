# qymcad-meshfit

Layer: 2 meshfit

## Owns
Mesh recognition: a triangle mesh in, the exact surfaces it is made of out. The mesh is prepared (corners welded,
slivers mended or dropped, every triangle wound outward, holes found), split into regions each lying on one surface -
a plane, cylinder, cone, sphere or torus, a screw surface (a thread's flank, an auger's flight, a spring's wire) or a
smooth wall fitted by one bicubic B-spline - and the corners and edges where the regions meet are placed on the
surfaces, every edge given its curve (line, circle, ellipse or the points it runs through). A free form gathered
from a mosaic is that one spline wherever the spline holds it. The pieces of one smooth wall are joined where one
spline holds them, and the border of two walls meeting smoothly is drawn as short as it can be. Every corner is seated
on the curves that end in it, and an edge no line, circle or ellipse fits is drawn smooth between its two surfaces, not
along the teeth of the triangles. The faces are tried by
the kernel through the `FaceTrial` trait in rounds, and a region whose face fails is cut into smooth walls, and only
what no wall holds stays a mesh. Where the shell still does not close, the regions round its open sides go back to the
mesh ring by ring until it does. The regions of a large mesh are tried for side by side on the threads given, and are
the same on any number of them. The result, a
`Recognition`, is plain data the kernel turns into faces and sews. The same split without the edges, `classify`, is
the preview: the kind of surface of every triangle and the count of regions of each kind; the count of a
`Recognition` after its rounds (`Recognition::kinds`) is what the kernel builds. Both are
built from one setup (`RecogniseSettings::tolerance`), so the preview and the build cannot disagree on a tolerance.
The fits themselves stand on the shared engines of `qymcad-math` (plane, sphere, circle and axis fits,
Levenberg-Marquardt, the sparse Cholesky solve).

## Doors
Recognising:
- `recognise`, `RecogniseRefusal` - the whole chain: prepare, split, find corners and edges, try faces in rounds, give a
  `Recognition`
- `MOST_REGIONS`, `RecogniseRefusal::FreeForm` - the most surfaces a mesh is split into; past them it is a relief or a
  scan, foreseen from a sample of its triangles before it is split
- `classify`, `Classification`, `TriangleKind`, `regions_of`, `SurfaceKind` - the same split without the edges,
  triangle by triangle, the split its contract reads; the count of a kind in a `KindCounts` of `qymcad-kernel-port`
- `surfaces_of`, `MeshSurface` - the same split as pieces of the mesh as given, in the numbers of its triangles, each
  with its kind and its axis: the faces of a mesh no body is built of; a free form is refused
- `Recognition::kinds` - the faces of each kind after the rounds and the triangles left as mesh
- `prepare_report`, `PreparedReport`, `BorderLoop`, `Closure` - the preparation alone: borders, triangles dropped, sides
  three triangles share, windings turned, the chord deflection the mesh was made with
- `RecogniseSettings`, `RecogniseSettings::tolerance`, `Tolerance::distance`, `Tolerance::angle`, `Tolerance::sharp` -
  how strictly a mesh is recognised, as the person sets it, and the one tolerance both doors run with
- `Stop`, `Stopped` - asked at every region of every phase and every few thousand triangles within its loops, so a
  recognition nobody waits for ends in a moment, a mesh of one region too; asked no more once it said yes

What the kernel tries and builds:
- `FaceTrial`, `FaceTrialReport`, `FaceTrialReport::unsewn`, `FaceTried`, `FaceBuild` - the kernel's trial of the faces
  of a round: what each face took of its surface, which sides stayed unsewn
- `Recognition`, `RecognisedFace`, `RecognisedFace::kind`, `SurfaceFace`, `MeshPatch`, `FaceLoop`, `EdgeUse`, `Way`,
  `Facing` - the faces by region, their loops of edges and which way their surface faces
- `RecognisedSurface`, `RecognisedSurface::kind`, `Sphere`, `Cone`, `Torus`, `HelixFace`, `RoundHelixFace`, `CoilFace`,
  `Screw`, `FreeForm`, `AngleSpan`, `LengthSpan` - the surface of a face
- `SurfaceSpline`, `SurfaceSpline::at`, `SurfaceSpline::param_of`, `SurfaceSpline::poles`, `SurfaceSpline::knots_u`,
  `SurfaceSpline::knots_v`, `SurfaceSpline::frame`, `SplineFrame`, `Param`, `ParamSpan` - a smooth wall as the bicubic
  B-spline the kernel's surface takes
- `RecognisedEdge`, `EdgeCurve`, `EdgeEllipse`, `EdgeEnds`, `EdgeSide`, `Hold` - an edge between two faces and the curve
  it runs along

## Must not
- call the kernel itself: it asks through `FaceTrial` and receives a `Recognition` as plain data
- start a thread: the tries are mapped over the `ThreadBudget` it is given (`qymcad_threads::map_on`)
- depend on egui, eframe, wgpu, `qymcad-words` or `qymcad-occt`
- depend on a crate of a higher layer
