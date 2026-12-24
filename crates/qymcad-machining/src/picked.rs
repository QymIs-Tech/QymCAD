//! WHAT OF THE PLAN IS SELECTED: the parts, the setups, the operations, the manual steps and the clamps whose rows are.
//! The one job owned here: the selection of the program read as these records - for the menu of a row, the keys, the
//! commands that work on what is selected and the paths that stand bright.

use qymcad_cam::{CamSection, FixtureId, OperationEntry, OperationId, PartCopyId, SetupId};
use qymcad_doc::ItemRef;
use qymcad_select::Picked;

use crate::kept::OwnSection;
use crate::laid::copy_of;
use crate::named::{Named, RowSort, record_of};

/// The records of the plan selected, each in the order picked.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct PlanPicked {
    /// The parts.
    pub(crate) parts: Vec<PartCopyId>,
    /// The setups.
    pub(crate) setups: Vec<SetupId>,
    /// The operations and the manual steps.
    pub(crate) rows: Vec<Named<OperationId>>,
    /// The clamps.
    pub(crate) fixtures: Vec<Named<FixtureId>>,
}

/// The one thing of the plan selected.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum OnePicked {
    /// A part.
    Part(PartCopyId),
    /// A setup.
    Setup(SetupId),
    /// An operation or a manual step.
    Row(Named<OperationId>),
    /// A clamp.
    Fixture(Named<FixtureId>),
}

/// How a path stands in the view.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum PathLook {
    /// In its own colours.
    Bright,
    /// Aside: another is selected.
    Aside,
}

impl PlanPicked {
    /// Those of the items `items` selected whole that are of the plan of the section `own`: a face of a copy is none.
    pub(crate) fn of(items: &[Picked], own: &OwnSection) -> PlanPicked {
        let mut plan = PlanPicked::default();
        for picked in items {
            let Picked { item: ItemRef::Laid(item), sub: None } = *picked else { continue };
            if let Some(part) = copy_of(item, own) {
                plan.parts.push(part);
            } else if let Some(setup) = record_of::<SetupId>(item) {
                plan.setups.push(setup.id);
            } else if let Some(row) = record_of::<OperationId>(item) {
                plan.rows.push(row);
            } else if let Some(fixture) = record_of::<FixtureId>(item) {
                plan.fixtures.push(fixture);
            }
        }
        plan
    }

    /// The one thing selected; `None` for none or several.
    pub(crate) fn one(&self) -> Option<OnePicked> {
        match (self.parts.as_slice(), self.setups.as_slice(), self.rows.as_slice(), self.fixtures.as_slice()) {
            ([part], [], [], []) => Some(OnePicked::Part(*part)),
            ([], [setup], [], []) => Some(OnePicked::Setup(*setup)),
            ([], [], [row], []) => Some(OnePicked::Row(*row)),
            ([], [], [], [fixture]) => Some(OnePicked::Fixture(*fixture)),
            _ => None,
        }
    }

    /// How the path of `entry` stands: bright while it or its setup is selected, or nothing cut is.
    pub(crate) fn looks(&self, entry: OperationEntry<'_>) -> PathLook {
        let cut = |row: &Named<OperationId>| row.sort != RowSort::Manual;
        let none = self.setups.is_empty() && !self.rows.iter().any(cut);
        let own = self.setups.contains(&entry.op.setup) || self.rows.iter().any(|row| row.id == entry.id);
        if none || own { PathLook::Bright } else { PathLook::Aside }
    }

    /// The rows it takes in: those selected, and every row of a setup selected.
    pub(crate) fn rows_of(&self, section: &CamSection) -> Vec<Named<OperationId>> {
        let of_setups = section.rows().filter(|entry| self.setups.contains(&entry.row.setup()));
        let mut rows = self.rows.clone();
        for entry in of_setups {
            let row = Named { id: entry.id, sort: RowSort::of(entry.row) };
            if !rows.contains(&row) {
                rows.push(row);
            }
        }
        rows
    }
}
