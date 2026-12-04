//! The sketch solver through its public doors.

mod axis_distance;
mod conflicts;
mod constraints_take_freedom;
mod drag;
mod fixtures;
mod focus;
mod freedom;
mod jacobian_matches_differences;
mod kept_layout;
mod kinds_land;
mod kinds_of_sketches;
mod least_apart;
mod parts_and_threads;
mod parts_by_kind;
mod pattern_condensed;
#[path = "../common/pool.rs"]
mod pool;
mod robustness;
mod row_kind_matrix;
mod verdicts;
