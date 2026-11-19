//! A formula: the text the person typed and its tree, parsed once.
//!
//! Every question about a formula is answered from the tree: its value ([`Formula::eval`]), whether it is a plain
//! number ([`Formula::as_literal`]), which names it reads ([`Formula::names`], [`Formula::mentions`]) and the same
//! formula after a rename ([`Formula::renamed`]). The text is kept as typed, so the field shows what the person
//! wrote; only a number the program writes itself gets the canonical text of [`Formula::literal`].

use serde::{Deserialize, Deserializer, Serialize, Serializer};

use crate::lexer::{Span, tokens};
use crate::names::{Constant, Ident, Rename};
use crate::parser::{Chain, ChainOp, Expr, NameAt, OneArgCall, OneArgFunc, TwoArgCall, TwoArgFunc, parse};
use crate::{ExprError, Quantity};

/// Formula text and its tree. Both fields are private: a `Formula` exists only after [`Formula::parse`] accepted
/// its text, or read from a file as a text that does not read ([`Expr::Unread`]), whose every evaluation answers the
/// error it met.
#[derive(Clone, Debug, PartialEq)]
pub struct Formula {
    text: String,
    ast: Expr,
}

/// Where a formula finds the values of its names. Implemented by the document's evaluation, and by a map for a
/// formula checked on its own.
pub trait Scope {
    /// The value of `name`, none when the scope holds no value under that name.
    fn value_of(&self, name: &Ident) -> Option<f64>;
}

impl Scope for std::collections::BTreeMap<Ident, f64> {
    fn value_of(&self, name: &Ident) -> Option<f64> {
        self.get(name).copied()
    }
}

/// The digits after the point of the canonical text of a number: four is a micron on a metre-long part, and there
/// is nothing to show beyond that.
const LITERAL_DECIMALS: usize = 4;

impl Formula {
    /// The formula `text`, parsed.
    ///
    /// # Errors
    ///
    /// The first [`ExprError`] the text meets: a character the language does not know, a malformed number, an
    /// unknown function, a wrong count of arguments, a missing or stray parenthesis or token, a comma outside an
    /// argument list, or nesting past [`crate::Limits::MAX_FORMULA_DEPTH`].
    pub fn parse(text: &str) -> Result<Formula, ExprError> {
        let tokens = tokens(text)?;
        let ast = parse(text, &tokens)?;
        Ok(Formula { text: text.to_owned(), ast })
    }

    /// A number the program writes into a formula, in canonical text: at most four decimals, no trailing zeros, no
    /// trailing point, and no `-0` (a minus sign on a zero that rounding made reads as a fault). `12.750000000000002`
    /// is written `12.75`. None for a value that is not finite: it has no text a formula reads back.
    ///
    /// What a person typed never passes through here: their text is their own.
    #[must_use]
    pub fn literal(number: f64) -> Option<Formula> {
        if !number.is_finite() {
            return None;
        }
        let fixed = format!("{number:.LITERAL_DECIMALS$}");
        let trimmed = fixed.trim_end_matches('0').trim_end_matches('.');
        let text = if trimmed.is_empty() || trimmed == "-" || trimmed == "-0" { "0" } else { trimmed };
        Formula::parse(text).ok()
    }

    /// The number this formula is, when it is a plain number: a number, or a number with a sign (`12.5`, `-3`,
    /// `1e3`). None for anything that reads a name, calls a function or computes. The only place the program asks
    /// "is this text a number".
    #[must_use]
    pub fn as_literal(&self) -> Option<f64> {
        match &self.ast {
            Expr::Number(number) => Some(number.value),
            Expr::Negate(inner) => match **inner {
                Expr::Number(number) => Some(-number.value),
                Expr::Name(_)
                | Expr::Constant(_)
                | Expr::Negate(_)
                | Expr::Chain(_)
                | Expr::Power(_)
                | Expr::OneArg(_)
                | Expr::TwoArg(_)
                | Expr::Unread(_) => None,
            },
            Expr::Name(_)
            | Expr::Constant(_)
            | Expr::Chain(_)
            | Expr::Power(_)
            | Expr::OneArg(_)
            | Expr::TwoArg(_)
            | Expr::Unread(_) => None,
        }
    }

