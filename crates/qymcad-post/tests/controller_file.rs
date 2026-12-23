//! A controller file that does not hold is refused when it is read, with the problem that names the place: a field
//! misspelt, a template that does not read, a number format, an angle, a character the comment rule cannot use.

#[expect(dead_code, reason = "each probe of the post takes what it needs of the shared reference part")]
mod common;

use common::{Swap, source_of, swapped};
use qymcad_home::{Resource, ResourceBytes};
use qymcad_phrase::{Said, Tone};
use qymcad_post::{
    BlockName, Controller, ControllerProblem, CycleName, NumberRole, Placeholder, Template, TemplateFault,
};

/// One broken file and the problem it must meet.
struct Row {
    /// What is wrong.
    what: &'static str,
    /// The switch that breaks the GRBL file.
    swap: Swap,
    /// The problem.
    problem: ControllerProblem,
}

/// Every broken file of the table.
fn rows() -> Vec<Row> {
    vec![
        Row {
            what: "an unknown placeholder",
            swap: Swap { from: "{units} {distance}", to: "{units} {distanse}" },
            problem: ControllerProblem::BadTemplate {
                block: BlockName::SafeStart,
                line: 0,
                fault: TemplateFault::Unknown { name: "distanse".to_owned() },
            },
        },
        Row {
            what: "a brace never closed",
            swap: Swap { from: "Code(\"M0\")", to: "Code(\"M0 {\")" },
            problem: ControllerProblem::BadTemplate {
                block: BlockName::ToolChange,
                line: 2,
                fault: TemplateFault::Unclosed { at: 3 },
            },
        },
        Row {
            what: "a brace never opened",
            swap: Swap { from: "Code(\"M30\")", to: "Code(\"M30}\")" },
            problem: ControllerProblem::BadTemplate {
                block: BlockName::End,
                line: 2,
                fault: TemplateFault::StrayBrace { at: 3 },
            },
        },
        Row {
            what: "a call of a cycle naming a value no cycle has",
            swap: Swap {
                from: "native: []",
                to: "written: Calls, native: [(kind: Drill, code: \"C({cycle.depth})\")]",
            },
            problem: ControllerProblem::BadCycleCall {
                cycle: CycleName::Drill,
                fault: TemplateFault::Unknown { name: "cycle.depth".to_owned() },
            },
        },
        Row {
            what: "a call of a cycle of one stroke naming a peck",
            swap: Swap {
                from: "native: []",
                to: "written: Calls, native: [(kind: Drill, code: \"C({cycle.first})\")]",
            },
            problem: ControllerProblem::BadCycleCall {
                cycle: CycleName::Drill,
                fault: TemplateFault::Unknown { name: "cycle.first".to_owned() },
            },
        },
        Row {
            what: "a call of a cycle with a brace never closed",
            swap: Swap { from: "native: []", to: "written: Calls, native: [(kind: Tap, code: \"C({cycle.pitch\")]" },
            problem: ControllerProblem::BadCycleCall {
                cycle: CycleName::Tap,
                fault: TemplateFault::Unclosed { at: 2 },
            },
        },
        Row {
            what: "more decimals than any word",
            swap: Swap { from: "axis: (decimals: 3,", to: "axis: (decimals: 7," },
            problem: ControllerProblem::BadNumberFormat { role: NumberRole::Axis },
        },
        Row {
            what: "a widest arc of nothing",
            swap: Swap { from: "max_sweep_deg: 360.0", to: "max_sweep_deg: 0.0" },
            problem: ControllerProblem::SweepOutOfRange,
        },
        Row {
            what: "a widest arc past a turn",
            swap: Swap { from: "max_sweep_deg: 360.0", to: "max_sweep_deg: 361.0" },
            problem: ControllerProblem::SweepOutOfRange,
        },
    ]
}

