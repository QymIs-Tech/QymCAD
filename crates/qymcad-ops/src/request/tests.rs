//! The draft of a parameter being added.

use super::{NewParam, ParamDraft};
use qymcad_doc::ValueInput;
use qymcad_value::Ident;

/// A DRAFT ASKS ITS PARAMETER ONCE BOTH ITS NAME AND ITS VALUE ARE IN, in either order.
#[test]
fn a_draft_asks_once_named_and_valued() {
    let w = Ident::new("w").expect("a name");
    let mut named_first = ParamDraft::default();
    assert_eq!(named_first.named(w.clone()), None, "a name alone asked a parameter");
    assert_eq!(
        named_first.valued(ValueInput::Literal(40.0)),
        Some(NewParam { name: w.clone(), value: ValueInput::Literal(40.0) })
    );
    let mut valued_first = ParamDraft::default();
    assert_eq!(valued_first.valued(ValueInput::Literal(40.0)), None, "a value alone asked a parameter");
    assert_eq!(valued_first.named(w.clone()), Some(NewParam { name: w, value: ValueInput::Literal(40.0) }));
}
