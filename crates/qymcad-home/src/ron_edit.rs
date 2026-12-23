//! A RON TEXT WRITTEN AGAIN IN ITS PLACE: the values of fields of its record, or rows of a list field of it, put where
//! the text holds theirs, everything else - the comments with the sources of its facts, the layout - left as it
//! stands. The one job owned here: the places of fields and rows in the text of a RON record, past its comments, its
//! strings and the records inside it.

use std::ops::Range;

use serde::Serialize;

use crate::{RonWrong, ron_text};

/// A value to put in the place of the value of a field of the record, or of a record inside it.
pub struct Put {
    /// The field: its name, or the names of the fields it stands inside and its own, parted by dots
    /// (`program.spacing`).
    pub field: &'static str,
    /// The value, as RON writes it.
    pub value: String,
}

/// `text` as a RON string.
#[must_use]
pub fn quoted(text: &str) -> String {
    format!("\"{}\"", text.escape_debug())
}

/// `text` with every value of `puts` in the place of the value its field holds. A field inside another put with it is
/// not put: the outer value stands.
///
/// # Errors
///
/// The first field of `puts` the record does not hold: no text is given rather than one that still says the old value.
pub fn with_values(text: &str, puts: &[Put]) -> Result<String, RonWrong> {
    let edits = puts.iter().map(|put| {
        let place = value_at(text, put).ok_or(RonWrong::Missing { field: put.field })?;
        Ok(Edit { place, with: put.value.clone() })
    });
    Ok(spliced(text, edits.collect::<Result<_, RonWrong>>()?))
}

/// Where the value of the field of `put` stands in `text`: its name, or names parted by dots, each the field of the
/// record the one before it holds; `None` for a field that is not there.
fn value_at(text: &str, put: &Put) -> Option<Range<usize>> {
    put.field.split('.').try_fold(0..text.len(), |place, name| {
        let record = text.get(place.clone())?;
        let held = fields_of(record).into_iter().find(|held| record.get(held.name.clone()) == Some(name))?;
        Some(place.start + held.value.start..place.start + held.value.end)
    })
}

/// `text` with the field of `put` added as the last field of the record: on a line of its own after its last value or
/// comma and the comment on that line, before the comments that stand before its closing bracket. A header of RON
/// (`#![enable(...)]`) before the record is passed over. A text with no closing bracket of the record is given back
/// with the field at its end; it does not read whatever is put in it.
#[must_use]
pub fn with_field_added(text: &str, put: &Put) -> String {
    let mut depth = 0_usize;
    let mut header = false;
    let mut last = None;
    for Laid { piece, here } in pieces(text) {
        match piece {
            Piece::Word if depth == 0 => header = text.get(here.clone()).is_some_and(|word| word.starts_with('#')),
            Piece::Open => depth += 1,
            Piece::Close if depth == 1 && !header => break,
            Piece::Close => depth = depth.saturating_sub(1),
            Piece::Comma | Piece::Colon | Piece::Word | Piece::Between => {}
        }
        if piece != Piece::Between {
            last = Some(Laid { piece, here });
        }
    }
    let after_last = last.as_ref().map_or(text.len(), |laid| laid.here.end);
    // a comment on the line of the last value stays with it
    let rest_of_line = text.get(after_last..).map_or(0, |rest| rest.find('\n').unwrap_or(rest.len()));
    let line = text.get(after_last..after_last + rest_of_line).unwrap_or_default();
    let at = if line.trim_start().starts_with("//") { after_last + rest_of_line } else { after_last };
    let comma = match last.map(|laid| laid.piece) {
        Some(Piece::Comma | Piece::Open) | None => "",
        Some(Piece::Close | Piece::Colon | Piece::Word | Piece::Between) => ",",
    };
    let Put { field, value } = put;
    let before = text.get(..after_last).unwrap_or_default();
    let between = text.get(after_last..at).unwrap_or_default();
    let after = text.get(at..).unwrap_or_default();
    format!("{before}{comma}{between}\n    {field}: {value},{after}")
}

/// `value` AS RON WRITES IT ON ONE LINE, as a value or a row put in a text stands: `Known(x_mm: 600.0, y_mm: 400.0)`;
/// `None` for a value its types cannot write.
#[must_use]
pub fn ron_line<T: Serialize>(value: &T) -> Option<String> {
    let config = ron::ser::PrettyConfig::new().new_line("").indentor("").compact_structs(true).compact_arrays(true);
    ron::ser::to_string_pretty(value, config).ok()
}

