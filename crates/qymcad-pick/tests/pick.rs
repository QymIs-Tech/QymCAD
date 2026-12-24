//! The checks of the pick carried over from the released program, each on the real crates: what the pointer takes on
//! the sheet of a sketch, where the cursor snaps while drawing, how far a pick reaches by the role of what is aimed at
//! and the person's precision, and which curves lie over each other.

macro_rules! p {
    ($x:expr, $y:expr) => {
        qymcad_math::Point2 { x: $x, y: $y }
    };
}

#[path = "pick/box_takes.rs"]
mod box_takes;
#[path = "pick/conflict_badges.rs"]
mod conflict_badges;
#[path = "pick/kit.rs"]
mod kit;
#[path = "pick/only_what_is_near.rs"]
mod only_what_is_near;
#[path = "pick/overlapping_curves.rs"]
mod overlapping_curves;
#[path = "pick/pick_takes_what_is_drawn.rs"]
mod pick_takes_what_is_drawn;
#[path = "pick/point_over_marks.rs"]
mod point_over_marks;
#[path = "pick/reach_by_role.rs"]
mod reach_by_role;
#[path = "pick/ring_pick.rs"]
mod ring_pick;
#[path = "pick/sketch_pick_points.rs"]
mod sketch_pick_points;
#[path = "pick/snap_shows_what_is_placed.rs"]
mod snap_shows_what_is_placed;
#[path = "pick/turned_sheet.rs"]
mod turned_sheet;
