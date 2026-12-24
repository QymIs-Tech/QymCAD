//! THE DRIVER OF THE PROGRAM IN A CHECK, and what stands on it.
//!
//! - [`Driver`]: the program started on a home of the checks ([`Machine`], [`CheckHome`]) and driven only through its
//!   one door for checks (`qymcad::harness`), with real frames of the toolkit: the pointer comes, rests, presses and
//!   lets go in frames of their own; a double click is two clicks four frames apart, and two clicks meant apart are a
//!   second apart; keys go down and up in frames of their own. Buttons and fields are found in the accessibility tree
//!   the toolkit builds, by their words ([`Wanted`]); a point of the model is aimed at through the camera the
//!   window projects it with ([`Driver::aim`]).
//! - [`check_all`]: what holds after every step - the document passes its own audit, one action is one undo step, a
//!   refusal changes nothing and is said in words, the pick takes only what the scene shows and where the pointer is,
//!   the picture of the view renders ([`Violation`]).
//! - [`Driver::save_picture`]: the 3D view drawn by the raster and written as PNG under the home of the check.
//! - [`Fixture`]: every document the tool contracts start from, built through the driver as a person builds it.
//! - [`run_contracts`]: every registered tool's contract points ([`qymcad_tool::contract_points`]) driven through the
//!   window, each answered passed, failed with why, or not driven with the door that is missing.
//! - [`user_case`]: the chain of real use - a sketch on a face of another part, holes, a shell, a second part, an
//!   assembly, a dimension edited in the middle - with [`check_all`] after every step and every tool a step of it.
//! - [`edit_chain`] and [`run_chain`]: generated chains of edits through the driver (sketches with their constraints
//!   and dimensions, every tool on its contract's document, joints of every kind, refused text, edits while a rebuild
//!   runs), checked after every step and by the round trips (undo all and redo all, save and open); their size by
//!   [`ChainBudget`].

mod chains;
mod check;
mod contract;
mod driver;
mod error;
mod fixture;
mod machine;
mod measure;
mod person;
mod picture;
mod pieces;
mod user_case;

pub use chains::{
    ChainBudget, ChainReport, Drawn, EditStep, Ending, Heavy, Hurry, REFUSED_TEXTS, RoundTrip, RoundTripFault,
    TOOL_PLACES, Tie, edit_chain, edit_step, run_chain,
};
pub use check::{Changed, Checked, Count, Snapshot, StepFault, StepKind, UndoScope, Violation, Watch, check_all};
pub use contract::{
    AfterSeen, ContractReport, Gap, LeftOver, Only, PointAnswer, PointFault, PointReport, run_contract,
    run_contract_only, run_contracts,
};
pub use driver::{
    Button, ClipKey, CommandButton, DoorTaken, DragPath, Driver, Entry, KeyGiven, LanguageSwitch, MoreList, MoreRow,
    Sight, TEXT_INPUT, Wanted, words_of,
};
pub use error::{DriverError, PathPixels, StillRuns};
pub use fixture::machining::{
    BlockOf, LONE_SPOT, ProgramsInto, RowCarried, RunEnds, RunOn, SPOT_CIRCLE, SPOT_RADIUS, TALLER, active_setup_place,
    block_as_high_as, bring_in_at, carry_plan_row, choose_machine, choose_setup, files_in, first_copy_box, laid_volume,
    machining_on, machining_section, made_taller, manual_step, number_tool, part_set_up, plan_row_words,
    press_machining, press_on_tool_card, programs_written, run_on, run_on_line, seen_on_last_sketch, tool_row_words,
};
pub use fixture::{
    Corners, FaceDrawn, Fixture, PARAMETER, PARAMETER_VALUE, Parameter, Place, Round, Setup, block, circle, cylinder,
    extrude, extrude_on_face, lines, plane_xy, plane_xz, plane_yz, point, rectangle, select_rows, sketch_on,
};
pub use machine::{CheckHome, Greeting, KernelWorkers, Machine, SCREEN, SettingsWritten, Tier};
pub use measure::{Against, DerivedSeen, Measured, Mismatch, derived_differ, derived_now, measure_like, outcome_holds};
pub use person::{
    CHECK_BOX, End, KeyChoice, ListChoice, NewDoc, ParamFields, ParamTyped, Reached, RowButton, RowEntry, ToolUse,
    Typed,
};
pub use picture::{CHECK_PICTURE, Shade, blank, drawn_in};
pub use qymcad::harness::{AnswerFrom, MachineGraphics, StartSplash, ThisCopy, WindowDensity, WorkersHeld};
pub use user_case::{CaseReport, TourPart, TourReport, user_case, user_tour};