/// WHERE THE COMMENTS OF THE RON TEXT `text` STAND, in order: each `//` to the end of its line and each `/* */`, a
/// `//` inside a string being none.
#[must_use]
pub fn ron_comments(text: &str) -> Vec<Range<usize>> {
    pieces(text)
        .filter(|laid| laid.piece == Piece::Between)
        .map(|laid| laid.here)
        .filter(|here| {
            text.get(here.clone()).is_some_and(|between| between.starts_with("//") || between.starts_with("/*"))
        })
        .collect()
}

/// A FIELD OF A NUMBER TURNED INTO ANOTHER wherever it stands in a text: `(radians: 1.0471975511965976)` into
/// `(degrees: 60.0)`.
#[derive(Clone, Copy, Debug)]
pub struct NumberTurn {
    /// The name of the field turned.
    pub from: &'static str,
    /// The name it is given.
    pub to: &'static str,
    /// Its number turned; `None` leaves the field as it stands.
    pub value: fn(f64) -> Option<f64>,
}

/// `text` WITH EVERY FIELD `turn.from` HOLDING A NUMBER WRITTEN AS `turn.to` with its number turned, every other letter
/// as it stands.
#[must_use]
pub fn with_numbers_turned(text: &str, turn: &NumberTurn) -> String {
    let laid: Vec<Laid> = pieces(text).filter(|laid| laid.piece != Piece::Between).collect();
    let mut edits = Vec::new();
    for three in laid.windows(3) {
        let [name, colon, number] = three else { continue };
        let is_name = name.piece == Piece::Word && text.get(name.here.clone()) == Some(turn.from);
        if !is_name || colon.piece != Piece::Colon || number.piece != Piece::Word {
            continue;
        }
        let Some(value) = text.get(number.here.clone()).and_then(|word| word.parse::<f64>().ok()) else { continue };
        let Some(turned) = (turn.value)(value).and_then(|turned| ron_line(&turned)) else { continue };
        edits.push(Edit { place: name.here.clone(), with: turn.to.to_owned() });
        edits.push(Edit { place: number.here.clone(), with: turned });
    }
    spliced(text, edits)
}

/// A ROW OF A LIST FIELD PUT BY ITS KEY: a row is a record whose field `key` names it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RowPut {
    /// The key of the row, as its field `key` holds it unquoted.
    pub key: String,
    /// What becomes of it.
    pub row: RowIs,
}

/// What a row put becomes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RowIs {
    /// This text, in the place of the row of its key, or after the last row where none has it.
    Written(String),
    /// Taken out, with its comma and its line.
    Gone,
}

/// A row of a list as it stands in the text.
struct Row {
    /// The row, without the spaces and the comments around it.
    place: Range<usize>,
    /// The comma after it, where one stands.
    comma: Option<Range<usize>>,
}

/// `text` WITH THE ROWS OF ITS LIST FIELD `list` PUT: each row of `puts` written in the place of the row of its key,
/// or after the last row where none has it, or taken out; every other row, comment and letter as it stands. A key put
/// as gone that no row has changes nothing.
///
/// # Errors
///
/// [`RonWrong::Missing`] when the record has no field `list`; [`RonWrong::Spelling`] when its value is no list.
pub fn with_rows(text: &str, list: &'static str, puts: &[RowPut]) -> Result<String, RonWrong> {
    let field = fields_of(text)
        .into_iter()
        .find(|held| text.get(held.name.clone()) == Some(list))
        .ok_or(RonWrong::Missing { field: list })?;
    let value = text.get(field.value.clone()).unwrap_or_default();
    if !value.starts_with('[') {
        return Err(RonWrong::Spelling);
    }
    let rows = rows_of(value, field.value.start);
    let mut edits: Vec<Edit> = Vec::new();
    let mut added: Vec<&str> = Vec::new();
    let mut end_row = Last::Stays;
    for put in puts {
        let held = rows.iter().find(|row| key_of(text, row).as_deref() == Some(put.key.as_str()));
        match &put.row {
            RowIs::Written(written) => match held {
                Some(row) => edits.push(Edit { place: row.place.clone(), with: written.clone() }),
                None => added.push(written),
            },
            RowIs::Gone => {
                let Some(row) = held else { continue };
                if rows.last().is_some_and(|end| end.place == row.place) {
                    end_row = Last::Gone;
                }
                edits.push(Edit { place: line_of(text, row), with: String::new() });
            }
        }
    }
    if !added.is_empty() {
        edits.extend(added_at_end(&Listed { text, rows: &rows, open: field.value.start }, &added, end_row));
    }
    Ok(spliced(text, edits))
}

