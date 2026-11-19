//! Tokens -> the private tree of a formula.
//!
//! Grammar, loosest first:
//!
//! ```text
//! sum     := product (('+' | '-') product)*
//! product := unary (('*' | '/') unary)*
//! unary   := ('-' | '+') unary | power
//! power   := atom ('^' unary)?
//! atom    := number | name | name '(' args ')' | '(' sum ')'
//! ```
//!
//! A sign binds looser than a power, so `-w^2` is `-(w^2)`: the reading of every textbook and of every formula a
//! person copies from one. Reported behaviour: `-w^2` with `w = 3` gave 9 where 9 below zero was meant. A power is
//! right-associative, `2^3^2 = 2^9 = 512`, and its exponent may carry a sign, `2^-1 = 0.5`.
//!
//! Every way the parser calls itself again (a sign, an exponent, parentheses, an argument) goes one level deeper,
//! and past [`Limits::MAX_FORMULA_DEPTH`] levels the formula is refused rather than allowed to run the stack out.
//! Chains of `+ - * /` are stored flat ([`Chain`]), so a long sum adds no depth to the tree and evaluating it or
//! dropping it does not recurse once per term.

use crate::lexer::{Number, Span, Token, TokenKind};
use crate::names::{Constant, Ident};
use crate::{ExprError, Limits};

/// A node of a formula's tree.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Expr {
    /// A number as typed, with the unit typed after it.
    Number(Number),
    /// A name, read from the scope.
    Name(NameAt),
    /// A constant under its exact lowercase name.
    Constant(Constant),
    /// The negation of what follows.
    Negate(Box<Expr>),
    /// A run of additions and subtractions, or of multiplications and divisions.
    Chain(Box<Chain>),
    /// A power.
    Power(Box<PowerExpr>),
    /// A call of a built-in function of one argument.
    OneArg(Box<OneArgCall>),
    /// A call of a built-in function of two arguments.
    TwoArg(Box<TwoArgCall>),
    /// A formula a file stored that its text does not read as: the error the reading met, met again by every
    /// evaluation, so the document opens and the value is named among the faults (released: a parameter nested too deep
    /// was named, not fatal). Never made by [`parse`]: what a person types and does not read is refused at the field.
    Unread(ExprError),
}

/// A name and where it was typed: renaming rewrites the text exactly there.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct NameAt {
    /// The name.
    pub(crate) ident: Ident,
    /// Where it stands in the formula text.
    pub(crate) span: Span,
}

/// `first op operand op operand ...`, worked left to right.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Chain {
    /// The leftmost operand.
    pub(crate) first: Expr,
    /// Each further operator with its operand.
    pub(crate) rest: Vec<Link>,
}

/// One step of a [`Chain`].
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Link {
    /// The operator.
    pub(crate) op: ChainOp,
    /// The operand on its right.
    pub(crate) operand: Expr,
}

/// An operator of a [`Chain`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ChainOp {
    /// `+`.
    Add,
    /// `-`.
    Subtract,
    /// `*`.
    Multiply,
    /// `/`.
    Divide,
}

/// `base ^ exponent`.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct PowerExpr {
    /// The base.
    pub(crate) base: Expr,
    /// The exponent.
    pub(crate) exponent: Expr,
}

/// A call of a built-in function of one argument.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct OneArgCall {
    /// The function.
    pub(crate) func: OneArgFunc,
    /// The argument.
    pub(crate) arg: Expr,
}

/// A call of a built-in function of two arguments.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct TwoArgCall {
    /// The function.
    pub(crate) func: TwoArgFunc,
    /// The first argument.
    pub(crate) first: Expr,
    /// The second argument.
    pub(crate) second: Expr,
}

/// A built-in function of one argument. Angles are in degrees, as the document stores them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum OneArgFunc {
    /// Sine of an angle in degrees.
    Sin,
    /// Cosine of an angle in degrees.
    Cos,
    /// Tangent of an angle in degrees.
    Tan,
    /// Arc sine, in degrees.
    Asin,
    /// Arc cosine, in degrees.
    Acos,
    /// Arc tangent, in degrees.
    Atan,
    /// Square root.
    Sqrt,
    /// Absolute value.
    Abs,
    /// Largest whole number not above.
    Floor,
    /// Smallest whole number not below.
    Ceil,
    /// Nearest whole number, halves away from zero.
    Round,
    /// Natural logarithm.
    Ln,
}

/// A built-in function of two arguments.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum TwoArgFunc {
    /// The smaller of two.
    Min,
    /// The larger of two.
    Max,
}

/// A built-in function by its arity. Names are read in any case (`SIN`, `Max`).
enum Func {
    /// A function of one argument.
    One(OneArgFunc),
    /// A function of two arguments.
    Two(TwoArgFunc),
}

