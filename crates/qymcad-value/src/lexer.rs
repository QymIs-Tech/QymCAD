//! Formula text -> tokens, each with the byte span it was typed at.
//!
//! Numbers: digits with one decimal point (`12`, `12.5`, `.5`, `5.`), optionally followed by an exponent (`1e3`,
//! `1E-3`, `2.5e+2`). Exponent notation is a number because a person who types `1e-3` means one thousandth, and a
//! value pasted from another program arrives in that form. A run of digits and points that is not one number (`1.2.3`,
//! `.`) is [`ExprError::BadNumber`], and so is a number past what a float holds (`1e400`): neither becomes
//! "infinity". `inf` and `nan` are never numbers: they are scanned as names. A comma is a token of its own (it
//! separates the arguments of `min` and `max`), never a decimal point. The Unicode minus sign U+2212 is a minus, as a
//! text copied from a typeset page writes it. A number may carry a unit typed right after it (`25.4mm`, `1in`,
//! `2.5cm`, `0.1m`, `30deg`, `30°`): the number becomes the stored unit (millimetres, degrees) at once, and the token
//! keeps the unit, so the formula can tell what the unit measures ([`crate::Formula::units_fit`]).

use crate::names::{continues_name, starts_name};
use crate::{ExprError, LengthUnit, Quantity, shown_per_stored};

/// The Unicode minus sign, read as `-`.
pub(crate) const MINUS_SIGN: char = '\u{2212}';

/// The bytes of the formula text a token or a name was typed at.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Span {
    /// First byte.
    pub(crate) start: usize,
    /// One past the last byte.
    pub(crate) end: usize,
}

/// What a token is.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum TokenKind {
    /// A number.
    Number(Number),
    /// A name: a value, a constant or a function; the text is in the span.
    Word,
    /// `+`.
    Plus,
    /// `-` or U+2212.
    Minus,
    /// `*`.
    Star,
    /// `/`.
    Slash,
    /// `^`.
    Caret,
    /// `(`.
    Open,
    /// `)`.
    Close,
    /// `,`.
    Comma,
}

/// A number as typed: its value in the stored unit (millimetres, degrees) and the unit typed after it, if one was.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Number {
    /// The value, the unit typed already applied.
    pub(crate) value: f64,
    /// The unit typed after the digits.
    pub(crate) unit: Option<TypedUnit>,
}

/// A unit typed right after a number.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum TypedUnit {
    /// A unit of length.
    Length(LengthUnit),
    /// A degree, written as the word `deg`.
    DegreeWord,
    /// A degree, written as the sign.
    DegreeSign,
    /// A per cent of a share.
    Percent,
}

impl TypedUnit {
    /// The stored units in one of this unit: millimetres of a length unit, one for a degree.
    fn factor(self) -> f64 {
        match self {
            TypedUnit::Length(unit) => unit.millimetres(),
            TypedUnit::DegreeWord | TypedUnit::DegreeSign => 1.0,
            TypedUnit::Percent => 1.0 / shown_per_stored(Quantity::Share),
        }
    }

    /// What the unit measures.
    pub(crate) fn quantity(self) -> Quantity {
        match self {
            TypedUnit::Length(_) => Quantity::Length,
            TypedUnit::DegreeWord | TypedUnit::DegreeSign => Quantity::Angle,
            TypedUnit::Percent => Quantity::Share,
        }
    }

    /// The unit as it is typed.
    pub(crate) fn text(self) -> &'static str {
        match self {
            TypedUnit::Length(unit) => unit.typed(),
            TypedUnit::DegreeWord => DEGREE_WORD,
            TypedUnit::DegreeSign => DEGREE_SIGN_TEXT,
            TypedUnit::Percent => PERCENT_SIGN_TEXT,
        }
    }
}

/// A token and where it was typed.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Token {
    /// What it is.
    pub(crate) kind: TokenKind,
    /// Where it stands in the text.
    pub(crate) span: Span,
}

/// Whether a comma between two digits is a decimal comma or a separator of arguments.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum CommaReads {
    /// Outside the argument list of a call, in a grouping parenthesis too: `40,5` and `(40,5 + w) + 5` read 40.5, as
    /// the released box of a sketch dimension read them, and a formula the program wraps in parentheses to move it or
    /// turn it reads as typed.
    Decimal,
    /// Directly in the argument list of a call: `max(1,5)` is two arguments, never `max(1.5)`.
    Separator,
}

/// The tokens of `text`.
pub(crate) fn tokens(text: &str) -> Result<Vec<Token>, ExprError> {
    let mut out = Vec::new();
    let mut at = 0;
    let mut open: Vec<CommaReads> = Vec::new();
    while let Some(c) = text[at..].chars().next() {
        let start = at;
        let next = at + c.len_utf8();
        let sign = |kind| Token { kind, span: Span { start, end: next } };
        let token = match c {
            '+' => sign(TokenKind::Plus),
            '-' | MINUS_SIGN => sign(TokenKind::Minus),
            '*' => sign(TokenKind::Star),
            '/' => sign(TokenKind::Slash),
            '^' => sign(TokenKind::Caret),
            '(' => {
                let call = out.last().is_some_and(|before: &Token| before.kind == TokenKind::Word);
                open.push(if call { CommaReads::Separator } else { CommaReads::Decimal });
                sign(TokenKind::Open)
            }
            ')' => {
                open.pop();
                sign(TokenKind::Close)
            }
            ',' => sign(TokenKind::Comma),
            _ if c.is_whitespace() => {
                at = next;
                continue;
            }
            _ if mantissa_char(c) => {
                let comma = open.last().copied().unwrap_or(CommaReads::Decimal);
                let end = number_end(text, NumberStart { at: start, comma });
                let value = number(&text[start..end])?;
                match unit_after(text, end) {
                    Some(after) => {
                        let typed = Number { value: value * after.unit.factor(), unit: Some(after.unit) };
                        Token { kind: TokenKind::Number(typed), span: Span { start, end: after.end } }
                    }
                    None => Token { kind: TokenKind::Number(Number { value, unit: None }), span: Span { start, end } },
                }
            }
            _ if starts_name(c) => {
                Token { kind: TokenKind::Word, span: Span { start, end: scan_while(text, next, continues_name) } }
            }
            _ => return Err(ExprError::UnknownChar { found: c }),
        };
        at = token.span.end;
        out.push(token);
    }
    Ok(out)
}

