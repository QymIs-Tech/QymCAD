//! The sixteen ways controllers differ, switched one at a time in a built-in controller
//! file: each switch changes the written program as the switch says, and only by editing data - no code.
//!
//! Every row names a text of the built-in file and the text put in its place; the lines it expects must be absent
//! before the switch and present after it, so a row that the switch does not move fails.

#[expect(dead_code, reason = "each probe of the post takes what it needs of the shared reference part")]
mod common;

use common::{CatalogueNames, Operation, Swap, controller, source_of, swapped};
use qymcad_post::{Controller, Job, PostRefusal, ProgramInfo, ProgramUnits, emit};
use qymcad_toolpath::WorkOffset;

/// One switch of one field.
struct Row {
    /// The way controllers differ, numbered as the table of the schema of a controller file (or `distance`, `motion`).
    axis: &'static str,
    /// The built-in controller switched.
    controller: &'static str,
    /// The switch.
    swap: Swap,
    /// The program written.
    operation: Operation,
    /// Whole lines the switch must bring.
    brings: &'static [&'static str],
    /// Whole lines the switch must take away.
    takes: &'static [&'static str],
}

/// The text `controller` writes for `operation` named by `info`.
fn written(controller: &Controller, operation: Operation, info: &ProgramInfo) -> String {
    let names = CatalogueNames::english();
    let program = operation.program();
    let job = Job { program: &program, info, names: &names };
    emit(job, controller).expect("the program is written").text().to_owned()
}

/// The whole lines of a written program.
fn lines(text: &str) -> Vec<&str> {
    text.lines().collect()
}

