//! A ROW OF A LIST FIELD OF A RON RECORD PUT BY ITS KEY in its place: written over, taken out with its line, added
//! after the last row - every other row and every comment as it stood - over lists with and without a comma after their
//! last row, an empty list, and a record with no such field. A value put in a field of a record inside the record: its
//! own alone changed, of several fields of one name the one on the path.

use qymcad_home::{Put, RonWrong, RowIs, RowPut, ron_comments, with_rows, with_values};

/// A library as a person keeps it: comments above, inside and after its rows, one with brackets of its own.
const KEPT: &str = r#"// my cutters (the ones on the left shelf)
ToolLibrary(
    format: 1,
    id: "mine",
    tools: [
        // the roughing one
        (key: "a", tool: (d: 6.0)),
        (key: "b", tool: (d: 3.0)), // worn (half)
        /* the last */ (key: "c", tool: (d: 1.0))
    ],
)
"#;

/// The comments of `text`, in order.
fn comments(text: &str) -> Vec<&str> {
    ron_comments(text).into_iter().map(|here| &text[here]).collect()
}

/// One put of a row.
fn put(key: &str, row: RowIs) -> Vec<RowPut> {
    vec![RowPut { key: key.to_owned(), row }]
}

/// What a put asks and what the text written holds.
struct Case {
    puts: Vec<RowPut>,
    holds: &'static [&'static str],
    lacks: &'static [&'static str],
    /// The comment lines that may go: those on the line of a row taken out.
    gone: &'static [&'static str],
}

#[test]
fn a_row_put_by_its_key_is_written_taken_out_or_added_and_every_other_row_and_comment_stays() {
    let cases = [
        Case {
            puts: put("b", RowIs::Written(r#"(key: "b", tool: (d: 4.0))"#.to_owned())),
            holds: &[r#"(key: "b", tool: (d: 4.0)), // worn (half)"#, r#"(key: "a", tool: (d: 6.0)),"#],
            lacks: &["d: 3.0"],
            gone: &[],
        },
        Case {
            puts: put("a", RowIs::Gone),
            holds: &[r#"(key: "b", tool: (d: 3.0)), // worn (half)"#, "// the roughing one"],
            lacks: &["d: 6.0"],
            gone: &[],
        },
        Case {
            puts: put("b", RowIs::Gone),
            holds: &[r#"(key: "a", tool: (d: 6.0)),"#, r#"(key: "c", tool: (d: 1.0))"#],
            lacks: &["d: 3.0"],
            gone: &["// worn (half)"],
        },
        Case {
            puts: put("d", RowIs::Written(r#"(key: "d", tool: (d: 2.0))"#.to_owned())),
            holds: &[r#"(key: "c", tool: (d: 1.0)),"#, "        (key: \"d\", tool: (d: 2.0)),\n    ],"],
            lacks: &[],
            gone: &[],
        },
        // the last row taken out and one added at once: the new one where the last stood, its comment gone with it
        Case {
            puts: vec![
                RowPut { key: "c".to_owned(), row: RowIs::Gone },
                RowPut { key: "d".to_owned(), row: RowIs::Written(r#"(key: "d", tool: (d: 2.0))"#.to_owned()) },
            ],
            holds: &[r#"(key: "b", tool: (d: 3.0)), // worn (half)"#, "        (key: \"d\", tool: (d: 2.0)),\n    ],"],
            lacks: &["d: 1.0"],
            gone: &[],
        },
        Case { puts: put("z", RowIs::Gone), holds: &[r#"(key: "c", tool: (d: 1.0))"#], lacks: &[], gone: &[] },
    ];
    for Case { puts, holds, lacks, gone } in cases {
        let written = with_rows(KEPT, "tools", &puts).expect("the list is there");
        for line in holds {
            assert!(written.contains(line), "{puts:?}: no {line}\n{written}");
        }
        for word in lacks {
            assert!(!written.contains(word), "{puts:?}: still {word}\n{written}");
        }
        let kept: Vec<&str> = comments(KEPT).into_iter().filter(|line| !gone.contains(line)).collect();
        assert_eq!(comments(&written), kept, "{puts:?}: a comment changed\n{written}");
    }
}

#[test]
fn every_row_written_as_it_stands_leaves_the_text_as_it_stands() {
    let row = |key: &str, d: &str| RowPut {
        key: key.to_owned(),
        row: RowIs::Written(format!(r#"(key: "{key}", tool: (d: {d}))"#)),
    };
    let puts = vec![row("a", "6.0"), row("b", "3.0"), row("c", "1.0")];
    assert_eq!(with_rows(KEPT, "tools", &puts).expect("the list is there"), KEPT);
}

#[test]
fn a_row_is_added_to_an_empty_list_and_a_record_with_no_list_is_refused() {
    let empty = "ToolLibrary(format: 1, tools: [])";
    let written = with_rows(empty, "tools", &put("a", RowIs::Written(r#"(key: "a")"#.to_owned()))).expect("a list");
    assert_eq!(written, "ToolLibrary(format: 1, tools: [\n    (key: \"a\"),\n])");
    assert_eq!(with_rows(empty, "holders", &[]), Err(RonWrong::Missing { field: "holders" }));
    assert_eq!(with_rows("Lib(tools: 3)", "tools", &[]), Err(RonWrong::Spelling));
}

#[test]
fn a_row_added_after_a_last_row_with_a_comment_on_its_line_leaves_the_comment_where_it_stood() {
    let text = "Lib(\n    tools: [\n        (key: \"старый\"), // изношен (немного)\n    ],\n)\n";
    let added = put("it's", RowIs::Written(r#"(key: "it's")"#.to_owned()));
    let written = with_rows(text, "tools", &added).expect("a list");
    assert!(written.contains("(key: \"старый\"), // изношен (немного)\n        (key: \"it's\"),\n    ],"), "{written}");
    // a key read as the string it is: written with an escape, it is still the row of its key
    let escaped = "Lib(tools: [(key: \"it\\'s\", d: 1), (key: \"b\", d: 2)])";
    let gone = with_rows(escaped, "tools", &put("it's", RowIs::Gone)).expect("a list");
    assert_eq!(gone, "Lib(tools: [(key: \"b\", d: 2)])");
}

/// A record of records: one name on three levels, a comment inside the inner record, a named value with fields.
const NESTED: &str = r#"Controller(
    // spacing: said here only
    spacing: Outer,
    program: (
        numbers: On(letter: "N", step: 10), // every tenth (as the manual)
        spacing: Spaced,
    ),
    words: (program: (spacing: Inner)),
)
"#;

#[test]
fn a_value_put_by_the_path_of_its_field_changes_that_field_alone() {
    struct Row {
        path: &'static str,
        from: &'static str,
        to: &'static str,
    }
    let rows = [
        Row { path: "spacing", from: "spacing: Outer", to: "spacing: New" },
        Row { path: "program.spacing", from: "spacing: Spaced", to: "spacing: New" },
        Row { path: "words.program.spacing", from: "spacing: Inner", to: "spacing: New" },
        Row { path: "program.numbers.step", from: "step: 10", to: "step: New" },
    ];
    for Row { path, from, to } in rows {
        let written = with_values(NESTED, &[Put { field: path, value: "New".to_owned() }]).expect("the field is there");
        assert_eq!(written, NESTED.replacen(from, to, 1), "{path}");
    }
    for lost in ["step", "program.step", "program.spacing.step", "program."] {
        let refused = with_values(NESTED, &[Put { field: lost, value: "New".to_owned() }]);
        assert!(matches!(refused, Err(RonWrong::Missing { .. })), "{lost}: {refused:?}");
    }
}
