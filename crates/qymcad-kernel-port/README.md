# qymcad-kernel-port

Layer: 2 kernel

## Owns
The port to the B-rep kernel: traits and typed records only, no kernel and no FFI. Every crate that builds, asks about,
tessellates, saves or exchanges an exact body does it through this port; the one implementation (`qymcad-occt`) is
written against it and nothing above sees it. It holds the session a document keeps its bodies in (`KernelFactory`,
`KernelSession`, `KernelSettings`) and the parcels a parallel wave splits it into; the one build request
(`BodyOperation`) with every operation the kernel performs as a named ask record (`Work`: prism, revolve, sweep, loft,
primitive, fillet, chamfer, hole, helical groove or rib, shell, thicken, draft, push, remove, split, copy and offset
faces, patch, replace faces, stitch, split body, pattern, pattern of features, mirror, move, trim, boolean, take one
solid, a mesh made a body or recognised into exact surfaces, a read solid landed); what an operation means to do to the
volume and the one rule that judges it (`Intent`, `judge_intent`); what a build gives back (`Landed`, `TrialOutcome`,
`LandingNote`) or why it refused (`KernelRefusal`, `RefusalReason`, each said through catalogue keys); every question
the kernel answers about held bodies (`Question`, `Answer`: clashes, the axis of a face, edges - each sharp one told convex or concave - the edges of a face, the
edges a blend takes along its chain,
soundness, volume, solids, kind, box, the largest tolerance, an export mesh); topological names as values with ids fixed
across machines (`FaceName`, `EdgeName`, `VertexName`, `NameId`), read through `NameLookup` and returned as
`NamedAfter`; the one tessellation rule (`GeomQuality::deflection` and `GeomQuality::angle`, together
`GeomQuality::step` -> `MeshStep`); a body saved as bytes (`BodyBlobs`); and the tree of an exact STEP or IGES file read or written (`ExactTree`, `ExportTree`).

## Doors
Sessions:
- `KernelFactory`, `KernelSettings` - open a `KernelSession` per document, with its `GeomQuality`, thread budget,
  `DiagnosticSink` and scratch folder
- `KernelSession::apply` - THE build door: a `BodyOperation` lands as `Landed` or is refused with a `KernelRefusal`
- `KernelSession::trial`, `TrialOutcome` - the same door on copies, landing nothing: what a preview and a field check
  ask
- `KernelSession::recognised_kinds`, `RecognisedKinds`, `KindCounts` - a recognition of a mesh counted by kind as the
  kernel builds it, nothing landed, with a stop: what the count before Enter reads
- `Drawn::rounded`, `Drawn::surface_strays`, `Drawn::strays_about`, `chords_inside` - how far the triangles of a body drawn stray from its surface, and how far the chords of a bare mesh stand inside the circles its round edges are read as, of the whole and about one face
- `KernelSession::drawn`, `Drawn` - an exact shape no document holds (the copy of a part an add-on keeps) read from its bytes and drawn at the session's quality or within a length of its surface (`Fineness`), the kind and the axis of every face read with it (`FaceKinds`), mesh and edge lines, its vertices named as those of a landed body with no document (the same bytes drawn again give the same names), how far the mesh strays from the faces (`Drawn::strays`), on a session holding no body
- `KernelSession::hold_again`, `HeldAgain` - a held body standing under a second key too: one shape and two bodies, nothing copied, checked or tessellated
- `KernelSession::drop_body` - forget a body
- `KernelSession::split`, `KernelSession::join`, `ParcelPlan`, `ParcelAsk`, `Parcel` - the held bodies moved into
  sessions of their own for a parallel wave, and taken back
- `KernelSession::save_bodies`, `KernelSession::load_bodies`, `BodyBlobs`, `BodyBlob`, `ShapeBytes` - bodies as bytes
  for the bundle, and back

Building:
- `BodyOperation`, `BodyOperation::source_check` - the one build request: target `BodyKey`, source, `Work`,
  `RoleRecipe`, `Intent`
- `Work`, `Work::kind`, `Work::source`, `OpKind`, `OpKind::name`, `SourceUse` - every operation the kernel performs, and
  the kind a refusal or a step is told under