const ROWS: &[Row] = &[
    Row {
        axis: "1 tape marks",
        controller: "grbl",
        swap: Swap { from: "tape: NoMarks", to: "tape: Percent" },
        operation: Operation::Contour,
        brings: &["%"],
        takes: &[],
    },
    Row {
        axis: "1 program number",
        controller: "grbl",
        swap: Swap { from: "number: NotWritten", to: "number: Word(letter: \"O\", digits: 5, max: 99999, name: Bare)" },
        operation: Operation::Contour,
        brings: &["O01001"],
        takes: &[],
    },
    Row {
        axis: "1 start block",
        controller: "grbl",
        swap: Swap {
            from: "start: [Comment(\"{program.name}\")]",
            to: "start: [Comment(\"{program.name} T{tool.number} S{spindle.rpm}\")]",
        },
        operation: Operation::Contour,
        brings: &["; Contour T1 S18000"],
        takes: &["; Contour"],
    },
    Row {
        axis: "7 tool change: the diameter of the tool",
        controller: "grbl",
        swap: Swap {
            from: "Comment(\"T{tool.number} {tool.name} - change by hand\")",
            to: "Comment(\"T{tool.number} {tool.name} D{tool.diameter} - change by hand\")",
        },
        operation: Operation::Contour,
        brings: &["; T1 Flat end mill D6 D6.000 - change by hand"],
        takes: &["; T1 Flat end mill D6 - change by hand"],
    },
    Row {
        axis: "1 program number in a block, where the controller writes no O-word",
        controller: "grbl",
        swap: Swap {
            from: "start: [Comment(\"{program.name}\")]",
            to: "start: [Comment(\"{program.name} {program.number}\")]",
        },
        operation: Operation::Contour,
        brings: &["; Contour 1001"],
        takes: &["; Contour"],
    },
    Row {
        axis: "5 a start block without the plane: the first arc names it",
        controller: "grbl",
        swap: Swap { from: "Code(\"{units} {distance} {plane} G94\")", to: "Code(\"{units} {distance} G94\")" },
        operation: Operation::Contour,
        brings: &["G21 G90 G94", "G17 G3 X18.000 Y15.000 I-2.000 J0.000 F1200"],
        takes: &["G21 G90 G17 G94"],
    },
    Row {
        axis: "2 line numbers",
        controller: "grbl",
        swap: Swap {
            from: "line_numbers: Off",
            to: "line_numbers: On(letter: \"N\", start: 5, step: 5, max: 99999, width: 4, past_max: Refuse)",
        },
        operation: Operation::Contour,
        brings: &["N0005 ; Contour", "N0010 G21 G90 G17 G94"],
        takes: &["G21 G90 G17 G94"],
    },
    Row {
        axis: "3 comment style and case",
        controller: "grbl",
        swap: Swap { from: "style: Semicolon, case: AsWritten", to: "style: Parens, case: Upper" },
        operation: Operation::Contour,
        brings: &["(CONTOUR)", "(T1 FLAT END MILL D6 - CHANGE BY HAND)"],
        takes: &["; Contour"],
    },
    Row {
        axis: "3 comments left out",
        controller: "grbl",
        swap: Swap { from: "style: Semicolon", to: "style: Omitted" },
        operation: Operation::Contour,
        brings: &[],
        takes: &["; Contour", "; T1 Flat end mill D6 - change by hand"],
    },
    Row {
        axis: "4 units word",
        controller: "grbl",
        swap: Swap { from: "units: Words(metric: \"G21\", inch: \"G20\")", to: "units: Omitted" },
        operation: Operation::Contour,
        brings: &["G90 G17 G94"],
        takes: &["G21 G90 G17 G94"],
    },
    Row {
        axis: "5 arc centre absolute",
        controller: "grbl",
        swap: Swap { from: "centre: Incremental", to: "centre: Absolute" },
        operation: Operation::Contour,
        brings: &["G3 X18.000 Y15.000 I20.000 J15.000 F1200"],
        takes: &["G3 X18.000 Y15.000 I-2.000 J0.000 F1200"],
    },
    Row {
        axis: "5 arc by radius, cut under a quarter turn",
        controller: "grbl",
        swap: Swap { from: "centre: Incremental", to: "centre: Radius" },
        operation: Operation::Contour,
        brings: &["G3 X20.000 Y17.000 R2.000 F1200", "G3 X18.000 Y15.000 R2.000", "G2 X5.000 Y33.000 R8.000"],
        takes: &["G3 X18.000 Y15.000 I-2.000 J0.000 F1200"],
    },
    Row {
        axis: "5 widest arc of one block",
        controller: "grbl",
        swap: Swap { from: "max_sweep_deg: 360.0", to: "max_sweep_deg: 90.0" },
        operation: Operation::Contour,
        brings: &["G3 X20.000 Y17.000 I-2.000 J0.000 F1200", "G3 X18.000 Y15.000 I0.000 J-2.000"],
        takes: &["G3 X18.000 Y15.000 I-2.000 J0.000 F1200"],
    },
    Row {
        axis: "5 plane not taken, arcs as lines",
        controller: "grbl",
        swap: Swap {
            from: "planes: [Xy, Xz, Yz], max_sweep_deg: 360.0, fallback: Refuse",
            to: "planes: [Xz, Yz], max_sweep_deg: 360.0, fallback: Lines(sag_mm: 0.01)",
        },
        operation: Operation::Contour,
        brings: &["G1 X21.962 Y15.390 F1200"],
        takes: &["G3 X18.000 Y15.000 I-2.000 J0.000 F1200"],
    },
    Row {
        axis: "6 a cycle the controller runs",
        controller: "grbl",
        swap: Swap { from: "native: [],", to: "native: [(kind: Peck, code: \"G83\")]," },
        operation: Operation::Drill,
        brings: &["G98 G83 X10.000 Y10.000 Z-5.000 R1.000 Q3.000 F100", "X30.000", "G80"],
        takes: &["G0 Z-1.746"],
    },
    Row {
        axis: "6 every hole with its whole set of words",
        controller: "linuxcnc",
        swap: Swap { from: "points: WhenChanged", to: "points: Every" },
        operation: Operation::Drill,
        brings: &["X30 Y10 Z-5 R1 Q3 F100"],
        takes: &["X30"],
    },
    Row {
        axis: "6 a cycle spelt out where the controller does not run it",
        controller: "linuxcnc",
        swap: Swap { from: "(kind: Peck, code: \"G83\"),", to: "" },
        operation: Operation::Drill,
        brings: &["Z-1.746"],
        takes: &["G98 G83 X10 Y10 Z-5 R1 Q3 F100"],
    },
    Row {
        axis: "7 tool change block",
        controller: "grbl",
        swap: Swap {
            from: "tool_change: [Code(\"M5\"), Comment(\"T{tool.number} {tool.name} - change by hand\"), Code(\"M0\")]",
            to: "tool_change: [Code(\"T{tool.number} M6\")]",
        },
        operation: Operation::Contour,
        brings: &["T1 M6"],
        takes: &["M0"],
    },
    Row {
        axis: "7 first rapid after a change as written",
        controller: "grbl",
        swap: Swap { from: "first_move: ZThenXy", to: "first_move: AsWritten" },
        operation: Operation::Contour,
        brings: &["G0 X22.000 Y15.000 Z5.000"],
        takes: &["G0 X22.000 Y15.000"],
    },
    Row {
        axis: "7 first rapid after a change up first",
        controller: "haas-ngc",
        swap: Swap { from: "first_move: XyThenZ", to: "first_move: ZThenXy" },
        operation: Operation::Contour,
        brings: &["N80 G0 G43 Z5. H1", "N90 G0 X22. Y15."],
        takes: &["N80 G0 X22. Y15."],
    },
    Row {
        axis: "8 tool length with the first Z",
        controller: "grbl",
        swap: Swap { from: "length: ByBlocks", to: "length: WithFirstZ(code: \"G43\", letter: \"H\")" },
        operation: Operation::Contour,
        brings: &["G0 G43 Z5.000 H1"],
        takes: &[],
    },
    Row {
        axis: "9 spindle turn before speed",
        controller: "grbl",
        swap: Swap { from: "order: SpeedFirst", to: "order: TurnFirst" },
        operation: Operation::Contour,
        brings: &["M3 S18000"],
        takes: &["S18000 M3"],
    },
    Row {
        axis: "9 dwell in milliseconds",
        controller: "grbl",
        swap: Swap { from: "unit: Seconds", to: "unit: Milliseconds" },
        operation: Operation::Dwell,
        brings: &["G4 P500"],
        takes: &["G4 P0.5"],
    },
    Row {
        axis: "10 coolant word",
        controller: "grbl",
        swap: Swap { from: "flood: Some(\"M8\")", to: "flood: Some(\"M08\")" },
        operation: Operation::Contour,
        brings: &["M08"],
        takes: &["M8"],
    },
    Row {
        axis: "12 number format",
        controller: "grbl",
        swap: Swap {
            from: "axis: (decimals: 3, zeros: Keep, point: WhenFraction",
            to: "axis: (decimals: 2, zeros: Trim, point: WhenFraction",
        },
        operation: Operation::Contour,
        brings: &["G0 X22 Y15", "G1 Z-1.5 F300"],
        takes: &["G0 X22.000 Y15.000"],
    },
    Row {
        axis: "12 decimal point on whole numbers",
        controller: "linuxcnc",
        swap: Swap {
            from: "axis: (decimals: 4, zeros: Trim, point: WhenFraction",
            to: "axis: (decimals: 4, zeros: Trim, point: Always",
        },
        operation: Operation::Contour,
        brings: &["X22. Y15."],
        takes: &["X22 Y15"],
    },
    Row {
        axis: "13 modal motion, every axis and feed",
        controller: "grbl",
        swap: Swap {
            from: "modal: (motion: Every, feed: WhenChanged, axes: WhenChanged)",
            to: "modal: (motion: WhenChanged, feed: Every, axes: Every)",
        },
        operation: Operation::Contour,
        brings: &["G1 X22.000 Y15.000 Z-1.500 F300", "X22.000 Y15.000 Z-1.500 I2.000 J0.000 F1200"],
        takes: &["G1 Z-1.500 F300"],
    },
    Row {
        axis: "14 words packed",
        controller: "grbl",
        swap: Swap { from: "spacing: Spaced", to: "spacing: Packed" },
        operation: Operation::Contour,
        brings: &["G0X22.000Y15.000", "S18000M3"],
        takes: &["G0 X22.000 Y15.000"],
    },
    Row {
        axis: "16 return at the end",
        controller: "grbl",
        swap: Swap {
            from: "end: [Code(\"M5\"), Code(\"M9\"), Code(\"M30\")]",
            to: "end: [Code(\"M5\"), Code(\"G53 G0 Z0\"), Code(\"M30\")]",
        },
        operation: Operation::Contour,
        brings: &["G53 G0 Z0"],
        takes: &["M9"],
    },
    Row {
        axis: "distance incremental",
        controller: "grbl",
        swap: Swap { from: "distance: Absolute", to: "distance: Incremental" },
        operation: Operation::Contour,
        brings: &[
            "G21 G91 G17 G94",
            "G90 G0 X22.000 Y15.000",
            "G91",
            "G1 Z-6.500 F300",
            "G3 X-4.000 Y0.000 I-2.000 J0.000 F1200",
        ],
        takes: &["G21 G90 G17 G94"],
    },
    Row {
        axis: "motion words",
        controller: "grbl",
        swap: Swap { from: "rapid: \"G0\"", to: "rapid: \"G00\"" },
        operation: Operation::Contour,
        brings: &["G00 X22.000 Y15.000"],
        takes: &["G0 X22.000 Y15.000"],
    },
];

