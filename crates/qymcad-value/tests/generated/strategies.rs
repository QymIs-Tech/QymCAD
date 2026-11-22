//! The generators of the value language's inputs: formula trees with their own printer and their own reading, names
//! in several scripts, numbers over the whole range of a float, and limits.

use std::collections::BTreeMap;
use std::fmt::Write as _;

use proptest::prelude::*;
use proptest::test_runner::Config;
use qymcad_value::{Ident, NumberKind, Range, ZeroRule};

/// The cases a property draws: the run's `PROPTEST_CASES` when it is set, else `usual`, a count that keeps the
/// suite of this crate under a few seconds.
pub(crate) fn config(usual: u32) -> Config {
    let cases = std::env::var("PROPTEST_CASES").ok().and_then(|text| text.parse().ok()).unwrap_or(usual);
    Config { cases, ..Config::default() }
}

/// An operator of two operands.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Op {
    Add,
    Subtract,
    Multiply,
    Divide,
}

/// Every operator of two operands.
const OPS: [Op; 4] = [Op::Add, Op::Subtract, Op::Multiply, Op::Divide];

/// A function of one argument, as the language spells it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum OneFn {
    Sin,
    Cos,
    Tan,
    Asin,
    Acos,
    Atan,
    Sqrt,
    Abs,
    Floor,
    Ceil,
    Round,
    Ln,
}

/// Every function of one argument.
const ONE_FNS: [OneFn; 12] = [
    OneFn::Sin,
    OneFn::Cos,
    OneFn::Tan,
    OneFn::Asin,
    OneFn::Acos,
    OneFn::Atan,
    OneFn::Sqrt,
    OneFn::Abs,
    OneFn::Floor,
    OneFn::Ceil,
    OneFn::Round,
    OneFn::Ln,
];

/// A function of two arguments.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum TwoFn {
    Min,
    Max,
}

/// A constant of the language.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Constant {
    Pi,
    Tau,
    E,
}

/// Two operands.
#[derive(Clone, Debug)]
pub(crate) struct Pair {
    pub(crate) left: Tree,
    pub(crate) right: Tree,
}

/// A call of one argument.
#[derive(Clone, Debug)]
pub(crate) struct OneCall {
    pub(crate) func: OneFn,
    pub(crate) arg: Tree,
}

/// A call of two arguments.
#[derive(Clone, Debug)]
pub(crate) struct TwoCall {
    pub(crate) func: TwoFn,
    pub(crate) args: Pair,
}

/// An operation of two operands.
#[derive(Clone, Debug)]
pub(crate) struct Binary {
    pub(crate) op: Op,
    pub(crate) operands: Pair,
}

/// A formula as the test writes it: its own tree, printed and read by the test, so the parser and the evaluation
/// are compared with an independent reading.
#[derive(Clone, Debug)]
pub(crate) enum Tree {
    /// A number, never negative: a sign is a [`Tree::Negate`].
    Number(f64),
    /// The name at this place of the scene's names.
    Name(usize),
    Constant(Constant),
    Negate(Box<Tree>),
    Binary(Box<Binary>),
    Power(Box<Pair>),
    One(Box<OneCall>),
    Two(Box<TwoCall>),
}

/// How a tree is printed.
#[derive(Clone, Copy, Debug)]
pub(crate) enum Layout {
    /// Every operation in parentheses.
    Full,
    /// Parentheses only where the precedence asks for them.
    Least,
}

/// The spaces between tokens.
#[derive(Clone, Copy, Debug)]
pub(crate) enum Spacing {
    Tight,
    Spaced,
}

/// The minus sign written.
#[derive(Clone, Copy, Debug)]
pub(crate) enum Minus {
    Ascii,
    /// U+2212, as a typeset page writes it.
    Typeset,
}

/// How numbers are written.
#[derive(Clone, Copy, Debug)]
pub(crate) enum Digits {
    Plain,
    Exponent,
}

/// Everything that decides the text of a tree.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Style {
    pub(crate) layout: Layout,
    pub(crate) spacing: Spacing,
    pub(crate) minus: Minus,
    pub(crate) digits: Digits,
}

/// A formula and the names it may read, each with its value.
#[derive(Clone, Debug)]
pub(crate) struct Scene {
    pub(crate) tree: Tree,
    pub(crate) names: Vec<Ident>,
    pub(crate) values: Vec<f64>,
}

