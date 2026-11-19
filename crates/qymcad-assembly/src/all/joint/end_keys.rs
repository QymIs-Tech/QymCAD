//! The codes of the two ends of a joint reopened: the pick of its secondary axis and its arm, the end as reopened,
//! the switch back to the derived axis, the quarter turn, where on its anchor it stands, its turn and its offsets.

use qymcad_ops::JointEnd;
use qymcad_tool::{FactKey, FieldKey, ModeKey, PressKey, SlotKey, SwitchKey};

use crate::common::KitFault;

/// The codes of one end of a reopened joint: the pick of its secondary axis, the switch back to the derived one, the
/// quarter turn, where on its anchor it stands, its turn and its offsets.
pub(super) struct EndKeys {
    /// Which end.
    pub(super) end: JointEnd,
    /// The pick of its secondary axis.
    pub(super) axis: SlotKey,
    /// The pick of the axis armed: the next click goes to the axis of this end, as the released "Pick axis" did.
    pub(super) aim: SwitchKey,
    /// The connector the end stood on when the joint was reopened, kept out of sight: what Esc puts back on an end
    /// picked anew.
    pub(super) was: SlotKey,
    /// The secondary axis derived from the anchor again.
    pub(super) auto: SwitchKey,
    /// A quarter turn added to its turn.
    pub(super) roll: PressKey,
    /// Where on the anchor it stands.
    pub(super) point: ModeKey,
    /// Its turn.
    pub(super) turn: FieldKey,
    /// Its offset along X.
    pub(super) x: FieldKey,
    /// Its offset along Y.
    pub(super) y: FieldKey,
    /// Its offset along Z.
    pub(super) z: FieldKey,
    /// The fact of an end whose anchor has a length along its axis.
    pub(super) extent: FactKey,
    /// The fact of an end whose secondary axis was picked.
    pub(super) along: FactKey,
    /// The fact of an end of a new joint picked on geometry, so the joint makes its connector and its numbers go to
    /// it (a connector picked by its row keeps its own).
    pub(super) fresh: FactKey,
}

impl EndKeys {
    /// The codes of the end `end` of a joint.
    pub(super) fn of(end: JointEnd) -> Result<EndKeys, KitFault> {
        match end {
            JointEnd::First => EndKeys::new(&EndCodes {
                end: JointEnd::First,
                extent: "extent-a",
                along: "along-a",
                fresh: "new-a",
                axis: "axis-a",
                aim: "aim-axis-a",
                was: "was-a",
                auto: "auto-a",
                roll: "roll-a",
                point: "point-a",
                turn: "a-turn",
                x: "a-x",
                y: "a-y",
                z: "a-z",
            }),
            JointEnd::Second => EndKeys::new(&EndCodes {
                end: JointEnd::Second,
                extent: "extent-b",
                along: "along-b",
                fresh: "new-b",
                axis: "axis-b",
                aim: "aim-axis-b",
                was: "was-b",
                auto: "auto-b",
                roll: "roll-b",
                point: "point-b",
                turn: "b-turn",
                x: "b-x",
                y: "b-y",
                z: "b-z",
            }),
        }
    }
}

/// The codes of one end.
struct EndCodes {
    end: JointEnd,
    extent: &'static str,
    along: &'static str,
    fresh: &'static str,
    axis: &'static str,
    aim: &'static str,
    was: &'static str,
    auto: &'static str,
    roll: &'static str,
    point: &'static str,
    turn: &'static str,
    x: &'static str,
    y: &'static str,
    z: &'static str,
}

impl EndKeys {
    fn new(codes: &EndCodes) -> Result<EndKeys, KitFault> {
        Ok(EndKeys {
            end: codes.end,
            axis: SlotKey::new(codes.axis)?,
            aim: SwitchKey::new(codes.aim)?,
            was: SlotKey::new(codes.was)?,
            auto: SwitchKey::new(codes.auto)?,
            roll: PressKey::new(codes.roll)?,
            point: ModeKey::new(codes.point)?,
            turn: FieldKey::new(codes.turn)?,
            x: FieldKey::new(codes.x)?,
            y: FieldKey::new(codes.y)?,
            z: FieldKey::new(codes.z)?,
            extent: FactKey::new(codes.extent)?,
            along: FactKey::new(codes.along)?,
            fresh: FactKey::new(codes.fresh)?,
        })
    }
}
