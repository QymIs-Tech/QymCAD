# qymcad-scene

Layer: 5 view

## Owns
What is shown: the one scene every reader of the 3D view takes (the renderers, the pick, the fit of the view, the
overlays). From a `SceneInput` (a revision of the document, its derived data, the context worked in, what is being
edited, the section, the looks a tool asks, the switches of the view, the items hidden by hand, the palette and the
door to the curves of sketches) `scene_of` makes the `Scene`, or hands back the last one when nothing changed. Every
body shown, the bodies of the copies of component patterns among them, is a `SceneItem` with its world placement from
the document's one door, its `Look` (colour, the colours a file gave its faces, selected or not, solid or see-through,
the colour of a clash), the kind of surface of each face, and its block: triangles, edges and vertices in the frame
of the body, read in the world through its placement, cut by the section, with a bounding volume hierarchy built with
it; its world boxes are the boxes of the block carried, as tight for a body moved along, a little wider for one
turned. The scene also holds the sketches shown on their
planes in the world (curves, points, closed contours, texts), the free contours, the datums with the shape each is
drawn as, and the three base planes of the component worked in. `shown` is the one visibility rule, with the reason
an item is hidden (gone, consumed, suppressed, past the bar, outside the context, hidden around the part worked in context, hidden by hand, cut away and so on),
so what is pickable is what is drawn. On a scene the crate answers the nearest surface a ray meets and every edge
segment within reach of a ray, the box of what is shown or of a selection, the caps that close a section, the edges a
frame draws within its budget (picked ones first), the looks that paint the clashes of an assembly, and the blocks
the graphics card takes as plain data (indexed vertices per item, the look table, pieces each keeping its
place among buffers within the card's limit, smooth shading normals). `SceneCache` (the blocks, one for
every item drawn by one shape and cut alike, and the tables of the colours of faces of the items shown, kept while what they were made
from stands; a body hidden by where the person works rests: its block and its place on the card are kept, so the step
back shows it in the first frame) and `BlockCache` are owned by the viewport and passed by `&mut`. A function that asks what is shown, where it stands in the world or what a ray meets in the view comes here.