impl Scene {
    /// The names with their values, as a scope.
    pub(crate) fn scope(&self) -> BTreeMap<Ident, f64> {
        self.names.iter().cloned().zip(self.values.iter().copied()).collect()
    }
}

/// The precedence of a printed form: what may stand without parentheses where.
const SUM: u8 = 1;
const PRODUCT: u8 = 2;
const UNARY: u8 = 3;
const POWER: u8 = 4;
const ATOM: u8 = 5;

impl Tree {
    /// The precedence of the tree's printed form.
    fn level(&self) -> u8 {
        match self {
            Tree::Number(_) | Tree::Name(_) | Tree::Constant(_) | Tree::One(_) | Tree::Two(_) => ATOM,
            Tree::Negate(_) => UNARY,
            Tree::Power(_) => POWER,
            Tree::Binary(binary) => match binary.op {
                Op::Add | Op::Subtract => SUM,
                Op::Multiply | Op::Divide => PRODUCT,
            },
        }
    }

    /// The text of the tree in `style`, with `names` for its names.
    pub(crate) fn print(&self, names: &[Ident], style: Style) -> String {
        let mut out = String::new();
        self.write(&Printing { names, style }, SUM, &mut out);
        out
    }

    fn write(&self, printing: &Printing<'_>, least: u8, out: &mut String) {
        let wrap = match printing.style.layout {
            Layout::Full => self.level() < ATOM,
            Layout::Least => self.level() < least,
        };
        if wrap {
            out.push('(');
        }
        self.write_bare(printing, out);
        if wrap {
            out.push(')');
        }
    }

    fn write_bare(&self, printing: &Printing<'_>, out: &mut String) {
        let gap = match printing.style.spacing {
            Spacing::Tight => "",
            Spacing::Spaced => " ",
        };
        match self {
            Tree::Number(value) => match printing.style.digits {
                Digits::Plain => write!(out, "{value}").unwrap(),
                Digits::Exponent => write!(out, "{value:e}").unwrap(),
            },
            Tree::Name(at) => out.push_str(printing.names[*at].as_str()),
            Tree::Constant(constant) => out.push_str(match constant {
                Constant::Pi => "pi",
                Constant::Tau => "tau",
                Constant::E => "e",
            }),
            Tree::Negate(inner) => {
                out.push(printing.minus());
                inner.write(printing, UNARY, out);
            }
            Tree::Binary(binary) => {
                let (sign, left, right) = match binary.op {
                    Op::Add => ('+', SUM, PRODUCT),
                    Op::Subtract => (printing.minus(), SUM, PRODUCT),
                    Op::Multiply => ('*', PRODUCT, UNARY),
                    Op::Divide => ('/', PRODUCT, UNARY),
                };
                binary.operands.left.write(printing, left, out);
                out.push_str(gap);
                out.push(sign);
                out.push_str(gap);
                binary.operands.right.write(printing, right, out);
            }
            Tree::Power(pair) => {
                pair.left.write(printing, ATOM, out);
                out.push_str(gap);
                out.push('^');
                out.push_str(gap);
                pair.right.write(printing, UNARY, out);
            }
            Tree::One(call) => {
                out.push_str(one_name(call.func));
                out.push('(');
                call.arg.write(printing, SUM, out);
                out.push(')');
            }
            Tree::Two(call) => {
                out.push_str(match call.func {
                    TwoFn::Min => "min",
                    TwoFn::Max => "max",
                });
                out.push('(');
                call.args.left.write(printing, SUM, out);
                out.push(',');
                out.push_str(gap);
                call.args.right.write(printing, SUM, out);
                out.push(')');
            }
        }
    }

    /// The value of the tree with `values` for its names, read by the test as the language defines it:
    /// trigonometry in degrees, operations left to right; not finite where the language refuses.
    pub(crate) fn value(&self, values: &[f64]) -> f64 {
        match self {
            Tree::Number(value) => *value,
            Tree::Name(at) => values[*at],
            Tree::Constant(Constant::Pi) => std::f64::consts::PI,
            Tree::Constant(Constant::Tau) => std::f64::consts::TAU,
            Tree::Constant(Constant::E) => std::f64::consts::E,
            Tree::Negate(inner) => -inner.value(values),
            Tree::Binary(binary) => {
                let left = binary.operands.left.value(values);
                let right = binary.operands.right.value(values);
                match binary.op {
                    Op::Add => left + right,
                    Op::Subtract => left - right,
                    Op::Multiply => left * right,
                    Op::Divide => left / right,
                }
            }
            Tree::Power(pair) => pair.left.value(values).powf(pair.right.value(values)),
            Tree::One(call) => one_value(call.func, call.arg.value(values)),
            Tree::Two(call) => {
                let left = call.args.left.value(values);
                let right = call.args.right.value(values);
                match call.func {
                    TwoFn::Min => left.min(right),
                    TwoFn::Max => left.max(right),
                }
            }
        }
    }

