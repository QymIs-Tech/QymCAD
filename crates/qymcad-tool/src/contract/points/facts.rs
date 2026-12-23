//! The facts of a spec and its contract that the points and the skips of a contract are decided by.

use qymcad_doc::FeatureCode;
use qymcad_pick::{SketchKind, WantKind};

use super::super::{Aim, ContractPoint, Skip, SkipWhy, ToolContract};
use crate::{FieldSpec, FieldValue, Need, OpKind, Origin, PreviewKind, TakesBefore, ToolSpec, ToolStart, usual};

/// The facts of a spec and its contract the points and the skips are decided by.
#[derive(Clone, Copy)]
pub(super) struct Facts<'s> {
    spec: &'s ToolSpec,
    contract: &'s ToolContract,
}

impl<'s> Facts<'s> {
    pub(super) fn of(spec: &'s ToolSpec, contract: &'s ToolContract) -> Facts<'s> {
        Facts { spec, contract }
    }

    /// Whether the contract skips the typical values of the fields hidden on a fresh take: a skip of that reason
    /// stands at [`ContractPoint::ValidValues`] alone and is taken field by field.
    pub(super) fn hidden_skipped(self) -> bool {
        self.contract.skips.iter().any(|s| s.why == SkipWhy::HiddenByDefault && s.point == ContractPoint::ValidValues)
    }

    /// Whether the ordinary result reads nothing the document holds upstream: every ordinary click is a point of
    /// empty space or a button of the bar (a primitive placed at the origin, a datum given outright), so no sketch,
    /// body or record it was made from can change under it.
    pub(super) fn picks_nothing(self) -> bool {
        self.contract.picks.iter().all(|aim| matches!(aim, Aim::Space(_) | Aim::Press(_)))
    }

    pub(super) fn slots(self) -> bool {
        !self.spec.slots.is_empty()
    }

    /// Whether a slot the tool shows as it is taken must be filled: a required slot of a mode not chosen at the take
    /// (the vertex of a datum point, whose fresh take stands at coordinates) asks nothing of a fresh Enter, which
    /// applies the standing values.
    pub(super) fn required(self) -> bool {
        let fresh = self.fresh();
        self.spec.slots.iter().any(|s| s.need == Need::Required && s.shown.holds(&fresh))
    }

    /// Whether a slot the tool shows as it is taken takes the selection: a slot of a mode not chosen at the take (the
    /// curves a touching circle touches) waits for its mode, and what was selected before is no pick of it.
    pub(super) fn taken_before(self) -> bool {
        let fresh = self.fresh();
        self.spec.slots.iter().any(|s| s.before == TakesBefore::FromSelection && s.shown.holds(&fresh))
    }

    pub(super) fn fields(self) -> bool {
        !self.spec.fields.is_empty()
    }

    pub(super) fn operates(self) -> bool {
        self.spec.product.operates()
    }

    pub(super) fn previews(self) -> bool {
        self.operates()
            && matches!(self.spec.preview, PreviewKind::OfOperation | PreviewKind::Trial | PreviewKind::Gesture)
    }

    /// Whether the tool declares it may make nothing beside its node (the move of a body: a move of nothing).
    pub(super) fn may_make_nothing(self) -> bool {
        self.spec.product.each().contains(&crate::ProductKind::Nothing)
    }

    /// Whether the tool reopens a node.
    pub(super) fn reopens(self) -> bool {
        !self.spec.reopens.is_empty()
    }

    /// Whether the tool puts no node and reopens nothing.
    pub(super) fn no_node(self) -> bool {
        !self.reopens() && self.contract.node.is_none()
    }

    /// Why the tool is not reopened by a contract, when it is not: it puts no node, no command reopens the node it
    /// puts, or it reopens records of an add-on's section alone.
    pub(super) fn not_reopened(self) -> Option<SkipWhy> {
        let add_on_only = self.spec.reopens.iter().all(|kind| matches!(kind, crate::Reopens::AddOn(_)));
        if self.reopens() && add_on_only {
            Some(SkipWhy::AddOnRecord)
        } else if self.reopens() {
            None
        } else if self.contract.node.is_some() {
            Some(SkipWhy::NotReopened)
        } else {
            Some(SkipWhy::NoNode)
        }
    }

    /// Whether the tool takes a click anywhere on the sheet, so a click on a curve, a point or a dimension is a place
    /// too: a drawing whose first slot takes a place of the sheet, or a tool every slot of which does (the measure).
    pub(super) fn takes_every_click(self) -> bool {
        let sheet = |slot: &crate::SlotSpec| slot.wants.takes(WantKind::Place(qymcad_pick::PlaceKind::Sheet));
        let drawing = matches!(self.spec.flow, crate::Flow::Drawing(_)) && self.spec.slots.first().is_some_and(sheet);
        // a tool that works on what is selected (move, copy, rotate, the circular pattern): every slot that takes no
        // place of the sheet is filled from the selection at the take, so once what it works on is selected every
        // click lands in a slot that takes the sheet
        let selected_first = |slot: &crate::SlotSpec| sheet(slot) || slot.before == TakesBefore::FromSelection;
        // a tool placed in space (a primitive): a click that finds nothing it takes lands on the place under it
        let space = |slot: &crate::SlotSpec| slot.wants.takes(WantKind::Place(qymcad_pick::PlaceKind::Space));
        let placed = !self.spec.slots.is_empty() && self.spec.slots.iter().all(space);
        drawing || placed || (self.spec.slots.iter().any(sheet) && self.spec.slots.iter().all(selected_first))
    }

    /// Whether a slot of the tool takes the curves of a sketch.
    pub(super) fn takes_curves(self) -> bool {
        self.spec.slots.iter().any(|slot| slot.wants.takes(WantKind::Sketch(SketchKind::Curve)))
    }

    /// The kind of node the tool makes: the first among its kinds.
    pub(super) fn node(self) -> Option<FeatureCode> {
        self.spec.product.operations().into_iter().find_map(|kind| match kind {
            OpKind::Feature(code) => Some(code),
            OpKind::Doc
            | OpKind::Value
            | OpKind::Sketch
            | OpKind::Body
            | OpKind::Timeline
            | OpKind::Assembly
            | OpKind::Land
            | OpKind::Paste => None,
        })
    }

    /// The state of a fresh take of the tool with nothing selected.
    pub(super) fn fresh(self) -> crate::ToolState {
        usual::start_from_selection(self.spec, &ToolStart::nothing(Origin::Button))
    }

    /// Whether a field is hidden on a fresh take of the tool with nothing selected.
    pub(super) fn hidden_by_default(self, field: &FieldSpec) -> bool {
        !field.shown.holds(&self.fresh())
    }

    /// The skip of a field's values, for a contract that skips the fields hidden on a fresh take: a field hidden then
    /// that no ordinary click, mode or switch shows ([`Facts::revealable`]); `None` for any other.
    pub(super) fn hidden_skip(self, field: &FieldSpec) -> Option<SkipWhy> {
        (self.hidden_skipped() && self.hidden_by_default(field) && !self.revealable(field))
            .then_some(SkipWhy::HiddenByDefault)
    }

    /// Whether a field hidden on a fresh take is shown by the ordinary clicks and the modes and switches its condition
    /// names ([`Condition::revealable`]): the contract sets them and types into it. A field always shown is never
    /// hidden on a fresh take, and so never asked here.
    pub(super) fn revealable(self, field: &FieldSpec) -> bool {
        match &field.shown {
            crate::Shown::Always => true,
            crate::Shown::When(condition) => condition.revealable(&self.fresh()),
            crate::Shown::ByCommand => false,
        }
    }

    /// Whether the reason of a skip holds for the tool at its point: a reason tied to one point stands at it alone.
    pub(super) fn proves(self, skip: Skip) -> bool {
        Self::point_of(skip.why).is_none_or(|point| point == skip.point) && self.holds(skip.why)
    }

    /// The one point a reason of skip stands at, for a reason tied to one.
    fn point_of(why: SkipWhy) -> Option<ContractPoint> {
        match why {
            SkipWhy::TakesEveryClick | SkipWhy::ToldNotRefused => Some(ContractPoint::WrongPicks),
            SkipWhy::BroughtFromFile => Some(ContractPoint::Upstream),
            SkipWhy::HiddenByDefault => Some(ContractPoint::ValidValues),
            SkipWhy::RefusedUntilValue => Some(ContractPoint::Picks),
            SkipWhy::TolerancesOnly => Some(ContractPoint::Preview),
            SkipWhy::ListWidensPanel | SkipWhy::FramesWhatItLays => Some(ContractPoint::BarStays),
            SkipWhy::NeedsClipboard => Some(ContractPoint::CurveKinds),
            SkipWhy::PlacementStep => Some(ContractPoint::FormulaKept),
            SkipWhy::NoSlots
            | SkipWhy::AddOnRecord
            | SkipWhy::NoKey
            | SkipWhy::NoButton
            | SkipWhy::NoMenu
            | SkipWhy::TakenByGrab
            | SkipWhy::DragHeld
            | SkipWhy::NothingUpstream
            | SkipWhy::NoFields
            | SkipWhy::NoNode
            | SkipWhy::NotReopened
            | SkipWhy::NoUndo
            | SkipWhy::ViewOnly
            | SkipWhy::InputsOnly
            | SkipWhy::NothingTakenBefore
            | SkipWhy::NoKernelWork
            | SkipWhy::Words => None,
        }
    }

    /// Whether the fact behind a reason of skip holds for the tool.
    fn holds(self, why: SkipWhy) -> bool {
        match why {
            SkipWhy::NoSlots => !self.slots(),
            SkipWhy::NoKey | SkipWhy::NoButton | SkipWhy::NoMenu | SkipWhy::TakenByGrab | SkipWhy::DragHeld => false,
            SkipWhy::TakesEveryClick => self.takes_every_click(),
            SkipWhy::NothingUpstream => self.picks_nothing(),
            SkipWhy::BroughtFromFile | SkipWhy::NoKernelWork => true,
            SkipWhy::NoFields => !self.fields(),
            SkipWhy::NoNode => self.no_node(),
            SkipWhy::NotReopened => !self.reopens() && self.contract.node.is_some(),
            SkipWhy::NoUndo | SkipWhy::ViewOnly => !self.operates(),
            SkipWhy::InputsOnly => !self.previews(),
            SkipWhy::NothingTakenBefore => !self.taken_before(),
            SkipWhy::HiddenByDefault => self.hides_by_default(),
            SkipWhy::Words => self.spec.fields.iter().any(|field| field.value == FieldValue::Words),
            SkipWhy::PlacementStep => self.spec.fields.iter().any(|field| super::is_placement_step(&field.value)),
            SkipWhy::RefusedUntilValue => self.slots() && self.fields(),
            SkipWhy::TolerancesOnly => self.fields() && self.previews(),
            SkipWhy::ListWidensPanel | SkipWhy::FramesWhatItLays => self.operates(),
            SkipWhy::ToldNotRefused => self.tells_wrong_picks(),
            SkipWhy::NeedsClipboard => self.spec.product.operations().contains(&OpKind::Paste),
            SkipWhy::AddOnRecord => {
                self.reopens() && self.spec.reopens.iter().all(|kind| matches!(kind, crate::Reopens::AddOn(_)))
            }
        }
    }

    /// Whether a field of the tool is hidden on a fresh take.
    fn hides_by_default(self) -> bool {
        self.spec.fields.iter().any(|field| self.hidden_by_default(field))
    }

    /// Whether the tool has slots and none of them takes a kind: a wrong pick is told, not refused.
    fn tells_wrong_picks(self) -> bool {
        self.slots() && self.spec.slots.iter().all(|slot| slot.wants.kinds.is_empty())
    }
}
