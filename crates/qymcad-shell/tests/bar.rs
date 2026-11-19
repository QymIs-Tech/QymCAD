//! The plan of a bar of buttons as a contract: columns at a side, rows at the top, groups apart with a line or a
//! caption, alignment, and "More" at the end that takes what does not fit - every button whole in its room.

use egui::{Rect, pos2, vec2};
use qymcad_settings::{BarAlign, BarLines, Captions};
use qymcad_shell::{BUTTON_GAP, BarGeometry, BarItem, CAPTION_HEIGHT, Edge, GROUP_GAP, MoreSlot, plan_bar};

#[path = "bar/bar_room.rs"]
mod bar_room;

/// The look of the bars in these checks: buttons of 30 points.
fn look(lines: BarLines, align: BarAlign) -> BarGeometry {
    BarGeometry { button: 30.0, lines, align, captions: Captions::Hidden }
}

/// `count` items of one group.
fn one_group(count: usize) -> Vec<BarItem> {
    vec![BarItem { group: 0 }; count]
}

/// Equal within a hundredth of a point. The two are alike in meaning, so they come as one array.
fn near(numbers: [f32; 2]) -> bool {
    let [a, b] = numbers;
    (a - b).abs() < 0.01
}

/// A rectangle and the room it should lie in.
struct Within {
    rect: Rect,
    room: Rect,
}

/// Does the rectangle lie inside its room, within a hair?
fn inside(within: &Within) -> bool {
    within.room.expand(0.01).contains_rect(within.rect)
}

/// An edge and the room a bar has at it.
struct Room {
    edge: Edge,
    room: Rect,
}

/// AT A SIDE IN TWO COLUMNS: two buttons a row, top to bottom, every one whole in the room.
#[test]
fn a_bar_at_a_side_lays_two_columns() {
    let room = Rect::from_min_size(pos2(10.0, 20.0), vec2(63.0, 600.0));
    let plan = plan_bar(Edge::Left, &look(BarLines::Two, BarAlign::Start), room, &one_group(9), MoreSlot::WhenFull);
    assert_eq!(plan.on_bar.len(), 9);
    assert!(plan.more.is_none() && plan.in_more.is_empty(), "everything fits: no More");
    let xs: Vec<f32> = plan.on_bar.iter().map(|place| place.rect.min.x).collect();
    for (x, expected) in xs.iter().zip([10.0, 43.0, 10.0, 43.0]) {
        assert!(near([*x, expected]), "two columns, the first at the edge of the room: {xs:?}");
    }
    assert!(near([plan.on_bar[2].rect.min.y, 20.0 + 33.0]), "the third button starts the second row");
    assert!(plan.on_bar.iter().all(|place| inside(&Within { rect: place.rect, room })));
    assert!(near([plan.used.width(), 63.0]), "the bar is two buttons and a gap wide");
}

/// AT THE TOP IN TWO ROWS: buttons stand in pairs one over the other; a group starts a pair of its own after a line.
#[test]
fn a_bar_at_the_top_lays_two_rows_with_its_groups_apart() {
    let room = Rect::from_min_size(pos2(0.0, 30.0), vec2(1000.0, 63.0));
    let items = [0, 0, 0, 1, 1].map(|group| BarItem { group });
    let plan = plan_bar(Edge::Top, &look(BarLines::Two, BarAlign::Start), room, &items, MoreSlot::WhenFull);
    let rects: Vec<Rect> = plan.on_bar.iter().map(|place| place.rect).collect();
    assert_eq!(rects[1].min, pos2(0.0, 63.0), "the second button stands under the first");
    assert_eq!(rects[2].min, pos2(33.0, 30.0), "the third starts the next pair");
    assert!(near([rects[3].min.x, rects[2].max.x + GROUP_GAP]), "the second group starts after the gap of a group");
    assert_eq!(plan.lines.len(), 1, "one line between two groups");
    let line = plan.lines[0];
    assert!(line.min.x > rects[2].max.x && line.min.x < rects[3].min.x, "the line stands in the gap");
    assert!(near([plan.used.height(), 63.0]));
}