## Doors
- `scene_of`, `Scene`, `SceneCache`, `SceneCache::on` (its blocks laid on threads), `SceneCache::take` with `ReadyBlock`, `LaidBody::block_ahead`, `LaidBody::weight` and `LaidWeight` (the block of a heavy laid body made by a job before the frame that shows it), `tree_of` (the hierarchy of a mesh grown on threads) - THE ONLY PRODUCER of what is shown: the scene of an input, the last one when every input is the same
- `part_scene` - the scene of one component cut out of a scene: its bodies alone, for the picture of a part saved into the library
- `SceneInput`, `Editing`, `SectionPlane`, `ShowRules`, `Neighbours`, `Outlines`, `HelperOutlines`, `CadBodies`, `BodiesSeen` (each body by its own look, or all see-through), `BasePlaneRule`, `UsedSketches`, `SketchBodies`, `HandShown`, `Carried`, `SceneInput::carried` - what a scene is made from (a body or a sketch a tool in hand drags drawn carried past where it stands among them): the revision, the context, what is edited, the section, the switches of the view (a sketch an operation is made of hidden by the setting, the bodies behind a sketch open put aside by its switch, among them) and the items the person ticked shown or hidden
- `LaidLook::StockLeft`, `LaidLook::StockWithin` - the stock of a simulation where it stands over the parts past the tolerance and where it is within it, beside `LaidLook::Gouge`
- `LaidBody`, `LaidLook`, `LaidLook::offers_elements`, `LaidLook::pickable`, `Pickable`, `SceneItem::pickable`, `LaidLook::frames_the_view`, `LaidPlate`, `PlateFramed` - a body a workbench lays in the view beside the CAD, how it looks, whether the pick takes it at all (the table and a body held against a copy never) and whether its faces, edges and vertices are offered and whether one more of it frames the view; a plate beside them, a box in a frame of its own - the table of a machine -, and whether the view is framed on it
- `SectionPlane::depth`, `SectionPlane::cuts_away` - the signed depth of a point past the section plane, and whether it lies on the side cut away
- `SketchCurves`, `SketchCurves::geometry` (the geometry curves of a sketch, each with what it remembers of its laying), `DocCurves`, `DocCurves::new`, `NoCurves` - the door that reads a sketch's stored geometry as exact curves and contours, and one that reads none
- `ItemLook`, `LookAsk` - a look a tool asks for one item: hot, in hand, clash, or a sketch shown beside the CAD while the CAD stands aside
- `clash_looks` - the bodies of an assembly that go into each other, or could not be measured, as looks painted in the colour of a clash
- `shown`, `Shown`, `Shown::standing`, `Standing`, `HiddenBecause`, `hand_tick` - THE visibility rule for every kind of item: shown as own or neighbour, or hidden with the reason, said through `Said`; the one reading of the tick the person gave an item
- `SketchesMadeOf`, `SketchesMadeOf::of`, `SketchTicks`, `SketchTicks::with`, `SketchTicks::ticked`, `SketchTicks::datum_ticked` - the operations made of each sketch, gathered once a revision by the reader that keeps it; the tick of a sketch in the tree by the same rule, and the tick of a datum by the person's tick alone
- `Scene::items`, `Scene::item`, `Scene::item_drawn_for`, `Scene::key` - the bodies shown in a stable order, one of them by its item (or the body drawn in its place while the feature that makes it is reopened), and the key the scene was made under
- `SceneItem`, `SceneItem::item`, `SceneItem::body`, `SceneItem::element_of`, `SceneItem::owner`, `SceneItem::world`, `SceneItem::standing`, `SceneItem::look`, `SceneItem::sheet` - one body shown: what it is, the part it stands in, its world placement, how it stands and looks, solid, sheet or bare mesh
- `SceneItem::built`, `SceneItem::colours`, `SceneItem::surface`, `FaceColours`, `FaceColours::colours`, `FaceColours::slots`, `FaceColours::slot`, `FaceColours::rows` - its mesh with faces and edges, the colours a file gave its faces, the kind of surface of a face
- `SceneItem::triangles`, `BlockTriangle`, `Clipped`, `SceneItem::vertices`, `SceneVertex`, `VertexKind`, `SceneItem::edges` - its triangles, vertices and edges in the world as the section leaves them, placed as they are read; `SceneItem::own_triangles` - the triangles in the frame of the body, as the card draws them
- `SceneItem::bounds`, `SceneItem::full_bounds` - the world box of what the section leaves of it, and of the whole of it
- `SceneItem::named_by` - whether a looked-at or selected item names this one: itself, its body, its node or a component it stands in
- `Scene::edges`, `Scene::edge`, `SceneEdge`, `SceneEdge::key`, `SceneEdge::points`, `SceneEdge::closure`, `SceneEdge::junction`, `SceneEdge::is_straight`, `SceneEdge::segments`, `EdgeKey`, `EdgeClosure` - the edges of the bodies shown as polylines in the world, by item and topological name, each a line or not by the kind of its curve
- `Scene::sketches`, `Scene::sketch`, `SceneSketch`, `SceneSketch::lift`, `SceneSketch::meet`, `SceneSketch::curve`, `SceneSketch::point` - the sketches shown on their planes in the world, a sketch point lifted into space, where a line meets a sketch's plane, and a curve or a point of a sketch by its record
- `SceneCurve`, `CurveSource`, `ScenePoint`, `SketchPointRole`, `PointStands`, `SceneContour`, `ContourEdge`, `SceneText` - the curves (with the points each stands on, drawn by the person or laid by a projection that follows its body), points (standing alone or on a curve), closed contours and texts of a sketch shown
- `SceneSketch::region`, `RegionPiece` - the triangles of a contour less the contours directly inside it, cut once for a sag
- `AxisGuides`, `AxisGuides::of` - the guide points the axes of a sketch's sheet run through, held as the selection of an axis
- `Scene::grown` - the scene with what a scale typed in a sketch holds of it taken to its size, nothing written yet
- `Scene::free_contours`, `SceneFreeContour` - the free contours shown, on the XY plane of the world
- `Scene::datums`, `SceneDatum`, `DatumShape`, `Scene::base_planes`, `SceneBasePlane` - the datums shown with the shape each is drawn as, and the base planes of the component worked in
- `DrawnSquare`, `DrawnSquare::corners`, `DrawnSquare::meet`, `DrawnPiece`, `PlaneMet`, `plane_met`, `AXIS_HALF` - the one size of a drawn plane or axis, which the pick takes and the drawing lays, and where a line meets it
- `Scene::cast`, `SceneRay`, `RayStart`, `SurfaceHit`, `Cast` - THE nearest surface a ray meets that the caller keeps, one walk of the hierarchies, with what the face hit belongs to - a body of the CAD or what a workbench lays - when its item offers elements (`SurfaceHit::of`)
- `Scene::edges_near`, `EdgeProbe`, `ConeReach`, `EdgesNear`, `EdgeNear` - every edge segment within a cone of reach round a ray, for the pick to measure on screen
- `Visited` (of `qymcad-mesh`) - how much a ray query looked at: nodes walked, triangles or segments tested
- `scene_bounds`, `BoundsOf` - THE box of what is shown or of the shown part of a selection, for the fit and the framing
- `Scene::section`, `section_caps`, `CapMesh`, `Scene::cap_look` - the section the scene is cut by, the caps that close the cut from the meshes, and how they look
- `Scene::edge_source`, `EdgeSource` - what the edges of a scene are laid from: the blocks shown that have edges, the sheet of a sketch open; the same, the edges in the frames of their bodies are the same wherever the bodies stand
- `edge_budget`, `SegmentBudget`, `SegmentBudget::FRAME`, `EdgeDraw`, `DrawnEdge` (each edge in the frame of its body with where the body stands), `Emphasis` - the edges a frame draws: every picked one first, the rest within the budget of segments
- `Look`, `Paint`, `Pass`, `Fill`, `LookRow` - how an item looks, which pass draws it, and a row of the look table the card and the raster read
- `blocks_ahead`, `BlocksAhead`, `BlocksAhead::laid`, `AheadWay`, `SceneCache::leave_out`, `SceneCache::leaves_out`,
  `LeftOut`, `SceneCache::of_document` - the heavy blocks of bodies shown, new or changed, laid by a job with what the
  card takes of them: what is to be laid, how, the last scene standing until it is - the bodies left out where there is
  none - and the bodies of a document closed forgotten
