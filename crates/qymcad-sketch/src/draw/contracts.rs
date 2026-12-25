//! The contracts of the drawing tools: the fixture each starts from, where it clicks, the typical values, the values
//! typed in the box of the shape the ordinary clicks laid, the texts of the text tool, the switches of the bar, the
//! clicks refused, and what an Apply leaves in the sketch. The one job owned here: what the spec of a tool cannot say
//! about it; the points to check are generated from the spec and the contract together.
//!
//! Every contract starts in the fixture `rectangle-in-sketch`: an open sketch on the XY plane holding one rectangle of
//! 40 x 30 mm drawn by its corners from the origin - four sides, four corners and its centre point. The clicks of a
//! new shape land on empty sheet to the right of it, so what an Apply adds is counted on top of the fixture.
//!
//! The counts are those the operation lays for each shape: a size typed in the box is kept as a dimension or a value
//! and adds no point or curve, a polygon given five sides lays five corners and five sides on its circle, the
//! construction and no-ties switches change what is drawn and tied, not how much.

use qymcad_math::Point2;
use qymcad_phrase::{Key, MessageKey, key};
use qymcad_tool::{
    Aim, ChoiceKey, ContractPoint, FieldCase, FieldKey, FixtureCase, FixtureRef, Lit, ModeCase, ModeIs, ModeKey,
    ModeOutcome, Outcome, RefusalKind, SequenceCase, SequenceOutcome, Skip, SkipWhy, SlotHeld, SlotKey, SwitchCase,
    SwitchIs, SwitchKey, ToolContract, ToolId, WordsCase, WordsOutcome, WrongAim,
};

use super::frame::{named, tool_id};
use crate::common::{BUDGET, Counted, fixture, missed_at};
use crate::names::SketchTool;
use qymcad_tool::kit::KitFault;

/// The points of the fixture: four corners and the centre of the rectangle.
const FIXTURE_POINTS: u32 = 5;

/// The lines of the fixture: the four sides of the rectangle.
const FIXTURE_LINES: u32 = 4;

/// The sketch after an Apply that added `added` to the fixture.
fn after(added: Counted) -> Outcome {
    Counted { points: FIXTURE_POINTS + added.points, lines: FIXTURE_LINES + added.lines, ..added }.outcome()
}

/// The contract of a tool, as the rows of its table give it.
struct Row {
    /// The tool.
    tool: SketchTool,
    /// The ordinary clicks.
    picks: Vec<Aim>,
    /// The clicks refused.
    wrong: Vec<WrongAim>,
    /// The typical values.
    typical: Vec<FieldCase>,
    /// The values typed in the box of the shape the ordinary clicks laid, reopened.
    reopened: Vec<FieldCase>,
    /// The texts of a field of words.
    words: Vec<WordsCase>,
    /// The modes and what they make.
    modes: Vec<ModeCase>,
    /// What the ordinary clicks and values make.
    result: Outcome,
    /// The name of the undo step the operation gives an Apply, for a tool that changes the sketch.
    undo: Option<Key>,
    /// The points that do not apply.
    skips: Vec<Skip>,
    /// Other documents the tool draws on.
    fixtures: Vec<FixtureCase>,
    /// Runs of clicks and what they leave.
    sequences: Vec<SequenceCase>,
}

/// The skip of a tool whose box is hidden on a fresh take: the typical values of its fields are the values typed on
/// the shape reopened.
fn box_hidden() -> Vec<Skip> {
    vec![Skip { point: ContractPoint::ValidValues, why: SkipWhy::HiddenByDefault }]
}

