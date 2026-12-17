//! THE BOX OF AN OPERATION IN SECTIONS: the cutter and its feeds, how deep it goes, its passes. The one job owned here:
//! the section each field of an operation stands in, for every tool that makes one; a section none of whose fields is
//! shown is not drawn.

use qymcad_phrase::{Key, key};
use qymcad_tool::kit::builtin;
use qymcad_tool::{BoxLayout, BoxRow, BoxSection, FieldAnchor, FieldKey, Opens, ToolSpec};

use crate::cuts::{DEPTH, DIAMETER};
use crate::drills::DRILL_DIAMETER;
use crate::op_coolant::coolant_row;
use crate::op_rates::{FEED, PLUNGE, SPINDLE};

/// A section of the box of an operation.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum OpPart {
    /// The cutter, its feeds and its speed.
    Tool,
    /// How deep it goes.
    Heights,
    /// How the material is taken: the steps down and aside, the pecks and pauses of a drilling.
    Passes,
}

impl OpPart {
    /// Every section in the order of the box.
    const ALL: [OpPart; 3] = [OpPart::Tool, OpPart::Heights, OpPart::Passes];

    /// The section the field `key` stands in: what is neither of the cutter nor of the depth says how the material is
    /// taken.
    fn of(key: &FieldKey) -> OpPart {
        match key.as_str() {
            DIAMETER | DRILL_DIAMETER | FEED | PLUNGE | SPINDLE => OpPart::Tool,
            DEPTH => OpPart::Heights,
            _ => OpPart::Passes,
        }
    }

    /// Its title.
    fn word(self) -> Key {
        match self {
            OpPart::Tool => key!("cam-tool"),
            OpPart::Heights => key!("cam-box-heights"),
            OpPart::Passes => key!("cam-box-passes"),
        }
    }
}

/// THE BOX OF THE OPERATION OF `spec` LAID IN SECTIONS, each with the fields of the spec it holds in their order, the
/// coolant under the speeds of the tool; every section stands open. A field at its arrow (the depth of a contour)
/// stands there alone and takes no title.
pub(crate) fn lay_in_sections(spec: &mut ToolSpec) {
    let in_box = || spec.fields.iter().filter(|field| field.anchor == FieldAnchor::InBox);
    let rows = |part| in_box().filter(move |field| OpPart::of(&field.key) == part).map(|field| BoxRow::of(&field.key));
    let coolant = |part| (part == OpPart::Tool).then(|| coolant_row(spec)).flatten();
    let sections = OpPart::ALL
        .into_iter()
        .map(|part| BoxSection::titled(builtin(part.word()), Opens::Open, rows(part).chain(coolant(part)).collect()))
        .collect();
    spec.layout = BoxLayout { sections, foot: Vec::new() };
}