- `Combine`, `Combine::joining`, `Joining` - how a profile tool or a primitive meets the source body
- `PrismAsk`, `RevolveAsk`, `SweepAsk`, `LoftAsk`, `Profiles`, `PlacedWire`, `ToolSpan`, `PrismReach`, `UpToWay`,
  `Crossing`, `LayerWalls`, `FacesOn` - plane profiles swept into a body; a prism up to a face or to several of one body (each
  region on the face its run meets) or along one (the layer a depth under it), a face of another part carried to where
  that part stands; a loft through its sections alone or along a path, sections
  of different counts of holes closing a hole without a pair to a point
- `PrimitiveAsk`, `PrimitiveShape`, `BlockSize`, `HoleAsk`, `HoleTool`, `HoleSite`, `HelicalAsk`, `HelixKind` - solids
  made or carved from numbers: primitives, holes, threads and augers
- `FilletAsk`, `FilletRadius` (one radius, a chord, radii varied or per edge, or two legs - `FilletRadius::TwoLegs`, the first on a reference face, `FilletAsk::turned` the edges laying it on the other; a chord turned - `FilletRadius::TiltedChord`, its legs found from the faces of each edge; `FilletAsk::first_legs_ask` the question of its first legs asked as of a chamfer of the same legs), `RadiusAt`, `RadiusAlong`, `RadiusTransition`, `EdgeRadius`, `EdgeChoice`, `ChamferAsk` (`ChamferAsk::partial` and `ChamferAsk::spans` its span of each edge, as of a fillet), `ChamferSize`, `EdgeChamfer`, `ChainReach`, `FilletPartial` (the whole edge or a span of it between two shares of its length), `EdgeSpan` (edges given a span of their own, `FilletAsk::spans`), `BlendOverflow` (rolled along an edge it runs off at, kept to the surface of its face and cut by the face it runs into, or Auto - the whole blend rolled if that builds, else kept), `FilletCorner`, `FilletSection`, `ChamferCorner`
  - fillets (a constant radius, a chord across the edge, a radius varying along the edges - at vertices and
    at points along them, smooth or straight between - or a radius per set of edges, two on
    one chain of tangent edges refused; the curve across them the arc, a conic of a shoulder, or a curve continuous
    in curvature with its faces, its corner patches smooth) and chamfers (one leg, two legs, or a leg and an angle,
    or a size per set of edges, two on one chain of tangent edges refused and a mitred corner of three refused, each
    edge asked able to lay its first leg on the other face of its pair - `ChamferAsk.turned`),
    reaching along the tangent chain of the edges asked or the edges asked only, the corners of roundings met there
    or set back, the bevels of a chamfer met in a flat patch, mitred or blended standing back
- `ShellAsk`, `ThickenAsk`, `DraftAsk`, `PushAsk`, `FaceSet`, `SplitFacesAsk`, `OffsetAsk`, `PatchAsk`, `ReplaceAsk`,
  `StitchAsk`, `TrimAsk` - the operations on faces of a held body
- `SplitAsk`, `PatternAsk`, `PatternJoins` (the copies united with the source, or alone side by side), `FeaturePatternAsk`, `FeatureCopy`, `MirrorAsk`, `MirrorOf`, `MirrorOf::image_names`, `MoveAsk`, `MovedNames` (a moved body named as it was or apart, a copy beside its original), `BooleanAsk` (its tool carried by a placement: a body of another part), `TakeSolidAsk`,
  `MeshAsk`, `RecogniseAsk`, `ImportAsk` - whole bodies split, copied, placed, combined, or brought in from a mesh or a
  file; what features did to a body, by the body before and after each, repeated at other places or reflected in a plane
- `MirrorKeeps::image_names` - the names the image of a mirror takes: its source's where it replaces it, the
  second instance's where it stands beside it
- `RoleRecipe`, `RoleSources`, `SideSource`, `ProfileFrom` (a side or a cap named after a record of the sketch or after an element of a body by its name), `PickedEdge`, `ImageNames` - what the faces an operation makes are named
  after
- `Intent`, `judge_intent`, `met_to_a_percent`, `VolumeChange`, `VolumeReading`, `ToolVolume` - what an operation means
  to do to the volume, the one rule that judges the result, and whether readings to a percent already show it met

Results and refusals:
- `Landed`, `EdgeLine`, `BodyVertex`, `MeetingEdge`, `EdgeEnds`, `LandingNote` - a body landed: display mesh, edges as
  drawn with the faces on their sides now (`EdgeLine::faces`, what the outline of a face is read from), vertices,
  names, yellow notes
