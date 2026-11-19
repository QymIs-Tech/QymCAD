//! The side a joint meets on and the arrangement it holds as built, decided by the operation that makes the joint or
//! changes what it stands on.
//!
//! Chosen again on every solve, while the joint itself moves the placement it is chosen from, the side depends on its
//! own consequence: measured on a machine document, a slider with 150 mm of travel read -310, -310, -10 over three
//! solves, the body swinging 300 mm as the side flipped. So the operation takes the side nearest to how the bodies
//! are seen now ([`nearest_side`], the solver's one rule) and writes it; from then on it changes only by the
//! person's request. A joint held as built has no side: the declared placement is complete, and a side laid on top
//! of it turned a body inside out (measured: 180.000 deg and 908.204 mm of travel with its spindle).
//!
//! The frame of a connector in the world is read from its records where they hold it whole (the origin and the base
//! planes of its component, its facing, its offsets and its turn), else from the derived facts for a connector on a
//! face, an edge or a vertex, or with a secondary axis picked on geometry: the built frame of the connector
//! ([`DerivedFacts::connector_frame`]) when the edit has not changed its record, and for one made or re-anchored in
//! the same step the frame its anchor gives on the body as last built ([`DerivedFacts::anchor_frame`]) with its
//! records' facing, offsets and turn laid on it. A joint is left [`JointSide::Undecided`] (the solve takes the nearest
//! side) only when the body under its anchor is not built yet.

use qymcad_doc::{
    AnyId, Axis3, ConnectorAnchor, ConnectorFacing, ConnectorField, ConnectorRec, ConnectorValue, DocView, Evaluation,
    Id, JointHold, JointRec, JointSide, SecondaryAxis, SideChoice, SideFacing, SideRoll, Value, ValueInput, ValueKey,
};
use qymcad_math::{Angle, Frame3, Placement, Rotation3, Unit3, Vec3};
use qymcad_solver::assembly::{Side, WorldFrames, nearest_side};

use crate::seen::seen_world;
use crate::{AnchorAsk, DerivedFacts};

/// The two connectors of a joint, first and second.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Ends {
    /// The first connector.
    pub(super) first: Id<ConnectorRec>,
    /// The second connector.
    pub(super) second: Id<ConnectorRec>,
}

/// What deciding a side reads: the draft, the revision the edit started from, where the bodies are seen and the
/// connectors built, and the numbers of the connectors' offsets and turns.
#[derive(Clone, Copy)]
pub(super) struct SideReading<'a> {
    /// The draft as it stands, with any connector made or changed in the same step.
    pub(super) view: DocView<'a>,
    /// The revision the edit started from: the facts are of its rebuild.
    pub(super) base: DocView<'a>,
    /// Where the last solve put the components and the connectors.
    pub(super) facts: &'a dyn DerivedFacts,
    /// The values of the revision the edit started from.
    pub(super) evaluation: &'a Evaluation,
}

