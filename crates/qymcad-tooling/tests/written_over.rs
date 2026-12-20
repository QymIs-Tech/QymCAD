//! A LIBRARY OF THE PERSON'S WRITTEN OVER THE TEXT IT WAS READ FROM: over every record of every built-in library -
//! cutters, holders, materials - a record changed, a record taken out, a record added and the library renamed each
//! read back as the library is, every comment outside the record touched kept in its order, none made up.

use qymcad_home::{BuiltIn, NumberTurn, ResourceBytes, ron_comments, with_numbers_turned};
use qymcad_tooling::{
    Library, LibraryEntry, Shelvable, built_in_holder_libraries, built_in_material_libraries, built_in_tool_libraries,
};
use qymcad_toolpath::RecordName;

/// The text of the one built-in library of `built_in`.
fn text_of(built_in: &[BuiltIn]) -> String {
    match &built_in[0].bytes {
        ResourceBytes::File(bytes) => String::from_utf8(bytes.clone()).expect("a built-in library is text"),
        ResourceBytes::Folder(_) => panic!("a built-in library is a file"),
    }
}

/// A comment of a text and the line it stands on.
#[derive(Debug, PartialEq)]
struct Comment<'a> {
    line: usize,
    text: &'a str,
}

/// The comments of `text` and the lines they stand on.
fn comments(text: &str) -> Vec<Comment<'_>> {
    ron_comments(text)
        .into_iter()
        .map(|here| Comment { line: text[..here.start].matches('\n').count(), text: &text[here] })
        .collect()
}

/// A row of a text, by its key.
struct RowIn<'a> {
    text: &'a str,
    key: &'a str,
}

/// A text written over the text kept.
struct Over<'a> {
    kept: &'a str,
    written: &'a str,
}

/// The lines of the row of `key` in `text`: from the line naming it to the line before the next row or the end of
/// the list.
fn row_lines(row: &RowIn<'_>) -> std::ops::Range<usize> {
    let RowIn { text, key } = row;
    let lines: Vec<&str> = text.lines().collect();
    let named = format!("key: \"{key}\"");
    let start = lines.iter().position(|line| line.contains(&named)).expect("the row is in the text");
    let end = (start + 1..lines.len())
        .find(|at| lines[*at].contains("key: \"") || lines[*at].trim_start().starts_with("],"))
        .unwrap_or(lines.len());
    start..end
}

/// `written` reads back as `library`, holds every comment of `kept` outside `touched` in its order, and none `kept`
/// does not hold.
fn holds<R: Shelvable>(library: &Library<R>, over: &Over<'_>, touched: &std::ops::Range<usize>) {
    let Over { kept, written } = over;
    let read = Library::<R>::parse(written.as_bytes()).expect("the text written reads");
    assert_eq!(read, *library, "the text written reads back as another library");
    let made: Vec<&str> = comments(written).into_iter().map(|comment| comment.text).collect();
    let all: Vec<&str> = comments(kept).into_iter().map(|comment| comment.text).collect();
    let outside: Vec<&str> =
        comments(kept).into_iter().filter(|comment| !touched.contains(&comment.line)).map(|c| c.text).collect();
    let mut rest = made.iter();
    for comment in &outside {
        assert!(rest.any(|made| made == comment), "lost: {comment}\n{written}");
    }
    assert!(made.iter().all(|comment| all.contains(comment)), "a comment made up\n{written}");
}

/// Every way a person changes a library, over every record of the library `kept`.
fn every_change_of<R: Shelvable>(kept: &str) {
    let library = Library::<R>::parse(kept.as_bytes()).expect("the built-in library reads");
    let records = library.records().to_vec();
    for at in 0..records.len() {
        let entry = &records[at];
        let touched = row_lines(&RowIn { text: kept, key: &entry.key });
        let other = records[(at + 1) % records.len()].record.clone();
        let changed = library.with(LibraryEntry { key: entry.key.clone(), record: other }).expect("a record put");
        holds(&changed, &Over { kept, written: &changed.written_over(kept).expect("written") }, &touched);
        let without = library.without(&entry.key);
        holds(&without, &Over { kept, written: &without.written_over(kept).expect("written") }, &touched);
        // the key renamed: the row taken out and one added in one write
        let renamed = without
            .with(LibraryEntry { key: format!("{}-own", entry.key), record: entry.record.clone() })
            .expect("the record under its new key");
        holds(&renamed, &Over { kept, written: &renamed.written_over(kept).expect("written") }, &touched);
    }
    let added = library
        .with(LibraryEntry { key: "mine-1".to_owned(), record: records[0].record.clone() })
        .expect("a record added")
        .named(RecordName::Typed("Mine".to_owned()));
    let written = added.written_over(kept).expect("written");
    holds(&added, &Over { kept, written: &written }, &(0..0));
    assert_eq!(comments(&written).len(), comments(kept).len(), "a comment lost by adding a record\n{written}");
}

#[test]
fn every_record_of_every_built_in_library_changed_taken_out_or_added_keeps_the_comments_around_it() {
    every_change_of::<qymcad_toolpath::ToolRecord>(&text_of(&built_in_tool_libraries()));
    every_change_of::<qymcad_toolpath::Holder>(&text_of(&built_in_holder_libraries()));
    every_change_of::<qymcad_toolpath::MaterialRecord>(&text_of(&built_in_material_libraries()));
}

/// Degrees back into radians, as a file of format 1 held its angles.
const IN_RADIANS: NumberTurn =
    NumberTurn { from: "degrees", to: "radians", value: |degrees| Some(degrees.to_radians()) };

#[test]
fn a_library_of_format_one_in_radians_reads_and_is_written_over_in_format_two_with_its_new_rows_in_degrees() {
    let two = text_of(&built_in_tool_libraries());
    let kept = with_numbers_turned(&two, &IN_RADIANS).replacen("format: 2", "format: 1", 1);
    assert!(kept.contains("radians") && !kept.contains("(degrees"), "{kept}");
    let library = Library::<qymcad_toolpath::ToolRecord>::parse(kept.as_bytes()).expect("format 1 reads");
    let angled =
        library.records().iter().find(|entry| row_of(&RowIn { text: &kept, key: &entry.key }).contains("radians"));
    let angled = angled.expect("a cutter with an angle").clone();
    let added = library.with(LibraryEntry { key: "mine-1".to_owned(), ..angled }).expect("a record added");
    let written = added.written_over(&kept).expect("written");
    assert!(written.contains("format: 2") && !written.contains("format: 1"), "{written}");
    assert!(row_of(&RowIn { text: &written, key: "mine-1" }).contains("(degrees:"), "{written}");
    let back = Library::<qymcad_toolpath::ToolRecord>::parse(written.as_bytes()).expect("read back");
    assert_eq!(back, added);
}

/// The lines of `row`, as one text.
fn row_of(row: &RowIn<'_>) -> String {
    row.text.lines().collect::<Vec<_>>()[row_lines(row)].join("\n")
}
