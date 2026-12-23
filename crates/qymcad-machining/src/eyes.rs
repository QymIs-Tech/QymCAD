//! THE TICKS OF THE PARTS, SETUPS AND OPERATIONS of the plan, as the tree of the CAD ticks its bodies and components: a
//! part unticked shows no copy; a setup unticked shows no stock, no zero and no path; an operation unticked shows no
//! path. Each tick hides what its row stands for alone: a setup unticked leaves its parts in the view, a part its
//! setups. Setups are clamped in turn, each in the middle of the table: with one active, the parts, the stocks and the
//! paths of the others are left out whatever their ticks, so one clamping never stands over another and nothing moves
//! when the active one changes; a part of no setup is left to its tick. While a tool plays a setup, the marks laid are
//! of that one, clamped in turn whichever is active. A tick is the person's tick of the item of its
//! record or of its copy, kept by the one door of the ticks (`BenchAsk::HandShow`, read back through
//! [`qymcad_tool::SketchEyes::hand_ticked`]): for the document open, not saved, no step. The one job owned here: which
//! parts, setups and operations the view leaves out, the tick a row of the plan shows, and the tick a press turns.

use qymcad_cam::{CamSection, OperationEntry, OperationId, PartCopyId, SetupId};
use qymcad_doc::{ItemRef, LaidRef, Visibility};
use qymcad_scene::HandShown;
use qymcad_tool::{BenchAsk, ItemTick, ListPicked, SketchEyes, TickCount, WorkbenchId};

use crate::cam_step::CamStep;
use crate::kept::OwnSection;
use crate::laid::copy_item;
use crate::named::{Named, OperationSort, RowSort, SetupSort, item_of, put_of, record_picked, request_on};
use crate::plan::{PlanFolder, part_picked};

/// What the view leaves out, read off the person's ticks.
#[derive(Clone, Copy)]
pub(crate) struct Hidden<'a> {
    eyes: &'a dyn SketchEyes,
    /// The section whose copies are ticked.
    own: &'a OwnSection,
    /// What it holds: the parts and setups a folder turns.
    section: &'a CamSection,
    /// The setup a tool in hand plays, clamped in place of the active one.
    played: Option<SetupId>,
}

impl<'a> Hidden<'a> {
    /// The ticks as `eyes` holds them, of the records and copies of `own`, which holds `section`.
    pub(crate) fn of(eyes: &'a dyn SketchEyes, own: &'a OwnSection, section: &'a CamSection) -> Hidden<'a> {
        Hidden { eyes, own, section, played: None }
    }

    /// The same with the setup `played` clamped in place of the active one; as it was with none played.
    pub(crate) fn playing(self, played: Option<SetupId>) -> Hidden<'a> {
        Hidden { played, ..self }
    }

    /// How the person ticked the item `laid`: shown where they never touched it.
    fn seen(self, laid: LaidRef) -> Visibility {
        self.eyes.hand_ticked(&ItemRef::Laid(laid)).unwrap_or(Visibility::Shown)
    }

    /// Whether the person unticked the item `laid`.
    fn off(self, laid: LaidRef) -> bool {
        self.seen(laid) == Visibility::Hidden
    }

    /// Whether the copy of `part` is left out: its row unticked, or it is clamped in setups none of which is the
    /// active one.
    pub(crate) fn copy_hidden(self, part: PartCopyId) -> bool {
        self.off(copy_item(self.own, part)) || self.of_another_setup(part)
    }

    /// Whether `part` is clamped in some setup of the section but not in the active one.
    pub(crate) fn of_another_setup(self, part: PartCopyId) -> bool {
        self.setup_of_part_away(part).is_some()
    }

    /// The first setup clamping `part` when none of the setups clamping it is the active one.
    fn setup_of_part_away(self, part: PartCopyId) -> Option<SetupId> {
        let active = self.section.active_setup()?;
        if active.setup.parts.contains(&part) {
            return None;
        }
        self.section.setups().find(|entry| entry.setup.parts.contains(&part)).map(|entry| entry.id)
    }

    /// Whether `setup` is another than the one clamped: the one played, else the active one.
    fn away(self, setup: SetupId) -> bool {
        let clamped = self.played.or_else(|| self.section.active_setup().map(|active| active.id));
        clamped.is_some_and(|clamped| clamped != setup)
    }

    /// Whether the stock, the zero and the paths of `setup` are left out: its row unticked, or it is not the active
    /// setup.
    pub(crate) fn setup_hidden(self, setup: SetupId) -> bool {
        self.off(setup_item(setup)) || self.away(setup)
    }

    /// Whether the path of the operation `entry` is left out: it, or its setup, unticked.
    pub(crate) fn path_hidden(self, entry: &OperationEntry<'_>) -> bool {
        let named = Named { id: entry.id, sort: RowSort::Operation(OperationSort::of(&entry.op.kind)) };
        self.off(item_of(named)) || self.setup_hidden(entry.op.setup)
    }

    /// The tick of the row of `part`: off while the setups clamping it are not active, as the view leaves it out.
    pub(crate) fn part_tick(self, part: PartCopyId) -> ItemTick {
        if self.of_another_setup(part) {
            return ItemTick::Off;
        }
        tick_of(self.seen(copy_item(self.own, part)))
    }

