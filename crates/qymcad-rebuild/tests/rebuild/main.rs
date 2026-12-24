//! The checks of the rebuild carried over from the released program, each on the real crates: the real kernel, the
//! real operations, the real session. A check builds its document as a person's tools build it and reads the derived
//! data the rebuild leaves.

mod aside_seat;
mod assembly_datums;
mod assembly_motion;
#[expect(dead_code, reason = "the bench is shared whole with the probes of the session, the scene and the operations")]
#[path = "../../../qymcad-session/tests/common/bench.rs"]
mod bench;
mod clones;
mod edges;
mod export_policy;
mod face_names;
mod features_build;
mod fields_read;
mod fillet_legs;
mod host_busy;
mod idle_refused;
mod incremental;
mod interference;
mod loft_holes;
mod lost_reference;
mod mesh_faces;
mod open_contour;
mod own_sets;
mod part_bars;
#[expect(dead_code, reason = "the block is shared whole with the probes of the recognition and of the session")]
#[path = "../../../qymcad-meshfit/tests/meshfit/pocketed.rs"]
mod pocketed;
mod quality;
mod renamed_face;
mod same_result;
mod saved_bodies;
mod up_to;
mod upstream;
