# qymcad-rebuild

Layer: 4 behaviour

## Owns
The derived data of a document and everything computed from a revision and its bodies. `Derived` is what one revision
gives: the outcome of every node (`NodeOutcome`, `NodeNote`), every body (`BodyDerived` under its `BodyKey`), every
datum place, every sketch plane and the sketch as its constraints place it (`SketchDerived::settled`, `SketchSettled`,
`SettledCopy`: what the nodes reading it are built from, the document left as saved), the solved assembly
(`AssemblyDerived`), the table of topological names and one `RebuildReport`. A node needs work iff its `RecipeKey`
differs from the memo's; there is no dirty flag. A node refused stands with no body, after an edit as in the first
rebuild of an opened file, so the running program and the file opened say the same; a profile builds from the contours
that still have their curves, the others said lost (`NodeNote::ContoursLost`); a face whose name is gone is found by
the place it was picked at - its centre there, or the point lying on it facing the same way; a sketch whose face or
plane is not found stands where it stood last (on the plane XY of its part, never laid), marked
(`NodeNote::SeatLost`), and what is built of it builds; a sketch or a datum whose support's maker stands aside - past
the bar, switched off or refused - stands where it stood last, marked (`NodeNote::SeatAside`), not lost. The `Rebuilder` follows the head revision by itself and runs the pass
as a job on the document's `KernelHost`, the per-document lock on the kernel session that tool trials and kernel
questions go through without waiting. The crate also owns the translators from records to the kernel's build request
(`body_operation`), of a plate a sketch bounds to the same request with no body of the document (`plate_operation`),
and to the solver's assembly problem (`asm_problem`), the drag of a mechanism (`pull_poses`), the
topology resolver (also on a shape no rebuild holds - the copy of a part a machining keeps - by the very same steps,
`name_on`) and the anchors of connectors read on the bodies as built, a sketch on a face, an axis along an
edge of another part and a sketch of another component a node builds from carried into their own part through its
external reference (none held: refused red), the projection of body edges into a
sketch, the flat faces of bodies laid as regions of the profile of an extrusion or a sweep, with the contours of several
sketches in one plane laid on the frame of the first (one off that plane refused), a face an extrusion runs up to or
along carried from another part, a pattern or a mirror of features read
by the bodies each feature stands between and refused for a feature making no body, the export set, the
interference check, the freedoms and the state of the joints of an assembly, the first names
of bodies, a body that is the body of another (an instance, a copy of a pattern of components, a node passing its
source through) standing under a second key with the shape and the mesh of its source, the cache section a saved file keeps of the derived data, and the meshes a file of an earlier schema shows
before its first rebuild lands.

## Doors
- `Rebuilder` - THE scheduler of one document: `new`, `follow` the head, `tick` once a frame, `land` a finished job,
  `stop`, `everything` (the next run starts from nothing), `derived` (the data last installed)
- `Rebuilder::want`, `Rebuilder::want_all`, `Rebuilder::want_blobs`, `Rebuilder::ask`, `Rebuilder::held_in_kernel`, `Rebuilder::keep_blobs` - the exact shape of a
  body wanted in the kernel session, loaded from the bundle's blobs only when wanted; a kernel question asked once
  the bodies it reads are there
- `Rebuilder::moved`, `Moved`, `FrameOf` - the head moved in what only part of the derived data reads, and as much derived again: nothing for what no node reads, the assembly alone over the bodies last derived for a frame of a gesture
- `Rebuilder::compare_with`, `SavedBodies`, `SavedBodies::of`, `SavedBodies::otherwise_in`, `Otherwise`,
  `BodyChange`, `NodeNote::RebuiltOtherwise` - a file of an earlier schema rebuilt on opening: the volumes of the
  meshes it kept, each compared by the first run that settles its node; a body whose volume stands off, a body gone
  and a body added are said at their node by their slot
- `Rebuilder::hold`, `Settle::Held` - a sketch open: only the nodes it stands on are built, the rest is held at the memo
  and built once the sketch is closed
- `Derived::whole` - whether every node was built for the revision, none held for a sketch open: what an export and a plugin's snapshot wait for
- `Rebuilder::kernel_moved` - the kernel session moved onto another thread pool; its shapes are loaded again when wanted
- `Rebuilder::read_marks` - the sketches the session's settle leaves standing solved, read by the copies of the passes
- `KernelHost` - the kernel session of a document behind its lock, and the mesh `quality` it was opened with: `with` for jobs, `trial_if_free` and `ask_if_free`
  for the window's thread, which never waits; `save_bodies_if_free` and `SaveTry` for a save, which never waits on a run
  that does not hear its stop
- `Rebuilder::read_already` - the exact shape of a file the import has just read, taken by the rebuild in place of reading
  the bytes again
- `derive`, `RebuildWatch`, `EmbeddedFiles` - the pass alone: revision, memo and kernel session in, `Derived` out
- `plan`, `RebuildPlan`, `Wave`, `RecipeKey` - what a run will build against a memo at a mesh quality (part of every recipe key), in waves of independent nodes
- `Derived::empty`, `Derived::node`, `Derived::body`, `Derived::sketch`, `Derived::datums`, `Derived::part_body`,
  `Derived::assembly`, `Derived::names`, `Derived::report`, `Derived::rev` - the reads of derived data
