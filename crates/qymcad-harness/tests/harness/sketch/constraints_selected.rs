//! EVERY CONSTRAINT ON WHAT WAS SELECTED BEFORE ITS BUTTON: a sketch holding two points, two lines, two circles (the
//! first sized by a dimension) and two arcs, and every constraint of the bar pressed over every set of them a person
//! selects, by clicks or by a box drawn round a pair (which takes their points and the dimension with them) - a set
//! the constraint ties is tied at once (one undo step, nothing left in hand; a thing held is held by each of its
//! points), any other is never met by silence: it is tied as the sketcher ties it, refused in words, or the tool waits
//! holding what it took for the rest.
//!
//! Reported behaviour: two circles, one of them sized, selected by a box and Equal pressed on the bar did nothing;
//! Equal taken first and the circles clicked one by one made them equal.

use qymcad_harness::{Button, DragPath, Driver, Fixture};
use qymcad_math::Point2;
use qymcad_tool::{Aim, ChoiceKey, Code, Lit, ModeIs, ModeKey, SwitchIs, SwitchKey, code};

use crate::start;

/// One of the things of the sketch, by where a person clicks it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Thing {
    /// The point at (40, 10).
    P1,
    /// The point at (55, 20).
    P2,
    /// The line of the fixture from (-20, 0) to (20, 0).
    L1,
    /// The line from (-20, 20) to (20, 30).
    L2,
    /// The circle about (-50, 40) of radius 10.
    C1,
    /// The circle about (-10, 60) of radius 6.
    C2,
    /// The arc from (30, 40) to (50, 40) through (40, 46).
    A1,
    /// The arc from (30, 70) to (50, 72) through (40, 78).
    A2,
}

impl Thing {
    /// Where a click picks it: the point itself, the middle of a line, the top of a circle, the point an arc was laid
    /// through.
    fn at(self) -> Aim {
        let at = match self {
            Thing::P1 => Point2 { x: 40.0, y: 10.0 },
            Thing::P2 => Point2 { x: 55.0, y: 20.0 },
            Thing::L1 => Point2 { x: 10.0, y: 0.0 },
            Thing::L2 => Point2 { x: 0.0, y: 25.0 },
            Thing::C1 => Point2 { x: -50.0, y: 50.0 },
            Thing::C2 => Point2 { x: -10.0, y: 66.0 },
            Thing::A1 => Point2 { x: 40.0, y: 46.0 },
            Thing::A2 => Point2 { x: 40.0, y: 78.0 },
        };
        Aim::Sheet(at)
    }
}

/// Every set a person selects before a constraint: each kind alone, each pair of kinds, and the two points with a line
/// a symmetry ties.
const SETS: [&[Thing]; 15] = [
    &[Thing::P1],
    &[Thing::L2],
    &[Thing::C1],
    &[Thing::A1],
    &[Thing::P1, Thing::P2],
    &[Thing::P1, Thing::L2],
    &[Thing::P1, Thing::C1],
    &[Thing::P1, Thing::A1],
    &[Thing::L1, Thing::L2],
    &[Thing::L2, Thing::C1],
    &[Thing::L2, Thing::A1],
    &[Thing::C1, Thing::C2],
    &[Thing::C1, Thing::A1],
    &[Thing::A1, Thing::A2],
    &[Thing::P1, Thing::P2, Thing::L2],
];

/// A constraint of the bar and the sets it ties, as a person expects of any sketcher: a point onto a point or a curve,
/// two lines on one line, round curves about one centre, sizes alike, a thing held, a line or two points level or
/// upright, a point at the middle of a line or an arc, two lines parallel or square, two points mirrored about a line,
/// a line or a round curve touching a round curve.
struct Ties {
    command: Code,
    sets: &'static [&'static [Thing]],
}