    /// The number this formula is stored as, when it is a bare number: a plain number ([`Formula::as_literal`]) with
    /// no unit typed after it. A number typed with its unit (`2in`, `30deg`) is no bare number: it is kept as typed,
    /// so the unit stays with the value and is judged against the value's quantity wherever it is read
    /// ([`Formula::units_fit`]); stored as its millimetres it would be taken by an angle as degrees.
    #[must_use]
    pub fn bare_number(&self) -> Option<f64> {
        let bare = match &self.ast {
            Expr::Number(number) => number.unit.is_none(),
            Expr::Negate(inner) => matches!(&**inner, Expr::Number(number) if number.unit.is_none()),
            Expr::Name(_)
            | Expr::Constant(_)
            | Expr::Chain(_)
            | Expr::Power(_)
            | Expr::OneArg(_)
            | Expr::TwoArg(_)
            | Expr::Unread(_) => false,
        };
        self.as_literal().filter(|_| bare)
    }

    /// The formula moved by `by` as a term of its own, so the names it reads stay: `(w) + 5`, `(w * 2) - 2.5`. A plain
    /// number is moved by addition (`12` -> `17`, in the text of [`Formula::literal`]). The term is written in the
    /// text of [`Formula::literal`], so a drag of `0.30000000000000004` adds `0.3`. `None` when `by` is not finite,
    /// or when the wrapped formula would nest past [`crate::Limits::MAX_FORMULA_DEPTH`].
    #[must_use]
    pub fn plus_literal(&self, by: f64) -> Option<Formula> {
        if let Some(number) = self.as_literal() {
            return Formula::literal(number + by);
        }
        let step = Formula::literal(by.abs())?;
        let sign = if by.is_sign_negative() { '-' } else { '+' };
        Formula::parse(&format!("({}) {sign} {}", self.text, step.text)).ok()
    }

    /// The formula turned to the other side as a term of its own, so the names it reads stay: `w` -> `-(w)`,
    /// `2 + 3` -> `-(2 + 3)`. The one way the program negates a formula: a side or a way kept as the sign of its
    /// number. `None` when the wrapped formula would nest past [`crate::Limits::MAX_FORMULA_DEPTH`].
    #[must_use]
    pub fn negated(&self) -> Option<Formula> {
        Formula::parse(&format!("-({})", self.text)).ok()
    }

    /// Whether every unit typed in the formula measures what its place takes: `quantity`, the quantity of the value
    /// the formula is typed for, and an angle in the argument of `sin`, `cos` and `tan` (`10 * sin(30deg)` is a
    /// length). An exponent and the argument of `asin`, `acos`, `atan` and `ln` take a plain number, so no unit there.
    /// Every place that judges a formula against a [`crate::ValueSpec`] asks this first with the spec's quantity: a
    /// unit is applied when the number is read, before any quantity is known, so `1in` typed for an angle would
    /// otherwise be read as 25.4 deg, `30deg` for a length as 30 mm and `2m` for a count as 2000.
    ///
    /// # Errors
    ///
    /// [`ExprError::UnitOfOtherQuantity`] for the first unit, in written order, of another quantity than its place
    /// takes.
    pub fn units_fit(&self, quantity: Quantity) -> Result<(), ExprError> {
        units_in(&self.ast, quantity)
    }

    /// The text as typed.
    #[must_use]
    pub fn text(&self) -> &str {
        &self.text
    }

    /// The names the formula reads, in the order they are written, a name read twice listed twice. Function names
    /// and constants are not names.
    pub fn names(&self) -> impl Iterator<Item = &Ident> {
        let mut found = Vec::new();
        names_in(&self.ast, &mut found);
        found.into_iter().map(|at| &at.ident)
    }

    /// Whether the formula reads `name` as a whole name: `L` is not mentioned by `Length`, `w` not by `w2`.
    #[must_use]
    pub fn mentions(&self, name: &Ident) -> bool {
        self.names().any(|found| found == name)
    }

    /// The formula with every name `rename.from` read as `rename.to`. The rest of the text stays as typed: spaces,
    /// other names, a function of the same spelling (`sin(sin)` renames only the argument).
    #[must_use]
    pub fn renamed(&self, rename: &Rename) -> Formula {
        let mut spots: Vec<Span> = Vec::new();
        let mut found = Vec::new();
        names_in(&self.ast, &mut found);
        spots.extend(found.into_iter().filter(|at| at.ident == rename.from).map(|at| at.span));
        if spots.is_empty() {
            return self.clone();
        }
        spots.sort_by_key(|span| span.start);
        let mut text = String::with_capacity(self.text.len() + spots.len() * rename.to.as_str().len());
        let mut cut = 0;
        for spot in &spots {
            text.push_str(&self.text[cut..spot.start]);
            text.push_str(rename.to.as_str());
            cut = spot.end;
        }
        text.push_str(&self.text[cut..]);
        let shift = Shift { spots: &spots, from_len: rename.from.as_str().len(), to_len: rename.to.as_str().len() };
        let mut ast = self.ast.clone();
        rename_in(&mut ast, rename, &shift);
        Formula { text, ast }
    }