impl Row {
    /// The contract, with the two switches of the bar each set on and what they make.
    fn contract(self, fixture: &FixtureRef) -> Result<ToolContract, KitFault> {
        let tool: ToolId = tool_id(self.tool)?;
        let switches = switch_cases(self.tool, &self.result)?;
        let mut skips = self.skips;
        // A shape is drawn wherever the sheet is clicked, on a dimension, a badge or a text too, as the released
        // drawing tools took every click (`sketch_tool_click` reads no label under the click): no click is wrong.
        if self.wrong.is_empty() {
            skips.push(Skip { point: ContractPoint::WrongPicks, why: SkipWhy::TakesEveryClick });
        }
        Ok(ToolContract {
            taken: qymcad_tool::TakenBy::Command,
            fixtures: self.fixtures,
            items: Vec::new(),
            sequences: self.sequences,
            reopened: self.reopened,
            switches,
            tool,
            fixture: fixture.clone(),
            picks: self.picks,
            wrong: self.wrong,
            typical: self.typical,
            words: self.words,
            modes: self.modes,
            result: self.result,
            node: None,
            undo: self.undo.map(MessageKey::Builtin),
            undo_steps: u32::from(self.undo.is_some()),
            kernel_refusal: None,
            upstream: None,
            dependency: None,
            contexts: Vec::new(),
            curves: Vec::new(),
            budget: BUDGET,
            skips,
        })
    }
}

/// What the construction and no-ties switches make, each set on: the same counts as the ordinary result, drawn as
/// a construction aid or tied to nothing. The construction tool has no bar switches.
fn switch_cases(tool: SketchTool, result: &Outcome) -> Result<Vec<SwitchCase>, KitFault> {
    if tool == SketchTool::Construction {
        return Ok(Vec::new());
    }
    let mut cases: Vec<SwitchCase> = ["construction", "no-ties"]
        .into_iter()
        .map(|code| {
            Ok(SwitchCase {
                mode: None,
                switch: SwitchIs { key: named(code, SwitchKey::new)?, is: Lit::On },
                outcome: ModeOutcome::Builds(result.clone()),
            })
        })
        .collect::<Result<_, KitFault>>()?;
    // a text laid as a note: one note, no letters
    if tool == SketchTool::Text {
        cases.push(SwitchCase {
            mode: None,
            switch: SwitchIs { key: named("note", SwitchKey::new)?, is: Lit::On },
            outcome: ModeOutcome::Builds(after(Counted { notes: 1, ..Counted::default() })),
        });
    }
    Ok(cases)
}

/// The codes of a mode and of the choice it is set to.
#[derive(Clone, Copy)]
struct ModeCodes {
    group: &'static str,
    choice: &'static str,
}

/// A mode set to a choice, by their codes.
fn mode(codes: ModeCodes) -> Result<ModeIs, KitFault> {
    Ok(ModeIs { group: named(codes.group, ModeKey::new)?, choice: named(codes.choice, ChoiceKey::new)? })
}

/// A value of a field and what it makes.
fn typical(field: &'static str, value: f64, outcome: &Outcome) -> Result<FieldCase, KitFault> {
    Ok(FieldCase { field: named(field, FieldKey::new)?, typical: value, outcome: outcome.clone() })
}

/// A text of the field of words and what becomes of it.
fn text_of(text: &str, outcome: WordsOutcome) -> Result<WordsCase, KitFault> {
    Ok(WordsCase { field: named("words", FieldKey::new)?, text: text.to_owned(), outcome })
}

/// The fixture of a line across a circle: a circle of radius 10 about the origin and a line from (-20, 0) to (20, 0)
/// across it - the two ends of the line and the circle's centre, one line, one circle.
const LINE_THROUGH_CIRCLE: &str = "line-through-circle";

/// The sketch of `line-through-circle` after an Apply that added `added` to it.
fn across(added: Counted) -> Outcome {
    Counted { points: 3 + added.points, lines: 1 + added.lines, circles: 1 + added.circles, ..added }.outcome()
}

/// What a run of clicks lays, applied.
fn builds(clicks: Vec<Aim>, outcome: Outcome) -> SequenceCase {
    SequenceCase { fixture: None, mode: None, clicks, outcome: SequenceOutcome::Builds(outcome), switch: None }
}

/// A slot holding `count` values, by its code.
fn held(slot: &'static str, count: u32) -> Result<SlotHeld, KitFault> {
    Ok(SlotHeld { slot: named(slot, SlotKey::new)?, count })
}

/// The contracts of every tool of the group.
pub(super) fn contracts() -> Result<Vec<ToolContract>, KitFault> {
    let fixture = fixture("rectangle-in-sketch")?;
    let rows = vec![
        point(),
        line()?,
        rect()?,
        circle()?,
        arc()?,
        polygon()?,
        slot()?,
        ellipse()?,
        spline(),
        text()?,
        construction(),
    ];
    rows.into_iter().map(|row| row.contract(&fixture)).collect()
}