impl SideReading<'_> {
    /// The side a joint between `ends` held by `hold` meets on.
    pub(super) fn side(&self, ends: Ends, hold: &JointHold) -> JointSide {
        match hold {
            JointHold::AsBuilt { .. } => {
                JointSide::Decided(SideChoice { facing: SideFacing::Kept, roll: SideRoll::Kept })
            }
            JointHold::Align => match self.frames(ends) {
                Some(frames) => JointSide::Decided(side_between(frames)),
                None => JointSide::Undecided,
            },
        }
    }

    /// The arrangement of `ends` as the bodies stand now, held as built: the second frame in the first, which is what
    /// the rebuild lays on the first frame ([`JointHold::AsBuilt`]). `None` when a frame is not known, or the
    /// arrangement is not finite.
    pub(super) fn as_built_now(&self, ends: Ends) -> Option<JointHold> {
        as_built_hold(self.frames(ends)?)
    }

    /// The world frames of both ends, when both are known.
    fn frames(&self, ends: Ends) -> Option<WorldFrames> {
        let first = self.world(ends.first)?;
        let second = self.world(ends.second)?;
        Some(WorldFrames { first, second })
    }

    /// The frame of a connector in the world: from its records when they hold it whole; as the latest rebuild built it
    /// when the edit has not changed the connector since; else, for a connector on geometry made or re-anchored in this
    /// step, the frame its anchor gives on the body as last built ([`DerivedFacts::anchor_frame`]) with the
    /// connector's facing, offsets and turn laid on it.
    fn world(&self, connector: Id<ConnectorRec>) -> Option<Placement> {
        let record = self.view.connector(connector)?;
        if let Some(local) = self.local(record) {
            let owner = seen_world(self.view, self.facts, AnyId::Connector(connector)).ok()?;
            return Some(local.then(owner));
        }
        if self.base.connector(connector) == Some(record) {
            return self.facts.connector_frame(connector).map(Frame3::placement);
        }
        let ask = AnchorAsk {
            owner: record.owner,
            anchor: &record.anchor,
            point: record.point,
            secondary: &record.secondary,
        };
        let anchor = self.facts.anchor_frame(ask)?;
        Some(self.dressing(record)?.then(anchor.placement()))
    }

    /// The frame of a connector in its component, when its records hold it: the anchor's axes with the connector's
    /// dressing on them ([`SideReading::dressing`]). `None` for an anchor or a secondary axis on geometry.
    fn local(&self, record: &ConnectorRec) -> Option<Placement> {
        match record.secondary {
            SecondaryAxis::Derived => {}
            SecondaryAxis::Along(_) => return None,
        }
        let anchor = turning(anchor_axes(&record.anchor)?);
        Some(self.dressing(record)?.then(anchor))
    }

    /// What a connector lays on the frame of its anchor: the facing reversing it, the offsets along the faced axes, the
    /// turn about its normal (the order the rebuild places a connector in). `None` when a number has no value.
    fn dressing(&self, record: &ConnectorRec) -> Option<Placement> {
        let facing = match record.facing {
            ConnectorFacing::AsAnchor => Placement::IDENTITY,
            ConnectorFacing::Reversed => turning(Rotation3::about(Unit3::X, Angle::HALF_TURN)),
        };
        let key = |field: ConnectorField| ValueKey::Connector(ConnectorValue { connector: record.id, field });
        let offset = Vec3 {
            x: self.number(&record.offset.x, &key(ConnectorField::Offset(Axis3::X)))?,
            y: self.number(&record.offset.y, &key(ConnectorField::Offset(Axis3::Y)))?,
            z: self.number(&record.offset.z, &key(ConnectorField::Offset(Axis3::Z)))?,
        };
        let degrees = self.number(&record.turn, &key(ConnectorField::Turn))?;
        let turn = turning(Rotation3::about(Unit3::Z, Angle::degrees(degrees)));
        Some(turn.then(Placement::shift(offset)).then(facing))
    }

    /// The number of a value: a literal as typed, a formula as the evaluation gave it.
    fn number(&self, value: &Value, key: &ValueKey) -> Option<f64> {
        match value.input() {
            ValueInput::Literal(number) => Some(*number),
            ValueInput::Formula(_) => self.evaluation.number(key).ok(),
        }
    }
}

/// A placement that only turns.
fn turning(rotation: Rotation3) -> Placement {
    Placement { rotation, shift: Vec3::ZERO }
}

/// The axes an anchor gives in its component, when its records hold them: the component's own for its origin, the
/// frame of the base plane for a base plane ([`qymcad_doc::BasePlane::frame`]).
fn anchor_axes(anchor: &ConnectorAnchor) -> Option<Rotation3> {
    match anchor {
        ConnectorAnchor::Origin => Some(Rotation3::IDENTITY),
        ConnectorAnchor::BasePlane(base) => Some(base.frame().placement().rotation),
        ConnectorAnchor::FaceCentre { .. } | ConnectorAnchor::EdgeMiddle { .. } | ConnectorAnchor::Vertex { .. } => {
            None
        }
    }
}