/// THE CONSTRAINTS OF THE BAR, each with the sets it ties.
fn ties() -> [Ties; 12] {
    use Thing::{A1, A2, C1, C2, L1, L2, P1, P2};
    [
        Ties { command: code!("con-coincident"), sets: &[&[P1, P2], &[P1, L2], &[P1, C1], &[P1, A1]] },
        Ties { command: code!("con-collinear"), sets: &[&[L1, L2]] },
        Ties { command: code!("con-concentric"), sets: &[&[C1, C2], &[C1, A1], &[A1, A2]] },
        Ties { command: code!("con-equal"), sets: &[&[L1, L2], &[C1, C2], &[C1, A1], &[A1, A2]] },
        Ties { command: code!("con-fix"), sets: &SETS },
        Ties { command: code!("con-horizontal"), sets: &[&[L2], &[P1, P2]] },
        Ties { command: code!("con-vertical"), sets: &[&[L2], &[P1, P2]] },
        Ties { command: code!("con-midpoint"), sets: &[&[P1, L2], &[P1, A1]] },
        Ties { command: code!("con-parallel"), sets: &[&[L1, L2]] },
        Ties { command: code!("con-perpendicular"), sets: &[&[L1, L2]] },
        Ties { command: code!("con-symmetric"), sets: &[&[P1, P2, L2]] },
        Ties { command: code!("con-tangent"), sets: &[&[L2, C1], &[L2, A1], &[C1, C2], &[C1, A1], &[A1, A2]] },
    ]
}

/// The sketch of every kind: the fixture's line, and the rest laid by their tools with no ties, so nothing is tied
/// before a constraint is pressed.
fn every_kind(driver: &mut Driver) {
    Fixture::LineInSketch.build(driver).expect("a sketch");
    let exact = SwitchIs { key: SwitchKey::of(code!("no-ties")), is: Lit::On };
    let lay = |driver: &mut Driver, tool: Code, mode: Option<&str>, clicks: &[Point2]| {
        let taken = driver.tool("sketch", tool).expect("a drawing tool");
        driver.take(&taken).expect("taken");
        driver.set_switch(&exact).expect("no ties");
        if let Some(choice) = mode {
            let way = ModeIs { group: ModeKey::of(code!("mode")), choice: ChoiceKey::new(choice).expect("a choice") };
            driver.set_mode(&way).expect("the way");
        }
        for at in clicks {
            driver.click_aim(&Aim::Sheet(*at)).expect("a click");
        }
        driver.put_down().expect("put down");
    };
    let p = |x: f64, y: f64| Point2 { x, y };
    lay(driver, code!("point"), None, &[p(40.0, 10.0), p(55.0, 20.0)]);
    lay(driver, code!("line"), None, &[p(-20.0, 20.0), p(20.0, 30.0)]);
    // each circle by a tool of its own: the circle tool keeps the radius of the circle before for the next; the first
    // sized by its dimension, as a person types it
    super::level::sized_circle(driver, p(-50.0, 40.0), 20.0);
    lay(driver, code!("circle"), None, &[p(-10.0, 60.0), p(-4.0, 60.0)]);
    let arcs = [p(30.0, 40.0), p(50.0, 40.0), p(40.0, 46.0), p(30.0, 70.0), p(50.0, 72.0), p(40.0, 78.0)];
    lay(driver, code!("arc"), Some("three-points"), &arcs);
}

/// A box drawn on the sheet from the corner `from` to the corner `to` round a pair: drawn from left to right it takes
/// what stands wholly inside, from right to left whatever it touches.
struct Framed {
    from: Point2,
    to: Point2,
    pair: &'static [Thing],
}

/// THE PAIRS A BOX TAKES: the two circles with their centres and the dimension of the first, the two lines with their
/// ends, the two arcs with their ends, each drawn from left to right; and the two circles by a box drawn from right to
/// left over the origin of the sketch, which takes both lines it crosses too - two circles and two lines, which no
/// constraint of a pair ties and which is refused in words.
const FRAMED: [Framed; 4] = [
    Framed { from: Point2 { x: -64.0, y: 26.0 }, to: Point2 { x: -2.0, y: 70.0 }, pair: &[Thing::C1, Thing::C2] },
    Framed { from: Point2 { x: -24.0, y: -4.0 }, to: Point2 { x: 24.0, y: 34.0 }, pair: &[Thing::L1, Thing::L2] },
    Framed { from: Point2 { x: 27.0, y: 37.0 }, to: Point2 { x: 53.0, y: 81.0 }, pair: &[Thing::A1, Thing::A2] },
    Framed {
        from: Point2 { x: 4.0, y: 70.0 },
        to: Point2 { x: -64.0, y: -4.0 },
        pair: &[Thing::C1, Thing::C2, Thing::L1, Thing::L2],
    },
];

/// How a set is selected before the button.
enum Picked<'a> {
    /// Clicked one by one, the rest with Shift.
    Clicked(&'a [Thing]),
    /// A box drawn round it.
    Boxed(&'a Framed),
}

impl Picked<'_> {
    /// The things selected.
    fn set(&self) -> &[Thing] {
        match self {
            Picked::Clicked(set) => set,
            Picked::Boxed(framed) => framed.pair,
        }
    }
}

