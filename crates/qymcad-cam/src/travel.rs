//! THE TRAVEL HEIGHTS OF AN OPERATION, whatever its kind: where the cutter travels between chains or holes, and where
//! it comes down to at a rapid before it feeds. The one job owned here: reading and setting these two for every kind,
//! each kept as its record keeps it - a height from its reference (the top of the stock for a fresh one) of a cut, the
//! clearance and the plane R over the top of the stock of a drilling, a boring and a thread milling.

use qymcad_math::Length;

use crate::{DrillHeights, HelicalHeights, OpHeights, OperationKind};

/// The two heights of an operation a person sets by hand, each over its reference.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TravelHeights {
    /// Where the cutter travels between chains and holes.
    pub clearance: Length,
    /// Where it comes down to at a rapid and feeds from: the retract of a cut, the plane R of a drilling.
    pub retract: Length,
}

impl OpHeights {
    /// Its clearance and retract, each over its reference.
    fn travel(&self) -> TravelHeights {
        TravelHeights { clearance: self.clearance.offset, retract: self.retract.offset }
    }

    /// Its clearance and retract set to `travel`, each over the reference it has.
    fn set_travel(&mut self, travel: TravelHeights) {
        self.clearance.offset = travel.clearance;
        self.retract.offset = travel.retract;
    }
}

impl HelicalHeights {
    /// Its clearance and the height it comes down to at a rapid.
    fn travel(&self) -> TravelHeights {
        TravelHeights { clearance: self.clearance, retract: self.feed_above }
    }

    /// Its clearance and the height it comes down to at a rapid set to `travel`.
    fn set_travel(&mut self, travel: TravelHeights) {
        self.clearance = travel.clearance;
        self.feed_above = travel.retract;
    }
}

impl DrillHeights {
    /// Its clearance and its plane R.
    fn travel(&self) -> TravelHeights {
        TravelHeights { clearance: self.clearance, retract: self.feed_above }
    }

    /// Its clearance and its plane R set to `travel`.
    fn set_travel(&mut self, travel: TravelHeights) {
        self.clearance = travel.clearance;
        self.feed_above = travel.retract;
    }
}

impl OperationKind {
    /// ITS TRAVEL HEIGHTS, each over its reference.
    #[must_use]
    pub fn travel(&self) -> TravelHeights {
        match self {
            OperationKind::Contour(record) => record.heights.travel(),
            OperationKind::Pocket(record) => record.heights.travel(),
            OperationKind::Flats(record) => record.heights.travel(),
            OperationKind::Face(record) => record.heights.travel(),
            OperationKind::Slot(record) => record.heights.travel(),
            OperationKind::Engrave(record) | OperationKind::VCarve(record) => record.heights.travel(),
            OperationKind::Chamfer(record) => {
                TravelHeights { clearance: record.clearance.offset, retract: record.retract.offset }
            }
            OperationKind::Bore(record) => record.heights.travel(),
            OperationKind::Thread(record) => record.heights.travel(),
            OperationKind::Drill(record) => record.heights.travel(),
        }
    }

    /// ITS TRAVEL HEIGHTS SET TO `travel`, each over the reference it has.
    pub fn set_travel(&mut self, travel: TravelHeights) {
        match self {
            OperationKind::Contour(record) => record.heights.set_travel(travel),
            OperationKind::Pocket(record) => record.heights.set_travel(travel),
            OperationKind::Flats(record) => record.heights.set_travel(travel),
            OperationKind::Face(record) => record.heights.set_travel(travel),
            OperationKind::Slot(record) => record.heights.set_travel(travel),
            OperationKind::Engrave(record) | OperationKind::VCarve(record) => record.heights.set_travel(travel),
            OperationKind::Chamfer(record) => {
                record.clearance.offset = travel.clearance;
                record.retract.offset = travel.retract;
            }
            OperationKind::Bore(record) => record.heights.set_travel(travel),
            OperationKind::Thread(record) => record.heights.set_travel(travel),
            OperationKind::Drill(record) => record.heights.set_travel(travel),
        }
    }
}
