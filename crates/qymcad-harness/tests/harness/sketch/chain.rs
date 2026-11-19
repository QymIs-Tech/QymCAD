//! THE CHAIN OF THE LINE TOOL ENDS AND THE TOOL STAYS: a double click finishes the chain and Esc breaks it off, and in
//! both the line tool stays in hand, so the next click starts a new chain, its first segment standing apart from the
//! last one. The released window cleared the chain's clicks on a double click (`viewport_2d`) and on the first Esc
//! (`escape_lower_step` -> `end_construction`), the tool kept armed.

use qymcad_doc::{ConstraintKind, EntityKind};
use qymcad_harness::{Driver, Fixture};
use qymcad_math::Point2;
use qymcad_tool::{Aim, code};

use super::open_sketch;
use crate::start;

/// How the chain is ended between the two chains.
#[derive(Clone, Copy, Debug)]
enum Ended {
    /// A double click on the last node.
    DoubleClick,
    /// A click on the last node, then Esc.
    Escape,
}

/// The lines of the open sketch, each by its two points.
fn lines(driver: &mut Driver) -> Vec<qymcad_doc::LinePoints> {
    let sketch = open_sketch(driver);
    driver
        .harness()
        .read(|read| {
            read.doc()
                .sketch(sketch)
                .map(|held| {
                    held.entities
                        .iter()
                        .filter_map(|e| match &e.kind {
                            EntityKind::Line(line) => Some(*line),
                            EntityKind::Arc(_)
                            | EntityKind::Circle { .. }
                            | EntityKind::Ellipse { .. }
                            | EntityKind::Spline { .. } => None,
                        })
                        .collect()
                })
                .unwrap_or_default()
        })
        .expect("the program runs")
}

#[test]
fn a_double_click_or_esc_ends_the_chain_of_lines_and_keeps_the_tool() {
    let mut faults = Vec::new();
    for ended in [Ended::DoubleClick, Ended::Escape] {
        let mut driver = start("line-chain-ends");
        Fixture::LineInSketch.build(&mut driver).expect("a sketch");
        let before = lines(&mut driver).len();
        let tool = driver.tool("sketch", code!("line")).expect("the line tool");
        driver.take(&tool).expect("taken");
        driver.click_aim(&Aim::Sheet(Point2 { x: 60.0, y: 0.0 })).expect("the start");
        let last = Point2 { x: 90.0, y: 10.0 };
        match ended {
            Ended::DoubleClick => {
                let at = driver.aim(&Aim::Sheet(last)).expect("on screen");
                driver.double_click(at).expect("the double click");
            }
            Ended::Escape => {
                driver.click_aim(&Aim::Sheet(last)).expect("the last node");
                driver.escape().expect("Esc");
            }
        }
        let kept = driver.tool_in_hand().as_ref() == Some(&tool);
        driver.click_aim(&Aim::Sheet(Point2 { x: 60.0, y: 40.0 })).expect("a new start");
        driver.click_aim(&Aim::Sheet(Point2 { x: 95.0, y: 45.0 })).expect("its end");
        driver.put_down().expect("put down");
        let drawn: Vec<_> = lines(&mut driver).into_iter().skip(before).collect();
        driver.quit();
        if !kept {
            faults.push(format!("{ended:?}: the line tool was not in hand after the chain ended"));
        }
        match drawn.as_slice() {
            [first, second] if second.start != first.end && second.start != first.start => {}
            other => faults.push(format!("{ended:?}: drawn {other:?}, wanted two segments standing apart")),
        }
    }
    assert!(faults.is_empty(), "the chain of lines ended:\n{}", faults.join("\n"));
}

/// A tie a segment of the chain takes by itself.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Lined {
    Level,
    Upright,
    Square,
}

/// The ties the last line of the open sketch holds by itself: level, upright, square to another line.
fn lined(driver: &mut Driver) -> Vec<Lined> {
    let sketch = open_sketch(driver);
    driver
        .harness()
        .read(|read| {
            let doc = read.doc();
            let held = doc.sketch(sketch).expect("the sketch held");
            let last = held.entities.iter().filter_map(|e| match &e.kind {
                EntityKind::Line(line) => Some(*line),
                EntityKind::Arc(_)
                | EntityKind::Circle { .. }
                | EntityKind::Ellipse { .. }
                | EntityKind::Spline { .. } => None,
            });
            let Some(last) = last.last() else { return Vec::new() };
            let mine =
                |first, second| [first, second] == [last.start, last.end] || [first, second] == [last.end, last.start];
            held.constraints
                .iter()
                .filter_map(|c| {
                    if let ConstraintKind::Horizontal { first, second } = c.kind
                        && mine(first, second)
                    {
                        return Some(Lined::Level);
                    }
                    if let ConstraintKind::Vertical { first, second } = c.kind
                        && mine(first, second)
                    {
                        return Some(Lined::Upright);
                    }
                    if let ConstraintKind::Perpendicular { first, second } = c.kind
                        && (first == last || second == last)
                    {
                        return Some(Lined::Square);
                    }
                    None
                })
                .collect()
        })
        .expect("the program runs")
}

