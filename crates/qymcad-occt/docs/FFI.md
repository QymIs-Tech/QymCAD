# The bridge of `qymcad-occt`: the FFI contract

This is the contract between the Rust side of `qymcad-occt` and its C++ side. Three pieces of work are written
against it at once: the Rust side, and two halves of the C++. Each works only from the files of the contract below;
when one of them finds the contract wrong or missing something, it stops and says so instead of working around it.

## 1. The files of the contract

| File | What it holds | Who changes it |
| --- | --- | --- |
| `src/ffi.rs` | with `src/ffi/ask_calls.rs` the `extern "C"` blocks of the program (87 entries), the readers of C++ views (`QymSlice::read`, `QymStr::bytes`, `QymRowsView::rows`), the typed readers of the facts union | contract |
| `src/ffi/wire.rs` | `Code<T>`, the number a code enum crosses as, and `CodeOf` | contract |
| `src/ffi/codes.rs` | every code enum and its numbers | contract |
| `src/ffi/base.rs` | geometry, lists, text, names, labels, options, context, status and facts, rows, process records | contract |
| `src/ffi/profile.rs` | the profile wire and the asks of the tools from profiles and numbers | contract |
| `src/ffi/asks.rs` | the asks of the entries that work on held shapes | contract |
| `src/ffi/walls.rs` | the asks of the walls of a thickness: a shell, a plate, faces offset | contract |
| `src/ffi/questions.rs` | question asks, their fixed answers and the rows of their list answers | contract |
| `src/ffi/answers.rs` | the views of result objects, naming rows, exchange records, how a list answer reads its rows, opaque result types | contract |
| `src/ffi/recognised.rs` | the request of `qym_build_recognised` and `qym_try_recognised`, the step the trial draws at (`QymDrawnAt`), its codes, and the row of the trial (`QymFaceTriedRow`) | contract |
| `cpp/ffi.hpp` | the contract in words, the role table, the 82 entry declarations | contract |
| `cpp/ffi_codes.hpp` | the codes, written from the Rust lists | contract |
| `cpp/ffi_records.hpp`, `cpp/ffi_asks.hpp`, `cpp/ffi_walls.hpp`, `cpp/ffi_recognised.hpp`, `cpp/ffi_answers.hpp` | the C++ twins of the records | contract |
| `cpp/common.hpp` | the helpers every C++ file is written with: status and guard, checks, conversions, labels, the
shape, the one lookup of faces and edges by name (`qym_find_by_name`), the one middle of a face (`qym_face_middle`) and
the point and normal of a face at its parameters (`qym_face_at`), the one asking of a skin offset into a solid
(`qym_skin_offset_asked`), the order of the legs of a chamfer by the axes (`qym_leg_faces`), rows, booleans, locks, the
naming door, the one heal of a shape (`qym_healed`), the largest tolerance (`qym_largest_tolerance`), the one check of
soundness (`qym_sound`), whether a face is a crack (`qym_crack_face`), a flat face of straight edges measured by its
corners (`qym_flat_face`, `flat.cpp`), whether a boolean came clean (`qym_came_clean`) and the ceiling of its tolerance
(`qym_boolean_ceiling`), a solid turned to face out (`qym_face_out`), whether an edge can carry a blend
(`qym_bladeable`), the tolerance of the derivatives a normal or a curvature is read with (`QYM_NORMAL_TOLERANCE`), the
shared declarations; the one laying of display triangles on a shape (`qym_lay_triangles`, `mesh.cpp`) | contract | |
`cpp/histories.hpp` | what became of an element in an algorithm: the history records the carrying of labels reads
(included by `common.hpp`) | contract | | `cpp/build.hpp` | the declarations shared by the split files of half A:
`qym_chain_build`, `qym_islands_swept` (`build.cpp`), `qym_blend_seams_moved_off`, `QymSeamTurn`, `QymSeamWhere`,
`QymSeamNear` and `QYM_SEAM_ON_END` (`blend_seams.cpp`; the wall moves seams too, `shell.cpp`), `qym_chord_rounding`,
`qym_spine_parameter_at`, `qym_crossings_of` (`blend_chord.cpp`; the inner rounding of a wall reads them too,
`shell_inner.cpp`), `qym_runout_rounding` (`blend_runout.cpp`), `qym_smooth_step` (the law 3u^2 - 2u^3 of both) | half A
| | `cpp/blend_job.hpp` | the job of a blend (`BlendJob`), the edges of a body carrying the names asked, and the one
build of a blend (`blend`, its way of running off a face chosen in `blend_overflow.cpp`), the radii of a varied fillet
laid on its contours (`qym_varied_rounding`, `blend_varied.cpp`) - shared by `blend.cpp` and `blend_alone.cpp` | half A
| | `cpp/recognised.hpp` | what the split recognised files share: `QymRecognisedFaces`, `qym_recognised_faces`,
`qym_recognised_surface`, `qym_not_filled` (the faces the drawing of a body leaves with a hole, `recognised_drawn.cpp`)
| half B | | `cpp/naming.hpp` | what the split naming files share: `qym_round_faces_laid` (`naming_surfaces.cpp`), run
by the merging of faces in `naming.cpp` | half B | | `cpp/exchange.hpp` | what the split exchange files share:
`qym_step_name`, `qym_iges_name`, `qym_iges_own_name` | half B | | `cpp/exchange_tree.hpp` | the tree of a file as it is
read, shared by the reading of STEP (`exchange.cpp`) and of IGES (`exchange_iges.cpp`): `QymTree`, its colours,
`qym_iges_tree`, `qym_iges_shape` | half B | | `build.rs` | compiles every `cpp/*.cpp`, links OCCT and the C++ runtime |
contract |

Every record carries its size, alignment and field offsets twice: `layout!` on the Rust side, `QYM_LAYOUT` / `QYM_AT`
on the C++ side, with the same numbers. A record changed on one side only does not build. At the time of writing the
200 records shared by both sides were printed by a Rust and a C++ program and compared: size, alignment and every
field offset identical.

The records of `src/ffi` and the headers of `cpp/` are split by what they hold because one file of each holds at most
800 lines; `src/ffi.rs` and `cpp/ffi.hpp` stay the files every reader starts from.

## 2. The rules every entry keeps

1. Every entry returns `QymStatus`: `QymReason::Ok` and every output written, or the reason, its facts and the
   kernel's own words in `detail`, and no output written. `Ok` with a null shape or result object is never returned.
