//! WHAT AN OPERATION MADE IN THE CHAIN OF REAL USE HOLDS of what was chosen in its box: a contour led in by an arc, a
//! facing staying down between levels, a pocket cleared adaptive. The one job owned here: those checks of the records
//! made.

use qymcad_cam::{ContourSide, FeedHeight, OpLead, OperationKind};
use qymcad_phrase::key;
use qymcad_toolpath::{Between, ClearBy};

use crate::driver::Driver;
use crate::error::DriverError;
use crate::fixture::machining::machining_section;

/// Whether the contour made runs inside, as its arrow was clicked, and is led onto its passes by an arc, as chosen in
/// its box.
pub(super) fn led_in_by_an_arc(driver: &Driver) -> Result<(), DriverError> {
    let by_an_arc = |kind: &OperationKind| match kind {
        OperationKind::Contour(made) => made.side == ContourSide::Inside && matches!(made.lead_in, OpLead::Arc { .. }),
        OperationKind::Pocket(_)
        | OperationKind::Slot(_)
        | OperationKind::Flats(_)
        | OperationKind::Face(_)
        | OperationKind::Drill(_)
        | OperationKind::Bore(_)
        | OperationKind::Thread(_)
        | OperationKind::Engrave(_)
        | OperationKind::VCarve(_)
        | OperationKind::Surface(_)
        | OperationKind::Chamfer(_) => false,
    };
    let section = machining_section(driver).ok_or(DriverError::NotRunning)?;
    if section.operations().any(|entry| by_an_arc(&entry.op.kind)) {
        Ok(())
    } else {
        Err(DriverError::NoSuchWords { words: driver.say(key!("cam-lead-in")) })
    }
}

/// Whether the facing made stays down between levels, as chosen in its box.
pub(super) fn faced_staying_down(driver: &Driver) -> Result<(), DriverError> {
    let section = machining_section(driver).ok_or(DriverError::NotRunning)?;
    let stays = section
        .operations()
        .any(|entry| matches!(&entry.op.kind, OperationKind::Face(made) if made.between == Between::StayDown));
    if stays { Ok(()) } else { Err(DriverError::NoSuchWords { words: driver.say(key!("cam-between")) }) }
}

/// Whether the facing made feeds from a height of its own, as typed in its box.
pub(super) fn faced_from_its_feed_height(driver: &Driver) -> Result<(), DriverError> {
    let section = machining_section(driver).ok_or(DriverError::NotRunning)?;
    let typed = section.operations().any(
        |entry| matches!(&entry.op.kind, OperationKind::Face(made) if matches!(made.heights.feed, FeedHeight::At(_))),
    );
    if typed { Ok(()) } else { Err(DriverError::NoSuchWords { words: driver.say(key!("cam-feed-height")) }) }
}

/// Whether the pocket made clears its floor adaptive, as chosen in its box.
pub(super) fn cleared_adaptive(driver: &Driver) -> Result<(), DriverError> {
    let section = machining_section(driver).ok_or(DriverError::NotRunning)?;
    let found: Vec<ClearBy> = section
        .operations()
        .filter_map(|entry| match &entry.op.kind {
            OperationKind::Pocket(made) => Some(made.clearing),
            OperationKind::Contour(_)
            | OperationKind::Slot(_)
            | OperationKind::Flats(_)
            | OperationKind::Face(_)
            | OperationKind::Drill(_)
            | OperationKind::Bore(_)
            | OperationKind::Thread(_)
            | OperationKind::Engrave(_)
            | OperationKind::VCarve(_)
            | OperationKind::Surface(_)
            | OperationKind::Chamfer(_) => None,
        })
        .collect();
    if found == [ClearBy::Adaptive] { Ok(()) } else { Err(DriverError::NotCleared { found }) }
}