    /// The value of the formula with names read from `scope`.
    ///
    /// # Errors
    ///
    /// [`ExprError::UnknownName`] for a name the scope holds no value for and that is not a constant in another
    /// case; [`ExprError::NotANumber`] when the result is not finite (`1/0`, `sqrt(-1)`).
    pub fn eval(&self, scope: &dyn Scope) -> Result<f64, ExprError> {
        let value = value_of(&self.ast, scope)?;
        if value.is_finite() { Ok(value) } else { Err(ExprError::NotANumber) }
    }
}

impl Serialize for Formula {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(&self.text)
    }
}

impl<'de> Deserialize<'de> for Formula {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Formula, D::Error> {
        let text = String::deserialize(deserializer)?;
        // a stored text that does not read keeps the document open: the formula holds it and the error it met
        // ([`Expr::Unread`]), and every evaluation names that error
        Ok(Formula::parse(&text).unwrap_or_else(|refused| Formula { ast: Expr::Unread(refused), text }))
    }
}

/// Every name node of `expr`, in written order.
fn names_in<'a>(expr: &'a Expr, found: &mut Vec<&'a NameAt>) {
    match expr {
        Expr::Number(_) | Expr::Constant(_) | Expr::Unread(_) => {}
        Expr::Name(at) => found.push(at),
        Expr::Negate(inner) => names_in(inner, found),
        Expr::Chain(chain) => {
            names_in(&chain.first, found);
            for link in &chain.rest {
                names_in(&link.operand, found);
            }
        }
        Expr::Power(power) => {
            names_in(&power.base, found);
            names_in(&power.exponent, found);
        }
        Expr::OneArg(call) => names_in(&call.arg, found),
        Expr::TwoArg(call) => {
            names_in(&call.first, found);
            names_in(&call.second, found);
        }
    }
}

/// The first unit of `expr` that does not measure `wanted`, the quantity its place takes.
fn units_in(expr: &Expr, wanted: Quantity) -> Result<(), ExprError> {
    match expr {
        Expr::Number(number) => match number.unit {
            Some(unit) if unit.quantity() != wanted => {
                Err(ExprError::UnitOfOtherQuantity { text: unit.text().to_owned() })
            }
            Some(_) | None => Ok(()),
        },
        Expr::Name(_) | Expr::Constant(_) => Ok(()),
        Expr::Unread(error) => Err(error.clone()),
        Expr::Negate(inner) => units_in(inner, wanted),
        Expr::Chain(chain) => {
            units_in(&chain.first, wanted)?;
            chain.rest.iter().try_for_each(|link| units_in(&link.operand, wanted))
        }
        Expr::Power(power) => {
            units_in(&power.base, wanted)?;
            units_in(&power.exponent, Quantity::Plain)
        }
        Expr::OneArg(call) => units_in(&call.arg, takes(call.func, wanted)),
        Expr::TwoArg(call) => {
            units_in(&call.first, wanted)?;
            units_in(&call.second, wanted)
        }
    }
}

/// The quantity the argument of `func` takes when the call stands where `wanted` is taken: an angle for the
/// trigonometry of an angle, a plain number for the inverse trigonometry and the logarithm, `wanted` itself for the
/// functions that keep what they are given (`abs(-2in)` is a length).
fn takes(func: OneArgFunc, wanted: Quantity) -> Quantity {
    match func {
        OneArgFunc::Sin | OneArgFunc::Cos | OneArgFunc::Tan => Quantity::Angle,
        OneArgFunc::Asin | OneArgFunc::Acos | OneArgFunc::Atan | OneArgFunc::Ln => Quantity::Plain,
        OneArgFunc::Sqrt | OneArgFunc::Abs | OneArgFunc::Floor | OneArgFunc::Ceil | OneArgFunc::Round => wanted,
    }
}

/// Where a byte of the old text stands in the renamed text.
struct Shift<'a> {
    /// The spans of the renamed names in the old text, in order.
    spots: &'a [Span],
    /// Length of the old name.
    from_len: usize,
    /// Length of the new name.
    to_len: usize,
}