/// A unit typed after a number and the byte after the unit.
struct UnitAfter {
    /// The unit.
    unit: TypedUnit,
    /// One past the last byte of the unit.
    end: usize,
}

/// The unit typed right after the number that ends at `from`, spaces between allowed (`25.4mm`, `1 in`, `30deg`,
/// `30°`). A word after a number is no formula otherwise (no product is written without `*`), so a parameter named
/// like a unit (`m`) keeps its meaning everywhere else.
fn unit_after(text: &str, from: usize) -> Option<UnitAfter> {
    let at = scan_while(text, from, char::is_whitespace);
    let first = text[at..].chars().next()?;
    if first == DEGREE_SIGN {
        return Some(UnitAfter { unit: TypedUnit::DegreeSign, end: at + first.len_utf8() });
    }
    if first == PERCENT_SIGN {
        return Some(UnitAfter { unit: TypedUnit::Percent, end: at + first.len_utf8() });
    }
    if !starts_name(first) {
        return None;
    }
    let end = scan_while(text, at + first.len_utf8(), continues_name);
    let word = &text[at..end];
    let unit = if word == DEGREE_WORD {
        TypedUnit::DegreeWord
    } else {
        TypedUnit::Length(LengthUnit::ALL.into_iter().find(|unit| unit.typed() == word)?)
    };
    Some(UnitAfter { unit, end })
}

/// The degree sign typed after an angle.
const DEGREE_SIGN: char = '\u{b0}';

/// The degree sign as text.
const DEGREE_SIGN_TEXT: &str = "\u{b0}";

/// The sign typed after a share in per cent.
const PERCENT_SIGN: char = '%';

/// The per cent sign as text.
const PERCENT_SIGN_TEXT: &str = "%";

/// The word typed after an angle in degrees, the stored unit of an angle.
const DEGREE_WORD: &str = "deg";

/// The first byte at or after `from` whose character does not satisfy `keep`.
fn scan_while(text: &str, from: usize, keep: fn(char) -> bool) -> usize {
    text[from..].char_indices().find(|(_, c)| !keep(*c)).map_or(text.len(), |(at, _)| from + at)
}

/// Whether `c` is a digit or a decimal point.
fn mantissa_char(c: char) -> bool {
    c.is_ascii_digit() || c == '.'
}

/// Whether `c` is an ASCII digit.
fn digit(c: char) -> bool {
    c.is_ascii_digit()
}

/// Where a number starts and how a comma after its digits reads.
#[derive(Clone, Copy)]
struct NumberStart {
    /// The first byte of the number.
    at: usize,
    /// How a comma between two digits reads here.
    comma: CommaReads,
}

/// The end of the number that starts at `start`: digits and points, a decimal comma and its digits where one reads
/// so and no point was typed, then an exponent when one follows whole (`e`, an optional sign, at least one digit). An
/// `e` not followed so is the start of a name, as in `2e` or `2em`.
fn number_end(text: &str, start: NumberStart) -> usize {
    let mut mantissa_end = scan_while(text, start.at, mantissa_char);
    if start.comma == CommaReads::Decimal && !text[start.at..mantissa_end].contains('.') {
        let mut after = text[mantissa_end..].chars();
        if after.next() == Some(',') && after.next().is_some_and(digit) {
            mantissa_end = scan_while(text, mantissa_end + 1, digit);
        }
    }
    let mut rest = text[mantissa_end..].chars();
    if !matches!(rest.next(), Some('e' | 'E')) {
        return mantissa_end;
    }
    let mut digits_from = mantissa_end + 1;
    let mut after_e = rest.clone();
    if let Some(sign @ ('+' | '-' | MINUS_SIGN)) = after_e.next() {
        digits_from += sign.len_utf8();
        rest = after_e;
    }
    if rest.next().is_some_and(digit) { scan_while(text, digits_from, digit) } else { mantissa_end }
}

/// The value of a scanned number, a decimal comma read as a point.
fn number(typed: &str) -> Result<f64, ExprError> {
    let refused = || ExprError::BadNumber { text: typed.to_owned() };
    let plain = typed.replace(',', ".").replace(MINUS_SIGN, "-");
    let points = plain.chars().filter(|c| *c == '.').count();
    let mantissa_digits = plain.chars().take_while(|c| mantissa_char(*c)).any(digit);
    if points > 1 || !mantissa_digits {
        return Err(refused());
    }
    match plain.parse::<f64>() {
        Ok(value) if value.is_finite() => Ok(value),
        Ok(_) | Err(_) => Err(refused()),
    }
}
