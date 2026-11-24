//! The elements an expansion of a pick found, given to a slot whole ([`super::ToolEvent::Described`]). The one job
//! owned here: they replace what the slot held, each taken only when the slot takes its kind, as many as the slot
//! takes, so a slot of one takes the first and a slot of a few its first few.

use qymcad_doc::TopoKind;
use qymcad_pick::WantKind;

use super::step::{drop_item, unknown};
use super::{DescribedFill, HostEffect, HostView, ToolHost, refresh};
use crate::{SlotFill, SlotValue, Takes};

/// The slot filled with the elements found.
pub(super) fn filled(host: &mut ToolHost, fill: DescribedFill, view: &HostView<'_>) -> Vec<HostEffect> {
    let Some(held) = host.held.as_mut() else {
        return Vec::new();
    };
    let Some(slot) = held.tool.spec().slot(&fill.slot) else {
        return unknown(held, fill.slot.as_str());
    };
    let most = match slot.takes {
        Takes::One => 1,
        Takes::Many { max: Some(most) } | Takes::Exactly { count: most } => usize::try_from(most).unwrap_or(usize::MAX),
        Takes::Many { max: None } => usize::MAX,
    };
    let wants = slot.wants.clone();
    let values: Vec<SlotValue> = fill
        .items
        .into_iter()
        .filter(|picked| {
            picked.sub.is_some_and(|sub| match sub.kind() {
                TopoKind::Face => wants.takes(WantKind::Face),
                TopoKind::Edge => wants.takes(WantKind::Edge),
                TopoKind::Vertex => wants.takes(WantKind::AnyVertex),
            })
        })
        .take(most)
        .map(SlotValue::Item)
        .collect();
    if values.is_empty() {
        return Vec::new();
    }
    let slot = match &fill.query {
        Some(query) => SlotFill::described(values, query.clone()),
        None => SlotFill::of(values),
    };
    let _was = held.state.slots.insert(fill.slot.clone(), slot);
    drop_item(held, &fill.slot, None);
    refresh::refresh(host, view)
}