impl Shift<'_> {
    /// The new offset of old offset `at`, which lies outside every renamed span or at its start.
    fn of(&self, at: usize) -> usize {
        let before = self.spots.iter().filter(|spot| spot.end <= at).count();
        at - before * self.from_len + before * self.to_len
    }
}

/// Rename the names of `expr` and move every name span to where it stands in the renamed text.
fn rename_in(expr: &mut Expr, rename: &Rename, shift: &Shift<'_>) {
    match expr {
        Expr::Number(_) | Expr::Constant(_) | Expr::Unread(_) => {}
        Expr::Name(at) => {
            let start = shift.of(at.span.start);
            if at.ident == rename.from {
                at.ident = rename.to.clone();
                at.span = Span { start, end: start + shift.to_len };
            } else {
                at.span = Span { start, end: start + (at.span.end - at.span.start) };
            }
        }
        Expr::Negate(inner) => rename_in(inner, rename, shift),
        Expr::Chain(chain) => {
            rename_in(&mut chain.first, rename, shift);
            for link in &mut chain.rest {
                rename_in(&mut link.operand, rename, shift);
            }
        }
        Expr::Power(power) => {
            rename_in(&mut power.base, rename, shift);
            rename_in(&mut power.exponent, rename, shift);
        }
        Expr::OneArg(call) => rename_in(&mut call.arg, rename, shift),
        Expr::TwoArg(call) => {
            rename_in(&mut call.first, rename, shift);
            rename_in(&mut call.second, rename, shift);
        }
    }
}

/// The value of `expr`. A name is looked up in the scope under its own spelling first; with no value there, a
/// constant in another case (`PI`, `E`) is read. Intermediate infinities are allowed (`min(1/0, 3)` is 3): only the
/// result is judged.
fn value_of(expr: &Expr, scope: &dyn Scope) -> Result<f64, ExprError> {
    match expr {
        Expr::Number(number) => Ok(number.value),
        Expr::Unread(error) => Err(error.clone()),
        Expr::Constant(constant) => Ok(constant.value()),
        Expr::Name(at) => scope
            .value_of(&at.ident)
            .or_else(|| Constant::named(&at.ident.as_str().to_lowercase()).map(Constant::value))
            .ok_or_else(|| ExprError::UnknownName { name: at.ident.clone() }),
        Expr::Negate(inner) => Ok(-value_of(inner, scope)?),
        Expr::Chain(chain) => chain_value(chain, scope),
        Expr::Power(power) => Ok(value_of(&power.base, scope)?.powf(value_of(&power.exponent, scope)?)),
        Expr::OneArg(call) => one_arg_value(call, scope),
        Expr::TwoArg(call) => two_arg_value(call, scope),
    }
}

/// The value of a chain, worked left to right.
fn chain_value(chain: &Chain, scope: &dyn Scope) -> Result<f64, ExprError> {
    let mut total = value_of(&chain.first, scope)?;
    for link in &chain.rest {
        let operand = value_of(&link.operand, scope)?;
        total = match link.op {
            ChainOp::Add => total + operand,
            ChainOp::Subtract => total - operand,
            ChainOp::Multiply => total * operand,
            ChainOp::Divide => total / operand,
        };
    }
    Ok(total)
}

/// The value of a call of one argument. Trigonometry takes and gives degrees.
fn one_arg_value(call: &OneArgCall, scope: &dyn Scope) -> Result<f64, ExprError> {
    let x = value_of(&call.arg, scope)?;
    Ok(match call.func {
        OneArgFunc::Sin => x.to_radians().sin(),
        OneArgFunc::Cos => x.to_radians().cos(),
        OneArgFunc::Tan => x.to_radians().tan(),
        OneArgFunc::Asin => x.asin().to_degrees(),
        OneArgFunc::Acos => x.acos().to_degrees(),
        OneArgFunc::Atan => x.atan().to_degrees(),
        OneArgFunc::Sqrt => x.sqrt(),
        OneArgFunc::Abs => x.abs(),
        OneArgFunc::Floor => x.floor(),
        OneArgFunc::Ceil => x.ceil(),
        OneArgFunc::Round => x.round(),
        OneArgFunc::Ln => x.ln(),
    })
}

/// The value of a call of two arguments.
fn two_arg_value(call: &TwoArgCall, scope: &dyn Scope) -> Result<f64, ExprError> {
    let first = value_of(&call.first, scope)?;
    let second = value_of(&call.second, scope)?;
    Ok(match call.func {
        TwoArgFunc::Min => first.min(second),
        TwoArgFunc::Max => first.max(second),
    })
}