/// Whether the last row of a list stays.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Last {
    /// It stays: a row added after it needs a comma after it.
    Stays,
    /// It is taken out.
    Gone,
}

/// A list field in its text.
struct Listed<'a> {
    text: &'a str,
    rows: &'a [Row],
    /// Where its `[` stands.
    open: usize,
}

/// The edits that add `added` after the last row of `listed`: each on a line of its own after the line of the last
/// row and the comment on it, so no comment moves onto a row it was not written beside; into an empty list on lines
/// of their own before its `]`.
fn added_at_end(listed: &Listed<'_>, added: &[&str], last: Last) -> Vec<Edit> {
    let Listed { text, rows, open } = listed;
    let indent = indent_of(text, rows, *open);
    let Some(end_row) = rows.last() else {
        let field_indent = line_indent(text, *open);
        let lines: String = added.iter().flat_map(|row| ["\n", indent.as_str(), row, ","]).collect();
        return vec![Edit { place: open + 1..open + 1, with: format!("{lines}\n{field_indent}") }];
    };
    let mut edits = Vec::new();
    if end_row.comma.is_none() && last == Last::Stays {
        edits.push(Edit { place: end_row.place.end..end_row.place.end, with: ",".to_owned() });
    }
    let end = end_row.comma.as_ref().map_or(end_row.place.end, |comma| comma.end);
    let rest = text.get(end..).unwrap_or_default();
    // the line of the last row ends with it, or with a comment on it: the rows added go on lines after it
    let own_line = rest.find('\n').map(|at| end + at + 1).filter(|line_end| {
        text.get(end..*line_end).is_some_and(|after| {
            let after = after.trim();
            after.is_empty() || after.starts_with("//")
        })
    });
    edits.push(match own_line {
        Some(line_end) => Edit {
            place: line_end..line_end,
            with: added.iter().flat_map(|row| [indent.as_str(), row, ",\n"]).collect(),
        },
        None => {
            Edit { place: end..end, with: added.iter().flat_map(|row| ["\n", indent.as_str(), row, ","]).collect() }
        }
    });
    edits
}

/// A piece of the text to put in the place of another.
struct Edit {
    place: Range<usize>,
    with: String,
}

/// `text` with `edits` made, in the order they stand; an edit that begins inside one before it begins at its end.
fn spliced(text: &str, mut edits: Vec<Edit>) -> String {
    edits.sort_by_key(|edit| edit.place.start);
    let mut written = String::with_capacity(text.len());
    let mut from = 0;
    for Edit { place, with } in edits {
        let start = place.start.max(from);
        written.push_str(text.get(from..start).unwrap_or_default());
        written.push_str(&with);
        from = place.end.max(start);
    }
    written.push_str(text.get(from..).unwrap_or_default());
    written
}

/// The spaces the line of `at` in `text` begins with.
fn line_indent(text: &str, at: usize) -> &str {
    let line_start = text.get(..at).map_or(0, |before| before.rfind('\n').map_or(0, |found| found + 1));
    let line = text.get(line_start..at).unwrap_or_default();
    line.get(..line.len() - line.trim_start().len()).unwrap_or_default()
}

/// The rows of the list `value`, which begins at `from` in its text.
fn rows_of(value: &str, from: usize) -> Vec<Row> {
    let mut rows: Vec<Row> = Vec::new();
    let mut depth = 0_usize;
    let mut open: Option<Range<usize>> = None;
    for Laid { piece, here } in pieces(value) {
        let here = here.start + from..here.end + from;
        match piece {
            Piece::Open if depth == 0 => depth = 1,
            Piece::Close if depth == 1 => {
                rows.extend(open.take().map(|place| Row { place, comma: None }));
                depth = 0;
            }
            Piece::Comma if depth == 1 => {
                rows.extend(open.take().map(|place| Row { place, comma: Some(here) }));
            }
            Piece::Between => {}
            Piece::Open | Piece::Close | Piece::Comma | Piece::Colon | Piece::Word => {
                if piece == Piece::Open {
                    depth += 1;
                } else if piece == Piece::Close {
                    depth = depth.saturating_sub(1);
                }
                let place = open.take().map_or(here.clone(), |place| place.start..here.end);
                open = Some(place);
            }
        }
    }
    rows
}