impl Func {
    /// The function of this name, in any case.
    fn named(name: &str) -> Option<Func> {
        let func = match name.to_lowercase().as_str() {
            "sin" => Func::One(OneArgFunc::Sin),
            "cos" => Func::One(OneArgFunc::Cos),
            "tan" => Func::One(OneArgFunc::Tan),
            "asin" => Func::One(OneArgFunc::Asin),
            "acos" => Func::One(OneArgFunc::Acos),
            "atan" => Func::One(OneArgFunc::Atan),
            "sqrt" => Func::One(OneArgFunc::Sqrt),
            "abs" => Func::One(OneArgFunc::Abs),
            "floor" => Func::One(OneArgFunc::Floor),
            "ceil" => Func::One(OneArgFunc::Ceil),
            "round" => Func::One(OneArgFunc::Round),
            "ln" => Func::One(OneArgFunc::Ln),
            "min" => Func::Two(TwoArgFunc::Min),
            "max" => Func::Two(TwoArgFunc::Max),
            _ => return None,
        };
        Some(func)
    }
}

/// The tree of the formula `text` made of `tokens`.
pub(crate) fn parse(text: &str, tokens: &[Token]) -> Result<Expr, ExprError> {
    let mut parser = Parser { text, tokens, at: 0, depth: 0 };
    let tree = parser.sum()?;
    match parser.peek() {
        None => Ok(tree),
        Some(Token { kind: TokenKind::Comma, .. }) => Err(ExprError::Comma),
        Some(token) => Err(ExprError::TrailingInput { text: parser.typed(token) }),
    }
}

/// A recursive-descent parser over the tokens of one formula.
struct Parser<'a> {
    /// The formula text, for the names and the token text of a refusal.
    text: &'a str,
    /// The tokens.
    tokens: &'a [Token],
    /// The next token.
    at: usize,
    /// How many levels deep the parse is, see [`Limits::MAX_FORMULA_DEPTH`].
    depth: usize,
}

