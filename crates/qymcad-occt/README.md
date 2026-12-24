# qymcad-occt

Layer: 3 kernel

## Owns
The only kernel: the one implementation of `qymcad-kernel-port` over OCCT (Open CASCADE Technology), with its C++
sources under `cpp/` and the contract of the bridge, entry by entry, in `docs/FFI.md`. `OcctFactory` is the crate's
one door; it sets the process up once (OCCT's fault handlers chained, its thread pool sized, the build checked to
refuse in words) and opens a `KernelSession` per document. Every job of the port is done here: the session owning its
shapes by `BodyKey` behind one lock, and split into parcels for a parallel wave where no two share a sub-shape; the
one build door every operation goes through (the source checked, the work at its size, the exact limiting case and the
step back when the size is refused, a rounding that cannot end at its radius run out to nothing at that end and said as a warning, a rounding of two legs measured along its faces (its first leg laid on the face chosen as a bevel of two legs lays it), the exact construction of bevels mitred at a corner (straight edges and arcs, inner corners), a corner of bevels blended standing back, the result cleaned of pinched faces, cracks and slivers, the intent judged by
`judge_intent`, the display mesh laid by `GeomQuality::step`, the faces, edges and vertices named); every
operation of `Work` turned into calls of the bridge (the edges listed, each sharp one told convex or concave at its middle by `qym_lean_of_edge`; profiles, primitives, holes, threads, blends with the edges that
refuse told with what they take, shells - their walls meeting sharp, the rounds a wall swallows taken off - face
operations, booleans and copies - a pattern of features by the difference of the bodies before and after each, refused when the two are seen apart - a mesh made a body); the naming
engine,
which reads the document's names and returns `NamedAfter`; the question door (clashes, volumes, soundness, boxes,
solids, faces, edges); bodies saved and loaded as bytes, those of a file of the earlier format included; the exact
exchange of STEP and IGES files; a recognised mesh (`qymcad-meshfit`) tried and built into faces; and a memory of
blend outcomes, of the last solid made of a mesh and of the last recognitions of a mesh, shared by every session of the
factory, where a mesh asked for by two sessions at once is recognised once. The bridge holds the only `extern "C"` block
of the program.

## Doors
- `OcctFactory::bound_heaps` - the heaps of the C library bounded; first thing in `main`, before any thread starts
- `OcctFactory::leave` - the process ended at once with success; last thing in `main`, a kernel call still running left as it is
- `OcctFactory::start`, `StartRefusal` - the process set up once and the build checked; refused in words when the OCCT
  of the machine would fail silently
- `OcctFactory` as `KernelFactory` (`session`) - opens a `KernelSession` per document; every other job is reached
  through the port's traits
- `OcctFactory::pool_threads` - how many threads OCCT's own pool stands at now
- `OcctFactory::edges_built_alone` - how many times a fillet built an edge alone, answers of the memory not counted
- `OcctFactory::works_built` - how many blends and solids of meshes were built whole, answers of the memory not counted

## Must not
- be a dependency of any crate except the app (`qymcad`) and the harness (`qymcad-harness`); other crates take it in
  their checks only
- expose anything but `OcctFactory` and `StartRefusal`; the rest is private
- write the document's name table: the naming engine reads names and returns `NamedAfter`
- hold `unsafe` outside `bridge` and `ffi`, and every `unsafe` block carries a `SAFETY` comment
- depend on egui, eframe, wgpu or `qymcad-words`