fn point() -> Row {
    Row {
        tool: SketchTool::Point,
        picks: vec![Aim::Sheet(Point2 { x: 60.0, y: 10.0 })],
        wrong: Vec::new(),
        typical: Vec::new(),
        reopened: Vec::new(),
        words: Vec::new(),
        modes: Vec::new(),
        result: after(Counted { points: 1, ..Counted::default() }),
        undo: Some(key!("sk-point")),
        skips: Vec::new(),
        // a point put on the circle of another sketch's drawing stands on it, tied to it: one point more
        fixtures: vec![point_on_circle()],
        sequences: Vec::new(),
    }
}

fn line() -> Result<Row, KitFault> {
    let laid = after(Counted { points: 2, lines: 1, ..Counted::default() });
    Ok(Row {
        tool: SketchTool::Line,
        picks: vec![Aim::Sheet(Point2 { x: 60.0, y: 0.0 }), Aim::Sheet(Point2 { x: 90.0, y: 0.0 })],
        wrong: Vec::new(),
        typical: Vec::new(),
        // the segment of 30 mm given 50: a dimension along it, no point or curve more
        reopened: vec![typical("length", 50.0, &laid)?],
        words: Vec::new(),
        // a chain and one segment at a time lay the same segment of the two clicks
        modes: vec![
            ModeCase {
                mode: mode(ModeCodes { group: "way", choice: "chain" })?,
                outcome: ModeOutcome::Builds(laid.clone()),
            },
            ModeCase {
                mode: mode(ModeCodes { group: "way", choice: "segment" })?,
                outcome: ModeOutcome::Builds(laid.clone()),
            },
        ],
        result: laid,
        undo: Some(key!("sk-line")),
        skips: box_hidden(),
        fixtures: Vec::new(),
        sequences: vec![
            // a second click on the start of the segment lays nothing: the start is held, the end waits
            SequenceCase {
                fixture: None,
                mode: None,
                clicks: vec![Aim::Sheet(Point2 { x: 60.0, y: 0.0 }), Aim::Sheet(Point2 { x: 60.0, y: 0.0 })],
                outcome: SequenceOutcome::Holds(vec![held("from", 1)?]),
                switch: None,
            },
            // three clicks lay a chain of two segments joined at the middle click
            builds(
                vec![
                    Aim::Sheet(Point2 { x: 60.0, y: 0.0 }),
                    Aim::Sheet(Point2 { x: 90.0, y: 0.0 }),
                    Aim::Sheet(Point2 { x: 90.0, y: 20.0 }),
                ],
                after(Counted { points: 3, lines: 2, ..Counted::default() }),
            ),
        ],
    })
}

fn rect() -> Result<Row, KitFault> {
    let laid = after(Counted { points: 5, lines: 4, ..Counted::default() });
    // drawn from its centre, a rectangle lays its two construction diagonals too
    let centred = after(Counted { points: 5, lines: 6, ..Counted::default() });
    Ok(Row {
        tool: SketchTool::Rect,
        picks: vec![Aim::Sheet(Point2 { x: 60.0, y: 0.0 }), Aim::Sheet(Point2 { x: 100.0, y: 20.0 })],
        wrong: Vec::new(),
        typical: Vec::new(),
        reopened: vec![typical("width", 50.0, &laid)?, typical("height", 25.0, &laid)?],
        words: Vec::new(),
        modes: vec![
            ModeCase {
                mode: mode(ModeCodes { group: "mode", choice: "centre" })?,
                outcome: ModeOutcome::Builds(centred),
            },
            // by three points the two clicks lay one side and the rectangle waits for its third: Enter asks for it
            ModeCase {
                mode: mode(ModeCodes { group: "mode", choice: "three-points" })?,
                outcome: ModeOutcome::Refuses(RefusalKind::Said(MessageKey::Builtin(key!("tb-rect-hint")))),
            },
        ],
        result: laid,
        undo: Some(key!("sk-rect")),
        skips: box_hidden(),
        fixtures: Vec::new(),
        sequences: Vec::new(),
    })
}

