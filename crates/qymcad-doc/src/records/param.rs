//! Global parameters: a named value the person keeps in the parameters table.

use serde::{Deserialize, Serialize};

use qymcad_value::Ident;

use crate::{Id, Value};

/// A global parameter. Its name is its identity in formulas; it is unique among all names of the document.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ParamRec {
    /// The id.
    pub id: Id<ParamRec>,
    /// The name formulas read it by.
    pub name: Ident,
    /// The value.
    pub value: Value,
    /// A note the person wrote beside it.
    pub comment: String,
}