    /// The places of the names the tree reads, in written order, a name read twice listed twice.
    pub(crate) fn names(&self, found: &mut Vec<usize>) {
        match self {
            Tree::Number(_) | Tree::Constant(_) => {}
            Tree::Name(at) => found.push(*at),
            Tree::Negate(inner) => inner.names(found),
            Tree::Binary(binary) => {
                binary.operands.left.names(found);
                binary.operands.right.names(found);
            }
            Tree::Power(pair) => {
                pair.left.names(found);
                pair.right.names(found);
            }
            Tree::One(call) => call.arg.names(found),
            Tree::Two(call) => {
                call.args.left.names(found);
                call.args.right.names(found);
            }
        }
    }
}

/// What a printing needs besides the tree.
struct Printing<'a> {
    names: &'a [Ident],
    style: Style,
}

impl Printing<'_> {
    fn minus(&self) -> char {
        match self.style.minus {
            Minus::Ascii => '-',
            Minus::Typeset => '\u{2212}',
        }
    }
}

fn one_name(func: OneFn) -> &'static str {
    match func {
        OneFn::Sin => "sin",
        OneFn::Cos => "cos",
        OneFn::Tan => "tan",
        OneFn::Asin => "asin",
        OneFn::Acos => "acos",
        OneFn::Atan => "atan",
        OneFn::Sqrt => "sqrt",
        OneFn::Abs => "abs",
        OneFn::Floor => "floor",
        OneFn::Ceil => "ceil",
        OneFn::Round => "round",
        OneFn::Ln => "ln",
    }
}

fn one_value(func: OneFn, x: f64) -> f64 {
    match func {
        OneFn::Sin => x.to_radians().sin(),
        OneFn::Cos => x.to_radians().cos(),
        OneFn::Tan => x.to_radians().tan(),
        OneFn::Asin => x.asin().to_degrees(),
        OneFn::Acos => x.acos().to_degrees(),
        OneFn::Atan => x.atan().to_degrees(),
        OneFn::Sqrt => x.sqrt(),
        OneFn::Abs => x.abs(),
        OneFn::Floor => x.floor(),
        OneFn::Ceil => x.ceil(),
        OneFn::Round => x.round(),
        OneFn::Ln => x.ln(),
    }
}

/// A number written in a formula: zero, small, ordinary, whole, huge.
pub(crate) fn plain_number() -> BoxedStrategy<f64> {
    prop_oneof![Just(0.0), 1e-9..1.0_f64, 0.0..1e4_f64, (0..10_000_u32).prop_map(f64::from), 1e4..1e300_f64].boxed()
}

/// A finite float over the whole range, the edges as often as the ordinary: zero of either sign, the smallest and
/// largest, subnormals, and every bit pattern that is finite.
pub(crate) fn any_finite() -> BoxedStrategy<f64> {
    prop_oneof![
        Just(0.0),
        Just(-0.0),
        Just(f64::MIN_POSITIVE),
        Just(f64::MAX),
        Just(f64::MIN),
        -1e6..1e6_f64,
        -1e-3..1e-3_f64,
        any::<f64>().prop_filter("finite", |x| x.is_finite()),
    ]
    .boxed()
}

/// A float that may not be finite.
pub(crate) fn any_float() -> BoxedStrategy<f64> {
    prop_oneof![8 => any_finite(), 1 => Just(f64::NAN), 1 => Just(f64::INFINITY), 1 => Just(f64::NEG_INFINITY)].boxed()
}

/// The characters a name is made of: Latin, Cyrillic and Greek letters and `_`, digits after the first.
const FIRST: &[char] = &['a', 'b', 'w', 'x', 'E', 'P', '_', 'ш', 'и', 'Р', 'я', 'α', 'Ω'];
const NEXT: &[char] = &['a', 'e', 'i', 'n', 'Z', '_', '0', '7', 'ш', 'ь', 'Д', 'β'];

