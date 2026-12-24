#pragma once
// THE ENTRIES OF THE BRIDGE: every `extern "C"` function the C++ side exports, the twin of the one `extern "C"` block
// of the program (`src/ffi.rs`). The records are in `ffi_codes.hpp`, `ffi_records.hpp`, `ffi_asks.hpp`,
// `ffi_recognised.hpp` and `ffi_answers.hpp`; the helpers every entry is written with are in `common.hpp`. Which file
// implements which entry, and which Rust module calls it, is in `docs/FFI.md`.
//
// THE CONTRACT, kept by every entry:
//
// 1. Every entry is `noexcept` and returns a `QymStatus`. Its body runs inside `qym_guarded` (`common.hpp`): signals
//    of OCCT turned into exceptions, every exception caught and written as `KernelFault` with its words. No entry
//    returns without a status, and no `catch` drops the words it caught. The one that ends the process
//    (`qym_process_leave`) returns nothing and touches no OCCT.
// 2. Every pointer is checked before use, before anything else: a null context, request, view or output is a
//    `KernelFault` ("null <parameter>"); a null shape in a request is `BodyNotHeld` naming the input its field
//    documents; a list of one or more items with a null pointer is a `KernelFault`. Outputs are cleared first
//    (`*out = nullptr`), written only on `Ok`; `Ok` with a null shape or result object is never returned
//    (`qym_hand_out` in `common.hpp` makes the null a `KernelFault`).
// 3. A shape handed as `const QymShape*` is never changed: an algorithm that may write into its arguments works on
//    `qym_own_copy`. A shape handed as `QymShape*` belongs to the caller, is not landed, and is changed in place.
// 4. Every face and edge of every shape an entry hands out carries a `QymLabel`: through `qym_result` (a shape an
//    algorithm made of others, its history carrying the labels) or `qym_born` (a shape no history leads to).
// 5. A refusal is a typed `QymReason` with its facts, plus the step and the kernel's words in the detail. A size
//    that is zero or below, a list that names nothing, a version of the wire not read: refused before OCCT is asked.
// 6. No global mutable state but OCCT's own pool and the locks of `qym_alone` (`common.hpp`), which guard what OCCT
//    itself shares across the process (the exchange framework, the building of blends). Nothing is written to
//    standard output or standard error; no environment switch is read.
// 7. Compiled with every warning on and warnings as errors.
//
// THE LABELS A BUILDING ENTRY GIVES THE FACES IT MAKES (`QymLabelKind::Role`; `R` source `Recipe`, `W` `WirePlace`,
// `N` `Name`). Faces it does not make keep the labels they carry; faces no history tells are numbered Positional.
//
//   entry                    role          index                              piece                          src
//   qym_build_prism          CapStart/End  region k                           0                              R
//                            Wall          EdgeRole::Named face / wire place  0 / region k                   R / W
//   qym_build_revolve        Revolved, caps as a prism's                                                     R / W
//   qym_build_sweep          Swept, caps as a prism's                                                        R / W
//   qym_build_loft           Lofted after the edges of the first section; caps index 0                       R / W
//   qym_build_primitive      CapStart z=0, CapEnd top; Side 0 (round), Side 0..3 (block: y=0, x=X, y=Y, x=0) R
//   qym_build_hole_tool      Hole          site k                             0                              R
//                            HoleTool      site k                             QymDrillSurface                R
//   qym_build_pattern        Instance      copy k >= 1                        0                              N face
//   qym_build_mirror         Instance (QymImageNames::Instance only)  1       0                              N face
//   qym_build_move           Instance (QymImageNames::Instance only)  ask   0                              N face
//   qym_build_split_body     CutSection    0                                  0                              R
//   qym_build_fillet/chamfer Blend         edge k of the ask                  0                              N edge
//      and blend_limit       Corner        edge k of the ask                  0 start / 1 end                R
//   qym_build_shell          ShellWall     0                                  0                              N face
//   qym_build_thicken        Thickened     0                                  0                              N face
//                            ThickenWall   0                                  0                              N edge
//   qym_build_offset_faces,  Instance      0                                  0                              N face
//      qym_build_copy_faces
//   qym_build_draft          DraftSide     0                                  0                              N face
//   qym_build_patch          Patch         0                                  0                              R
//   qym_build_helical        ThreadGroove  wire place e of the profile        start s                        W
//                            ThreadRelief  QymReliefKind                      QymHelixEnd                    R
//   from_mesh, recognised,   none: every face and edge Positional
//      exchange_read solids
//
// `Seam` and `Placed` are given by the Rust naming only. A Named label carries the order of its name in the two places
// its kind leaves free: `index` the node the name was handed out at, `piece` its place within the node
// (`qym_naming_relabel` writes it; `qym_named_order`). When two labelled faces merge, the winner is Named over Role
// over Positional; between two Named the earlier by that order, then the smaller name; between two of another kind
// the smaller by (name, role, index, piece) (`qym_label_wins`); a Named loser is recorded in the absorbed rows.

