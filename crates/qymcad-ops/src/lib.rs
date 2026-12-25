//! Every change of the document as a typed request, and the one check of each.
//!
//! - [`OpRequest`]: one enum over every operation of every workbench ([`DocOp`], [`ValueOp`], [`SketchOp`],
//!   [`FeatureOp`], [`TimelineOp`], [`AssemblyOp`], [`LandOp`], [`PasteOp`]). A panel, a tool, a menu or a hotkey
//!   changes the document only by handing one of these to the session's edit door.
//! - [`Operation`]: what every family of requests answers: its step name ([`qymcad_doc::OpName`]), its effect
//!   ([`OpEffect`]), its cost ([`Cost`]), its intent ([`OpIntent`]), THE check of its input ([`Operation::refusal`])
//!   and its write ([`Operation::apply`], which asks the check first). The field on every keystroke, the pick, the
//!   preview, Apply and the rebuild ask the same check, so a value refused at one is refused at all of them.
//! - [`CheckCtx`], [`ApplyCtx`]: what the check and the write read besides the records: the context worked in, the
//!   facts of the derived data ([`DerivedFacts`]) and the trials of the kernel and the solver ([`TrialProbe`]).
//! - [`run`]: the body the session hands to [`qymcad_doc::History::run`]: the check, then the family's write.
//! - [`OpsSettle`]: what the commit does after every edit: evaluates the values, lays what counts drive, solves the
//!   sketches the edit touched; and the spec source of the new revision's evaluation.
//! - [`Specs`], [`FieldDecl`], [`FieldTable`]: where every range of a typed value is declared, routed by the owner of
//!   each [`qymcad_doc::ValueKey`].
//! - [`OpDoor`], [`Preview`]: what a tool asks of the session without holding it.
//! - [`NamedRequest`]: a request with the names typed with its values, given inside its edit; [`value_key_of`]: the
//!   key of a number of a record by its field, the one rule a request made and a tool reopened read.
//! - [`Batch`]: several requests as one change, one undo step, checked as one: the door of every compound edit.
//! - [`datum_base_refusal`]: whether body geometry picked can carry a datum (a flat face for a plane, a straight edge
//!   or a round face for an axis), the one judge the datum tool asks at the pick and the check of a datum made asks;
//!   [`offset_plane`]: where a datum plane offset from a base stands, the one rule the rebuild places it by and a
//!   tool lays its handles by; [`PlacedPlane::seat`]: the frame a sketch on it is laid on, carried with its shift.
//! - [`corner_pairs`]: the corners a set of picked sketch curves makes, paired in pick order, the one pairing a
//!   corner tool shows and a corner request cuts; [`GeomClip::of`]: the copy of picked sketch geometry;
//!   [`tangency`]: the constraints that make two curves of a sketch touch, by their kinds, an end that falls short held
//!   on the other curve.
//! - [`ClipRequest`], [`clip_refusal`]: a copy or a cut as typed data and its one check, asked by the tool that copies
//!   and by the session's clipboard door alike.
//! - [`seen_world`]: where a record standing in a component is seen in the world, the one placement every operation
//!   and every tool keeps a component by; [`level_in`]: the component of an assembly a joint, a mate or a grounding of
//!   it joins; [`as_built_hold`]: the arrangement of two frames held as built, the one rule the rebuild lays it by.
//! - [`joint_freedom`], [`slot_axis`]: how many freedoms a joint kind leaves and along or about which axis of which end
//!   each slot moves, from the solver's one table; [`drive_sweep`]: the range a play of a slot's drive runs over;
//!   [`hand_slots`]: the freedoms of a joint a hand may move and where their axes stand; [`drag_lead`]: what a drag of
//!   a body leads in an assembly context; [`DragSnap`]: the snap of an amount dragged by the hand.

