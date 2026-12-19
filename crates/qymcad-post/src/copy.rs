//! A RESOURCE FILE OF THIS CRATE WRITTEN AGAIN UNDER ANOTHER ID AND NAME: the values of its own `id` and `name` put in
//! their places in the text, everything else - the comments with the sources of its facts, the layout - left as it
//! stands. The one job owned here: the two values found in the text of a RON record, past its comments, its strings and
//! the records inside it.

use std::ops::Range;

use qymcad_home::ResourceId;

use crate::file::RonWrong;

/// What a copy of a resource file is known by.
#[derive(Clone, Copy, Debug)]
pub struct CopyAs<'a> {
    /// Its id.
    pub id: &'a ResourceId,
    /// The name it shows, as the person reads it.
    pub name: &'a str,
}

/// A value to put in the place of the value of a field of the record itself.
pub(crate) struct Put {
    /// The field.
    pub(crate) field: &'static str,
    /// The value, as RON writes it.
    pub(crate) value: String,
}

/// `text` as a RON string.
pub(crate) fn quoted(text: &str) -> String {
    format!("\"{}\"", text.escape_debug())
}

/// `text` with every value of `puts` in the place of the value its field of the record holds.
///
/// # Errors
///
/// The first field of `puts` the record does not hold: no text is given rather than one that still says the old value.
pub(crate) fn with_values(text: &str, puts: &[Put]) -> Result<String, RonWrong> {
    let fields = fields_of(text);
    let is = |held: &Field, put: &Put| text.get(held.name.clone()) == Some(put.field);
    if let Some(lost) = puts.iter().find(|put| !fields.iter().any(|held| is(held, put))) {
        return Err(RonWrong::Missing { field: lost.field });
    }
    let mut written = String::with_capacity(text.len());
    let mut from = 0;
    for held in fields {
        let Some(put) = puts.iter().find(|put| is(&held, put)) else { continue };
        written.push_str(text.get(from..held.value.start).unwrap_or_default());
        written.push_str(&put.value);
        from = held.value.end;
    }
    written.push_str(text.get(from..).unwrap_or_default());
    Ok(written)
}

/// `text` with the field of `put` added as the last field of the record: on a line of its own after its last value or
/// comma and the comment on that line, before the comments that stand before its closing bracket. A header of RON
/// (`#![enable(...)]`) before the record is passed over. A text with no closing bracket of the record is given back
/// with the field at its end; it does not read whatever is put in it.
pub(crate) fn with_field_added(text: &str, put: &Put) -> String {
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
        let (piece, length) = match rest.chars().next()? {
            '(' | '[' | '{' => (Piece::Open, 1),
            ')' | ']' | '}' => (Piece::Close, 1),
            ',' => (Piece::Comma, 1),
            ':' => (Piece::Colon, 1),
            _ => match between(rest) {
                0 => (Piece::Word, word_length(rest)),
                length => (Piece::Between, length),
            },
        };
        let here = at..at + length;
        at = here.end;
        Some(Laid { piece, here })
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
    for (at, character) in inside.char_indices() {
        if escaped {
            escaped = false;
        } else if character == '\\' {
            escaped = true;
        } else if character == close {
            return Some(at + close.len_utf8());
        }
    }
    None
}