/// The value of the field `key` of the row `row`, read as the string it is, however the text escapes it.
fn key_of(text: &str, row: &Row) -> Option<String> {
    let inside = text.get(row.place.clone())?;
    let start = inside.find('(')?;
    let record = inside.get(start..)?;
    let field = fields_of(record).into_iter().find(|held| record.get(held.name.clone()) == Some("key"))?;
    ron_text::<String>(record.get(field.value)?).ok()
}

/// The spaces a row added stands after: those of the first row of `rows` where it begins its line, else four more than
/// the line of the list that opens at `open`.
fn indent_of(text: &str, rows: &[Row], open: usize) -> String {
    const MORE: &str = "    ";
    let first = rows.first().filter(|first| {
        let line_start = text.get(..first.place.start).map_or(0, |before| before.rfind('\n').map_or(0, |at| at + 1));
        text.get(line_start..first.place.start).is_some_and(|before| before.trim().is_empty())
    });
    match first {
        Some(first) => line_indent(text, first.place.start).to_owned(),
        None => format!("{}{MORE}", line_indent(text, open)),
    }
}

/// What a row taken out takes with it: from the start of its line, where only spaces stand before it, past its comma
/// and the end of its line, where only spaces or a comment stand after.
fn line_of(text: &str, row: &Row) -> Range<usize> {
    let end = row.comma.as_ref().map_or(row.place.end, |comma| comma.end);
    let line_start = text.get(..row.place.start).map_or(0, |before| before.rfind('\n').map_or(0, |at| at + 1));
    let alone_before = text.get(line_start..row.place.start).is_some_and(|before| before.trim().is_empty());
    let rest = text.get(end..).unwrap_or_default();
    let line_end = rest.find('\n').map_or(text.len(), |at| end + at + 1);
    // a comment on the line of the row is of the row, and goes with it
    let alone_after = text.get(end..line_end).is_some_and(|after| {
        let after = after.trim();
        after.is_empty() || after.starts_with("//")
    });
    if alone_before && alone_after {
        return line_start..line_end;
    }
    // a row of a line of many: with the spaces after its comma, so the next row stands where it stood
    let spaces = rest.len() - rest.trim_start_matches(' ').len();
    row.place.start..end + spaces
}

/// A field of the record itself: where its name and its value stand in the text.
struct Field {
    /// Its name.
    name: Range<usize>,
    /// Its value, without the spaces and the comments around it.
    value: Range<usize>,
}

/// What a piece of a RON text is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Piece {
    /// Spaces or a comment.
    Between,
    /// An opening bracket.
    Open,
    /// A closing bracket.
    Close,
    /// A comma.
    Comma,
    /// A colon.
    Colon,
    /// A word, a number, a string.
    Word,
}

/// A piece of a text and where it stands in it.
struct Laid {
    piece: Piece,
    here: Range<usize>,
}

/// The pieces of `text`, one after another, to its end.
fn pieces(text: &str) -> impl Iterator<Item = Laid> + '_ {
    let mut at = 0;
    std::iter::from_fn(move || {
        let rest = text.get(at..).filter(|rest| !rest.is_empty())?;
        let laid = |piece: Piece, length: usize| Laid { piece, here: at..at + length };
        let next = match rest.chars().next()? {
            '(' | '[' | '{' => laid(Piece::Open, 1),
            ')' | ']' | '}' => laid(Piece::Close, 1),
            ',' => laid(Piece::Comma, 1),
            ':' => laid(Piece::Colon, 1),
            _ => match between(rest) {
                0 => laid(Piece::Word, word_length(rest)),
                length => laid(Piece::Between, length),
            },
        };
        at = next.here.end;
        Some(next)
    })
}

