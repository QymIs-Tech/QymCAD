//! THE PLAN OF A BAR OF THE SIZE OF A WORKBENCH'S BAR: forty buttons in ten groups, as the bar of a part holds, laid in
//! two rows in the middle of a wide top, gathered into one "More" in a narrow one, at every size of a button whole in
//! its room, and the captions of the groups only when they are asked for.

use egui::{Rect, pos2, vec2};
use qymcad_settings::{BarAlign, BarLines, Captions};
use qymcad_shell::{BarGeometry, BarItem, BarPlan, Edge, MoreSlot, plan_bar};

use crate::{Within, inside};

/// The side of a button of the factory settings, points.
const FACTORY: f32 = 34.0;

/// Forty items in ten groups of four: about what the bar of a part holds.
fn workbench() -> Vec<BarItem> {
    (0_u32..40).map(|item| BarItem { group: item / 4 }).collect()
}

/// The room a bar has at `edge` in a window of `length` points along it: as thick as the bar is across.
struct Window {
    edge: Edge,
    length: f32,
}

fn room(window: &Window, look: BarGeometry) -> Rect {
    let thick = look.across(window.edge);
    let size = if window.edge.upright() { vec2(thick, window.length) } else { vec2(window.length, thick) };
    Rect::from_min_size(pos2(0.0, 0.0), size)
}

/// The rows the buttons stand in, by their tops: tops apart by less than half a button are one row.
fn rows_of(plan: &BarPlan) -> usize {
    let mut tops: Vec<f32> = plan.on_bar.iter().map(|place| place.rect.min.y).collect();
    tops.sort_by(f32::total_cmp);
    tops.dedup_by(|later, earlier| (*later - *earlier).abs() < FACTORY / 2.0);
    tops.len()
}

/// Every button and "More" whole in the room, and every item on the bar or in "More", in its order.
fn cut_or_lost(plan: &BarPlan, room: Rect, count: usize) -> Vec<String> {
    let mut out = Vec::new();
    let laid = plan.on_bar.iter().map(|place| place.rect).chain(plan.more);
    for rect in laid {
        if !inside(&Within { rect, room }) {
            out.push(format!("{rect:?} is cut by the room {room:?}"));
        }
    }
    let all: Vec<usize> = plan.on_bar.iter().map(|place| place.item).chain(plan.in_more.iter().copied()).collect();
    if all != (0..count).collect::<Vec<usize>>() {
        out.push(format!("not every item on the bar or in More, in its order: {all:?}"));
    }
    out
}

/// THE BAR AT THE TOP IN TWO ROWS IN THE MIDDLE: in a window of 1280 points the forty buttons stand in two rows, as
/// far from the left end of the bar as from the right, with no "More"; in a window of 640 one "More" takes the rest and
/// nothing is cut.
#[test]
fn the_bar_at_the_top_lays_two_rows_in_the_middle_and_gathers_the_rest_in_more() {
    let look =
        BarGeometry { button: FACTORY, lines: BarLines::Two, align: BarAlign::Centre, captions: Captions::Hidden };
    let items = workbench();
    let wide = room(&Window { edge: Edge::Top, length: 1280.0 }, look);
    let plan = plan_bar(Edge::Top, &look, wide, &items, MoreSlot::WhenFull);
    assert_eq!(plan.on_bar.len(), items.len(), "everything fits a window of 1280");
    assert!(plan.more.is_none(), "everything fits a window of 1280 and there is a More");
    assert_eq!(rows_of(&plan), 2, "the buttons stand in two rows");
    let left = plan.on_bar.iter().map(|place| place.rect.min.x).fold(f32::MAX, f32::min) - wide.min.x;
    let right = wide.max.x - plan.on_bar.iter().map(|place| place.rect.max.x).fold(f32::MIN, f32::max);
    assert!((left - right).abs() < 1.0, "the buttons are not in the middle: {left} on the left, {right} on the right");
    let cut = cut_or_lost(&plan, wide, items.len());
    assert!(cut.is_empty(), "a window of 1280: {}", cut.join("; "));
    let narrow = room(&Window { edge: Edge::Top, length: 640.0 }, look);
    let plan = plan_bar(Edge::Top, &look, narrow, &items, MoreSlot::WhenFull);
    assert!(plan.more.is_some(), "a narrow window gathers the rest of the bar into More");
    assert!(!plan.in_more.is_empty() && !plan.on_bar.is_empty(), "{} on the bar", plan.on_bar.len());
    assert_eq!(rows_of(&plan), 2, "the buttons of a narrow window still stand in two rows");
    let cut = cut_or_lost(&plan, narrow, items.len());
    assert!(cut.is_empty(), "a window of 640: {}", cut.join("; "));
}