/// A name a formula can read, in any of the scripts above.
pub(crate) fn name() -> BoxedStrategy<Ident> {
    (proptest::sample::select(FIRST), proptest::collection::vec(proptest::sample::select(NEXT), 0..6))
        .prop_filter_map("a name, not a constant", |parts| {
            let text: String = std::iter::once(parts.0).chain(parts.1).collect();
            Ident::new(&text).ok()
        })
        .boxed()
}

/// One to five different names.
pub(crate) fn names() -> BoxedStrategy<Vec<Ident>> {
    proptest::collection::btree_set(name(), 1..=5).prop_map(|set| set.into_iter().collect()).boxed()
}

/// A tree over `count` names, up to a few levels deep.
fn tree(count: usize) -> BoxedStrategy<Tree> {
    let leaf = prop_oneof![
        3 => plain_number().prop_map(Tree::Number),
        3 => (0..count).prop_map(Tree::Name),
        1 => proptest::sample::select(&[Constant::Pi, Constant::Tau, Constant::E][..]).prop_map(Tree::Constant),
    ];
    leaf.prop_recursive(6, 48, 2, |inner| {
        prop_oneof![
            inner.clone().prop_map(|tree| Tree::Negate(Box::new(tree))),
            (proptest::sample::select(&OPS[..]), inner.clone(), inner.clone()).prop_map(|parts| {
                Tree::Binary(Box::new(Binary { op: parts.0, operands: Pair { left: parts.1, right: parts.2 } }))
            }),
            (inner.clone(), inner.clone())
                .prop_map(|parts| Tree::Power(Box::new(Pair { left: parts.0, right: parts.1 }))),
            (proptest::sample::select(&ONE_FNS[..]), inner.clone())
                .prop_map(|parts| Tree::One(Box::new(OneCall { func: parts.0, arg: parts.1 }))),
            (proptest::sample::select(&[TwoFn::Min, TwoFn::Max][..]), inner.clone(), inner).prop_map(|parts| {
                Tree::Two(Box::new(TwoCall { func: parts.0, args: Pair { left: parts.1, right: parts.2 } }))
            }),
        ]
    })
    .boxed()
}

/// A formula with its names and their values.
pub(crate) fn scene() -> BoxedStrategy<Scene> {
    names()
        .prop_flat_map(|names| {
            let count = names.len();
            let values = proptest::collection::vec(prop_oneof![-1e3..1e3_f64, plain_number()], count);
            (Just(names), tree(count), values)
        })
        .prop_map(|parts| Scene { names: parts.0, tree: parts.1, values: parts.2 })
        .boxed()
}

/// A style of printing.
pub(crate) fn style() -> BoxedStrategy<Style> {
    (
        proptest::sample::select(&[Layout::Full, Layout::Least][..]),
        proptest::sample::select(&[Spacing::Tight, Spacing::Spaced][..]),
        proptest::sample::select(&[Minus::Ascii, Minus::Typeset][..]),
        proptest::sample::select(&[Digits::Plain, Digits::Exponent][..]),
    )
        .prop_map(|parts| Style { layout: parts.0, spacing: parts.1, minus: parts.2, digits: parts.3 })
        .boxed()
}

/// Limits of a field: a range (an end may be infinite), whole or real, zero taken or refused.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Limits {
    pub(crate) range: Range,
    pub(crate) number: NumberKind,
    pub(crate) zero: ZeroRule,
}

/// An end of a range: ordinary, whole, zero, or none on that side.
fn end() -> BoxedStrategy<f64> {
    prop_oneof![
        -1e4..1e4_f64,
        (-100..100_i32).prop_map(f64::from),
        Just(0.0),
        Just(f64::INFINITY),
        Just(f64::NEG_INFINITY)
    ]
    .boxed()
}

/// Generated limits.
pub(crate) fn limits() -> BoxedStrategy<Limits> {
    (
        end(),
        end(),
        proptest::sample::select(&[NumberKind::Real, NumberKind::Whole][..]),
        proptest::sample::select(&[ZeroRule::Takes, ZeroRule::Refused, ZeroRule::Point][..]),
    )
        .prop_filter_map("a range with a finite number in it", |parts| {
            let min = parts.0.min(parts.1);
            let max = parts.0.max(parts.1);
            let holds_a_number = min < f64::INFINITY && max > f64::NEG_INFINITY;
            let range = Range::new(min..=max).filter(|_| holds_a_number)?;
            Some(Limits { range, number: parts.2, zero: parts.3 })
        })
        .boxed()
}