mod assembly;
mod batch;
mod clip;
mod doc_ops;
mod door;
mod drag_snap;
mod face_outline;
mod facts;
mod feature;
mod fields;
mod flat_edge;
mod free;
mod holes;
mod land;
mod named;
mod naming;
mod operation;
mod paste;
mod probe;
mod remove;
mod request;
mod run;
mod scratch;
mod seen;
mod settle;
mod sketch;
mod timeline_ops;
mod tree_doors;
mod value_ops;
pub use value_ops::value_checked;

pub use assembly::{
    DragDriveAsk, DragLead, DriveSweep, DrivenSlot, GROUP_FEWEST, Grab, HandAsk, HandSlot, LevelAsk, LimitEnd,
    LimitReached, MirrorImage, Reanchored, SideSeen, SweepAsk, as_built_hold, assembly_at, assembly_worked_in,
    component_worked_in, context_candidates, drag_lead, drag_slot, dragged_drive, drive_sweep, drive_within,
    faces_read, frozen_by_break, hand_slots, level_in, limits_reached, mirror_image, on_still_geometry, owner_at_level,
    part_under, placed_toward, reading_in_units, seen_in_parent, side_between, side_choice, side_in_effect,
    side_reanchored, stay_where_solved, ties_of,
};
pub use clip::clip_refusal;
pub use door::*;
pub use drag_snap::{DragSnap, DragSteps};
pub use face_outline::{
    BodyDrawn, FaceDrawn, FaceLaidOn, edges_on, face_outline, flat_edge_named, line_named, lines_on,
};
pub use facts::*;
pub use feature::{
    DatumBase, DatumOn, OffsetBy, OffsetFrom, OffsetLaid, PlacedPlane, datum_base_refusal, datum_where_it_stands,
    face_base, manual_shape, offset_plane, trial_place_of,
};
pub use fields::*;
pub use flat_edge::flat_edge;
pub use holes::{
    HoleEnd, HoleGroup, HoleMouth, HoleStep, HolesAsk, HolesFound, LeftHole, LeftOut, RoundHole, holes_along,
    rods_along,
};
pub use named::value_key_of;
pub use operation::*;
pub use probe::*;
/// The world frames of the two ends of a joint, as [`as_built_hold`] takes them.
pub use qymcad_solver::assembly::WorldFrames;
pub use request::*;
pub use run::*;
pub use seen::{recorded_world, seen_body_axis, seen_face, seen_line, seen_pattern_line, seen_pick, seen_world};
pub use settle::*;
pub use sketch::{
    AsReference, CarriedSketch, ConstraintStanding, ConstraintStandings, CopyRead, CornerLimit, CornerPair,
    CornerPairs, DragHold, EndIds, FrameCtx, FreedomAnswer, LineFrom, MarkKind, RepeatedPins, SheetLine, SheetMark,
    SketchApart, SketchFreedom, SketchStandings, SolvedMarks, StandingOf, Tangency, TieKind, TieMark, TouchPair,
    TrimHold, after_frames, as_reference, break_marks, carried_with, carries, corner_limit, corner_lines, corner_pairs,
    curve_distance_places, curves_ending_at, curves_following, deleted_said, dimension_laid_as, dimension_measure,
    dimension_misfit, dimension_standing, draw_ties, ends_of, extend_lines, extend_marks, farther_end, follows_body,
    held_points, least_distance, offset_lines, offset_side, reference_point, repeated_pins, shape_lines, shape_refusal,
    sketch_freedom, sketch_problem, sketch_standings, solved_copy, step_cuts, stitched_points, tangency, text_lines,
    text_place, tie_held, trail_crosses, trim_lines,
};
pub use sketch::{
    PlateContours, RegionRuns, RunsAsk, RunsRefused, SketchRead, SketchRun, SketchRuns, SketchSpot, SketchSpots,
    plate_contours, run_of_curve, sketch_picked, sketch_runs, sketch_spots,
};
pub use tree_doors::{
    DropZone, ShownName, SketchLanding, TreeDrop, built_on, delete_request, drop_request, rename_item_request,
    rename_request, reseat_request, seat_on, sketch_paste_request, visibility_request,
};