/// The side of the solver as a side a joint holds: the one mapping the operation writes a side by and the rebuild
/// reports the side it laid by.
#[must_use]
pub fn side_choice(side: Side) -> SideChoice {
    match side {
        Side::AsIs => SideChoice { facing: SideFacing::Kept, roll: SideRoll::Kept },
        Side::MainReversed => SideChoice { facing: SideFacing::Turned, roll: SideRoll::Kept },
        Side::RollReversed => SideChoice { facing: SideFacing::Kept, roll: SideRoll::HalfTurn },
        Side::BothReversed => SideChoice { facing: SideFacing::Turned, roll: SideRoll::HalfTurn },
    }
}

/// THE SIDE A JOINT STANDS ON: its decided side, else the side the last solve laid it on
/// ([`DerivedFacts::joint_side`]: the nearest to how the bodies stood, as the rebuild takes an undecided side); kept
/// while it was not laid. What a tool shows as the side in effect and turns over from.
#[must_use]
pub fn side_in_effect(joint: &JointRec, facts: &dyn DerivedFacts) -> SideChoice {
    match joint.side {
        JointSide::Decided(choice) => choice,
        JointSide::Undecided => {
            facts.joint_side(joint.id).unwrap_or(SideChoice { facing: SideFacing::Kept, roll: SideRoll::Kept })
        }
    }
}

/// The side a joint aligned between two ends standing in the world at `frames` meets on: the one nearest to how the
/// bodies are seen ([`nearest_side`]), the rule the operation writes the side of a joint made or re-anchored by, and
/// so what a tool shows before its Enter writes it.
#[must_use]
pub fn side_between(frames: WorldFrames) -> SideChoice {
    side_choice(nearest_side(frames))
}

/// What a side seen before a step is read over: the document as it stands, the facts of its last rebuild and solve, and
/// its values.
#[derive(Clone, Copy)]
pub struct SideSeen<'a> {
    /// The document.
    pub view: DocView<'a>,
    /// Where the last solve put the components and the connectors.
    pub facts: &'a dyn DerivedFacts,
    /// The values of the document.
    pub evaluation: &'a Evaluation,
}

/// An end of a joint anchored anew, before the step writes it: the connector it keeps - its point, secondary axis,
/// facing, offsets and turn, as a change of the anchor keeps them - on the anchor picked on `owner`.
#[derive(Clone, Copy)]
pub struct Reanchored<'a> {
    /// The connector of the end.
    pub connector: &'a ConnectorRec,
    /// The component the anchor is picked on.
    pub owner: Id<qymcad_doc::ComponentRec>,
    /// The anchor picked.
    pub anchor: &'a ConnectorAnchor,
}

/// THE SIDE A JOINT MEETS ON WITH ONE END ANCHORED ANEW, as the operation decides it at the step ([`side_between`]):
/// the end anchored anew seen where its anchor stands on the body as last built with its connector's facing, offsets
/// and turn on it, the other where the last solve left it. What a tool shows before Enter writes it. `None` while a
/// frame is not known or the connector is no end of `joint`.
#[must_use]
pub fn side_reanchored(seen: SideSeen<'_>, joint: &JointRec, end: Reanchored<'_>) -> Option<SideChoice> {
    let reading = SideReading { view: seen.view, base: seen.view, facts: seen.facts, evaluation: seen.evaluation };
    let record = end.connector;
    let ask = AnchorAsk { owner: end.owner, anchor: end.anchor, point: record.point, secondary: &record.secondary };
    let anew = reading.dressing(record)?.then(seen.facts.anchor_frame(ask)?.placement());
    let frames = if record.id == joint.first {
        WorldFrames { first: anew, second: reading.world(joint.second)? }
    } else if record.id == joint.second {
        WorldFrames { first: reading.world(joint.first)?, second: anew }
    } else {
        return None;
    };
    Some(side_between(frames))
}

/// The arrangement of the two ends of a joint as they stand in the world, held as built: the second frame in the
/// first, which is what the rebuild lays on the first frame ([`JointHold::AsBuilt`]). The one rule a joint made or
/// changed to hold as it stands is written by, by the operation and by the tool alike. `None` when the arrangement is
/// not finite.
#[must_use]
pub fn as_built_hold(frames: WorldFrames) -> Option<JointHold> {
    let relative = frames.second.then(frames.first.inverse());
    relative.rows().values.iter().all(|v| v.is_finite()).then_some(JointHold::AsBuilt { relative })
}