/// Those of the names, the offsets and the numbers of a program.
fn rows_of_names() -> Vec<Row> {
    vec![
        Row {
            what: "arcs as lines of no sag",
            swap: Swap { from: "fallback: Refuse", to: "fallback: Lines(sag_mm: 0.0)" },
            problem: ControllerProblem::SagNotPositive,
        },
        Row {
            what: "an empty id",
            swap: Swap { from: "id: \"grbl\"", to: "id: \"\"" },
            problem: ControllerProblem::BadId,
        },
        Row {
            what: "an extension with a dot",
            swap: Swap { from: "extension: \"nc\"", to: "extension: \"n.c\"" },
            problem: ControllerProblem::BadExtension,
        },
        Row {
            what: "a name of a file begun by one letter",
            swap: Swap { from: "line_end: Lf,", to: "line_end: Lf, file_name: Identifier(begin: \"P\", max: 24)," },
            problem: ControllerProblem::BadFileName,
        },
        Row {
            what: "a name of a file begun by a digit",
            swap: Swap { from: "line_end: Lf,", to: "line_end: Lf, file_name: Identifier(begin: \"1P\", max: 24)," },
            problem: ControllerProblem::BadFileName,
        },
        Row {
            what: "a name of a file with no room for the operation",
            swap: Swap { from: "line_end: Lf,", to: "line_end: Lf, file_name: Identifier(begin: \"OP\", max: 9)," },
            problem: ControllerProblem::BadFileName,
        },
        Row {
            what: "a replacement the comment rule refuses",
            swap: Swap { from: "forbidden: \"!?~\", replacement: ' '", to: "forbidden: \"_\", replacement: '_'" },
            problem: ControllerProblem::BadReplacement,
        },
        Row {
            what: "numbered offsets of none",
            swap: Swap { from: "extended: NoMore", to: "extended: Numbered(code: \"G54.1\", letter: \"P\", count: 0)" },
            problem: ControllerProblem::BadOffsets,
        },
        Row {
            what: "coded offsets past the numbers a word holds",
            swap: Swap { from: "extended: NoMore", to: "extended: Coded(letter: \"G\", first: 65000, count: 600)" },
            problem: ControllerProblem::BadOffsets,
        },
        Row {
            what: "line numbers of no step",
            swap: Swap {
                from: "line_numbers: Off",
                to: "line_numbers: On(letter: \"N\", start: 10, step: 0, max: 99999, width: 0, past_max: Wrap)",
            },
            problem: ControllerProblem::BadLineNumbers,
        },
        Row {
            what: "a program number of more digits than a number holds",
            swap: Swap {
                from: "number: NotWritten",
                to: "number: Word(letter: \"O\", digits: 11, max: 9999, name: Bare)",
            },
            problem: ControllerProblem::BadProgramNumber,
        },
    ]
}

#[test]
fn a_file_that_does_not_hold_is_refused_with_the_problem_that_names_its_place() {
    for row in rows().into_iter().chain(rows_of_names()) {
        let read = Controller::parse(swapped("grbl", row.swap).as_bytes());
        assert_eq!(read.err(), Some(row.problem.clone()), "{}", row.what);
        assert_eq!(row.problem.tone(), Tone::Refusal);
    }
}
#[test]
fn a_misspelt_field_is_refused_with_its_line() {
    let source = swapped("grbl", Swap { from: "spacing: Spaced", to: "spaceing: Spaced" });
    let line = source.lines().position(|text| text.contains("spaceing")).expect("the line") + 1;
    match Controller::parse(source.as_bytes()) {
        Err(ControllerProblem::NotRon { line: at, .. }) => assert_eq!(at, line),
        other => panic!("a misspelt field is not RON of a controller: {other:?}"),
    }
}

#[test]
fn bytes_that_are_no_controller_are_refused_unread() {
    assert_eq!(Controller::parse(&[0xff, 0xfe]).err(), Some(ControllerProblem::NotText));
    let huge = vec![b' '; 65 * 1024];
    assert_eq!(Controller::parse(&huge).err(), Some(ControllerProblem::TooBig { limit: 64 * 1024 }));
    let folder = ResourceBytes::Folder(std::collections::BTreeMap::new());
    assert!(Controller::read(folder).is_err(), "a controller is one file");
    assert!(Controller::read(ResourceBytes::File(source_of("grbl").into_bytes())).is_ok());
}

#[test]
fn every_placeholder_reads_by_its_name_and_no_other_name_does() {
    for placeholder in Placeholder::ALL {
        let template = Template::parse(&format!("X{{{}}}Y", placeholder.name())).expect("a placeholder reads");
        for other in Placeholder::ALL {
            assert_eq!(template.mentions(other), other == placeholder, "{}", placeholder.name());
        }
    }
    assert_eq!(Template::parse("{tool}").err(), Some(TemplateFault::Unknown { name: "tool".to_owned() }));
    assert_eq!(Template::parse("G0 {").err(), Some(TemplateFault::Unclosed { at: 3 }));
    assert_eq!(Template::parse("}").err(), Some(TemplateFault::StrayBrace { at: 0 }));
    assert!(Template::parse("G21 G90").is_ok_and(|template| Placeholder::ALL.iter().all(|p| !template.mentions(*p))));
}
