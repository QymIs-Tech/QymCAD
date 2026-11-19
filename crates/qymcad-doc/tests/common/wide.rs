//! The spec the probes of records and values judge every value by: any real number within [`LIMIT`] either way, so a
//! value a probe builds is never refused by its range unless the probe asks past it.

use qymcad_doc::{DocView, SpecSource, ValueKey};
use qymcad_value::{NumberKind, Quantity, Range, ValueSpec, ZeroRule};

/// The largest number either way the spec takes.
pub(crate) const LIMIT: f64 = 1.0e6;

/// One spec for every key: any real number within [`LIMIT`] either way.
pub(crate) struct Wide;

impl Wide {
    /// The spec of every value.
    pub(crate) fn value_spec() -> ValueSpec {
        ValueSpec {
            quantity: Quantity::Plain,
            range: Range::new(-LIMIT..=LIMIT).expect("a range"),
            number: NumberKind::Real,
            zero: ZeroRule::Takes,
        }
    }
}

impl SpecSource for Wide {
    fn spec(&self, _view: DocView<'_>, _key: &ValueKey) -> ValueSpec {
        Wide::value_spec()
    }
}