fn circle() -> Result<Row, KitFault> {
    let laid = after(Counted { points: 1, circles: 1, ..Counted::default() });
    let touching_first = RefusalKind::Said(MessageKey::Builtin(key!("sk-tangent-pick-base")));
    Ok(Row {
        tool: SketchTool::Circle,
        picks: vec![Aim::Sheet(Point2 { x: 70.0, y: 10.0 }), Aim::Sheet(Point2 { x: 80.0, y: 10.0 })],
        wrong: Vec::new(),
        typical: Vec::new(),
        // the circle of radius 10 given a diameter of 30: a diameter dimension, no point or curve more
        reopened: vec![typical("diameter", 30.0, &laid)?],
        words: Vec::new(),
        modes: vec![
            ModeCase {
                mode: mode(ModeCodes { group: "mode", choice: "two-points" })?,
                outcome: ModeOutcome::Builds(laid.clone()),
            },
            ModeCase {
                mode: mode(ModeCodes { group: "mode", choice: "touching" })?,
                outcome: ModeOutcome::Refuses(touching_first),
            },
            // through three points the two clicks wait for the third: Enter asks for it
            ModeCase {
                mode: mode(ModeCodes { group: "mode", choice: "three-points" })?,
                outcome: ModeOutcome::Refuses(RefusalKind::Said(MessageKey::Builtin(key!("tb-circle-hint")))),
            },
            // the sign of the size in the box: the circle the same, its size shown as a radius
            ModeCase {
                mode: mode(ModeCodes { group: "sign", choice: "by-radius" })?,
                outcome: ModeOutcome::Builds(laid.clone()),
            },
        ],
        result: laid,
        undo: Some(key!("sk-circle")),
        skips: box_hidden(),
        // a circle drawn about the centre of the circle of `line-through-circle` owns a centre of its own, held on that
        // point: one circle and one point more
        fixtures: vec![
            FixtureCase {
                fixture: fixture(LINE_THROUGH_CIRCLE)?,
                picks: vec![Aim::Sheet(Point2 { x: 0.0, y: 0.0 }), Aim::Sheet(Point2 { x: 0.0, y: 5.0 })],
                outcome: ModeOutcome::Builds(across(Counted { points: 1, circles: 1, ..Counted::default() })),
                mode: None,
                setup: qymcad_tool::FixtureSetup::default(),
            },
            // touching the line and the circle there, its place not clicked yet: Enter asks for the place, and the radius
            // is typed
            FixtureCase {
                fixture: fixture(LINE_THROUGH_CIRCLE)?,
                picks: vec![Aim::OnCurve(Point2 { x: 15.0, y: 0.0 }), Aim::OnCurve(Point2 { x: 0.0, y: 10.0 })],
                outcome: ModeOutcome::Refuses(RefusalKind::Said(MessageKey::Builtin(key!("sk-tangent-place")))),
                mode: Some(mode(ModeCodes { group: "mode", choice: "touching" })?),
                setup: qymcad_tool::FixtureSetup {
                    sweeps: vec![named("touching-radius", FieldKey::new)?],
                    ..qymcad_tool::FixtureSetup::default()
                },
            },
        ],
        sequences: Vec::new(),
    })
}

fn arc() -> Result<Row, KitFault> {
    let laid = after(Counted { points: 3, arcs: 1, ..Counted::default() });
    let from_end = RefusalKind::Said(MessageKey::Builtin(key!("sk-tangent-arc-hint")));
    Ok(Row {
        tool: SketchTool::Arc,
        picks: vec![
            Aim::Sheet(Point2 { x: 70.0, y: 0.0 }),
            Aim::Sheet(Point2 { x: 80.0, y: 0.0 }),
            Aim::Sheet(Point2 { x: 70.0, y: 10.0 }),
        ],
        wrong: Vec::new(),
        typical: Vec::new(),
        // the arc of radius 10 given a radius of 8: a radius dimension
        reopened: vec![typical("radius", 8.0, &laid)?],
        words: Vec::new(),
        modes: vec![
            ModeCase {
                mode: mode(ModeCodes { group: "mode", choice: "tangent" })?,
                outcome: ModeOutcome::Refuses(from_end),
            },
            // through the three clicks: an arc through them, its centre and its two ends
            ModeCase {
                mode: mode(ModeCodes { group: "mode", choice: "three-points" })?,
                outcome: ModeOutcome::Builds(laid.clone()),
            },
            // the sign of the size in the box: the arc the same, its size shown as a diameter
            ModeCase {
                mode: mode(ModeCodes { group: "sign", choice: "by-diameter" })?,
                outcome: ModeOutcome::Builds(laid.clone()),
            },
        ],
        result: laid,
        undo: Some(key!("sk-arc")),
        skips: box_hidden(),
        fixtures: Vec::new(),
        sequences: Vec::new(),
    })
}