/// How a constraint pressed over a set came out.
#[derive(Debug, PartialEq, Eq)]
enum Came {
    /// One undo step, nothing in hand: constraints laid, or points made one (two circles made coincident share their
    /// centre).
    Tied,
    /// Refused in words, nothing changed.
    Refused,
    /// The tool in hand holding what it took, waiting for the rest.
    Waiting,
    /// Anything else: nothing said and nothing done, or more than one step, or a step with the tool still in hand.
    Other { added: Added, taken: usize, hand: Hand, told: Told },
}

/// What a constraint pressed added: constraints and undo steps.
#[derive(Debug, PartialEq, Eq)]
struct Added {
    constraints: usize,
    steps: usize,
}

/// Whether a tool stands in hand after the button.
#[derive(Debug, PartialEq, Eq)]
enum Hand {
    /// A tool in hand.
    Held,
    /// Nothing in hand.
    Empty,
}

/// Whether a refusal was said after the button.
#[derive(Debug, PartialEq, Eq)]
enum Told {
    /// A refusal said.
    Refused,
    /// No refusal said.
    Silent,
}

/// `command` pressed over a set selected as `picked` says, and the sketch brought back as it was.
fn pressed(driver: &mut Driver, command: &Code, picked: &Picked<'_>) -> Came {
    match picked {
        Picked::Clicked(set) => {
            let aims: Vec<Aim> = set.iter().map(|thing| thing.at()).collect();
            driver.select(&aims).expect("the set selected");
        }
        Picked::Boxed(framed) => {
            driver.clear_selection().expect("nothing selected");
            let from = driver.sheet_on_screen(framed.from).ok().flatten().expect("on screen");
            let to = driver.sheet_on_screen(framed.to).ok().flatten().expect("on screen");
            driver.drag(&DragPath { from, to, button: Button::Primary, steps: None }).expect("the box");
        }
    }
    let before = super::level::held(driver);
    let said_before = driver.harness().told_count();
    driver.run_named("sketch", command.clone()).expect("the constraint");
    driver.settle().expect("settled");
    let hand = if driver.tool_in_hand().is_some() { Hand::Held } else { Hand::Empty };
    let taken = driver
        .harness()
        .held(|tool| tool.state.slots.values().map(|fill| fill.values().len()).sum::<usize>())
        .unwrap_or(0);
    let refused = driver.harness().told_since(said_before).iter().any(|told| told.tone == qymcad_phrase::Tone::Refusal);
    let told = if refused { Told::Refused } else { Told::Silent };
    driver.put_down().expect("put down");
    let after = super::level::held(driver);
    let added = Added {
        constraints: after.constraints.saturating_sub(before.constraints),
        steps: after.steps.saturating_sub(before.steps),
    };
    for _ in 0..added.steps {
        driver.undo().expect("undone");
    }
    driver.settle().expect("settled");
    if added.steps == 1 && hand == Hand::Empty {
        Came::Tied
    } else if added.steps == 0 && told == Told::Refused {
        Came::Refused
    } else if added.steps == 0 && hand == Hand::Held && taken > 0 {
        Came::Waiting
    } else {
        Came::Other { added, taken, hand, told }
    }
}

#[test]
fn every_constraint_pressed_over_what_was_selected_ties_it_or_says_why_not() {
    let mut faults = Vec::new();
    for Ties { command, sets } in ties() {
        let mut driver = start("constraints-selected");
        every_kind(&mut driver);
        let clicked = SETS.iter().map(|set| Picked::Clicked(set));
        let boxed = FRAMED.iter().map(Picked::Boxed);
        for picked in clicked.chain(boxed) {
            let set = picked.set();
            let came = pressed(&mut driver, &command, &picked);
            let ties = sets.contains(&set);
            let right =
                if ties { came == Came::Tied } else { matches!(came, Came::Tied | Came::Refused | Came::Waiting) };
            if !right {
                let how = if matches!(picked, Picked::Boxed(_)) { "boxed" } else { "clicked" };
                let should = if ties { "ties" } else { "does not tie" };
                faults.push(format!("{command} over {set:?} {how}: {came:?}, {should}"));
            }
        }
        driver.quit();
    }
    assert!(faults.is_empty(), "{} constraints over a selection went wrong:\n{}", faults.len(), faults.join("\n"));
}