#include "ffi_codes.hpp"
#include "ffi_records.hpp"
#include "ffi_asks.hpp"
#include "ffi_walls.hpp"
#include "ffi_recognised.hpp"
#include "ffi_answers.hpp"

extern "C" {

// --- signals.cpp: the process ----------------------------------------------------------------------------------------
QymStatus qym_process_init(const QymProcessInit* init) noexcept;
QymStatus qym_process_heaps() noexcept;
[[noreturn]] void qym_process_leave() noexcept;
QymStatus qym_occt_version(QymVersionOut* out) noexcept;
QymStatus qym_pool_fit(uint32_t threads) noexcept;
QymStatus qym_pool_threads(uint32_t* out) noexcept;

// --- handles.cpp: shapes and rows ------------------------------------------------------------------------------------
QymStatus qym_shape_free(QymShape* shape) noexcept;
QymStatus qym_shape_copy(const QymContext* cx, const QymShape* shape, QymTrianglesHeld held, QymShape** out) noexcept;
QymStatus qym_shape_again(const QymShape* shape, QymShape** out) noexcept;
QymStatus qym_rows_view(const QymRows* rows, QymRowsView* view) noexcept;
QymStatus qym_rows_free(QymRows* rows) noexcept;

// --- questions.cpp ---------------------------------------------------------------------------------------------------
QymStatus qym_ask_kind(const QymContext* cx, const QymShape* shape, QymKindOut* out) noexcept;
QymStatus qym_ask_tolerance(const QymContext* cx, const QymShape* shape, QymToleranceOut* out) noexcept;
QymStatus qym_ask_volume(const QymContext* cx, const QymVolumeAsk* ask, QymVolumeOut* out) noexcept;
QymStatus qym_ask_validity(const QymContext* cx, const QymShape* shape, QymValidityOut* out) noexcept;
QymStatus qym_ask_bounds(const QymContext* cx, const QymBoundsAsk* ask, QymBoundsOut* out) noexcept;
QymStatus qym_ask_marks(const QymContext* cx, const QymShape* shape, QymMarksOut* out) noexcept;
QymStatus qym_keep_exact_box(const QymContext* cx, const QymShape* shape, const QymBoundsOut* box) noexcept;
QymStatus qym_ask_solids(const QymContext* cx, const QymShape* shape, QymRows** rows) noexcept;
QymStatus qym_ask_faces(const QymContext* cx, const QymShape* shape, QymRows** rows) noexcept;
QymStatus qym_ask_face_axis(const QymContext* cx, const QymFaceAsk* ask, QymFaceAxisOut* out) noexcept;
QymStatus qym_ask_face_edges(const QymContext* cx, const QymFaceAsk* ask, QymRows** rows) noexcept;
QymStatus qym_ask_blend_chain(const QymContext* cx, const QymBlendChainAsk* ask, QymRows** rows) noexcept;
QymStatus qym_ask_edge_curvature(const QymContext* cx, const QymEdgeCurvatureAsk* ask, QymRows** rows) noexcept;
/// The section of the ball of the radius asked rolling along an edge between its two faces, at stations along it:
/// rows of `QymRibbonRow`; none for an edge with no two faces of its own.
QymStatus qym_ask_blend_ribbon(const QymContext* cx, const QymBlendRibbonAsk* ask, QymRows** rows) noexcept;
/// The full round of the face whose edges are asked: the radius inscribed in it and its two flat sides running the
/// same way, and the two edges it shares with them; refused `FullRoundNotFound` where no such face is.
QymStatus qym_ask_full_round(const QymContext* cx, const QymFullRoundAsk* ask, QymFullRoundOut* out) noexcept;
QymStatus qym_ask_chamfer_legs(const QymContext* cx, const QymChamferAsk* ask, QymRows** rows) noexcept;
QymStatus qym_ask_interference(const QymContext* cx, const QymClashAsk* ask, QymInterferenceOut* out) noexcept;
QymStatus qym_ask_names_held(const QymContext* cx, const QymNamesAsk* ask, QymNamesHeldOut* out,
                             QymRows** missing) noexcept;
/// The shapes tied by a sub-shape: for every shape asked, the place of the first shape of its group; rows of
/// `uint32_t`.
QymStatus qym_ask_shares(const QymContext* cx, const QymSharesAsk* ask, QymRows** firsts) noexcept;

// --- build.cpp: tools from profiles and numbers ----------------------------------------------------------------------
QymStatus qym_build_prism(const QymContext* cx, const QymPrismAsk* ask, QymShape** out) noexcept;
QymStatus qym_build_revolve(const QymContext* cx, const QymRevolveAsk* ask, QymShape** out) noexcept;
QymStatus qym_build_sweep(const QymContext* cx, const QymSweepAsk* ask, QymShape** out) noexcept;
QymStatus qym_build_loft(const QymContext* cx, const QymLoftAsk* ask, QymShape** out) noexcept;
QymStatus qym_build_primitive(const QymContext* cx, const QymPrimitiveAsk* ask, QymShape** out) noexcept;
QymStatus qym_build_hole_tool(const QymContext* cx, const QymHoleAsk* ask, QymShape** out) noexcept;

// --- boolean.cpp: whole shapes ---------------------------------------------------------------------------------------
QymStatus qym_build_boolean(const QymContext* cx, const QymBooleanAsk* ask, QymShape** out) noexcept;
QymStatus qym_build_pattern(const QymContext* cx, const QymPatternAsk* ask, QymShape** out) noexcept;
QymStatus qym_build_mirror(const QymContext* cx, const QymMirrorAsk* ask, QymShape** out) noexcept;
QymStatus qym_build_move(const QymContext* cx, const QymMoveAsk* ask, QymShape** out) noexcept;
QymStatus qym_build_gather(const QymContext* cx, const QymGatherAsk* ask, QymShape** out) noexcept;
QymStatus qym_build_scale(const QymContext* cx, const QymScaleAsk* ask, QymShape** out) noexcept;
QymStatus qym_build_split_body(const QymContext* cx, const QymPlaneAsk* ask, QymShape** out) noexcept;
QymStatus qym_build_take_solid(const QymContext* cx, const QymTakeSolidAsk* ask, QymShape** out) noexcept;

// --- blend.cpp, blend_limit.cpp --------------------------------------------------------------------------------------
QymStatus qym_build_fillet(const QymContext* cx, const QymFilletAsk* ask, QymShape** out,
                           QymEdgeFault* faults) noexcept;
QymStatus qym_build_chamfer(const QymContext* cx, const QymChamferAsk* ask, QymShape** out,
                            QymEdgeFault* faults) noexcept;
QymStatus qym_blend_room(const QymContext* cx, const QymBlendLimitAsk* ask, QymRoomOut* rooms) noexcept;
QymStatus qym_build_blend_limit(const QymContext* cx, const QymBlendLimitAsk* ask, QymShape** out) noexcept;
QymStatus qym_fillet_alone(const QymContext* cx, const QymAloneAsk* ask, uint32_t* took) noexcept;
QymStatus qym_contours_laid_on_surface(const QymShape* shape, uint32_t* out) noexcept;
QymStatus qym_add_contours_laid_on_surface(QymShape* shape, uint32_t more) noexcept;
QymStatus qym_blend_kept_in(const QymContext* cx, const QymBlendKeptAsk* ask) noexcept;

// --- shell.cpp -------------------------------------------------------------------------------------------------------
QymStatus qym_build_shell(const QymContext* cx, const QymShellAsk* ask, QymShape** out, QymShellNotes* notes) noexcept;
QymStatus qym_build_thicken(const QymContext* cx, const QymThickenAsk* ask, QymShape** out) noexcept;
QymStatus qym_build_offset_faces(const QymContext* cx, const QymOffsetAsk* ask, QymShape** out) noexcept;

// --- faces.cpp -------------------------------------------------------------------------------------------------------
QymStatus qym_build_draft(const QymContext* cx, const QymDraftAsk* ask, QymShape** out) noexcept;
QymStatus qym_build_push_face(const QymContext* cx, const QymPushAsk* ask, QymShape** out) noexcept;
QymStatus qym_build_remove_faces(const QymContext* cx, const QymFaceSetAsk* ask, QymShape** out) noexcept;
QymStatus qym_build_split_faces(const QymContext* cx, const QymPlaneAsk* ask, QymShape** out) noexcept;
QymStatus qym_build_trim(const QymContext* cx, const QymTrimAsk* ask, QymShape** out) noexcept;
QymStatus qym_build_copy_faces(const QymContext* cx, const QymFaceSetAsk* ask, QymShape** out) noexcept;
QymStatus qym_build_patch(const QymContext* cx, const QymPatchAsk* ask, QymShape** out) noexcept;
QymStatus qym_build_replace_faces(const QymContext* cx, const QymReplaceAsk* ask, QymShape** out) noexcept;
QymStatus qym_build_stitch(const QymContext* cx, const QymStitchAsk* ask, QymShape** out) noexcept;

// --- helical.cpp -----------------------------------------------------------------------------------------------------
QymStatus qym_build_helical(const QymContext* cx, const QymHelicalAsk* ask, QymShape** out) noexcept;

// --- mesh.cpp --------------------------------------------------------------------------------------------------------
QymStatus qym_mesh_tessellate(const QymContext* cx, const QymTessellateAsk* ask, QymMesh** out) noexcept;
QymStatus qym_mesh_view(const QymMesh* mesh, QymMeshView* view) noexcept;
QymStatus qym_mesh_free(QymMesh* mesh) noexcept;
QymStatus qym_mesh_strays(const QymContext* cx, const QymStraysAsk* ask, double* out) noexcept;
QymStatus qym_edges_list(const QymContext* cx, const QymShape* shape, QymEdges** out) noexcept;
QymStatus qym_edges_view(const QymEdges* edges, QymEdgesView* view) noexcept;
QymStatus qym_edges_free(QymEdges* edges) noexcept;
QymStatus qym_build_from_mesh(const QymContext* cx, const QymFromMeshAsk* ask, QymShape** out) noexcept;

// --- recognised.cpp --------------------------------------------------------------------------------------------------
QymStatus qym_build_recognised(const QymContext* cx, const QymRecognisedAsk* ask, QymShape** out,
                               QymRecognisedOut* report) noexcept;
QymStatus qym_try_recognised(const QymContext* cx, const QymRecognisedAsk* ask, const QymDrawnAt* drawn,
                             QymRows** rows) noexcept;

// --- naming.cpp ------------------------------------------------------------------------------------------------------
QymStatus qym_naming_facts(const QymContext* cx, const QymShape* shape, QymNamingFacts** out) noexcept;
QymStatus qym_naming_facts_view(const QymNamingFacts* facts, QymNamingFactsView* view) noexcept;
QymStatus qym_naming_facts_free(QymNamingFacts* facts) noexcept;
QymStatus qym_naming_piece_sides(const QymContext* cx, const QymPieceSidesAsk* ask, QymRows** rows) noexcept;
QymStatus qym_naming_relabel(const QymContext* cx, const QymRelabelAsk* ask, QymRelabelOut* out) noexcept;
QymStatus qym_naming_unshare_edges(const QymContext* cx, QymShape* shape, QymUnshareOut* out) noexcept;

// --- heal.cpp --------------------------------------------------------------------------------------------------------
QymStatus qym_heal_pinched(const QymContext* cx, QymShape* shape, QymHealOut* out) noexcept;
QymStatus qym_heal_drop_slivers(const QymContext* cx, const QymSliverAsk* ask, QymHealOut* out) noexcept;
QymStatus qym_heal_fix(const QymContext* cx, const QymShape* shape, QymShape** out) noexcept;

// --- exchange.cpp ----------------------------------------------------------------------------------------------------
QymStatus qym_exchange_read(const QymContext* cx, const QymReadAsk* ask, QymImport** out) noexcept;
QymStatus qym_import_view(const QymImport* import, QymImportView* view) noexcept;
QymStatus qym_import_free(QymImport* import) noexcept;
QymStatus qym_exchange_write(const QymContext* cx, const QymWriteAsk* ask, QymRows** bytes) noexcept;

// --- blob.cpp --------------------------------------------------------------------------------------------------------
QymStatus qym_blob_write(const QymContext* cx, const QymShape* shape, QymRows** bytes) noexcept;
QymStatus qym_blob_read(const QymContext* cx, const QymBytesAsk* ask, QymShape** out) noexcept;
QymStatus qym_blob_state(const QymContext* cx, const QymShape* shape, QymRows** bytes) noexcept;

}  // extern "C"