fn polygon() -> Result<Row, KitFault> {
    // a hexagon: six corners and the centre, six sides and the construction circle they stand on
    let laid = after(Counted { points: 7, lines: 6, circles: 1, ..Counted::default() });
    // given five sides: five corners and the centre, five sides on the same circle
    let pentagon = after(Counted { points: 6, lines: 5, circles: 1, ..Counted::default() });
    Ok(Row {
        tool: SketchTool::Polygon,
        picks: vec![Aim::Sheet(Point2 { x: 80.0, y: 10.0 }), Aim::Sheet(Point2 { x: 90.0, y: 10.0 })],
        wrong: Vec::new(),
        typical: vec![typical("sides", 6.0, &laid)?],
        reopened: vec![
            typical("count", 5.0, &pentagon)?,
            typical("radius", 12.0, &laid)?,
            typical("turn", 15.0, &laid)?,
        ],
        words: Vec::new(),
        modes: vec![
            ModeCase {
                mode: mode(ModeCodes { group: "fit", choice: "circumscribed" })?,
                outcome: ModeOutcome::Builds(laid.clone()),
            },
            ModeCase {
                mode: mode(ModeCodes { group: "fit", choice: "edge" })?,
                outcome: ModeOutcome::Builds(laid.clone()),
            },
            // the sign of the size in the box: the polygon the same, its size shown as a diameter
            ModeCase {
                mode: mode(ModeCodes { group: "sign", choice: "by-diameter" })?,
                outcome: ModeOutcome::Builds(laid.clone()),
            },
        ],
        result: laid,
        undo: Some(key!("sk-polygon")),
        skips: box_hidden(),
        fixtures: Vec::new(),
        sequences: Vec::new(),
    })
}

fn slot() -> Result<Row, KitFault> {
    // two sides and two end arcs: the two centres and the four ends of the sides
    let laid = after(Counted { points: 6, lines: 2, arcs: 2, ..Counted::default() });
    Ok(Row {
        tool: SketchTool::Slot,
        picks: vec![
            Aim::Sheet(Point2 { x: 60.0, y: 10.0 }),
            Aim::Sheet(Point2 { x: 90.0, y: 10.0 }),
            Aim::Sheet(Point2 { x: 75.0, y: 15.0 }),
        ],
        wrong: Vec::new(),
        // the third click gives the width 10: a width typed is another, so the box has something to try
        typical: vec![typical("width", 8.0, &laid)?],
        reopened: vec![typical("length", 40.0, &laid)?, typical("width", 8.0, &laid)?],
        words: Vec::new(),
        modes: Vec::new(),
        result: laid,
        undo: Some(key!("sk-slot")),
        skips: box_hidden(),
        fixtures: Vec::new(),
        sequences: Vec::new(),
    })
}

fn ellipse() -> Result<Row, KitFault> {
    let laid = after(Counted { points: 3, ellipses: 1, ..Counted::default() });
    Ok(Row {
        tool: SketchTool::Ellipse,
        picks: vec![
            Aim::Sheet(Point2 { x: 80.0, y: 10.0 }),
            Aim::Sheet(Point2 { x: 95.0, y: 10.0 }),
            Aim::Sheet(Point2 { x: 80.0, y: 15.0 }),
        ],
        wrong: Vec::new(),
        typical: Vec::new(),
        reopened: vec![typical("width", 40.0, &laid)?, typical("height", 12.0, &laid)?, typical("turn", 30.0, &laid)?],
        words: Vec::new(),
        modes: Vec::new(),
        result: laid,
        undo: Some(key!("sk-ellipse")),
        skips: box_hidden(),
        fixtures: Vec::new(),
        sequences: Vec::new(),
    })
}

