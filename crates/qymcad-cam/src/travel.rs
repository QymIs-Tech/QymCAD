//! THE HEIGHTS OF AN OPERATION A PERSON SETS BY HAND, whatever its kind: where the cutter travels between chains or
//! holes, where it rises to, where it feeds from and the top of what it cuts. The one job owned here: reading and
//! setting them for every kind that has them, each kept as its record keeps it - a height from its reference (the top
//! of the stock for a fresh one) of a cut, the clearance and the plane R over the top of the stock of a drilling, a
//! boring and a thread milling, which feed from that plane.

use qymcad_math::Length;
use serde::{Deserialize, Serialize};

use crate::{
    ChamferRecord, ContourRecord, DrillHeights, EngraveRecord, FaceRecord, FlatsRecord, GivenBy, HeightAt,
    HelicalHeights, OpHeights, OperationKind, PocketRecord, SlotRecord,
};

/// Where the cutter of a cut feeds down from.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub enum FeedHeight {
    /// From the retract height, wherever it is set.
    #[default]
    Retract,
    /// From a height of its own, between the retract and the top of the cut: down to it at a rapid.
    At(HeightAt),
}

impl FeedHeight {
    /// Whether it is the retract, which a file does not say.
    pub(crate) fn is_retract(&self) -> bool {
        matches!(self, FeedHeight::Retract)
    }
}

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
    /// The heights a cut along curves keeps whole; `None` for a chamfer, whose top and bottom its cone tells, and for
    /// an operation of holes.
    fn cut_heights(&self) -> Option<&OpHeights> {
        match self {
            OperationKind::Contour(ContourRecord { heights, .. })
            | OperationKind::Pocket(PocketRecord { heights, .. })
            | OperationKind::Flats(FlatsRecord { heights, .. })
            | OperationKind::Face(FaceRecord { heights, .. })
            | OperationKind::Slot(SlotRecord { heights, .. })
            | OperationKind::Engrave(EngraveRecord { heights, .. })
            | OperationKind::VCarve(EngraveRecord { heights, .. })
            | OperationKind::Surface(crate::SurfaceRecord { heights, .. }) => Some(heights),
            OperationKind::Chamfer(_) | OperationKind::Drill(_) | OperationKind::Bore(_) | OperationKind::Thread(_) => {
                None
            }
        }
    }

    /// [`OperationKind::cut_heights`], to be set.
    fn cut_heights_mut(&mut self) -> Option<&mut OpHeights> {
        match self {
            OperationKind::Contour(ContourRecord { heights, .. })
            | OperationKind::Pocket(PocketRecord { heights, .. })
            | OperationKind::Flats(FlatsRecord { heights, .. })
            | OperationKind::Face(FaceRecord { heights, .. })
            | OperationKind::Slot(SlotRecord { heights, .. })
            | OperationKind::Engrave(EngraveRecord { heights, .. })
            | OperationKind::VCarve(EngraveRecord { heights, .. })
            | OperationKind::Surface(crate::SurfaceRecord { heights, .. }) => Some(heights),
            OperationKind::Chamfer(_) | OperationKind::Drill(_) | OperationKind::Bore(_) | OperationKind::Thread(_) => {
                None
            }
        }
    }

    /// THE BOTTOM OFFERED ALONG ITS CURVES PUT IN IT: a cut whose bottom the program gave takes `bottom`; one whose
    /// bottom the person typed, and an operation that keeps no such height, stays as it is.
    pub fn offer_bottom(&mut self, bottom: HeightAt) {
        if let Some(heights) = self.cut_heights_mut()
            && heights.bottom_by == GivenBy::Offered
        {
            heights.bottom = bottom;
        }
    }

    /// THE TOP OF WHAT IT CUTS, where a person sets it; `None` for an operation of holes and for a cut of a cone, whose
    /// top is the plane of its curves: the depth of its point is told by the width from there.
    #[must_use]
    pub fn top(&self) -> Option<HeightAt> {
        if matches!(self, OperationKind::VCarve(_)) { None } else { self.cut_heights().map(|heights| heights.top) }
    }

    /// [`OperationKind::top`], to be set.
    pub fn top_mut(&mut self) -> Option<&mut HeightAt> {
        if matches!(self, OperationKind::VCarve(_)) {
            None
        } else {
            self.cut_heights_mut().map(|heights| &mut heights.top)
        }
    }

    /// WHERE IT FEEDS DOWN FROM; `None` for an operation of holes, which feeds from its plane R
    /// ([`TravelHeights::retract`]).
    #[must_use]
    pub fn feed_height(&self) -> Option<FeedHeight> {
        if let OperationKind::Chamfer(ChamferRecord { feed, .. }) = self {
            return Some(*feed);
        }
        self.cut_heights().map(|heights| heights.feed)
    }

    /// [`OperationKind::feed_height`], to be set.
    pub fn feed_height_mut(&mut self) -> Option<&mut FeedHeight> {
        if let OperationKind::Chamfer(ChamferRecord { feed, .. }) = self {
            return Some(feed);
        }
        self.cut_heights_mut().map(|heights| &mut heights.feed)
    }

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
            OperationKind::Surface(record) => record.heights.travel(),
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
            OperationKind::Surface(record) => record.heights.set_travel(travel),
            OperationKind::Bore(record) => record.heights.set_travel(travel),
            OperationKind::Thread(record) => record.heights.set_travel(travel),
            OperationKind::Drill(record) => record.heights.set_travel(travel),
        }
    }
}