#[test]
fn each_axis_switched_alone_in_the_data_changes_the_program_as_it_says() {
    for row in ROWS {
        let operation = row.operation;
        let before = written(&controller(row.controller), operation, &operation.info());
        let changed = Controller::parse(swapped(row.controller, row.swap).as_bytes()).expect("the switched file reads");
        let after = written(&changed, operation, &operation.info());
        for line in row.brings {
            assert!(!lines(&before).contains(line), "{}: `{line}` is there before the switch", row.axis);
            assert!(lines(&after).contains(line), "{}: `{line}` is brought by the switch\n{after}", row.axis);
        }
        for line in row.takes {
            assert!(lines(&before).contains(line), "{}: `{line}` is there before the switch", row.axis);
            assert!(!lines(&after).contains(line), "{}: `{line}` is taken by the switch\n{after}", row.axis);
        }
    }
}

#[test]
fn the_line_end_and_the_extension_are_the_controllers() {
    let changed = Controller::parse(
        swapped("grbl", Swap { from: "line_end: Lf", to: "line_end: CrLf" })
            .replacen("extension: \"nc\"", "extension: \"tap\"", 1)
            .as_bytes(),
    )
    .expect("the switched file reads");
    let names = CatalogueNames::english();
    let program = Operation::Contour.program();
    let info = Operation::Contour.info();
    let code = emit(Job { program: &program, info: &info, names: &names }, &changed).expect("written");
    assert_eq!(code.extension(), "tap");
    let lines = code.text().split_inclusive('\n').count();
    assert_eq!(code.text().matches("\r\n").count(), lines, "every line ends in CR LF");
}

