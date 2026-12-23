//! THE CENTRE OF COPIES LAID ROUND, clicked in the view: the slot that asks for it while "Round a centre" is chosen,
//! and the click read into the two fields of the centre - a round edge gives its centre, another edge its nearer end, a
//! face the point clicked, in the axes of the setup of the operations picked. The one job owned here: that slot and
//! that reading. The slot holds nothing: the fields are the one place the centre stands in, typed or clicked.

use qymcad_cam::{CamSection, OperationId, SetupId};
use qymcad_math::Point2;
use qymcad_phrase::key;
use qymcad_pick::WantKind;
use qymcad_tool::kit::KitFault;
use qymcad_tool::{
    ChoiceKey, Condition, HitAnswer, ModeIs, ModeKey, Pick, SlotKey, SlotSpec, SlotValue, ToolSpec, ToolState,
};

use crate::chain::ChainRead;
use crate::named::{SectionRecord, record_in};
use crate::path_view::setup_measured;
use crate::patterns::{CENTRE_X, CENTRE_Y, KIND, TURN};
use crate::setup_stock::one_slot;
use crate::setup_zero::part_point;
use crate::start_pick::{PointHit, in_world, space_hit};
use crate::tool_parts::with_number;

/// The slot of the centre.
pub(crate) const CENTRE: &str = "centre";

/// THE SLOT OF THE CENTRE, shown while the copies go round one and an operation is picked in `rows`: before that there
/// is no setup to measure the centre in.
///
/// # Errors
///
/// A code is no code: a fault of this crate's own data.
pub(crate) fn centre_slot(rows: &SlotKey) -> Result<SlotSpec, KitFault> {
    let round = ModeIs { group: ModeKey::new(KIND)?, choice: ChoiceKey::new(TURN)? };
    let asked = Condition::All(vec![Condition::Filled(rows.clone()), Condition::Mode(round)]);
    one_slot(CENTRE, key!("cam-copies-centre-ask"), vec![WantKind::Edge, WantKind::Face, WantKind::Laid], asked)
}

/// THE CLICK `pick` READ AS THE CENTRE of the copies of the tool of `spec` in `state`: the same tool with the centre in
/// its fields. `None` while no centre is asked, for a click on the path of an operation, and for one on no copy of a
/// part: those are the tool's own.
pub(crate) fn centre_hit(spec: &ToolSpec, state: &ToolState, pick: &Pick, read: ChainRead<'_>) -> Option<HitAnswer> {
    let on_operation = pick.on.picked().is_some_and(|on| record_in::<OperationId>(&SlotValue::Item(on)).is_some());
    if on_operation {
        return None;
    }
    let HitAnswer::Fill(put) = space_hit(spec, state, PointHit { pick, slot: CENTRE })? else { return None };
    let world = in_world(part_point(&put.value, read)?, read.section)?;
    let setup = setup_of(state, read.section)?;
    let at: Point2 = setup_measured(setup, read.section).ok()?.in_setup(world).flat();
    let state = with_number(state.clone(), CENTRE_X, at.x);
    Some(HitAnswer::Replace(Box::new(with_number(state, CENTRE_Y, at.y))))
}

/// The setup of the first operation picked in `state`: the copies lie in its axes.
fn setup_of(state: &ToolState, section: &CamSection) -> Option<SetupId> {
    let rows = SlotKey::new(OperationId::SLOT).ok()?;
    let first = state.values(&rows).iter().find_map(record_in::<OperationId>)?;
    Some(section.operation(first.id)?.setup)
}
