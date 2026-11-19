//! The snap section: what the cursor and the handles snap to while drawing and moving, in every workbench alike. The
//! one job owned here: the person's snapping choices and their factory values, so the sketch's cursor, a gizmo's
//! steps and a joint's drive read one record.
//!
//! A section of its own and not a field of a workbench: the cursor of a sketch snaps to the grid, and a body or a part
//! moved by its gizmo in 3D steps by the same grid and turns by the same angle, so one switch and two steps serve every
//! workbench.

use serde::{Deserialize, Serialize};

use crate::choice::Toggle;

/// Whether the cursor snaps beyond the points of a sketch: to the middles of lines, crossings, quadrants, places on
/// curves, the axes and the grid; and whether a handle moves in whole steps. The points of a sketch and the places
/// curves cross are snapped to always, as topology.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum SnapInference {
    /// On: the factory value.
    #[default]
    On,
    /// Off: the cursor goes where the pointer is, past the points.
    Off,
}

impl Toggle for SnapInference {
    const ON: SnapInference = SnapInference::On;
    const OFF: SnapInference = SnapInference::Off;
}

/// The step of the grid the cursor snaps to and a handle moves by, in millimetres. The range is in the row table.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct GridStep(pub f64);

impl Default for GridStep {
    /// One millimetre, the step the sketcher snapped to.
    fn default() -> GridStep {
        GridStep(1.0)
    }
}

/// The step a ring handle turns by, in degrees. The range is in the row table.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct TurnStep(pub f64);

impl Default for TurnStep {
    /// 15 deg: 24 steps to a turn, the right angle among them.
    fn default() -> TurnStep {
        TurnStep(15.0)
    }
}

/// The snap section.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct SnappingSettings {
    /// Whether the snaps beyond the points are on.
    pub inference: SnapInference,
    /// The step of the grid.
    pub grid: GridStep,
    /// The step a ring handle turns by.
    pub turn: TurnStep,
}