/// THE WORDS OF THE WORK OFFSETS OF EVERY BUILT-IN CONTROLLER BY INDEX: of each, the last standard one or the first
/// past them, the last it writes and the one past the last refused - `G59 P7` the seventh of Mach3, `G154 P99` the
/// last of Haas, `G505` and `G599` of Sinumerik.
#[test]
fn every_work_offset_index_is_written_as_the_controller_names_it() {
    struct Case {
        controller: &'static str,
        index: u16,
        word: Option<&'static str>,
    }
    let case = |controller, index, word| Case { controller, index, word };
    let cases = [
        case("grbl", 1, Some("G54")),
        case("grbl", 6, Some("G59")),
        case("grbl", 7, None),
        case("linuxcnc", 9, Some("G59.3")),
        case("linuxcnc", 10, None),
        case("fanuc-0i", 1, Some("G54")),
        case("fanuc-0i", 6, Some("G59")),
        case("fanuc-0i", 7, Some("G54.1 P1")),
        case("fanuc-0i", 54, Some("G54.1 P48")),
        case("fanuc-0i", 55, None),
        case("mach3", 6, Some("G59")),
        case("mach3", 7, Some("G59 P7")),
        case("mach3", 254, Some("G59 P254")),
        case("mach3", 255, None),
        case("mach4", 7, Some("G54.1 P1")),
        case("mach4", 254, Some("G54.1 P248")),
        case("mach4", 255, None),
        case("haas-ngc", 7, Some("G154 P1")),
        case("haas-ngc", 105, Some("G154 P99")),
        case("haas-ngc", 106, None),
        case("sinumerik-iso", 6, Some("G59")),
        case("sinumerik-iso", 7, None),
        case("sinumerik", 4, Some("G57")),
        case("sinumerik", 5, Some("G505")),
        case("sinumerik", 99, Some("G599")),
        case("sinumerik", 100, None),
    ];
    let names = CatalogueNames::english();
    let program = Operation::Contour.program();
    let mut faults = Vec::new();
    for case in cases {
        let controller = controller(case.controller);
        let info = ProgramInfo { offset: WorkOffset::new(case.index).expect("an offset"), ..Operation::Contour.info() };
        let code = emit(Job { program: &program, info: &info, names: &names }, &controller);
        let fits = match (&code, case.word) {
            (Ok(code), Some(word)) => {
                code.text().lines().any(|line| line == word || line.ends_with(&format!(" {word}")))
            }
            (Err(PostRefusal::OffsetNotWritable { index }), None) => *index == case.index,
            (Ok(_) | Err(_), Some(_) | None) => false,
        };
        // the word the view labels the zero with is the word of the program
        let labelled = controller.offset_word(info.offset);
        if !fits || labelled.as_deref() != case.word {
            let said = code.map(|code| code.text().lines().take(6).collect::<Vec<_>>().join(" | "));
            faults.push(format!(
                "{} offset {}: wanted {:?}, got {said:?}, the view {labelled:?}",
                case.controller, case.index, case.word
            ));
        }
    }
    assert!(faults.is_empty(), "{faults:#?}");
}