/// The walk over the pieces of a record, as far as it has come.
#[derive(Default)]
struct Walk {
    /// How many brackets stand open.
    depth: usize,
    /// The word met last: the name of the field a colon after it begins.
    word: Option<Range<usize>>,
    /// The field whose value is being walked.
    open: Option<Field>,
    /// The fields whose value has ended.
    fields: Vec<Field>,
}

impl Walk {
    /// The walk past `laid`.
    fn past(&mut self, laid: Laid) {
        let Laid { piece, here } = laid;
        if piece == Piece::Close {
            self.depth = self.depth.saturating_sub(1);
        }
        self.value(piece, &here);
        match piece {
            Piece::Open => self.depth += 1,
            Piece::Word => self.word = Some(here),
            Piece::Colon if self.depth == 1 && self.open.is_none() => {
                self.open = self.word.take().map(|name| Field { name, value: here.end..here.end });
            }
            Piece::Colon | Piece::Comma | Piece::Close | Piece::Between => {}
        }
    }

    /// The value being walked ended at `piece`, or reaching to its end.
    fn value(&mut self, piece: Piece, here: &Range<usize>) {
        if self.depth == 0 || (self.depth == 1 && piece == Piece::Comma) {
            self.fields.extend(self.open.take());
            return;
        }
        let Some(field) = self.open.as_mut().filter(|_| piece != Piece::Between) else { return };
        if field.value.is_empty() {
            field.value.start = here.start;
        }
        field.value.end = here.end;
    }
}

/// The fields of the record `text` holds, in their order: those one bracket deep.
fn fields_of(text: &str) -> Vec<Field> {
    let mut walk = Walk::default();
    pieces(text).for_each(|laid| walk.past(laid));
    walk.fields
}

/// How many bytes of `rest` are the spaces or the one comment it begins with: to the end of the line, or nested between
/// `/*` and `*/`.
fn between(rest: &str) -> usize {
    if rest.starts_with("//") {
        return rest.find('\n').unwrap_or(rest.len());
    }
    if !rest.starts_with("/*") {
        return rest.len() - rest.trim_start().len();
    }
    let mut depth = 0_usize;
    let mut at = 0;
    while let Some(left) = rest.get(at..).filter(|left| !left.is_empty()) {
        if left.starts_with("/*") {
            depth += 1;
            at += 2;
        } else if left.starts_with("*/") {
            depth -= 1;
            at += 2;
            if depth == 0 {
                return at;
            }
        } else {
            at += left.chars().next().map_or(1, char::len_utf8);
        }
    }
    rest.len()
}

/// How many bytes the word `rest` begins with holds: a string to its closing quote, a raw one to the quote with its
/// marks, one character to its closing mark, anything else to the next space, bracket, comma, colon, quote or comment.
fn word_length(rest: &str) -> usize {
    if let Some(inside) = rest.strip_prefix('"') {
        return closed(inside, '"').map_or(rest.len(), |end| end + 1);
    }
    if let Some(inside) = rest.strip_prefix('\'') {
        return closed(inside, '\'').map_or(rest.len(), |end| end + 1);
    }
    let marks = rest.strip_prefix('r').map_or(0, |raw| raw.len() - raw.trim_start_matches('#').len());
    if rest.get(1 + marks..).is_some_and(|raw| rest.starts_with('r') && raw.starts_with('"')) {
        let end = format!("\"{}", "#".repeat(marks));
        let begins = marks + 2;
        let found = rest.get(begins..).and_then(|inside| inside.find(&end));
        return found.map_or(rest.len(), |at| begins + at + end.len());
    }
    let ends = |character: char| character.is_whitespace() || "()[]{},:\"".contains(character);
    let word = rest.find(ends).unwrap_or(rest.len());
    let comment = rest.get(..word).and_then(|word| word.find("//").or_else(|| word.find("/*"))).unwrap_or(word);
    // a character that begins no word is one of its own, so the walk always goes on
    comment.max(rest.chars().next().map_or(1, char::len_utf8))
}

/// How many bytes of `inside` run to the mark `close` and past it, a character after a backslash standing for itself.
fn closed(inside: &str, close: char) -> Option<usize> {
    let mut escaped = false;
    let mut at = 0;
    for character in inside.chars() {
        at += character.len_utf8();
        if escaped {
            escaped = false;
        } else if character == '\\' {
            escaped = true;
        } else if character == close {
            return Some(at);
        }
    }
    None
}
