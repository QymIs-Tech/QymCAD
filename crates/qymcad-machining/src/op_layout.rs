//! THE BOX OF AN OPERATION IN SECTIONS: the cutter and its feeds, how deep it goes, its passes, the way in and out.
//! The one job owned here: the section each field of an operation stands in, for every tool that makes one; a section
//! none of whose rows is shown is not drawn.

use qymcad_phrase::{Key, key};
use qymcad_tool::kit::builtin;
use qymcad_tool::{BoxLayout, BoxRow, BoxSection, FieldAnchor, FieldKey, Opens, ToolSpec};

use crate::cuts::{DEPTH, DIAMETER};
use crate::drills::DRILL_DIAMETER;
use crate::entry_fields;
use crate::op_coolant::COOLANT;
use crate::op_rates::{FEED, PLUNGE, SPINDLE};
use crate::op_spindle::SPINDLE_TURN;

/// A section of the box of an operation.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum OpPart {
    /// The cutter, its feeds and its speed.
    Tool,
    /// The coolant and the turn of the spindle; folded, as off and clockwise suit most cuts, so the box opened whole
    /// stays as tall as a window 800 high holds beside the part.
    Spindle,
    /// How deep it goes, the heights it travels at and feeds from, and the top of what it cuts.
    Heights,
    /// How the material is taken: the steps down and aside, the pecks and pauses of a drilling.
    Passes,
    /// Whether a roughing cuts the level floors apart and which room it cuts next; folded, as what is offered there
    /// suits most parts and the numbers of a roughing alone fill the box.
    Order,
    /// How the cutter gets into the material and out of it; folded, as what is offered there suits most cuts.
    InAndOut,
}

impl OpPart {
    /// Every section in the order of the box.
    const ALL: [OpPart; 6] =
        [OpPart::Tool, OpPart::Spindle, OpPart::Heights, OpPart::Passes, OpPart::Order, OpPart::InAndOut];

    /// The section the field `key` stands in: what is neither of the cutter, nor of the depth, nor of the way in
    /// and out says how the material is taken.
    fn of(key: &FieldKey) -> OpPart {
        match key.as_str() {
            DIAMETER | DRILL_DIAMETER | FEED | PLUNGE | SPINDLE => OpPart::Tool,
            DEPTH => OpPart::Heights,
            _ if crate::op_heights::holds(key) => OpPart::Heights,
            _ if entry_fields::holds(key) => OpPart::InAndOut,
            _ => OpPart::Passes,
        }
    }

    /// Its title.
    fn word(self) -> Key {
        match self {
            OpPart::Tool => key!("cam-tool"),
            OpPart::Spindle => key!("cam-box-spindle"),
            OpPart::Heights => key!("cam-box-heights"),
            OpPart::Passes => key!("cam-box-passes"),
            OpPart::Order => key!("cam-box-order"),
            OpPart::InAndOut => key!("cam-box-in-and-out"),
        }
    }

    /// Whether it stands open as the box opens.
    fn opens(self) -> Opens {
        match self {
            OpPart::Tool | OpPart::Heights | OpPart::Passes => Opens::Open,
            OpPart::Spindle | OpPart::Order | OpPart::InAndOut => Opens::Folded,
        }
    }
}

/// THE BOX OF THE OPERATION OF `spec` LAID IN SECTIONS, each with the fields of the spec it holds in their order, the
/// coolant and the turn of the spindle folded under the tool, the choices of the way in and out among its sizes. A
/// field at its arrow (the depth of a contour) stands there alone and takes no title.
pub(crate) fn lay_in_sections(spec: &mut ToolSpec) {
    let in_box = || spec.fields.iter().filter(|field| field.anchor == FieldAnchor::InBox);
    let fields =
        |part| in_box().filter(move |field| OpPart::of(&field.key) == part).map(|field| BoxRow::of(&field.key));
    let rows = |part: OpPart| -> Vec<BoxRow> {
        match part {
            OpPart::Tool => fields(part).collect(),
            OpPart::Heights => {
                let depth = in_box().filter(|field| field.key.as_str() == DEPTH).map(|field| BoxRow::of(&field.key));
                depth.chain(crate::op_heights::rows(spec)).chain(crate::op_zero::row(spec)).collect()
            }
            OpPart::Spindle => COOLANT.row(spec).into_iter().chain(SPINDLE_TURN.row(spec)).collect(),
            OpPart::Passes => {
                let side = crate::cut_side::row(spec).into_iter().chain(crate::helicals::THREAD_SIDE.row(spec));
                let ways = side.chain(crate::clear_fields::rows(spec)).chain(crate::aside_fields::row(spec));
                ways.chain(crate::surface_fields::rows(spec)).chain(fields(part)).collect()
            }
            OpPart::Order => crate::surface_fields::order_rows(spec).collect(),
            OpPart::InAndOut => entry_fields::rows(spec),
        }
    };
    let sections = OpPart::ALL
        .into_iter()
        .map(|part| BoxSection::titled(builtin(part.word()), part.opens(), rows(part)))
        .collect();
    spec.layout = BoxLayout { sections, foot: Vec::new() };
}