- `KernelRefusal`, `RefusalReason`, `RefusalReason::key`, `RefusalReason::edges`, `RefusalReason::faces` - every refusal of the kernel, typed, said through `Said`; the edges a refusal names, and the faces too narrow for a radius a fillet refused
- `FilletEdgeIssue`, `BlendEdgeFault`, `EdgeTakes`, `TakesNothing` (why an edge takes no radius at all), `EdgeScope`, `BlendStage`, `ShellStage`, `OffsetCause` (why the kernel could not offset the faces of a shell, as it told it), `PushStage`, `HelixStage`,
  `PathFault`, `RecogniseStage` - what a refusal carries: which edge of a fillet refused and what it takes, which edges
  the kernel named of a blend it did not build and where each stopped, the step that failed

Questions:
- `KernelSession::ask`, `Question`, `Answer` - every question about held bodies answered on copies, the answer named
  after the question
- `PlacedBody`, `Clash`, `Overlap`, `EdgeInfo`, `Junction`, `Junction::is_sharp`, `Lean`, `FaceInfo`, `FaceKinds`, `FaceKinds::of`, `FaceKinds::kept`, `KindsKept` (the kinds kept with a body in a file, read back), `FaceKinds::surface`, `FaceKinds::axis`, `FaceKinds::surfaces`, `FaceKinds::axes`, `SurfaceKind`, `FaceAxis`, `SolidInfo`,
  `BodyKind`, `Validity`, `BoxReading`, `BodyMarks`, `MadeFaces`, `CurvatureStation`, `FaceCurvature`, `FirstLeg`, `RibbonSection`, `TopologyCount`, `TopologyCount::characteristic` - what
  the questions ask and the answers hold, the shells, faces, edges, vertices and free edges of a body counted
  (`Question::Topology`), the curvature of the faces of an edge across it and the face the first leg of
  each edge of a chamfer lies on (`Question::ChamferLegs`) and the section of the ball of a rounding rolling along an edge (`Question::BlendRibbon`) among them
- `KernelSession::mesh`, `KernelSession::quality`, `GeomQuality::deflection`, `GeomQuality::angle`, `GeomQuality::step`,
  `MeshStep` - a held body tessellated, by THE tessellation rule of the program

Names:
- `FaceName`, `FaceName::whole`, `FaceRole`, `NameSource`, `CutOff`, `Side`, `EdgeName`, `FacePair`, `FacePair::holds` (whether an edge so named runs along a face), `EndFaces`,
  `VertexName`, `VertexEnd` - topological names as values
- `VertexName::of`, `VertexName::of_meetings`, `VertexName::at_end`, `VertexName::on`, `VertexName::end` - the name of a
  vertex: by the edges meeting there, or by the one edge that ends there alone and which end of it; the same place on
  other edges
- `NameId::of_face`, `NameId::of_edge`, `NameId::of_vertex` - the id of a name: a hash fixed across machines and
  releases
- `NamedAfter`, `NewName`, `NewName::id`, `Absorbed` - the naming facts of a landing, returned as values
- `NameLookup`, `NameBook`, `NoNames` - the read-only view of the document's name table the kernel names by

Exchange:
- `KernelSession::read`, `ExchangeSource`, `ExactFormat`, `ExactTree`, `ReadSolid`, `ReadFaceColour`, `ReadFaceName` - a
  STEP or IGES file read into its tree, nothing landed, a stop heard inside the reading of a STEP file
- `KernelSession::write`, `ExportTree`, `ExportNode`, `WriteFaceColour`, `LengthUnit` - held bodies written as the bytes
  of a file
- `ExchangeError` - why an exchange did not happen

Keys, amounts, cancellation:
- `BodyKey`, `NodeKey`, `EntityKey`, `PartKey` - the opaque keys the port receives (`from_bits`, `bits`)
- `PieceCount`, `SolidIndex`, `StationCount` (`of`, `get`, `MOST`), `Volume` - counts and amounts besides lengths and angles
- `Stop`, `NeverStop` - the cancellation every long kernel call listens to
- `DiagnosticSink`, `Diagnostics`, `Diagnostic` - where the developer detail of a refusal goes

## Must not
- hold a kernel, a binding or any FFI: the one implementation is `qymcad-occt`, which only the app and the harness may
  depend on (other crates take it in their checks only)
- write text for the person: every refusal, note and exchange error says itself through `Said` with catalogue keys
- depend on egui, eframe, wgpu, `qymcad-words` or a crate of a higher layer
- write the document's name table