    /// The tick of the row of `setup`: off while it is not the active one, as the view leaves it out.
    pub(crate) fn setup_tick(self, setup: SetupId) -> ItemTick {
        if self.away(setup) {
            return ItemTick::Off;
        }
        tick_of(self.seen(setup_item(setup)))
    }

    /// The tick of the row of the operation `named` of the setup `setup`: off while that is not the active one.
    pub(crate) fn operation_tick(self, named: Named<OperationId>, setup: SetupId) -> ItemTick {
        if self.away(setup) {
            return ItemTick::Off;
        }
        tick_of(self.seen(item_of(named)))
    }

    /// THE SETUP A TICK PRESSED ON `picked` MAKES ACTIVE: of a row the view leaves out because its setup is not the
    /// active one - the setup, an operation of it, a part it alone clamps - the setup; `None` for any other row.
    fn setup_to_activate(self, picked: &ListPicked) -> Option<SetupId> {
        if let Some(named) = record_picked::<SetupId>(picked) {
            return self.away(named.id).then_some(named.id);
        }
        if let Some(named) = record_picked::<OperationId>(picked) {
            let setup = self.section.operation(named.id)?.setup;
            return self.away(setup).then_some(setup);
        }
        self.setup_of_part_away(part_picked(picked)?)
    }

    /// THE STEP THAT MAKES ACTIVE THE SETUP OF THE ROW `picked` on the bench `bench`, where the view leaves the row out
    /// because its setup is not the active one ([`Hidden::setup_to_activate`]): what a tick pressed on it and a double
    /// click that opens it ask first. `None` for a row of the active setup or of none.
    pub(crate) fn activation(self, picked: &ListPicked, bench: &WorkbenchId) -> Option<BenchAsk> {
        let setup = self.setup_to_activate(picked)?;
        let put = put_of(Named { id: setup, sort: SetupSort::Setup })?;
        request_on(bench, CamStep::ActivateSetup, vec![put]).map(BenchAsk::Section)
    }

    /// The items the rows of `folder` stand for, in their order.
    fn folder_items(self, folder: PlanFolder) -> Vec<LaidRef> {
        match folder {
            PlanFolder::Parts => self.section.parts().map(|entry| copy_item(self.own, entry.id)).collect(),
            PlanFolder::Setups => self.section.setups().map(|entry| setup_item(entry.id)).collect(),
        }
    }

    /// How many rows of `folder` are ticked, of how many: the tick of the folder over theirs.
    pub(crate) fn folder_count(self, folder: PlanFolder) -> TickCount {
        let items = self.folder_items(folder);
        let ticked = items.iter().filter(|laid| !self.off(**laid)).count();
        TickCount { ticked, of: items.len() }
    }

    /// THE TICK OF THE ROW `picked` TURNED: of a row left out because its setup is not the active one, that setup made
    /// active as one step on the bench `bench` ([`Hidden::setup_to_activate`]); else its part, setup or operation
    /// shown again or left out; of a folder, every row under it shown where all were ticked off or some, else every
    /// one left out, as a heading of the tree of the CAD does; nothing for a row of none of them.
    pub(crate) fn ticked(self, picked: &ListPicked, bench: &WorkbenchId) -> Vec<BenchAsk> {
        if self.setup_to_activate(picked).is_some() {
            return self.activation(picked, bench).into_iter().collect();
        }
        if let Some(folder) = PlanFolder::picked(picked) {
            let visibility = match self.folder_count(folder).tick() {
                ItemTick::On => Visibility::Hidden,
                ItemTick::Off | ItemTick::Partly | ItemTick::Absent => Visibility::Shown,
            };
            let turned = self
                .folder_items(folder)
                .into_iter()
                .filter(|laid| self.off(*laid) != (visibility == Visibility::Hidden));
            return turned
                .map(|laid| BenchAsk::HandShow(HandShown { item: ItemRef::Laid(laid), visibility }))
                .collect();
        }
        self.row_ticked(picked).into_iter().collect()
    }

    /// The tick of the row `picked` of a part, a setup or an operation turned.
    fn row_ticked(self, picked: &ListPicked) -> Option<BenchAsk> {
        let laid = match record_picked::<SetupId>(picked) {
            Some(named) => item_of(named),
            None => match record_picked::<OperationId>(picked) {
                Some(named) => item_of(named),
                None => copy_item(self.own, part_picked(picked)?),
            },
        };
        let visibility = if self.off(laid) { Visibility::Shown } else { Visibility::Hidden };
        Some(BenchAsk::HandShow(HandShown { item: ItemRef::Laid(laid), visibility }))
    }
}

/// The item the row of `setup` stands for.
pub(crate) fn setup_item(setup: SetupId) -> LaidRef {
    item_of(Named { id: setup, sort: SetupSort::Setup })
}

/// The tick a row shows of `seen`.
fn tick_of(seen: Visibility) -> ItemTick {
    match seen {
        Visibility::Shown => ItemTick::On,
        Visibility::Hidden => ItemTick::Off,
    }
}