/// BUTTONS OF 20, 32 AND 48 POINTS at a side and at the top, in one line and in two: every button of that size, every
/// one and "More" whole in the bar, every item on it or in "More"; at the top no more rows than lines.
#[test]
fn buttons_of_every_size_are_whole_in_their_bar() {
    let items = workbench();
    let mut faults = Vec::new();
    for button in [20.0, 32.0, 48.0] {
        for lines in [BarLines::One, BarLines::Two] {
            for edge in Edge::ALL {
                let look = BarGeometry { button, lines, align: BarAlign::Start, captions: Captions::Hidden };
                let length = if edge.upright() { 700.0 } else { 1000.0 };
                let bar = room(&Window { edge, length }, look);
                let plan = plan_bar(edge, &look, bar, &items, MoreSlot::WhenFull);
                let case = format!("{button} at {edge:?} in {lines:?}");
                if let Some(wrong) = plan.on_bar.iter().find(|place| (place.rect.width() - button).abs() > 0.5) {
                    faults.push(format!("{case}: a button is {:?}", wrong.rect));
                }
                faults.extend(cut_or_lost(&plan, bar, items.len()).into_iter().map(|said| format!("{case}: {said}")));
                let most = if lines == BarLines::One { 1 } else { 2 };
                if !edge.upright() && rows_of(&plan) > most {
                    faults.push(format!("{case}: the buttons stand in {} rows", rows_of(&plan)));
                }
            }
        }
    }
    assert!(faults.is_empty(), "the bar at sizes of its buttons:\n{}", faults.join("\n"));
}

/// THE CAPTIONS OF THE GROUPS come only when asked for: hidden, the plan has none and the bar at the top is as thick
/// as its buttons; shown, every group on the bar has its caption, inside the room the bar takes.
#[test]
fn the_captions_of_the_groups_come_only_when_asked_for() {
    let items = workbench();
    let hidden =
        BarGeometry { button: FACTORY, lines: BarLines::Two, align: BarAlign::Start, captions: Captions::Hidden };
    let shown = BarGeometry { captions: Captions::Shown, ..hidden };
    for edge in [Edge::Top, Edge::Left] {
        let bar = room(&Window { edge, length: 2000.0 }, hidden);
        let plan = plan_bar(edge, &hidden, bar, &items, MoreSlot::WhenFull);
        assert!(plan.captions.is_empty(), "{edge:?}: a caption stands on the bar with the setting off");
        let bar = room(&Window { edge, length: 2000.0 }, shown);
        let plan = plan_bar(edge, &shown, bar, &items, MoreSlot::WhenFull);
        assert_eq!(plan.captions.len(), 10, "{edge:?}: a caption a group of the ten");
        for caption in &plan.captions {
            assert!(
                inside(&Within { rect: caption.rect, room: plan.used }),
                "{edge:?}: the caption {:?} stands out of the bar {:?}",
                caption.rect,
                plan.used
            );
        }
    }
    assert!(hidden.across(Edge::Top) < shown.across(Edge::Top), "the captions take a line at the top");
}
