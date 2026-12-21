//! THE TICKS OF THE SETUPS AND OPERATIONS of the plan, as the tree of the CAD ticks its bodies and components: a setup
//! unticked shows no stock, no zero and no path; an operation unticked shows no path. A tick is the person's tick of
//! the item of its record, kept by the one door of the ticks (`BenchAsk::HandShow`, read back through
//! [`qymcad_tool::SketchEyes::hand_ticked`]): for the document open, not saved, no step. The one job owned here: which
//! setups and operations the view leaves out, the tick a row of the plan shows, and the tick a press turns.

use qymcad_cam::{OperationEntry, OperationId, SetupId};
use qymcad_doc::{ItemRef, Visibility};
use qymcad_scene::HandShown;
use qymcad_tool::{BenchAsk, ItemTick, ListPicked, SketchEyes};

use crate::named::{Named, OperationSort, RowSort, SectionRecord, SetupSort, item_of, record_picked};

/// What the view leaves out, read off the person's ticks.
#[derive(Clone, Copy)]
pub(crate) struct Hidden<'a> {
    eyes: &'a dyn SketchEyes,
}

impl<'a> Hidden<'a> {
    /// The ticks as `eyes` holds them.
    pub(crate) fn of(eyes: &'a dyn SketchEyes) -> Hidden<'a> {
        Hidden { eyes }
    }

    /// How the person ticked the item of `named`: shown where they never did.
    fn seen<R: SectionRecord>(self, named: Named<R>) -> Visibility {
        self.eyes.hand_ticked(&ItemRef::Laid(item_of(named))).unwrap_or(Visibility::Shown)
    }

    /// Whether the stock, the zero and the paths of `setup` are left out.
    pub(crate) fn setup_hidden(self, setup: SetupId) -> bool {
        self.seen(Named { id: setup, sort: SetupSort::Setup }) == Visibility::Hidden
    }

    /// Whether the path of the operation `entry` is left out: it, or its setup, unticked.
    pub(crate) fn path_hidden(self, entry: &OperationEntry<'_>) -> bool {
        let named = Named { id: entry.id, sort: RowSort::Operation(OperationSort::of(&entry.op.kind)) };
        self.seen(named) == Visibility::Hidden || self.setup_hidden(entry.op.setup)
    }

    /// The tick of the row of `setup`.
    pub(crate) fn setup_tick(self, setup: SetupId) -> ItemTick {
        tick_of(self.seen(Named { id: setup, sort: SetupSort::Setup }))
    }

    /// The tick of the row of the operation `named`.
    pub(crate) fn operation_tick(self, named: Named<OperationId>) -> ItemTick {
        tick_of(self.seen(named))
    }

    /// THE TICK OF THE ROW `picked` TURNED: its setup or operation shown again or left out; `None` for a row of
    /// neither.
    pub(crate) fn ticked(self, picked: &ListPicked) -> Option<BenchAsk> {
        let item = match record_picked::<SetupId>(picked) {
            Some(named) => item_of(named),
            None => item_of(record_picked::<OperationId>(picked)?),
        };
        let item = ItemRef::Laid(item);
        let visibility = match self.eyes.hand_ticked(&item).unwrap_or(Visibility::Shown) {
            Visibility::Shown => Visibility::Hidden,
            Visibility::Hidden => Visibility::Shown,
        };
        Some(BenchAsk::HandShow(HandShown { item, visibility }))
    }
}

/// The tick a row shows of `seen`.
fn tick_of(seen: Visibility) -> ItemTick {
    match seen {
        Visibility::Shown => ItemTick::On,
        Visibility::Hidden => ItemTick::Off,
    }
}