2. Every entry is `noexcept` and runs its body in `qym_guarded` (`common.hpp`): OCCT's signals turned into exceptions
   on the thread, every exception caught and written as `KernelFault` with its words; an exception of the build of a
   blend is caught where it is built and said as the blend not built (`BlendNotBuilt`, the kernel's words kept). No
   `catch` drops its words.
3. Pointers are checked before use, first thing: a null context, request, view or output is `KernelFault` ("null
   ..."; `qym_need`); a null shape inside a request is `BodyNotHeld` naming the input its field documents
   (`qym_alive`, `qym_not_held`); a list of one or more items behind a null pointer is `KernelFault`
   (`qym_slice_ok`). Outputs are cleared (`*out = nullptr`) before any work and written only on `Ok`
   (`qym_hand_out`).
4. A shape handed as `const QymShape*` is never changed: work that may write into its arguments runs on
   `qym_own_copy`. A shape handed as `QymShape*` (the heal and naming entries) belongs to the caller, is not landed,
   and is changed in place.
5. What an entry hands out (`QymShape`, `QymRows`, `QymMesh`, `QymEdges`, `QymNamingFacts`, `QymImport`) is owned by
   the caller and freed exactly once by the free entry of its kind. The solids of an import belong to the import.
6. Every face and edge of every shape an entry hands out carries a `QymLabel`: through `qym_result` (a shape an
   algorithm made of others) or `qym_born` (a shape no history leads to). The role labels each entry gives are
   tabulated in `cpp/ffi.hpp`.
7. Text crosses only as length-prefixed UTF-8 (`QymStr`, `QymDetail`). A choice crosses as a `Code<T>` (`u32`) or, in a
   request only, a `#[repr(C, u32)]` enum (a tag and a union). A name of the document crosses as `QymName`.
8. Tolerances of sameness come in `QymContext::tolerances` from `qymcad_math::tol`. `QymContext::tally` (at 80, the
   record 88 bytes) points at the `QymWorkTally` of the call, or is null: every `qym_own_copy` adds one to its copies, and every build of a blend its pairs of stripes, curves hatched and faces read (`qym_count_blend`, the fork's `WorkDone`; the tally 32 bytes), read on
   the Rust side as `WorkKind::BodyCopied`; a constant internal to one
   algorithm is a named constant of its C++ file with the measurement that chose it.
9. No global mutable state but OCCT's own pool (`qym_process_init`) and the locks of `qym_alone`, which guard what OCCT
   shares across the process. No output to standard output or error; no environment switch.
10. Every warning on, warnings as errors (`build.rs`); C++17. A C++ file holds at most 800 lines: past that it splits
    into `<job>_<part>.cpp` files (`build.rs` compiles every `cpp/*.cpp`), the entries staying with their job.

On the Rust side:

- `unsafe` stands only in `src/ffi.rs` and in the one safe wrapper module per entry family (`src/bridge/<family>.rs`,
  table below). Each of those files starts with `#![expect(unsafe_code, reason = "...")]`; every `unsafe` block has a
  `// SAFETY:` comment. No other module of the crate holds a raw pointer of the bridge.
- `src/bridge/handles.rs` owns `Shape` (a `NonNull<QymShape>` freed on drop by `qym_shape_free`) and the row list
  guard; `Shape` is `Send` because the session moves a shape to another thread only in a parcel whose shapes share no
  sub-shape with any other parcel (`qym_ask_shares`), and never `Sync`.
- `src/bridge/status.rs` turns a `QymStatus` into a `KernelRefusal` (the table of section 5) and its `detail` into a
  `Diagnostic` for the session's `DiagnosticSink`; a code that decodes to nothing is `KernelFault`.

## 3. The entries, the file that implements each, the module that calls it

Half A of the C++ is the operations; half B the process, handles, questions, tessellation, naming, recognition,
exchange and blob. A file of half A calls into half B only through the declarations of `common.hpp` (the naming door
`qym_result` / `qym_born` / `qym_note_beside`, `qym_own_copy`, `qym_alone`, `qym_signals_here`,
`qym_largest_tolerance`, the remembered volume and validity); half B calls into half A only through `qym_wire_build` (none of
its entries needs it today), `qym_heal_pinched_faces`. Whether a work will build is no question of half B: the trial door builds the work itself
(`KernelSession::trial`), so the answer and the work cannot disagree.

| # | Entry | C++ file | Half | Rust wrapper | May return, besides `Ok` and `KernelFault` |
| ---: | --- | --- | --- | --- | --- |
| 1 | `qym_process_init` | `signals.cpp` | B | `bridge::process` | - |
| 2 | `qym_occt_version` | `signals.cpp` | B | `bridge::process` | - |
| 3 | `qym_shape_free` | `handles.cpp` | B | `bridge::handles` | - |
| 3b | `qym_shape_again` | `handles.cpp` | B | `bridge::handles` | `BodyNotHeld{Source}`; a second handle on the same shape with its labels, freed on its own |
| 4 | `qym_shape_copy` | `handles.cpp` | B | `bridge::handles` | `BodyNotHeld{Asked}` |
| 5 | `qym_rows_view` | `handles.cpp` | B | `bridge::handles` | - |
| 6 | `qym_rows_free` | `handles.cpp` | B | `bridge::handles` | - |
| 7 | `qym_ask_kind` | `questions.cpp` | B | `bridge::questions` | `BodyNotHeld{Asked}`; the kind; the solids, shells, faces, edges and vertices, and the edges bounding one face only (`QymKindOut`) |
| 8 | `qym_ask_volume` | `questions.cpp` | B | `bridge::questions` | `BodyNotHeld{Asked}` |
| 9 | `qym_ask_validity` | `questions.cpp` | B | `bridge::questions` | `BodyNotHeld{Asked}` |
| 10 | `qym_ask_bounds` | `questions.cpp` | B | `bridge::questions` | `BodyNotHeld{Asked}` |
| 11 | `qym_ask_solids` | `questions.cpp` | B | `bridge::questions` | `BodyNotHeld{Asked}` |
| 12 | `qym_ask_faces` | `questions.cpp` | B | `bridge::questions` | `BodyNotHeld{Asked}` |
| 13 | `qym_ask_face_axis` | `questions.cpp` | B | `bridge::questions` | `BodyNotHeld{Asked}`, `FacesNotFound` |
| 14 | `qym_ask_face_edges` | `questions.cpp` | B | `bridge::questions` | `BodyNotHeld{Asked}`, `FacesNotFound` |
| 14b | `qym_ask_blend_chain` | `blend.cpp` | B | `bridge::blend` | `BodyNotHeld{Asked}`; the edges a blend of the edges asked takes, reaching as `chain` asks: the maker set as the blend sets it, the sharp edges asked added once (a smooth junction passed over, `qym_meets_smoothly`), the contours read without a build; rows of labels |
| 16 | `qym_ask_interference` | `questions.cpp` | B | `bridge::questions` | `BodyNotHeld{Asked}` (not measured is an answer) |
| 17 | `qym_ask_names_held` | `questions.cpp` | B | `bridge::questions` | `BodyNotHeld{Asked}` |
| 18 | `qym_ask_shares` | `questions.cpp` | B | `bridge::questions` | `BodyNotHeld{Asked}` |
| 19 | `qym_build_prism` | `build_prism.cpp` (reader: `build.cpp`) | A | `bridge::build` | `BodyNotHeld{Source}`, `NoProfile`, `ProfileNotClosed`, `WireVersion`, `NotAboveZero{Distance}`, `FacesNotFound`, `FaceNotAhead`, `EmptyResult` |
| 20 | `qym_build_revolve` | `build_sweep.cpp` | A | `bridge::build` | `NoProfile`, `ProfileNotClosed`, `WireVersion`, `NotAboveZero{Angle}`, `AxisAcrossProfilePlane`, `ProfileCrossesAxis`, `EmptyResult`; `KernelFault` for an angle past a whole turn (the operation refuses it first; the kernel never clamps it) |
| 21 | `qym_build_sweep` | `build_sweep.cpp` | A | `bridge::build` | `NoProfile`, `ProfileNotClosed`, `WireVersion`, `BodyNotHeld{PathBody}`, `NothingNamed{PathEdges}`, `PathEdgesLost`, `PathEdgesApart`, `PathBroken`, `SweepNotBuilt`, `SweepProfileLost` |
| 22 | `qym_build_loft` | `build_sweep.cpp` | A | `bridge::build` | `LoftNeedsTwoSections`, `SectionNotClosed`, `WireVersion`, `LoftNotBuilt` |
| 23 | `qym_build_primitive` | `build_primitive.cpp` | A | `bridge::build` | `NotAboveZero{Radius, Height, Length}`, `TorusThroughItself` |
| 24 | `qym_build_hole_tool` | `build_primitive.cpp` | A | `bridge::build` | `BodyNotHeld{Source}`, `NothingNamed{Sites}`, `NotAboveZero{Diameter, Depth}`, `RecessNotWider` |
| 25 | `qym_build_boolean` | `boolean.cpp` (every boolean of bodies through `qym_boolean`/`qym_boolean_many` - a section, which makes no body, apart; this one and the union of a pattern `QymGaps::Welded`: built again with the gaps of the weld closed where the exact one left no body or a face a crack narrower than the weld, the welded one kept only where it comes clean - no crack, no tolerance past the ceiling; every boolean inside an operation `QymGaps::Kept`) | A | `bridge::boolean` | `BodyNotHeld{Source, Tool}`, `EmptyResult` |
| 26 | `qym_build_pattern` | `boolean.cpp` (the union of the copies as #25 builds a boolean) | A | `bridge::boolean` | `BodyNotHeld{Source}`, `NothingNamed{Copies}`, `EmptyResult` |
| 27 | `qym_build_mirror` | `boolean.cpp` | A | `bridge::boolean` | `BodyNotHeld{Source}`, `MirrorOfHollowBody`, `EmptyResult` |
| 28 | `qym_build_move` | `boolean.cpp` | A | `bridge::boolean` | `BodyNotHeld{Source}` |
| 29 | `qym_build_scale` | `boolean.cpp` | A | `bridge::boolean` | `BodyNotHeld{Source}` |
| 30 | `qym_build_split_body` | `boolean.cpp` | A | `bridge::boolean` | `BodyNotHeld{Source}`, `NeedsSolid`, `PlaneCrossesNoFace`, `EmptyResult` |
| 31 | `qym_build_take_solid` | `boolean.cpp` | A | `bridge::boolean` | `BodyNotHeld{Source}`, `SolidMissing` |
| 32 | `qym_build_fillet` | `blend.cpp` (seams: `blend_seams.cpp`, a chord: `blend_chord.cpp`, a run-out: `blend_runout.cpp`, the curve across: `blend_edges.cpp`, `QymFilletSection` and `rho` laid on every contour, a section of no known form or a shoulder past (0, 1) a fault); radii per edge (`QymFilletRadiusTag::PerEdge`, a radius by the edge's name, the fallback elsewhere) refused `FilletRadiiAlongOneChain` where one contour holds two; a varied radius (`QymFilletRadiusTag::Varied`: radii at vertices and `QymRadiusAlong` points along named edges, `QymRadiusTransition` smooth or straight, laid by `blend_varied.cpp`) - a share not strictly between 0 and 1, two radii at one share of an edge or a transition of no known form a fault | A | `bridge::blend` | `BodyNotHeld{Source}`, `NeedsSolid` (a body of no face; a sheet takes a blend), `NothingNamed{Edges}`, `EdgesNotFound`, `BodyHasNoEdges`, `NotAboveZero{Radius}`, `BlendNotBuilt` (what the kernel told of each edge asked written to `faults`, one place an edge asked), `BlendSeamStuck`, `BlendPastBody`, `BlendVolumeWrong`, `FilletChordTangent`, `FilletRadiiAlongOneChain` |
| 33 | `qym_build_chamfer` | `blend.cpp` (seams: `blend_seams.cpp`) | A | `bridge::blend` | as #32 with `NotAboveZero{Leg, Angle}`, `FacesNotFound` (reference face), `ChamferReferenceApart` (the reference face borders none of the edges), `ChamferAngleOpen` (the angle at or past that between the faces of an edge), `ChamferTooBig` (a symmetric chamfer whose kernel found no start, or gave no stage; with another stage `BlendNotBuilt`); what the kernel told of each edge written to `faults` as #32 |
| 34 | `qym_build_blend_limit` | `blend_limit.cpp` | A | `bridge::blend` | `BodyNotHeld{Source}`, `EdgesNotFound`, `BlendNotBuilt{TheseEdges}` (also where a tangent edge runs on from one, `chain` reaching along the chain); a chamfer by two legs or by a leg and an angle, the second leg of the angle made by each edge's faces; mitred corners built by `blend_mitre.cpp`: straight edges and arcs round the axis of their faces, corners of edges all going one way or two and one |
| 35 | `qym_build_shell` | `shell.cpp` (the wall of thickened faces: `shell_slabs.cpp`, every wall inward held to its faces by `qym_holds_its_walls`; the inner rounding r - t: `shell_inner.cpp`; how many inner edges stay sharp written to `QymShellNotes`, 4 bytes, read as `LandingNote::InnerRoundingSharp`) | A | `bridge::shell` | `BodyNotHeld{Source}`, `NeedsSolid`, `NotAboveZero{Thickness}`, `NothingNamed{Faces}`, `FacesNotFound`, `ShellOfMultiShellBody`, `ShellNotBuilt` |
| 36 | `qym_build_thicken` | `thicken.cpp` (the face whole, or parted: each sheet of it that looks one way along a direction a plate of its own, less what of it a sheet nearer the point the direction is looked from hides; or those sheets kept within columns before they are raised, the walls along the normal of the face: `QymPlateOf`) | A | `bridge::shell` | `BodyNotHeld{Source, Join, Tool}`, `NotAboveZero{Thickness}`, `FacesNotFound`, `NothingInCommon` (a column that meets no sheet), `ThickenNotBuilt`, `PlateNotJoined` |
| 37 | `qym_build_offset_faces` | `offset_faces.cpp` | A | `bridge::shell` | `BodyNotHeld{Source}`, `NothingNamed{Faces}`, `FacesNotFound`, `OffsetPastRadius`, `EmptyResult` |
| 38 | `qym_build_draft` | `faces_tilt.cpp` | A | `bridge::faces` | `BodyNotHeld{Source}`, `NothingNamed{Faces}`, `FacesNotFound`, `NotAboveZero{Angle}` (the angle crosses as the port's magnitude above zero, the way it leans as `pull`), `DraftFailed`, `DraftFaceCannotTilt` |
| 39 | `qym_build_push_face` | `faces_tilt.cpp` | A | `bridge::faces` | `BodyNotHeld{Source}`, `FacesNotFound`, `NotAboveZero{Distance}`, `PushCurvedFace`, `PushNotBuilt` |
| 40 | `qym_build_remove_faces` | `faces_cut.cpp` | A | `bridge::faces` | `BodyNotHeld{Source}`, `NothingNamed{Faces}`, `FacesNotFound`, `RemoveFacesNotClosed`, `RemovedNoFace` |
| 41 | `qym_build_split_faces` | `faces_cut.cpp` | A | `bridge::faces` | `BodyNotHeld{Source}`, `PlaneCrossesNoFace` |
| 42 | `qym_build_trim` | `faces_cut.cpp` | A | `bridge::faces` | `BodyNotHeld{Source, Tool}`, `TrimDividesNothing`, `TrimKeepsNothing` |
| 43 | `qym_build_copy_faces` | `faces_design.cpp` | A | `bridge::faces` | `BodyNotHeld{Source}`, `NothingNamed{Faces}`, `FacesNotFound` |
| 44 | `qym_build_patch` | `faces_design.cpp` | A | `bridge::faces` | `BodyNotHeld{Source}`, `NothingNamed{BoundaryEdges}`, `EdgesNotFound`, `PatchBoundaryOpen`, `PatchNotBuilt` |
| 45 | `qym_build_replace_faces` | `faces_design.cpp` | A | `bridge::faces` | `BodyNotHeld{Source, Surface}`, `NothingNamed{Faces}`, `FacesNotFound`, `SurfaceDoesNotClose` |
| 46 | `qym_build_stitch` | `faces_design.cpp` | A | `bridge::faces` | `BodyNotHeld{Sheet}`, `NothingNamed{Sheets}`, `NotAboveZero{Distance}`, `StitchNothingJoined` |
| 47 | `qym_build_helical` | `helical.cpp` | A | `bridge::helical` | `BodyNotHeld{Source}`, `NotAboveZero{SurfaceRadius, Length, Lead, Starts}`, `NoProfile`, `ProfileNotClosed`, `WireVersion`, `HelixProfilePastAxis`, `HelixTooShort`, `TooManyStarts`, `HelixNotBuilt` |
| 48 | `qym_mesh_tessellate` | `mesh.cpp` | B | `bridge::mesh` | `BodyNotHeld{Asked}`, `NotAboveZero{Distance}`, `NotAboveZero{Angle}`, `NotTessellated` |
| 49 | `qym_mesh_view` | `mesh.cpp` | B | `bridge::mesh` | - |
| 50 | `qym_mesh_free` | `mesh.cpp` | B | `bridge::mesh` | - |
| 51 | `qym_edges_list` | `mesh.cpp` | B | `bridge::mesh` | `BodyNotHeld{Asked}` |
| 52 | `qym_edges_view` | `mesh.cpp` | B | `bridge::mesh` | - |
| 53 | `qym_edges_free` | `mesh.cpp` | B | `bridge::mesh` | - |
| 54 | `qym_build_from_mesh` | `mesh_body.cpp` | B | `bridge::mesh` | `MeshNotSewn`, `EmptyResult` |
| 55 | `qym_build_recognised` | `recognised.cpp` (with `recognised_edges.cpp`, `recognised_faces.cpp`, `recognised_surfaces.cpp`) | B | `bridge::recognised` | `MeshNotRecognised{Faces, Sew}` |
| 56 | `qym_naming_facts` | `naming.cpp` | B | `bridge::naming` | `BodyNotHeld{Asked}` |
| 57 | `qym_naming_facts_view` | `naming.cpp` | B | `bridge::naming` | - |
| 58 | `qym_naming_facts_free` | `naming.cpp` | B | `bridge::naming` | - |
| 59 | `qym_naming_piece_sides` | `naming.cpp` | B | `bridge::naming` | `BodyNotHeld{Asked}` |
| 60 | `qym_naming_relabel` | `naming.cpp` | B | `bridge::naming` | `BodyNotHeld{Source}` |
| 61 | `qym_naming_unshare_edges` | `naming.cpp` | B | `bridge::naming` | `BodyNotHeld{Source}` |
| 62 | `qym_heal_pinched` | `heal.cpp` | A | `bridge::heal` | `BodyNotHeld{Source}` |
| 63 | `qym_heal_drop_slivers` | `heal.cpp` | A | `bridge::heal` | `BodyNotHeld{Source}` |
| 64 | `qym_heal_fix` | `heal.cpp` | A | `bridge::heal` | `BodyNotHeld{Source}`, `BrokenSolid`, `EmptyResult`, `ToleranceOverCeiling` (the repair left a tolerance past `tol::HELD` and past what the shape held) |
| 65 | `qym_exchange_read` | `exchange.cpp` (with `exchange_names.cpp`, IGES in `exchange_iges.cpp`) | B | `bridge::exchange` | `FileNotReadable`, `FileNothingInside`; `KernelFault` for IGES with no path |
| 66 | `qym_import_view` | `exchange.cpp` | B | `bridge::exchange` | - |
| 67 | `qym_import_free` | `exchange.cpp` | B | `bridge::exchange` | - |
| 68 | `qym_exchange_write` | `exchange_write.cpp` | B | `bridge::exchange` | `BodyNotHeld{Asked}`, `FileWriteFailed` |
| 69 | `qym_blob_write` | `blob.cpp` | B | `bridge::blob` | `BodyNotHeld{Asked}` |
| 70 | `qym_blob_read` | `blob.cpp` | B | `bridge::blob` | `ShapeBytesUnreadable` |
| 71 | `qym_try_recognised` | `recognised.cpp` (with `recognised_drawn.cpp`, `recognised_edges.cpp`, `recognised_faces.cpp`, `recognised_surfaces.cpp`) | B | `bridge::recognised` | - (a face that fails is a row, not a refusal) |
| 72 | `qym_blob_state` | `blob.cpp` | B | `bridge::blob` | `BodyNotHeld{Asked}` |
| 73 | `qym_process_heaps` | `signals.cpp` | B | `bridge::process` | - |
| 73a | `qym_process_leave` | `signals.cpp` | B | `bridge::process` | never returns |
| 74 | `qym_pool_fit` | `signals.cpp` | B | `bridge::process` | - |
| 75 | `qym_pool_threads` | `signals.cpp` | B | `bridge::process` | - |
| 76 | `qym_keep_exact_box` | `questions.cpp` | B | `bridge::questions` | `BodyNotHeld{Asked}` |
| 77 | `qym_fillet_alone` | `blend_alone.cpp` (the job and the door of a blend: `blend_job.hpp`) | A | `bridge::blend` | `BodyNotHeld{Source}`; what each edge came to rounded alone, reaching as `chain` asks with the curve across `section` (a conic of `rho`) (the refusals of #32 inside a try say only that it did not take) |
| 78 | `qym_blend_kept_in` | `blend_kept.cpp` | A | `bridge::blend` | `BodyNotHeld{Source, Asked}`, `BlendPastBody`, `BlendVolumeWrong` |
| 79 | `qym_ask_marks` | `questions.cpp` | B | `bridge::questions` | `BodyNotHeld{Asked}` |
| 80 | `qym_ask_tolerance` | `questions.cpp` | B | `bridge::questions` | `BodyNotHeld{Asked}` |
| 81 | `qym_blend_room` | `blend_limit.cpp` | A | `bridge::blend` | `BodyNotHeld{Source}`; the largest rounding the planar faces beside each edge hold, `Unbounded` where not measured ; a concave edge is measured as a convex one, the rounding touching each face r / tan(angle / 2) off it |
| 82 | `qym_ask_edge_curvature` | `questions_curvature.cpp` | B | `bridge::questions` | `BodyNotHeld{Asked}`, `EdgesNotFound`; rows of `QymCurvatureRow`: the normal curvature of the two faces of an edge across it at the stations asked |
| 83 | `qym_contours_laid_on_surface` | `blend.cpp` | A | `bridge::blend` | - (how many contours of the rounding that made the shape, asked rolled along their edges, the kernel built kept to their surface: read as `LandingNote::KeptOnSurface` where the edge mode was asked) |
| 84 | `qym_add_contours_laid_on_surface` | `blend.cpp` | A | `bridge::blend` | - (the contours of a rounding built before on the same body added: edges rounded one at a time count them all) |
| 85 | `qym_build_gather` | `boolean.cpp` | A | `bridge::boolean` | `BodyNotHeld{Source}`, `KernelFault` (a null list, no body) (the bodies of a part set side by side, every label kept: what a clone of a part of several bodies moves or mirrors) |
| 86 | `qym_mesh_strays` | `mesh_strays.cpp` | B | `bridge::mesh` | `BodyNotHeld{Asked}`, `NotAboveZero{Distance}`, `NotTessellated` |

Split summary: half A, 38 entries (`build.cpp` 0 - the reader of profiles and the sweep of regions -,
`build_prism.cpp` 1, `build_sweep.cpp` 3, `build_primitive.cpp` 2, `boolean.cpp` 8, `blend.cpp` 5 with
`blend_alone.cpp` 1 and `blend_overflow.cpp`, `blend_seams.cpp` 0 - the seams moved off -, `blend_limit.cpp` 2 with
`blend_mitre.cpp` and `blend_tools.cpp`, `shell.cpp` 1 with `shell_capped.cpp`, `shell_inner.cpp`,
`shell_rounds.cpp` and `shell_slabs.cpp`, `thicken.cpp` 1,
`offset_faces.cpp` 1, `faces_tilt.cpp` 2, `faces_cut.cpp` 3, `faces_design.cpp` 4, `helical.cpp` 1, `heal.cpp` 3); half
B, 46 entries (`signals.cpp` 5, `handles.cpp` 4, `questions.cpp` 14 with `questions_curvature.cpp` 1, `mesh.cpp` 6,
`mesh_body.cpp` 1, `recognised.cpp` 2 with `recognised_drawn.cpp`, `recognised_edges.cpp`, `recognised_faces.cpp` and `recognised_surfaces.cpp`, `naming.cpp` 6 with
`naming_merge.cpp`, `exchange.cpp` 3 with `exchange_names.cpp` and `exchange_iges.cpp`,
`exchange_write.cpp` 1, `blob.cpp` 3). Half B also defines the shared functions `common.hpp` declares for it:
`qym_signals_here`, `qym_alone` (`signals.cpp`), `qym_own_copy` (`handles.cpp`), `qym_exact_volume`, `qym_rough_volume`,
`qym_validity`, `qym_kind_of`, `qym_largest_tolerance` (`questions.cpp`), `qym_result`, `qym_born`, `qym_note_beside`
(`naming.cpp`), `qym_mesh_shells` (`mesh_body.cpp`), `qym_mid_on_face`, `qym_normal_at` (`mesh.cpp`); half A defines
`qym_wire_build` (`build.cpp`), the one heal
`qym_healed`, `qym_over_ceiling`, `qym_face_out` and `qym_heal_pinched_faces` (`heal.cpp`, the last given the session's
context so its low-level builders run on the session's parallel switch). `qym_find_by_name`, `qym_face_middle` and `qym_bladeable`
are inline in `common.hpp`: every entry that takes names from its request finds its faces and edges by the first, the
naming facts and the faces asked of a body place a face by the second, and the blends and the curvature across an edge
know an edge with two faces of its own by the third.

The C++ files beyond the list of the kernel spec (5.7): `handles.cpp` (the lifecycle of shapes and rows, which every
other file assumes and none owns), `questions.cpp` (the questions, which the old tree kept in a file named after
helices), `blend_limit.cpp` (the limiting construction of a blend, its own algorithm, kept apart so `blend.cpp`
stays under 800 lines), `blend_mitre.cpp` (the mitred corner of bevels, built as the tools they take off and lay on) and
`blend_tools.cpp` (what the two share: the landing of the tools on the body).

Where the behaviour is ported from, in the old tree (`crates/qymcad-kernel/src/`), read-only:

| C++ file | Old source |
| --- | --- |
| `signals.cpp` | `occt_bridge.cpp` `qym_signals_here` (454), `qym_alone` (1047), `qym_set_threads` (2635) |
| `handles.cpp` | `occt_io.cpp` `qym_shape_free` (115), `qym_own_copy` (397), `qym_shapes_share` (2701) |
| `questions.cpp` | `occt_helical.cpp` 725-1760 (volumes, boxes, kind, counts, round radius, validity, interference, solids), `occt_io.cpp` 795-845, 2149 (face axis, face edges, face cylinder) |
| `build*.cpp` | `occt_bridge.cpp` 2335-2595 (profile decode), 2939-3573 (prisms, primitives, revolve, sweep, loft), `occt_io.cpp` 186-257 (holes) |
| `boolean.cpp` | `occt_bridge.cpp` 4064-4140 (fuse many, boolean), `occt_io.cpp` 118 (transform), 258-290 (mirror), 2230 (split by plane), `occt_helical.cpp` 1751 (solid at), `ops/copies.rs` (pattern instances) |
| `blend.cpp`, `blend_alone.cpp`, `blend_seams.cpp` | `occt_io.cpp` 292-1907 (seams moved off, fillets, radii at vertices, chamfers) |
| `blend_limit.cpp`, `blend_tools.cpp` | `occt_limits.cpp` |
| `blend_mitre.cpp` | none: the old tree lays the kernel's patch at every corner |
| `shell.cpp`, `thicken.cpp`, `offset_faces.cpp` | `occt_io.cpp` 531-794 (shell), 2042-2148 (thicken), `occt_helical.cpp` 1380 (offset faces) |
| `faces_*.cpp` | `occt_io.cpp` 1908 (draft), 2180 (split faces), 2293 (trim), 2400 (remove faces), 2487 (push face); `occt_helical.cpp` 1001 (replace), 1071 (stitch), 1163 (patch), 1274 (copy faces) |
| `helical.cpp` | `occt_helical.cpp` 28-633 (`qym_shape_helical_profile` only; `qym_shape_thread` is dead and not ported) |
| `mesh.cpp` | `occt_helical.cpp` 1712 and `doc_from_shape` (tessellation), `occt_io.cpp` 1012-1105 (edges) |
| `mesh_body.cpp` | `occt_bridge.cpp` 1899-2267 (mesh to body) |
| `recognised.cpp`, `recognised_edges.cpp`, `recognised_faces.cpp`, `recognised_surfaces.cpp` | `occt_faces.cpp` (edges and putting together, faces, surfaces) |
| `naming.cpp` | `occt_bridge.cpp` 226-1018 (`qym_result`, histories, carrying), 3624-4064 (facts, relabel, unshare, piece sides), `occt_io.cpp` 2445 |
| `heal.cpp` | `occt_bridge.cpp` 576-974 and `occt_helical.cpp` 878 (pinched faces), `occt_io.cpp` 1272-1352 (slivers), `occt_helical.cpp` 1568 (heal) |
| `exchange.cpp`, `exchange_iges.cpp`, `exchange_names.cpp` | `occt_bridge.cpp` 1021-1898 (STEP and IGES read into a tree, names) |
| `exchange_write.cpp` | `occt_bridge.cpp` 1553-1579, 1749-1815 (STEP tree write, IGES write) |
| `blob.cpp` | `occt_io.cpp` 21-113 (the v3 blob) |

## 4. The port and the entries

The Rust side (`session`, `door`, `ops`, `naming`, `exchange`, `recognise`, `memo`, `bridge`) is written by one piece of
work; lib.rs lists those modules. Below, what each door of the port calls.

### 4.1 `KernelSession`

| Door | Entries |
| --- | --- |
| `apply`, `trial` | the entries of the work (4.2); then the door: `qym_heal_pinched`, `qym_heal_drop_slivers` (1e-5 mm; the strip of a step back for a sized work), `qym_ask_validity`, `qym_heal_fix` when broken, `qym_ask_kind` (none of these for a move, whose body landed clean and carries its triangles, `QymTrianglesHeld::Carried`), `qym_ask_volume` (before and after, for `judge_intent`), `qym_mesh_tessellate` + `qym_edges_list` (the `Built`, and `Landed::lines`: every named edge's polyline with its junction, `Seam` where `BRep_Tool::IsClosed` holds the edge on a face beside it), `qym_naming_unshare_edges` + `qym_naming_facts` + `qym_naming_piece_sides` + `qym_naming_relabel` (the names); `trial` stops before landing |
| `ask` | 4.3 |
| `mesh` | `qym_ask_bounds{Loose}` (the diagonal for `GeomQuality::step`: the deflection and the angle of the session's quality; a face left without triangles at a finer angle is tried at the angle of `GeomQuality::Normal`), `qym_mesh_tessellate`, `qym_edges_list`. The tessellation stores its triangles inside the held shape (OCCT's own cache on its faces): the one write into a shape handed as `const`, allowed because the triangles are no part of its geometry, labels or remembered measures and every call on a session's shapes runs under the session's one lock |
| `hold_again` | `qym_shape_again`; the saved bytes of the two are one (`Settled`) |
| `drop_body` | `qym_shape_free` (by `Drop` of `Shape`) |
| `split` | `qym_ask_shares` between the bodies of the groups asked |
| `join` | none: shapes move between sessions in Rust |
| `save_bodies` | `qym_blob_write` twice and `qym_blob_read` once, the first time a body is saved (its settled blob, kept on it); a body loaded from saved bytes keeps them |
| `load_bodies` | `qym_blob_read` |
| `read` | the file's bytes read in Rust (`FileMissing` there); for IGES the bytes written into a file of `KernelSettings::scratch` (the program's cache folder, never the system's temporary folder) and deleted on every way out, because OCCT 7.9.3 reads IGES from no stream; `qym_exchange_read` (STEP from the bytes, IGES from the path), `qym_import_view`, per solid `qym_blob_write` (the `ShapeBytes`) and `qym_mesh_tessellate` (the `Built<FaceIndex>`), `qym_import_free`. A refusal's words go to the sink under `OpKind::ExchangeRead` |
| `write` | `qym_exchange_write` (`NothingToWrite` and `BodyNotHeld` decided in Rust); a refusal's words go to the sink under `OpKind::ExchangeWrite` |
| `OcctFactory::start` | `qym_process_init` once per process, which sizes the pool and checks the build: one `Standard_Failure` thrown by a check compiled into OCCT and one converted fault must come back through the guard as typed reasons, or it answers `KernelFault` with the words of `process/self-test`; that is `StartRefusal::BuiltWithoutExceptions` (said as `kernel-built-without-exceptions`), its words noted under `OpKind::ProcessStart` with the version from `qym_occt_version` |

### 4.2 `Work`

The door asks `qym_ask_names_held` before every work that names faces or edges, so `EdgesNotFound`,
`FacesNotFound` and `PathEdgesLost` carry the lost names and the count held.

| `Work` | Entries |
| --- | --- |
| `Prism` | `qym_build_prism`, then `qym_build_boolean` unless `Combine::NewBody` (the tool's volume measured for the intent) |
| `Revolve` | `qym_build_revolve`, then `qym_build_boolean` unless `NewBody` |
| `Sweep` | `qym_build_sweep`, then `qym_build_boolean` unless `NewBody` |
| `Loft` | `qym_build_loft`; a solid then `qym_build_boolean` unless `NewBody` |
| `Primitive` | `qym_build_primitive`, then `qym_build_boolean` unless `NewBody` |
| `Fillet` | `qym_edges_list` (sharp edges for `EdgeChoice::Every`, smooth ones counted), `qym_blend_room` for a constant radius (an edge past what its faces hold refused `FilletRadiusTooBig` with that largest, nothing built), `qym_build_fillet` at the size, `qym_build_blend_limit` at the limiting case, `qym_build_fillet` stepped back; a constant radius not built, `qym_build_fillet` run out to nothing at the ends that need it over 0.5 and over the whole of the end edge (`LandingNote::RanOut`); `qym_fillet_alone` at the radius for the edges the kernel named (every edge where it named none, or where none of those it named refuses alone), then halving the radius 7 times for the largest each takes, built whole at it or at each of two halves of it (`FilletRadiusTooBig`), and where every edge takes it alone and not together - or the edges asked come out past the ceiling, or every edge not sound - the edges that do not take together looked for (`apart`) and the rest landed, those left out said in yellow (`EdgesDropped`); what each edge came to kept by the factory's memory |
| `Chamfer` | `qym_edges_list`, `qym_build_chamfer` at the size, `qym_build_blend_limit` at the limiting case (mitred where two edges meet and a mitre is asked), stepped back; a chamfer refused built again at halvings of its size, the whole chamfer each time: a symmetric one says the largest leg (`ChamferTooBig.largest`), one of two legs or of a leg and an angle the share (`BlendNotBuilt.builds_at`); no edge is tried alone |
| `Hole` | `qym_build_hole_tool`, then `qym_build_boolean{Cut}` |
| `Helical` | `qym_build_helical` |
| `Shell` | `qym_ask_kind` (shells), `qym_build_shell`; a rounding the walls turned over (`round_turned_over`, read on the Rust side from the walls built) refused `ShellThicknessOverRound` |
| `Thicken` | `qym_build_thicken` |
| `Draft` | `qym_build_draft` |
| `PushFace` | `qym_build_push_face` |
| `RemoveFaces` | `qym_build_remove_faces` |
| `SplitFaces` | `qym_build_split_faces` |
| `SplitBody` | `qym_build_split_body` (pieces counted by `qym_ask_kind` for `SplitPieceCount`) |
| `Pattern` | `qym_build_pattern` |
| `Mirror` | `qym_build_mirror` |
| `Move` | `qym_build_move` |
| `Trim` | `qym_build_trim` |
| `CopyFaces` | `qym_build_copy_faces` |
| `OffsetFaces` | `qym_build_offset_faces` |
| `Patch` | `qym_build_patch` |
| `ReplaceFaces` | `qym_build_replace_faces` |
| `Stitch` | `qym_build_stitch` |
| `Boolean` | `qym_build_boolean` |
| `TakeSolid` | `qym_build_take_solid` |
| `FromMesh` | `qym_build_from_mesh` |
| `Recognise` | `qymcad_meshfit::recognise` (Rust, asks `Stop` per region), each of its rounds asking `qym_try_recognised` what every face came to (built or failed - a face of a sound body drawn with a hole has failed -, its area, its unsewn sides), then `qym_build_recognised` |
| `LandImport` | `qym_blob_read`, `qym_build_scale` when the scale is not 1, the door on a copy (`qym_shape_copy`); refused, the body lands as it came with `LandingNote::KeptAsItCame` |

### 4.3 `Question`

| `Question` | Entries |
| --- | --- |
| `Clashes` | `qym_ask_interference` per pair of bodies of different parts (the 1e-3 mm^3 floor applied in Rust) |
| `FaceAxis` | `qym_ask_face_axis` |
| `Edges` | `qym_edges_list` |
| `FaceEdges` | `qym_ask_face_edges` |
| `BlendChain` | `qym_ask_blend_chain` |
| `EdgeCurvature` | `qym_ask_edge_curvature` |
| `Validity` | `qym_ask_validity` |
| `Volume` | `qym_ask_volume{Exact}` |
| `Solids` | `qym_ask_solids` |
| `Faces` | `qym_ask_faces` |
| `Kind` | `qym_ask_kind` |
| `Topology` | `qym_ask_kind` (its `edges`, `vertices`, `free_edges`, `degenerated` and `wires`, `QymKindOut` 36 bytes) |
| `Bounds` | `qym_ask_bounds` by the reading asked: `Exact`, `Poles`, `MadeFaces` -> `NewFaces` |
| `BlendKept` | `qym_blend_kept_in` |
| `Marks` | `qym_ask_marks` |
| `Tolerance` | `qym_ask_tolerance`, the larger of it and how far a curve of an edge stands off its face |
| `ExportMesh` | `qym_mesh_tessellate` at the deflection asked and the angle of the session's quality, `qym_edges_list` |

## 5. The reasons: `QymReason` -> `RefusalReason`

`QymReason::Ok` is 1. Every `RefusalReason` variant but two has one code, its place in the port's enum plus 2: the
rebuild's translator tells `ThreadTooDeep` and `ThreadLongerThanFace` before the kernel is asked, and no side of the
bridge makes them. "C++" means the
C++ side writes it; "Rust" means only the Rust door makes it (the code exists so the mapping is one to one and a
diagnostic can name it). A list payload of the port is filled by the Rust side from the entry named.

| Code | `QymReason` / `RefusalReason` | Facts member -> payload | Written by |
| ---: | --- | --- | --- |
| 2 | `NeedsSourceBody` | - | Rust (`BodyOperation::source_check`) |
| 3 | `SourceUnused` | - | Rust (`BodyOperation::source_check`) |
| 4 | `BodyNotHeld` | `body_not_held.input` -> `input` | C++ (null shape), Rust (body not in the session) |
| 5 | `NeedsSolid` | - | C++ |
| 6 | `NotAboveZero` | `not_above_zero.size` -> `size` | C++, Rust |
| 7 | `NothingNamed` | `nothing_named.what` -> `what` | C++, Rust |
| 8 | `EdgesNotFound` | `edges_not_found.{missing, held}`; `lost` from `qym_ask_names_held{Edge}` | C++, Rust |
| 9 | `FacesNotFound` | `faces_not_found.{missing, held}`; `lost` from `qym_ask_names_held{Face}` | C++, Rust |
| 10 | `PathEdgesLost` | `path_edges_lost.missing`; `lost` from `qym_ask_names_held{Edge}` | C++, Rust |
| 11 | `PathEdgesApart` | - | C++ |
| 12 | `AllEdgesSmooth` | - | Rust (edge listing) |
| 13 | `BodyHasNoEdges` | - | C++, Rust |
| 14 | `FilletRadiusTooBig` | `fillet_radius_too_big.{radius, smooth_skipped}`; `issues` from edge-by-edge trials | Rust |
| 15 | `FilletEdgesOneByOne` | `fillet_edges_one_by_one.radius` -> `radius` | Rust |
| 16 | `ChamferTooBig` | `chamfer_too_big.leg` -> `leg` (a symmetric chamfer the kernel found no start of, or gave no stage); the edges it named, from the list `faults` of `qym_build_chamfer` -> `faults`; `largest` is the Rust side's, found by halving the leg | C++, Rust |
| 18 | `BlendNotBuilt` | `blend_not_built.scope` -> `scope`; `blend_not_built.came` (built or not, sound or not) steers the step back of a size, and where the kernel stopped (`NoStart`, `WalkStopped`, `Twisted`, `Corner`, `Crossing`) -> `stage`; the edges it named, from the list `faults` of `qym_build_fillet` / `qym_build_chamfer` (one `QymEdgeFault` an edge asked, `Clear` where none was told) -> `faults`, as for `ChamferTooBig`; `builds_at` is the Rust side's, the largest share of the size that builds found by halving the whole blend (`with_largest_share`, a blend of up to 40 edges); `Unasked` where nothing was handed to the kernel (a run-out with no end to run out at), which counts no blend built | C++ |
| 19 | `BlendSeamStuck` | - | C++ |
| 20 | `BlendPastBody` | `blend_past_body.beyond` -> `beyond` | C++ |
| 21 | `BlendVolumeWrong` | `blend_volume_wrong.{before, after}` -> `Volume`s | C++ |
| 22 | `ShellThicknessOverRound` | `shell_thickness_over_round.{thickness, round}` | Rust (`round_turned_over`, a rounding of the source turned over by the walls) |
| 23 | `ShellOfMultiShellBody` | `shell_of_multi_shell_body.shells` | C++, Rust |
| 24 | `ShellNotBuilt` | `shell_not_built.stage` -> `stage` | C++ |
| 25 | `ThickenNotBuilt` | - | C++ |
| 26 | `PlateNotJoined` | - | C++ |
| 27 | `DraftFailed` | `draft_failed.angle` -> `angle` (radians) | C++ |
| 28 | `DraftFaceCannotTilt` | `draft_face_cannot_tilt.angle` -> `angle` | C++ |
| 29 | `PushCurvedFace` | - | C++ |
| 30 | `PushNotBuilt` | `push_not_built.stage` -> `stage` | C++ |
| 31 | `RemoveFacesNotClosed` | - | C++ |
| 32 | `RemovedNoFace` | - | C++ |
| 33 | `PlaneCrossesNoFace` | - | C++ |
| 34 | `SplitPieceCount` | `split_piece_count.{asked, got}` -> `PieceCount`s | Rust (`judge_intent`) |
| 35 | `SolidMissing` | `solid_missing.{solid, solids}` | C++ |
| 36 | `TrimDividesNothing` | - | C++ |
| 37 | `TrimKeepsNothing` | - | C++ |
| 38 | `MirrorOfHollowBody` | - | C++ |
| 39 | `OffsetPastRadius` | `offset_past_radius.radius` -> `radius` | C++ |
| 40 | `SurfaceDoesNotClose` | `surface_does_not_close.free` -> `free` | C++ |
| 41 | `StitchNothingJoined` | - | C++ |
| 42 | `PatchBoundaryOpen` | `patch_boundary_open.{found, asked}` | C++ |
| 43 | `PatchNotBuilt` | - | C++ |
| 44 | `HelixProfilePastAxis` | - | C++ |
| 45 | `HelixTooShort` | - | C++ |
| 46 | `HelixNotBuilt` | `helix_not_built.stage` -> `stage` | C++ |
| 47 | `TooManyStarts` | `too_many_starts.{starts, limit}` | C++ |
| 48 | `RecessNotWider` | `recess_not_wider.{recess, hole}` | C++ |
| 49 | `TorusThroughItself` | - | C++ |
| 50 | `NoProfile` | - | C++, Rust |
| 51 | `ProfileNotClosed` | - | C++ |
| 52 | `WireVersion` | `wire_version.got` -> `got` | C++ |
| 53 | `ProfileCrossesAxis` | - | C++ |
| 54 | `AxisAcrossProfilePlane` | - | C++ |
| 55 | `LoftNeedsTwoSections` | `loft_needs_two_sections.given` -> `given` | C++, Rust |
| 56 | `SectionNotClosed` | `section_not_closed.{section, of}` | C++ |
| 57 | `LoftNotBuilt` | - | C++ |
| 58 | `PathBroken` | `path_broken.fault` -> `fault` | C++ |
| 59 | `SweepNotBuilt` | - | C++ |
| 60 | `SweepProfileLost` | - | C++ |
| 61 | `FaceNotAhead` | - | C++ |
| 62 | `NothingRemoved` | `nothing_removed.{before, after}` | Rust (`judge_intent`) |
| 63 | `NothingAdded` | `nothing_added.{before, after}` | Rust (`judge_intent`) |
| 64 | `NothingInCommon` | - | Rust (`judge_intent`) |
| 65 | `EmptyResult` | - | C++, Rust (clean) |
| 66 | `BrokenSolid` | - | C++ (`qym_heal_fix`), Rust (clean) |
| 67 | `MeshNotSewn` | - | C++ |
| 68 | `MeshNotRecognised` | `mesh_not_recognised.stage` -> `stage` | C++ (`Faces`, `Sew`), Rust (`Regions`, from `qymcad_meshfit`) |
| 69 | `ShapeBytesUnreadable` | - | C++ |
| 70 | `NotTessellated` | - | C++ |
| 71 | `Stopped` | - | Rust (`Stop` asked between the steps of the door) |
| 72 | `KernelFault` | - (the words in `detail`) | C++, Rust (an unknown code, a broken view) |
| 73 | `HoleWiderThanFace` | `hole_wider_than_face.{asked, against}` -> `{diameter, face}` | neither: the rebuild's translator, before the kernel is asked |
| 74 | `AugerOuterNotAboveShaft` | `auger_outer_not_above_shaft.{asked, against}` -> `{outer, shaft}` | neither: the rebuild's translator |
| 75 | `ThreadNotOfFace` | `thread_not_of_face.{asked, against}` -> `{nominal, face}` | neither: the rebuild's translator |
| 76 | `ToleranceOverCeiling` | `tolerance_over_ceiling.{tolerance, ceiling}` -> `{tolerance, ceiling}` | C++ (`qym_heal_fix`, the heals inside a blend and a draft, and a sound blend left past the larger of `qym_tolerance_ceiling` and `QYM_BLEND_RESULT_CEILING`, 2e-2: `blend/result`) |
| 77 | `ChamferReferenceApart` | `chamfer_reference_apart.face` -> `face` | C++ (`qym_build_chamfer`) |
| 78 | `ChamferAngleOpen` | `chamfer_angle_open.{angle, most}` radians -> `Angle`s | C++ (`qym_build_chamfer`) |
| 79 | `FilletChordTangent` | - | C++ (`qym_build_fillet`, a rounding by a chord) |
| 83 | `FilletRadiiAlongOneChain` | - | C++ (`qym_build_fillet`, radii per edge differing within one contour of the kernel) |
| 84 | `ChamferSizesAlongOneChain` | - | C++ (`qym_build_chamfer`, sizes per edge differing within one contour of the kernel) |
| 85 | retired | - | a stop inside a tangent chain is cut flat whatever angle its faces meet at; the exact construction of the limit that cannot is not built (`BlendNotBuilt`) |
| 86 | `FullRoundNotFound` | - | C++ (`qym_ask_full_round`, no face between two sides to replace) |
| 87 | retired | - | sections of different counts of holes are lofted, a hole without a pair closed to a point |
| 88 | `BodyTooLoose` | `tolerance_over_ceiling.{tolerance, ceiling}` -> `{tolerance, ceiling}` | C++ (`qym_build_shell`: the wall not built on a body looser than `tol::HELD` builds on its copy held to it) |

The exchange entries map to `ExchangeError`, the format taken from the call:

| Code | `QymReason` | `ExchangeError` |
| ---: | --- | --- |
| 80 | `FileNotReadable` | `NotReadable { format }` |
| 81 | `FileNothingInside` | `NothingInside { format }` |
| 82 | `FileWriteFailed` | `WriteFailed { format }` |
| 72 | `KernelFault` from `qym_exchange_read` / `qym_exchange_write` | `NotReadable` / `WriteFailed` |

`FileMissing`, `NothingToWrite` and `BodyNotHeld` of `ExchangeError` are decided in Rust before the bridge is called.

The sub-codes map one to one by name: `QymInput` -> `InputBody`, `QymSizeName` -> `SizeName`, `QymNamed` -> `Named`,
`QymEdgeScope` -> `EdgeScope`, `QymShellStage` -> `ShellStage`, `QymPushStage` -> `PushStage`, `QymHelixStage` ->
`HelixStage`, `QymPathFault` -> `PathFault`, `QymRecogniseStage` -> `RecogniseStage`. Every `step` of a `Diagnostic`
is a `&'static str` the Rust wrapper names after the entry (`"fillet"`, `"fillet/limit"`), and its `detail` the
status's words (decoded as UTF-8, lossily).

## 6. Names and labels

A face or an edge of a held shape carries a `QymLabel`: `Positional` (a number in the walk of its own body), `Role` (a
face the operation made, by its role and places in the recipe, see the table in `cpp/ffi.hpp`) or `Named` (a
`NameId` of the document). The C++ side never makes a name: it carries labels through histories (`qym_result`) and
reports facts; the Rust naming engine turns Role and Positional labels into `FaceName` / `EdgeName` / `VertexName` by
the operation's `RoleRecipe`, computes their `NameId`s, writes them back with `qym_naming_relabel`, and returns
`NamedAfter`. After landing, every face and edge of a held shape is `Named`.

The order of the naming of one result: `qym_naming_unshare_edges` (one label, one edge), `qym_naming_facts` (one walk:
face places, faces on one surface, edge face pairs, faces at edge ends, edge middles at half length, edges on their
own face, split pieces, absorbed labels), `qym_naming_piece_sides` for the pieces of split faces, `qym_edges_list` for
the vertices (a vertex name is the three smallest edge names meeting at it), `qym_naming_relabel` (which also clears
the split and absorbed records: they are told once).

The face order of a tessellation, of `qym_ask_faces` and of the face colours of a read file is one order: the unique
faces of the shape as `TopExp_Explorer` meets them. `FaceIndex` of the port counts in it.

## 7. The blob

The one blob version, little-endian, written field by field (never a copy of a record's memory):

| Bytes | What |
| --- | --- |
| 4 | `QYMB` |
| 4 | version, `u32` = 2; any other is `ShapeBytesUnreadable` |
| 8 | length of the shape stream, `u64` |
| that length | `BinTools::Write` of the shape, without triangulation |
| 4 + rows | face labels: count `u32`, then per row the face's place in the unique-face order (`u32`) and its label (`kind`, `role`, `index`, `piece`, `source` as `u32`, `name` as `u64`) |
| 4 + rows | edge labels, likewise in the unique-edge order |
| 4 + rows | beside records of free sheet edges: edge place and the label of the face beside |
| 8 | the FNV-1a 64-bit sum of every byte before it, checked before the stream is read |

The remembered volumes, validity, box and fresh faces are not stored; neither are the split and absorbed records,
which are cleared before a shape lands. A blob whose stream does not read, or whose counts run past its end, is
`ShapeBytesUnreadable`, and nothing is loaded.

## 8. Building

`build.rs` compiles every `cpp/*.cpp` (name order) as C++17 with `-Wall -Wextra -Werror` (MSVC: `/W4 /WX`), the OCCT
headers as system headers (`-isystem`; MSVC `/external:I` with `/external:W0`), `_USE_MATH_DEFINES`; on GCC and Clang
`OCC_CONVERT_SIGNALS`, on MSVC `/EHa`, `NOMINMAX`, `WIN32_LEAN_AND_MEAN`. `OCCT_INCLUDE_DIR` (default
`/usr/include/opencascade`) and `OCCT_LIB_DIR` (default `/usr/lib`) locate OCCT; a `Standard_Version.hxx` naming
another version than 7.9.3 is warned about, not refused. Linked: `TKXCAF TKLCAF TKCAF TKCDF TKDESTEP TKDEIGES
TKXSBase TKDE TKMesh TKShHealing TKFillet TKOffset TKBool TKPrim TKBO TKFeat TKGeomAlgo TKTopAlgo TKBRep TKGeomBase
TKG3d TKG2d TKMath TKernel` (24) and the C++ runtime: `stdc++` on GNU toolchains, `c++` on Apple, none on MSVC.

The crate is a member of the workspace (`Cargo.toml` at the root of the repository).
