//! The arrow of a tool that sizes a wall from a face it holds - a shell's thickness, a plate's thickness, the push of a
//! face - as the released commands drew it (`face_arrow_geometry`, `cmd_arrow_ref`): out of the first face held, along
//! its outward normal, standing at the size its field holds, and dragged it moves that field. The one job owned here:
//! the arrow's spec and where it stands.

use qymcad_tool::{
    Drives, FieldKey, HandleKey, HandleKind, HandlePlace, HandleSpec, SlotKey, ToolRead, ToolState, usual,
};

use crate::common::{PartFault, bare, element_of};

/// The arrow of a face: the handle, the slot of faces it stands on and the field it drives.
#[derive(Clone, Debug)]
pub(super) struct FaceArrow {
    handle: HandleKey,
    slot: SlotKey,
    field: FieldKey,
}

impl FaceArrow {
    /// The arrow `size-arrow` standing on the first face of `slot`, driving `field`.
    pub(super) fn new(slot: &SlotKey, field: &FieldKey) -> Result<FaceArrow, PartFault> {
        Ok(FaceArrow { handle: HandleKey::new("size-arrow")?, slot: slot.clone(), field: field.clone() })
    }

    /// The spec of the arrow: free of the snap, as the released arrows of a command were.
    pub(super) fn spec(&self) -> HandleSpec {
        HandleSpec::of_command(&self.handle, HandleKind::Arrow, Drives::Field(self.field.clone()))
    }

    /// Where the arrow stands: out of the centre of the first face held along its outward normal, at the size the field
    /// reads (zero for a field that reads no number). None before a face is held, or for a face that is not flat.
    pub(super) fn places(&self, state: &ToolState, read: &ToolRead<'_>) -> Vec<HandlePlace> {
        let Some(element) = state.values(&self.slot).iter().find_map(element_of) else { return Vec::new() };
        let Some(face) = read.facts.face_place(element.sub.body(), &bare(element.sub.name())) else {
            return Vec::new();
        };
        let size = usual::field_number(state, &self.field, read).unwrap_or(0.0);
        vec![HandlePlace {
            item: qymcad_tool::HandleItem::Whole,
            rate: qymcad_tool::HandleRate::AsDragged,
            handle: self.handle.clone(),
            at: face.origin + face.normal.get() * size,
            dir: face.normal,
        }]
    }
}