/// An inch program: units word, every length and the feed divided by 25.4.
#[test]
fn an_inch_program_writes_the_inch_word_and_every_length_in_inches() {
    let info = ProgramInfo { units: ProgramUnits::Inches, ..Operation::Contour.info() };
    let text = written(&controller("grbl"), Operation::Contour, &info);
    for line in ["G20 G90 G17 G94", "G0 X0.866 Y0.591", "G1 Z-0.059 F12"] {
        assert!(lines(&text).contains(&line), "`{line}` in\n{text}");
    }
}

/// The diameter of the tool in an inch program is in inches, in the format of the axes.
#[test]
fn the_diameter_of_the_tool_is_written_in_the_units_of_the_program() {
    let changed = Controller::parse(
        swapped(
            "grbl",
            Swap {
                from: "Comment(\"T{tool.number} {tool.name} - change by hand\")",
                to: "Comment(\"T{tool.number} D{tool.diameter}\")",
            },
        )
        .as_bytes(),
    )
    .expect("the switched file reads");
    let inch = ProgramInfo { units: ProgramUnits::Inches, ..Operation::Contour.info() };
    assert!(lines(&written(&changed, Operation::Contour, &inch)).contains(&"; T1 D0.236"), "6 mm is 0.236 inch");
    let mm = Operation::Contour.info();
    assert!(lines(&written(&changed, Operation::Contour, &mm)).contains(&"; T1 D6.000"), "6 mm in millimetres");
}

/// A cycle back to the retract plane: the controller's own cycle says it with its word, a cycle spelt out rises only
/// to the retract plane between holes.
#[test]
fn a_cycle_back_to_the_retract_plane_rises_no_higher_between_holes() {
    let info = Operation::DrillBackToRetract.info();
    let own = written(&controller("linuxcnc"), Operation::DrillBackToRetract, &info);
    assert!(lines(&own).contains(&"G99 G83 X10 Y10 Z-5 R1 Q3 F100"), "the retract word in\n{own}");
    let start = written(&controller("grbl"), Operation::Drill, &info);
    let retract = written(&controller("grbl"), Operation::DrillBackToRetract, &info);
    let up = |text: &str| lines(text).iter().filter(|line| **line == "G0 Z10.000").count();
    assert_eq!(up(&start), 5, "back to the start: over the first hole and after each of four");
    assert_eq!(up(&retract), 1, "back to the retract plane: only over the first hole\n{retract}");
}

/// A controller that reads any printable character in a comment keeps the ones an ASCII controller replaces.
#[test]
fn a_comment_of_a_controller_that_reads_any_character_keeps_them() {
    let any = Controller::parse(swapped("linuxcnc", Swap { from: "charset: Ascii", to: "charset: Any" }).as_bytes())
        .expect("the switched file reads");
    let info =
        ProgramInfo { name: qymcad_phrase::DisplayName::Given("Bore \u{d8}6".to_owned()), ..Operation::Contour.info() };
    let text = written(&any, Operation::Contour, &info);
    assert!(lines(&text).contains(&"(Bore \u{d8}6)"), "the character kept in\n{text}");
}

