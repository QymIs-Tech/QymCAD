//! A settle that takes any real number, and a step run through it: the contracts of the tree's checks are the tree's,
//! not the operations'. Shared by the checks of the rows and of the card of a node.

use qymcad_doc::{DocView, Edit, History, OpName, Refusal, Settle, SpecSource, ValueKey};
use qymcad_phrase::{Arg, Phrase, key};
use qymcad_value::{NumberKind, Quantity, Range, ValueSpec, ZeroRule};

/// A settle that does nothing, and a spec that takes any real number.
pub(crate) struct Plain;

impl SpecSource for Plain {
    fn spec(&self, _view: DocView<'_>, _key: &ValueKey) -> ValueSpec {
        ValueSpec {
            quantity: Quantity::Plain,
            range: Range::new(-1.0e12..=1.0e12).expect("a range"),
            number: NumberKind::Real,
            zero: ZeroRule::Takes,
        }
    }
}

impl Settle for Plain {
    fn settle(&self, _edit: &mut Edit<'_>) -> Result<(), Refusal> {
        Ok(())
    }
}

/// `body` run as one step of `history`, what it answered.
pub(crate) fn run<A>(history: &mut History, body: &mut dyn FnMut(&mut Edit<'_>) -> Result<A, Refusal>) -> A {
    let name = OpName::new(Phrase::new(key!("op-test")).with("step", Arg::Text(String::from("check"))));
    history.run(name, &Plain, body).expect("the step commits").applied
}