fn spline() -> Row {
    Row {
        tool: SketchTool::Spline,
        picks: vec![
            Aim::Sheet(Point2 { x: 60.0, y: 0.0 }),
            Aim::Sheet(Point2 { x: 70.0, y: 10.0 }),
            Aim::Sheet(Point2 { x: 80.0, y: 0.0 }),
        ],
        wrong: Vec::new(),
        typical: Vec::new(),
        reopened: Vec::new(),
        words: Vec::new(),
        modes: Vec::new(),
        result: after(Counted { points: 3, splines: 1, ..Counted::default() }),
        undo: Some(key!("sk-spline")),
        skips: Vec::new(),
        fixtures: Vec::new(),
        // a click back on the first of three nodes closes the spline and lays it, with no double click
        sequences: vec![builds(
            vec![
                Aim::Sheet(Point2 { x: 60.0, y: 0.0 }),
                Aim::Sheet(Point2 { x: 70.0, y: 10.0 }),
                Aim::Sheet(Point2 { x: 80.0, y: 0.0 }),
                Aim::Sheet(Point2 { x: 60.0, y: 0.0 }),
            ],
            after(Counted { points: 3, splines: 1, ..Counted::default() }),
        )],
    }
}

fn text() -> Result<Row, KitFault> {
    // a text lays its outlines and no point or curve of its own
    let laid = after(Counted::default());
    let needs_words = || WordsOutcome::Refused(RefusalKind::Said(MessageKey::Builtin(key!("sk-text-needs-string"))));
    let no_letters = WordsOutcome::Refused(RefusalKind::Said(MessageKey::Builtin(key!("sk-text-no-letters"))));
    Ok(Row {
        tool: SketchTool::Text,
        picks: vec![Aim::Sheet(Point2 { x: 60.0, y: 0.0 })],
        // the words typed first, a text is placed wherever the sheet is clicked; the released one refused only a click
        // on a text already there, which the fixture holds none of
        wrong: Vec::new(),
        typical: vec![typical("height", 10.0, &laid)?],
        reopened: vec![typical("height", 5.0, &laid)?],
        words: vec![
            // an ordinary string, another alphabet, and a long one
            text_of("CAD", WordsOutcome::Takes(laid.clone()))?,
            text_of("\u{41f}\u{440}\u{438}\u{432}\u{435}\u{442}", WordsOutcome::Takes(laid.clone()))?,
            text_of("a line of text long enough to be a caption", WordsOutcome::Takes(laid.clone()))?,
            // empty, spaces alone, and letters the face has no glyphs for: a box on the sheet is not a word
            text_of("", needs_words())?,
            text_of("   ", needs_words())?,
            text_of("\u{4e2d}\u{6587}", no_letters)?,
            // a face named that is no family of the machine and no font file is refused, read as a file that is not
            // there
            WordsCase {
                field: named("font", FieldKey::new)?,
                text: "no face of this name".to_owned(),
                outcome: WordsOutcome::Refused(RefusalKind::Said(MessageKey::Builtin(key!("font-unreadable")))),
            },
        ],
        modes: Vec::new(),
        result: laid,
        undo: Some(key!("sk-text")),
        skips: Vec::new(),
        fixtures: Vec::new(),
        sequences: Vec::new(),
    })
}

/// A point put on the circle of `line-through-circle`, at its top.
fn point_on_circle() -> FixtureCase {
    FixtureCase {
        fixture: FixtureRef::Builtin(qymcad_tool::FixtureCode::of(qymcad_tool::code!("line-through-circle"))),
        picks: vec![Aim::Sheet(Point2 { x: 0.0, y: 10.0 })],
        outcome: ModeOutcome::Builds(across(Counted { points: 1, ..Counted::default() })),
        mode: None,
        setup: qymcad_tool::FixtureSetup::default(),
    }
}

fn construction() -> Row {
    Row {
        tool: SketchTool::Construction,
        // the bottom side of the fixture's rectangle
        picks: vec![Aim::Sheet(Point2 { x: 20.0, y: 0.0 })],
        wrong: vec![missed_at(Point2 { x: 60.0, y: 30.0 })],
        typical: Vec::new(),
        reopened: Vec::new(),
        words: Vec::new(),
        modes: Vec::new(),
        result: after(Counted::default()),
        undo: Some(key!("tool-construction")),
        skips: Vec::new(),
        fixtures: Vec::new(),
        sequences: Vec::new(),
    }
}