- `Derived::resolve` - a stored topological reference evaluated on a body as last built: the names it finds
- `name_on`, `ShapeNames`, `NameOn`, `NameOn::now` - a pick of a face or an edge looked for on a drawn shape no rebuild holds (the copy of a part a machining keeps, the body it is copied from) by the steps of the resolver in their order, no witness read or written
- `NodeDerived::stands_in`, `Standing` - the body a node reading a piece gone (`N/k`, k > 0) was built on: the body of
  the rebuild that holds the most of what the node names, found by the pass and kept with the node and in the cache
- `BodyDerived::edge_at` - the point of an edge at a share of its length, the way it runs there and its length
- `BodyDerived::edge_out` - the way out of the corner an edge's two faces make at a point of it
- `BodyDerived::edge_vertices` - the vertices at the ends of an edge as the body walks it
- `BodyDerived::edges_on` - the edges lying on a face as the body was last built
- `Derived::seen_place`, `BodyDerived::face_plane` - where an element of a body stands (face centre and normal, edge
  middle and direction, vertex); the plane of a flat face
- `Derived::anchor_frame` - the frame in the world an anchor of a connector gives on the bodies as built
- `Derived::edges_in_sketch` - the edges a projection takes of the bodies, laid into the plane of a sketch
- `BodyDerived::world_box` - the box of a body standing at a place in the world, laid once for a place and kept beside the body
- `BodyDerived::lighter` - THE mesh a node made of a mesh body reads (a recognition and its count before Enter, a mesh
  made solid): the body's mesh made lighter within a distance on the threads given, simplified once per distance and
  kept beside the body; none when told to stop; `mesh_within` - the same of a mesh that stands as no body yet: the side
  of a plane counted before Enter
- `BodyDerived::placed_by` - the component whose world placement places a body; `Derived::body_owner` - the component a
  body stands for (its part, or the copy a pattern of components laid it for), the part of its node for a body not built
- `Derived::to_cache`, `Derived::from_cache`, `CacheRefusal`, `CACHE_VERSION` - the derived data as the cache section
  of a saved file, stamped with the document key, and read back so a document opens without a rebuild
- `KeptShape`, `shown_body`, `Derived::shown_until_rebuilt` - the meshes a file of an earlier schema kept, shown as
  derived data until the first rebuild replaces them
- `drawn_mesh` - a bare mesh drawn as a body is, no document holding it: faces by angle named under a key, its feature edges and their lines (the table under the parts of a machining)
- `drawn_faces`, `GivenFace` - the same with the faces given, each with the kind and the axis of its surface, so an edge round an axis is a circle (the copy of a mesh a machining cuts)
- `mesh_trial`, `MeshTrial` - what a node working on a mesh body gives with no kernel, as a trial of it shows: a split
  (both meshes as one with the faces of the cut named), a move, a copy, an array of new bodies, a reflection
- `body_operation` - THE translator: a node of a revision -> the kernel's `BodyOperation`
- `plate_operation` - the plate a sketch bounds -> a `BodyOperation` for a kernel session that holds no body of the document
- `values_read` - the keys of the values a node asks while it is translated: what a check holds against the numbers the node stores
- `asm_problem` - THE translator: the records of an assembly -> the solver's assembly problem
- `pull_poses`, `PullOf`, `PullOn` - the assembly solved with a grabbed point led toward the pointer
- `component_freedom`, `FreedomMemo`, `rule_state` - the freedoms a component keeps and the state of a joint, a mate
  or a relation after the last solve
- `blend_chain`, `ChainAsk`, `ChainAnswer` - the edges a blend of the edges asked takes along their tangent chain or not,
  asked of the kernel before the blend is built, never waiting on a kernel a job holds
- `interference`, `InterferenceAsk`, `InterferenceMemo` - the clashes of the parts of an assembly, measured by the
  kernel once per revision and remembered
- `part_body_of`, `part_body_after` - the body a part leaves at the rollback bar, or after a node, by the document alone
- `passed_on` - the body a node hands on when it does not build, as a switched-off node passes it through; what its
  readers read once it is deleted alone
- `export_set`, `ExportTarget`, `ExportShape` - which bodies an export writes, where in the world and in what form
- `first_names`, `made_bodies` - the name a body gets when a node first makes it ("Body N", or the name of the body it
  took)
- `earliest_consumed` - the earliest body in the order of building a node took up (the name carried on, the node a
  deletion of a body reaches back to)
- `BodyKey::own`, `BodyKey::kernel` - a body of a node, and its key packed for the kernel port
- `RebuildReport`, `RebuildEnd`, `NodeFailure` - what one run built, refused, how many parcels each wave ran side by side and how it ended
- `RebuildRefusal` - what the translation itself refuses, as a phrase with its tone (an edge flipped twice, an edge
  given a size of its own that the blend does not take among them)

## Must not
- write the document or store anything derived in it
- be asked for "a rebuild": the rebuilder follows the revision, nothing marks a node dirty
- start a thread: parallel work goes through the one `ThreadBudget`, off-thread work through `qymcad-jobs`
- depend on `qymcad-occt`, egui, eframe, wgpu or `qymcad-words`; the kernel is reached through the port
- depend on a workbench crate: a tool reads derived data through these doors
- write words for the person: `RebuildRefusal` says itself through `Said`