/// A name of the person passes through the comment rule: refused characters become the replacement.
#[test]
fn a_comment_keeps_only_the_characters_the_controller_reads() {
    struct Case {
        controller: &'static str,
        name: &'static str,
        line: &'static str,
    }
    let cases = [
        Case { controller: "linuxcnc", name: "Pocket (D6)", line: "(Pocket  D6 )" },
        Case { controller: "linuxcnc", name: "Bore \u{d8}6", line: "(Bore  6)" },
        Case { controller: "fanuc-0i", name: "Bore (\u{d8}6) left", line: "O1001 (BORE   6  LEFT)" },
        Case { controller: "grbl", name: "Bore (\u{d8}6)", line: "; Bore ( 6)" },
        // a character the controller acts on wherever it stands
        Case { controller: "grbl", name: "Stop! Ready? ~5 mm", line: "; Stop  Ready   5 mm" },
        Case { controller: "fanuc-0i", name: "Feed 50% left", line: "O1001 (FEED 50  LEFT)" },
        Case { controller: "haas-ngc", name: "Feed 50%", line: "O01001 (FEED 50 )" },
        // a Cyrillic letter is read at the machine by its Latin letters, its case kept
        Case {
            controller: "linuxcnc",
            name: "\u{41a}\u{43e}\u{43d}\u{442}\u{443}\u{440} \u{2116}1",
            line: "(Kontur No.1)",
        },
        Case { controller: "grbl", name: "\u{429}\u{451}\u{447}\u{43a}\u{438} \u{2014} 2", line: "; Shchechki - 2" },
        Case { controller: "fanuc-0i", name: "\u{41a}\u{43e}\u{43d}\u{442}\u{443}\u{440} 1", line: "O1001 (KONTUR 1)" },
        Case { controller: "linuxcnc", name: "\u{49a}\u{4d9}\u{437}\u{456}\u{440} \u{404}", line: "(Qazir Ye)" },
    ];
    for case in cases {
        let info =
            ProgramInfo { name: qymcad_phrase::DisplayName::Given(case.name.to_owned()), ..Operation::Contour.info() };
        let text = written(&controller(case.controller), Operation::Contour, &info);
        assert!(lines(&text).contains(&case.line), "{}: `{}` in\n{text}", case.controller, case.line);
    }
}

/// A controller whose long comments are broken, and the marks and the number around a line of them.
#[derive(Clone, Copy, Debug)]
struct Broken {
    /// The built-in controller.
    controller: &'static str,
    /// Its line length as its file says it.
    length: &'static str,
    /// What stands before the words of a comment on a line, the digits of its number left out.
    before: &'static str,
    /// What stands after them.
    after: &'static str,
    /// The most characters the number, its space and the marks take.
    around: usize,
}

/// By a semicolon with no line numbers, in parentheses, and in parentheses behind a line number (`N99999 `).
const BROKEN: [Broken; 3] = [
    Broken { controller: "grbl", length: "max_line: Some(79)", before: "; ", after: "", around: 2 },
    Broken { controller: "linuxcnc", length: "max_line: Some(256)", before: "(", after: ")", around: 2 },
    Broken { controller: "haas-ngc", length: "max_line: None", before: "N (", after: ")", around: 9 },
];

proptest::proptest! {
    /// A comment longer than a line of the controller is written on several lines, each within its length; its words
    /// stand in their order, each whole on one line unless it is longer than a line.
    #[test]
    fn a_long_comment_is_broken_between_words_into_lines_the_controller_reads(
        words in proptest::collection::vec("[A-Z]{1,60}", 1..30),
        most in 40_usize..90,
        broken in proptest::sample::select(BROKEN.to_vec()),
    ) {
        let source = source_of(broken.controller).replacen(broken.length, &format!("max_line: Some({most})"), 1);
        let short = Controller::parse(source.as_bytes()).expect("the shortened file reads");
        let note = qymcad_phrase::DisplayName::Given(words.join(" "));
        let mut writer = qymcad_toolpath::ProgramWriter::new();
        writer.note(note);
        let program = writer.finish();
        let names = CatalogueNames::english();
        let info = Operation::NoteOnly.info();
        let text = match emit(Job { program: &program, info: &info, names: &names }, &short) {
            Ok(code) => code.text().to_owned(),
            Err(refusal) => return Err(proptest::test_runner::TestCaseError::fail(format!("{refusal:?}"))),
        };
        proptest::prop_assert!(lines(&text).iter().all(|line| line.chars().count() <= most), "{}", text);
        let said: Vec<String> = lines(&text)
            .into_iter()
            .filter_map(|line| {
                let unnumbered: String = line.chars().filter(|letter| !letter.is_ascii_digit()).collect();
                Some(unnumbered.strip_prefix(broken.before)?.strip_suffix(broken.after)?.to_owned())
            })
            .collect();
        let room = most - broken.around;
        let mut pieces = Vec::new();
        for word in &words {
            let letters: Vec<char> = word.chars().collect();
            pieces.extend(letters.chunks(room).map(|piece| piece.iter().collect::<String>()));
        }
        let read: Vec<&str> = said.iter().flat_map(|line| line.split(' ')).collect();
        let at = read.windows(pieces.len()).any(|run| run == pieces.as_slice());
        proptest::prop_assert!(at, "{:?} is not in\n{}", pieces, text);
    }
}
