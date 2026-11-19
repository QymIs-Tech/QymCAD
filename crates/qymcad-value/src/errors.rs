//! Why a formula was not taken, and how each refusal is said.
//!
//! A refusal carries the fragment the person typed (`UnexpectedToken { text: "*" }`), never a word of the program,
//! so the catalogue says "unexpected `*`" in the person's language and shows their own text as they wrote it.

use qymcad_phrase::{Arg, Key, Phrase, Said, Tone, key};
use serde::{Deserialize, Serialize};

use crate::Ident;

/// Why a formula has no value: refused by the parser, or by evaluation against a scope. Serialised so a field that
/// holds unreadable text crosses the plugin boundary with its reason.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ExprError {
    /// A character the language does not know (`#`, `°`, `;`).
    UnknownChar {
        /// The character.
        found: char,
    },
    /// Digits and points that are not one number (`1.2.3`, `.`), or a number past what a float holds (`1e400`).
    BadNumber {
        /// The text as typed.
        text: String,
    },
    /// A call of a function the language does not have (`foo(2)`, `w(2)`).
    UnknownFn {
        /// The name as typed.
        name: String,
    },
    /// A name the scope holds no value for, and not a constant. Separate from [`ExprError::UnknownFn`] because the
    /// advice differs: an unknown name calls for creating a value or fixing a typo. `inf` and `nan` are names too,
    /// so they are refused here unless a value of that name exists.
    UnknownName {
        /// The name.
        name: Ident,
    },
    /// A function of one argument called with none or more.
    NeedsOneArg {
        /// The function as typed.
        func: String,
    },
    /// A function of two arguments called with another count.
    NeedsTwoArgs {
        /// The function as typed.
        func: String,
    },
    /// A parenthesis opened and not closed: `(2`.
    ExpectedParen,
    /// The argument list of a call not closed: `max(1, 2`.
    ExpectedParenAfterArgs,
    /// A token where a number or a name was expected: `*3`, `)`.
    UnexpectedToken {
        /// The token as typed.
        text: String,
    },
    /// The text ends where a number or a name was expected: `60 +`, an empty field.
    UnexpectedEnd,
    /// A whole formula was read and text is left over: `2 3`, `2w`, `(1))`.
    TrailingInput {
        /// The first token left over, as typed.
        text: String,
    },
    /// The result is not a finite number: `1/0`, `sqrt(-1)`.
    NotANumber,
    /// The formula nests deeper than `limit` levels: parentheses, calls, signs and powers inside one another.
    TooDeep {
        /// The deepest nesting taken, [`crate::Limits::MAX_FORMULA_DEPTH`].
        limit: usize,
    },
    /// A unit typed after a number where its place takes another quantity: `1in` for an angle, `30deg` for a length,
    /// any unit for a count ([`crate::Formula::units_fit`]).
    UnitOfOtherQuantity {
        /// The unit as typed.
        text: String,
    },
    /// A comma outside the argument list of a call where it is not a decimal comma: `1 + ,5`, `1.5,5`. A comma between
    /// two digits outside an argument list is a decimal comma (`40,5` and `(40,5)` are 40.5); directly in the argument
    /// list of a call it separates, so `max(1,2)` is never `max(1.2)`.
    Comma,
}

impl ExprError {
    /// The catalogue key of the refusal.
    #[must_use]
    pub const fn key(&self) -> Key {
        match self {
            ExprError::UnknownChar { .. } => key!("error-expr-unknown-char"),
            ExprError::BadNumber { .. } => key!("error-expr-bad-number"),
            ExprError::UnknownFn { .. } => key!("error-expr-unknown-fn"),
            ExprError::UnknownName { .. } => key!("error-expr-unknown-name"),
            ExprError::NeedsOneArg { .. } => key!("error-expr-needs-one-arg"),
            ExprError::NeedsTwoArgs { .. } => key!("error-expr-needs-two-args"),
            ExprError::ExpectedParen => key!("error-expr-expected-paren"),
            ExprError::ExpectedParenAfterArgs => key!("error-expr-expected-paren-after-args"),
            ExprError::UnexpectedToken { .. } => key!("error-expr-unexpected-token"),
            ExprError::UnexpectedEnd => key!("error-expr-unexpected-end"),
            ExprError::TrailingInput { .. } => key!("error-expr-trailing-input"),
            ExprError::NotANumber => key!("error-expr-not-a-number"),
            ExprError::TooDeep { .. } => key!("error-expr-too-deep"),
            ExprError::UnitOfOtherQuantity { .. } => key!("error-expr-unit-of-other-quantity"),
            ExprError::Comma => key!("error-expr-comma"),
        }
    }
}

impl Said for ExprError {
    fn phrase(&self) -> Phrase {
        let phrase = Phrase::new(self.key());
        match self {
            ExprError::UnknownChar { found } => phrase.with("what", Arg::Text(found.to_string())),
            ExprError::BadNumber { text }
            | ExprError::UnexpectedToken { text }
            | ExprError::TrailingInput { text }
            | ExprError::UnitOfOtherQuantity { text }
            | ExprError::UnknownFn { name: text }
            | ExprError::NeedsOneArg { func: text }
            | ExprError::NeedsTwoArgs { func: text } => phrase.with("what", Arg::Text(text.clone())),
            ExprError::UnknownName { name } => phrase.with("what", Arg::Text(name.as_str().to_owned())),
            ExprError::TooDeep { limit } => phrase.with("limit", Arg::count(*limit)),
            ExprError::ExpectedParen
            | ExprError::ExpectedParenAfterArgs
            | ExprError::UnexpectedEnd
            | ExprError::NotANumber
            | ExprError::Comma => phrase,
        }
    }

    fn tone(&self) -> Tone {
        match self {
            ExprError::UnknownChar { .. }
            | ExprError::BadNumber { .. }
            | ExprError::UnknownFn { .. }
            | ExprError::UnknownName { .. }
            | ExprError::NeedsOneArg { .. }
            | ExprError::NeedsTwoArgs { .. }
            | ExprError::ExpectedParen
            | ExprError::ExpectedParenAfterArgs
            | ExprError::UnexpectedToken { .. }
            | ExprError::UnexpectedEnd
            | ExprError::TrailingInput { .. }
            | ExprError::NotANumber
            | ExprError::TooDeep { .. }
            | ExprError::UnitOfOtherQuantity { .. }
            | ExprError::Comma => Tone::Refusal,
        }
    }
}