- `coarse_within` - how far a corner of the coarse triangles of a piece, drawn where it is small, stands from its own
- `gpu_blocks`, `BlockCache`, `BlockCache::on` (its blocks laid on threads), `BlockAsk`, `BufferLimits`, `GpuBlocks`, `GpuBlocks::laid` (the pieces drawn and those at rest) - THE blocks of the scene for the graphics card, as plain data, each item's block in the frame of its body, reused wherever the body stands or made again, the bodies of one mesh in one look laid once
- `HeldPieces`, `HeldPieces::laid`, `HeldPieces::took`, `HeldPieces::holds`, `HeldPieces::place_of`, `HeldPieces::keep`, `HeldPieces::sending`, `Sending`, `PieceMade` - what the card holds of the pieces, told piece by piece as each is written whole, and what of a frame's blocks it must be sent: only the pieces it does not hold where they lie, all when a buffer is made longer or shorter
- `GpuPiece`, `GpuPiece::world`, `PieceOf`, `ChunkPlace`, `ChunkRoom`, `ChunkRoom::needed_by`, `ChunkRoom::bytes`, `GpuBlocks::rooms`, `GpuVertex`, `GpuPoint`, `VERTEX_BYTES`, `INDEX_BYTES`, `GeometryKey`, `BlockStats` - the pieces of the card's buffers, where they lie from call to call and how long the buffers are, a vertex as the card takes it, the key the card uploads again on, and what was made again
- `SceneCache::stats`, `SceneStats`, `Answer`, `SceneKey`, `SceneKey::of`, `ViewDigest` - what the last `scene_of` did, and the key a scene is made under: the revisions of the document and the derived data, the view and the palette

## Must not
- depend on egui, eframe, wgpu or `qymcad-words`
- draw anything or pick anything: the renderers draw the scene, the pick reads it
- compute a world placement of its own: placements come from the document's door over the solved assembly
- let a second function decide what is shown
- hold a cache of its own outside the caches the viewport passes in