/// A SEGMENT DRAWN NEARLY LEVEL, UPRIGHT OR SQUARE TO THE ONE BEFORE IS TIED SO: the released line tool laid a level tie
/// for a segment whose rise was within 0.06 of its run (about 3.4 deg), an upright one alike, and a square to the
/// segment before for a cosine within 0.06 (`infer_on_segment`); the solve then set the segment so. Each row draws such
/// a segment 2.9 deg, 3.3 deg or 1.3 deg off, its clicks on nodes of the grid (the snap puts them there at this zoom,
/// 1 mm apart).
#[test]
fn a_segment_drawn_nearly_level_upright_or_square_is_tied_so() {
    let rows = [
        ("level", vec![Point2 { x: 62.0, y: 22.0 }, Point2 { x: 102.0, y: 24.0 }], Lined::Level),
        ("upright", vec![Point2 { x: 62.0, y: 22.0 }, Point2 { x: 64.0, y: 57.0 }], Lined::Upright),
        (
            "square to the one before",
            vec![Point2 { x: 64.0, y: 23.0 }, Point2 { x: 94.0, y: 43.0 }, Point2 { x: 73.0, y: 73.0 }],
            Lined::Square,
        ),
    ];
    let mut faults = Vec::new();
    for (name, clicks, want) in rows {
        let mut driver = start("line-lined-up");
        Fixture::LineInSketch.build(&mut driver).expect("a sketch");
        super::chain(&mut driver, &clicks);
        let found = lined(&mut driver);
        let ends = super::line_ends(&mut driver);
        driver.quit();
        if !found.contains(&want) {
            faults.push(format!("{name}: the last segment holds {found:?}, wanted {want:?}; lines {ends:?}"));
        }
    }
    assert!(faults.is_empty(), "segments drawn nearly lined up:\n{}", faults.join("\n"));
}

/// A CHAIN GOING ON AFTER ITS OWN STEPS IS NOT TOLD ITS PICKS ARE GONE: every node of a chain of lines lays a step, and
/// the head moving lets go of the picks of the tool in hand whose things are gone ("What was picked is gone from the
/// document"). A chain of three lines clicked on the sheet says no such words, and its lines stand.
#[test]
fn a_chain_going_on_after_its_own_steps_is_not_told_its_picks_are_gone() {
    let mut driver = start("line-chain-not-gone");
    Fixture::LineInSketch.build(&mut driver).expect("a sketch");
    let before = lines(&mut driver).len();
    let told = driver.harness().told_count();
    let gone = driver.harness().say(
        &qymcad_phrase::Phrase::new(qymcad_phrase::key!("cmd-picks-gone"))
            .with("ask", qymcad_phrase::Arg::Text(String::new())),
    );
    let tool = driver.tool("sketch", code!("line")).expect("the line tool");
    driver.take(&tool).expect("taken");
    for at in [
        Point2 { x: 60.0, y: 0.0 },
        Point2 { x: 90.0, y: 10.0 },
        Point2 { x: 90.0, y: 40.0 },
        Point2 { x: 60.0, y: 40.0 },
    ] {
        driver.click_aim(&Aim::Sheet(at)).expect("a node of the chain");
    }
    let said: Vec<String> = driver.harness().words_since(told);
    driver.put_down().expect("put down");
    let drawn = lines(&mut driver).len() - before;
    driver.quit();
    let prefix = gone.trim_end();
    assert!(drawn == 3 && !said.iter().any(|words| words.starts_with(prefix)), "{drawn} lines drawn, told {said:?}");
}

/// THE LINE TOOL DRAWS A CHAIN OR ONE SEGMENT AT A TIME, by the way chosen on its bar: "Chain", as the released line
/// went on from point to point until Esc, lays a segment at each click from the end of the last one with no box
/// between them; "Segment" opens the length of the segment laid in the box at the geometry. Reported behaviour: the
/// line laid one segment, its box came up, and the next click only closed the box.
#[test]
fn the_line_tool_draws_a_chain_or_one_segment_at_a_time_by_the_way_chosen() {
    use qymcad_tool::{ChoiceKey, ModeIs, ModeKey};
    let mut faults = Vec::new();
    for way in [code!("chain"), code!("segment")] {
        let mut driver = start("line-ways");
        Fixture::LineInSketch.build(&mut driver).expect("a sketch");
        let before = lines(&mut driver).len();
        let tool = driver.tool("sketch", code!("line")).expect("the line tool");
        driver.take(&tool).expect("taken");
        let chain = way == code!("chain");
        driver.set_mode(&ModeIs { group: ModeKey::of(code!("way")), choice: ChoiceKey::of(way) }).expect("the way");
        // a chain of three clicks, one segment of two
        let nodes = [Point2 { x: 60.0, y: 0.0 }, Point2 { x: 90.0, y: 0.0 }, Point2 { x: 90.0, y: 30.0 }];
        for at in nodes.into_iter().take(if chain { 3 } else { 2 }) {
            driver.click_aim(&Aim::Sheet(at)).expect("a node");
            driver.settle().expect("settled");
        }
        let length = driver.say(qymcad_phrase::key!("sk-length"));
        let boxed = driver.field_at_geometry(&length).is_some();
        driver.put_down().expect("put down");
        let drawn: Vec<_> = lines(&mut driver).into_iter().skip(before).collect();
        driver.quit();
        match (chain, drawn.as_slice()) {
            (true, [first, second]) if second.start == first.end && !boxed => {}
            (false, [_one]) if boxed => {}
            (_, other) => faults.push(format!("chain {chain}: drawn {other:?}, the box of the length shown {boxed}")),
        }
    }
    assert!(faults.is_empty(), "the ways of the line:\n{}", faults.join("\n"));
}