/// WHAT DOES NOT FIT GOES INTO "MORE" at the end of the bar, and nothing is cut: every button and "More" are whole in
/// the room, and every item is either on the bar or in "More", in its order - at every edge.
#[test]
fn what_does_not_fit_goes_into_more_at_every_edge() {
    for Room { edge, room } in [
        Room { edge: Edge::Top, room: Rect::from_min_size(pos2(0.0, 0.0), vec2(200.0, 63.0)) },
        Room { edge: Edge::Bottom, room: Rect::from_min_size(pos2(0.0, 700.0), vec2(170.0, 30.0)) },
        Room { edge: Edge::Left, room: Rect::from_min_size(pos2(0.0, 0.0), vec2(63.0, 150.0)) },
        Room { edge: Edge::Right, room: Rect::from_min_size(pos2(900.0, 0.0), vec2(30.0, 100.0)) },
    ] {
        let lines = if room.width().min(room.height()) > 40.0 { BarLines::Two } else { BarLines::One };
        let items: Vec<BarItem> = (0_u32..30).map(|item| BarItem { group: item / 7 }).collect();
        let plan = plan_bar(edge, &look(lines, BarAlign::Start), room, &items, MoreSlot::WhenFull);
        let more = plan.more.unwrap_or_else(|| panic!("{edge:?}: thirty buttons do not fit {room:?} and no More"));
        assert!(inside(&Within { rect: more, room }), "{edge:?}: More {more:?} is cut by the room {room:?}");
        assert!(
            plan.on_bar.iter().all(|place| inside(&Within { rect: place.rect, room })),
            "{edge:?}: a button is cut"
        );
        assert!(
            plan.on_bar.iter().all(|place| !place.rect.intersects(more.shrink(0.5))),
            "{edge:?}: More over a button"
        );
        assert!(!plan.in_more.is_empty() && plan.on_bar.len() > 1, "{edge:?}: {} on the bar", plan.on_bar.len());
        let all: Vec<u32> =
            plan.on_bar.iter().map(|place| place.item).chain(plan.in_more.iter().copied()).map(index).collect();
        assert_eq!(all, (0..30).collect::<Vec<u32>>(), "{edge:?}: every item on the bar or in More, in its order");
    }
}

fn index(item: usize) -> u32 {
    u32::try_from(item).expect("a small index")
}

/// THE BUTTONS STAND AT THE START, IN THE MIDDLE OR AT THE END of a bar they do not fill.
#[test]
fn a_bar_is_set_to_its_alignment() {
    let room = Rect::from_min_size(pos2(0.0, 0.0), vec2(1000.0, 30.0));
    let first = |align| {
        plan_bar(Edge::Top, &look(BarLines::One, align), room, &one_group(4), MoreSlot::WhenFull).on_bar[0].rect.min.x
    };
    let width = 4.0 * 30.0 + 3.0 * BUTTON_GAP;
    assert!(near([first(BarAlign::Start), 0.0]));
    assert!(near([first(BarAlign::Centre), (1000.0 - width) / 2.0]));
    assert!(near([first(BarAlign::End), 1000.0 - width]));
}

/// "MORE" STANDS ON A BAR THAT HAS ROOM when the person put commands into it: after the last button, in its free lane.
#[test]
fn more_stands_when_the_person_put_commands_into_it() {
    let room = Rect::from_min_size(pos2(0.0, 0.0), vec2(63.0, 600.0));
    let plan = plan_bar(Edge::Left, &look(BarLines::Two, BarAlign::Start), room, &one_group(3), MoreSlot::Always);
    assert_eq!(plan.on_bar.len(), 3, "everything fits and stays on the bar");
    assert!(plan.in_more.is_empty(), "nothing is left over for more");
    let more = plan.more.expect("More stands although everything fits");
    assert_eq!(more.min, pos2(33.0, 33.0), "More takes the free lane after the third button");
}

/// THE CAPTIONS OF THE GROUPS: at a side a line across the bar before each group; at the top a line above each
/// group, the bar that much thicker.
#[test]
fn the_captions_of_the_groups_stand_before_and_above_them() {
    let items = [0, 0, 1].map(|group| BarItem { group });
    let with = BarGeometry { captions: Captions::Shown, ..look(BarLines::One, BarAlign::Start) };
    let side = Rect::from_min_size(pos2(0.0, 0.0), vec2(30.0, 600.0));
    let plan = plan_bar(Edge::Left, &with, side, &items, MoreSlot::WhenFull);
    assert_eq!(plan.captions.len(), 2, "a caption a group");
    assert!(near([plan.captions[0].rect.min.y, 0.0]));
    assert!(near([plan.on_bar[0].rect.min.y, CAPTION_HEIGHT + BUTTON_GAP]), "the first button under its caption");
    assert!(
        plan.captions[1].rect.min.y >= plan.on_bar[1].rect.max.y
            && plan.captions[1].rect.max.y <= plan.on_bar[2].rect.min.y,
        "the second caption stands between the groups"
    );
    assert!(plan.lines.is_empty(), "at a side the caption stands in place of the line");
    let top = Rect::from_min_size(pos2(0.0, 0.0), vec2(600.0, 60.0));
    let plan = plan_bar(Edge::Top, &with, top, &items, MoreSlot::WhenFull);
    assert!(near([plan.on_bar[0].rect.min.y, CAPTION_HEIGHT + BUTTON_GAP]), "at the top under the line of captions");
    assert!(near([plan.captions[1].rect.min.x, plan.on_bar[2].rect.min.x]), "a caption starts over its group");
    assert!(near([with.across(Edge::Top), 30.0 + CAPTION_HEIGHT + BUTTON_GAP]));
    assert!(near([with.across(Edge::Left), 30.0]), "at a side the captions take no room across");
}