impl Parser<'_> {
    /// One level deeper: every way the parser calls itself again goes through here.
    fn nest(&mut self, go: fn(&mut Self) -> Result<Expr, ExprError>) -> Result<Expr, ExprError> {
        if self.depth >= Limits::MAX_FORMULA_DEPTH {
            return Err(ExprError::TooDeep { limit: Limits::MAX_FORMULA_DEPTH });
        }
        self.depth += 1;
        let out = go(self);
        self.depth -= 1;
        out
    }

    /// The next token, not taken.
    fn peek(&self) -> Option<Token> {
        self.tokens.get(self.at).copied()
    }

    /// The next token, taken.
    fn bump(&mut self) -> Option<Token> {
        let token = self.peek();
        if token.is_some() {
            self.at += 1;
        }
        token
    }

    /// The text a token was typed as: a refusal shows what the person wrote, not a name of the parser's.
    fn typed(&self, token: Token) -> String {
        self.text[token.span.start..token.span.end].to_owned()
    }

    /// `sum := product (('+' | '-') product)*`.
    fn sum(&mut self) -> Result<Expr, ExprError> {
        self.chain(Parser::product, sum_op)
    }

    /// `product := unary (('*' | '/') unary)*`.
    fn product(&mut self) -> Result<Expr, ExprError> {
        self.chain(Parser::unary, product_op)
    }

    /// A run of operands joined by the operators `op_of` accepts.
    fn chain(
        &mut self,
        operand: fn(&mut Self) -> Result<Expr, ExprError>,
        op_of: fn(TokenKind) -> Option<ChainOp>,
    ) -> Result<Expr, ExprError> {
        let first = operand(self)?;
        let mut rest = Vec::new();
        while let Some(op) = self.peek().and_then(|token| op_of(token.kind)) {
            self.at += 1;
            rest.push(Link { op, operand: operand(self)? });
        }
        if rest.is_empty() { Ok(first) } else { Ok(Expr::Chain(Box::new(Chain { first, rest }))) }
    }

    /// `unary := ('-' | '+') unary | power`.
    fn unary(&mut self) -> Result<Expr, ExprError> {
        match self.peek().map(|token| token.kind) {
            Some(TokenKind::Minus) => {
                self.at += 1;
                Ok(Expr::Negate(Box::new(self.nest(Parser::unary)?)))
            }
            Some(TokenKind::Plus) => {
                self.at += 1;
                self.nest(Parser::unary)
            }
            Some(
                TokenKind::Number(_)
                | TokenKind::Word
                | TokenKind::Star
                | TokenKind::Slash
                | TokenKind::Caret
                | TokenKind::Open
                | TokenKind::Close
                | TokenKind::Comma,
            )
            | None => self.power(),
        }
    }

    /// `power := atom ('^' unary)?`, right-associative through `unary`.
    fn power(&mut self) -> Result<Expr, ExprError> {
        let base = self.atom()?;
        if self.peek().is_some_and(|token| token.kind == TokenKind::Caret) {
            self.at += 1;
            let exponent = self.nest(Parser::unary)?;
            return Ok(Expr::Power(Box::new(PowerExpr { base, exponent })));
        }
        Ok(base)
    }

    /// `atom := number | name | name '(' args ')' | '(' sum ')'`.
    fn atom(&mut self) -> Result<Expr, ExprError> {
        let Some(token) = self.bump() else {
            return Err(ExprError::UnexpectedEnd);
        };
        match token.kind {
            TokenKind::Number(number) => Ok(Expr::Number(number)),
            TokenKind::Open => {
                let inside = self.nest(Parser::sum)?;
                match self.bump().map(|close| close.kind) {
                    Some(TokenKind::Close) => Ok(inside),
                    Some(TokenKind::Comma) => Err(ExprError::Comma),
                    Some(
                        TokenKind::Number(_)
                        | TokenKind::Word
                        | TokenKind::Plus
                        | TokenKind::Minus
                        | TokenKind::Star
                        | TokenKind::Slash
                        | TokenKind::Caret
                        | TokenKind::Open,
                    )
                    | None => Err(ExprError::ExpectedParen),
                }
            }
            TokenKind::Word => {
                if self.peek().is_some_and(|next| next.kind == TokenKind::Open) {
                    self.at += 1;
                    self.call(token)
                } else {
                    self.name(token)
                }
            }
            TokenKind::Comma => Err(ExprError::Comma),
            TokenKind::Plus
            | TokenKind::Minus
            | TokenKind::Star
            | TokenKind::Slash
            | TokenKind::Caret
            | TokenKind::Close => Err(ExprError::UnexpectedToken { text: self.typed(token) }),
        }
    }

    /// A name without parentheses: a constant under its exact lowercase name, a value name otherwise.
    fn name(&self, token: Token) -> Result<Expr, ExprError> {
        let typed = self.typed(token);
        if let Some(constant) = Constant::named(&typed) {
            return Ok(Expr::Constant(constant));
        }
        // The tokenizer scanned the word with the character classes `Ident::new` checks, so this refusal is not
        // reached; it stays a refusal rather than a panic.
        let ident = Ident::new(&typed).map_err(|_| ExprError::UnexpectedToken { text: typed.clone() })?;
        Ok(Expr::Name(NameAt { ident, span: token.span }))
    }

    /// A call of the function named by `token`, its opening parenthesis already taken.
    fn call(&mut self, token: Token) -> Result<Expr, ExprError> {
        let mut args = Vec::new();
        if self.peek().is_none_or(|next| next.kind != TokenKind::Close) {
            args.push(self.nest(Parser::sum)?);
            while self.peek().is_some_and(|next| next.kind == TokenKind::Comma) {
                self.at += 1;
                args.push(self.nest(Parser::sum)?);
            }
        }
        if self.bump().is_none_or(|close| close.kind != TokenKind::Close) {
            return Err(ExprError::ExpectedParenAfterArgs);
        }
        let typed = self.typed(token);
        match Func::named(&typed) {
            None => Err(ExprError::UnknownFn { name: typed }),
            Some(Func::One(func)) => match one_arg(args) {
                Some(arg) => Ok(Expr::OneArg(Box::new(OneArgCall { func, arg }))),
                None => Err(ExprError::NeedsOneArg { func: typed }),
            },
            Some(Func::Two(func)) => match two_args(func, args) {
                Some(call) => Ok(Expr::TwoArg(Box::new(call))),
                None => Err(ExprError::NeedsTwoArgs { func: typed }),
            },
        }
    }
}

/// The only argument, none when there are more or fewer.
fn one_arg(mut args: Vec<Expr>) -> Option<Expr> {
    let only = args.pop()?;
    args.is_empty().then_some(only)
}

/// A call of `func` on exactly two arguments, none when there are more or fewer.
fn two_args(func: TwoArgFunc, mut args: Vec<Expr>) -> Option<TwoArgCall> {
    let second = args.pop()?;
    let first = args.pop()?;
    args.is_empty().then_some(TwoArgCall { func, first, second })
}

/// The operator of a sum.
fn sum_op(kind: TokenKind) -> Option<ChainOp> {
    match kind {
        TokenKind::Plus => Some(ChainOp::Add),
        TokenKind::Minus => Some(ChainOp::Subtract),
        TokenKind::Number(_)
        | TokenKind::Word
        | TokenKind::Star
        | TokenKind::Slash
        | TokenKind::Caret
        | TokenKind::Open
        | TokenKind::Close
        | TokenKind::Comma => None,
    }
}

/// The operator of a product.
fn product_op(kind: TokenKind) -> Option<ChainOp> {
    match kind {
        TokenKind::Star => Some(ChainOp::Multiply),
        TokenKind::Slash => Some(ChainOp::Divide),
        TokenKind::Number(_)
        | TokenKind::Word
        | TokenKind::Plus
        | TokenKind::Minus
        | TokenKind::Caret
        | TokenKind::Open
        | TokenKind::Close
        | TokenKind::Comma => None,
    }
}
