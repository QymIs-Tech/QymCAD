//! THE SIDE OF THE PARTS OF THE TOOL "SET UP": their top, their bottom, or a flat face of one set down, the X of the
//! setup as near the world's as the face lets, or along an edge picked, or against it. The one job owned here: the
//! choices and slots of the side on the bar and their reading into a [`SetupSide`].

use qymcad_cam::{FaceAsk, FaceDown, PartCopyId, SetupSide, XAlong};
use qymcad_doc::Refusal;
use qymcad_math::Unit3;
use qymcad_phrase::{Phrase, Said, Tone, key};
use qymcad_pick::WantKind;
use qymcad_tool::kit::KitFault;
use qymcad_tool::{Condition, ModeGroup, SlotKey, SlotSpec, SlotValue};

use crate::chain::{ChainRead, picked_copy};
use crate::named::picks_in;
use crate::section::told;
use crate::setup_stock::{Offer, StockRead, group_of, one_slot};
use crate::tool_parts::ChoiceOf;

/// The slot of the flat face of a copy the parts are set down on: of "Set up" and of "Lay part".
pub(crate) const FACE_DOWN: &str = "face-down";
/// The choice of the side: a face picked set down.
pub(crate) const ON_FACE: &str = "face";
/// The group of the way the X of a setup set down by a face runs.
const X_WAY: &str = "x-way";
/// The choice of X as near the world's X as the face lets.
const X_WORLD: &str = "x-world";
/// The choice of X along the edge picked, from its start to its end.
const X_ALONG: &str = "x-along";
/// The choice of X against the edge picked: "flip X".
const X_AGAINST: &str = "x-against";
/// The slot of the edge the X of a setup set down by a face runs along.
const X_EDGE: &str = "x-edge";

/// Why a request names a side the CAM cannot take.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum FaceSaid {
    /// The face picked to set the parts down on is not flat, or is of no copy.
    FaceNotFlat,
    /// X is asked along an edge, and no straight or round edge of a copy is picked.
    XNotEdge,
    /// The edge picked for X runs along the normal of the face set down: it lays no X.
    XAlongNormal,
}

impl Said for FaceSaid {
    fn phrase(&self) -> Phrase {
        match self {
            FaceSaid::FaceNotFlat => Phrase::new(key!("cam-setup-face-not-flat")),
            FaceSaid::XNotEdge => Phrase::new(key!("cam-setup-x-not-edge")),
            FaceSaid::XAlongNormal => Phrase::new(key!("cam-setup-x-along-normal")),
        }
    }

    fn tone(&self) -> Tone {
        match self {
            FaceSaid::FaceNotFlat | FaceSaid::XNotEdge | FaceSaid::XAlongNormal => Tone::Refusal,
        }
    }
}

/// The code of the choice of the side `side`.
pub(crate) fn side_code(side: SetupSide) -> &'static str {
    match side {
        SetupSide::Top => "top",
        SetupSide::Bottom => "bottom",
        SetupSide::OnFace(_) => ON_FACE,
    }
}

/// The code of the choice of the way of X `x`: a way picked is offered as "along" it, so flipping turns it round.
fn x_code(x: XAlong) -> &'static str {
    match x {
        XAlong::World => X_WORLD,
        XAlong::Picked(_) => X_ALONG,
    }
}

/// THE GROUPS OF THE BAR the side brings, in their order: the side of the parts (top, bottom, a face set down) and,
/// while a face is, the way of its X.
///
/// # Errors
///
/// A code is no code: a fault of this crate's own data.
pub(crate) fn side_groups() -> Result<Vec<ModeGroup>, KitFault> {
    let sides = [
        Offer { code: side_code(SetupSide::Top), word: key!("cam-setup-from-top") },
        Offer { code: side_code(SetupSide::Bottom), word: key!("cam-setup-from-bottom") },
        Offer { code: ON_FACE, word: key!("cam-setup-from-face") },
    ];
    let ways = [
        Offer { code: X_WORLD, word: key!("cam-setup-x-world") },
        Offer { code: X_ALONG, word: key!("cam-setup-x-along") },
        Offer { code: X_AGAINST, word: key!("cam-setup-x-against") },
    ];
    Ok(vec![
        group_of(crate::setups::FROM, key!("cam-setup-from"), &sides)?,
        ModeGroup { shown: qymcad_tool::Shown::When(on_face()?), ..group_of(X_WAY, key!("cam-setup-x"), &ways)? },
    ])
}

/// The condition "the parts are set down on a face".
fn on_face() -> Result<Condition, KitFault> {
    Ok(Condition::Mode(ChoiceOf::of(crate::setups::FROM, ON_FACE).mode()?))
}

/// The condition "X runs along an edge picked", either way.
fn x_by_edge() -> Result<Condition, KitFault> {
    let way = |code| ChoiceOf::of(X_WAY, code).mode().map(Condition::Mode);
    Ok(Condition::All(vec![on_face()?, Condition::Any(vec![way(X_ALONG)?, way(X_AGAINST)?])]))
}

/// THE SLOTS the side brings, each shown, once `parts` are picked, while the bar asks for it: the flat face of a copy
/// the parts are set down on, and the edge their X runs along.
///
/// # Errors
///
/// A code is no code: a fault of this crate's own data.
pub(crate) fn side_slots(parts: &SlotKey) -> Result<Vec<SlotSpec>, KitFault> {
    let with_parts = |condition: Condition| Condition::All(vec![Condition::Filled(parts.clone()), condition]);
    Ok(vec![
        one_slot(FACE_DOWN, key!("cam-setup-face-ask"), vec![WantKind::Face, WantKind::Laid], with_parts(on_face()?))?,
        one_slot(X_EDGE, key!("cam-setup-x-edge-ask"), vec![WantKind::Edge, WantKind::Laid], with_parts(x_by_edge()?))?,
    ])
}

/// The choices of the bar that ask the side `side` as it is: the side and, for a face, the way of its X.
pub(crate) fn side_chosen(side: SetupSide) -> Vec<ChoiceOf> {
    let mut chosen = vec![ChoiceOf::of(crate::setups::FROM, side_code(side))];
    if let SetupSide::OnFace(face) = side {
        chosen.push(ChoiceOf::of(X_WAY, x_code(face.x())));
    }
    chosen
}

/// THE SIDE A REQUEST ASKS: the top, the bottom, or the flat face picked set down with its X; what it does not name as
/// the setup it changes holds it - its face while no new face is picked, and the way of its X while neither a face
/// nor an edge is: a face picked anew takes X by the world until an edge of it is picked.
///
/// # Errors
///
/// The face picked is not flat or is on no copy of the section; X is asked along an edge and none is picked, or the
/// edge runs along the normal of the face.
pub(crate) fn side_asked(read: StockRead<'_>) -> Result<SetupSide, Refusal> {
    let was = read.was.side;
    match read.chosen(crate::setups::FROM) {
        None => Ok(was),
        Some(ON_FACE) => {
            let was_face = match was {
                SetupSide::OnFace(face) => Some(face),
                SetupSide::Top | SetupSide::Bottom => None,
            };
            let face = match picks_in(read.request, FACE_DOWN).into_iter().next() {
                Some(value) => face_picked(&value, read.chain).map(|normal| FaceKept { normal, x: XAlong::World }),
                None => was_face.map(|face| FaceKept { normal: PartNormal::of(face), x: face.x() }),
            }
            .ok_or_else(|| told(&FaceSaid::FaceNotFlat))?;
            let x = x_asked(read, face.x)?;
            let ask = FaceAsk { part: face.normal.part, normal: face.normal.normal, x };
            FaceDown::new(ask).map(SetupSide::OnFace).ok_or_else(|| told(&FaceSaid::XAlongNormal))
        }
        Some(code) => Ok(SetupSide::PLAIN.into_iter().find(|side| side_code(*side) == code).unwrap_or(was)),
    }
}

/// A flat face of a part: the part and the outward normal of the face, in the world.
#[derive(Clone, Copy)]
pub(crate) struct PartNormal {
    /// The part.
    pub(crate) part: PartCopyId,
    /// The outward normal of its face.
    pub(crate) normal: Unit3,
}

impl PartNormal {
    /// The face `face` is set down on.
    fn of(face: FaceDown) -> PartNormal {
        PartNormal { part: face.part(), normal: face.normal() }
    }
}

/// The face a request sets the parts down on and the way of X it keeps while no edge is picked.
#[derive(Clone, Copy)]
struct FaceKept {
    normal: PartNormal,
    x: XAlong,
}

/// THE WAY OF X A REQUEST ASKS: by the world, along the edge picked or against it; with no edge picked, along or
/// against the way `kept`.
fn x_asked(read: StockRead<'_>, kept: XAlong) -> Result<XAlong, Refusal> {
    let flipped = match read.chosen(X_WAY) {
        Some(X_ALONG) => Way::Along,
        Some(X_AGAINST) => Way::Against,
        Some(X_WORLD) => return Ok(XAlong::World),
        // no choice, or a code of no choice of the group, asks nothing of X
        Some(_) | None => return Ok(kept),
    };
    let along = match picks_in(read.request, X_EDGE).into_iter().next() {
        Some(value) => edge_way(&value, read.chain),
        None => kept_way(kept),
    }
    .ok_or_else(|| told(&FaceSaid::XNotEdge))?;
    Ok(XAlong::Picked(match flipped {
        Way::Along => along,
        Way::Against => along.reversed(),
    }))
}

/// The way `kept` holds, `None` for X by the world.
fn kept_way(kept: XAlong) -> Option<Unit3> {
    match kept {
        XAlong::Picked(way) => Some(way),
        XAlong::World => None,
    }
}

/// Which way X runs along a way picked.
#[derive(Clone, Copy)]
enum Way {
    /// Along it.
    Along,
    /// Against it.
    Against,
}

/// THE FLAT FACE `value` PICKS ON A COPY: its part and its outward normal carried to the world, as the copy lies.
/// `None` for a face that is not flat and for a pick of no face of a copy.
pub(crate) fn face_picked(value: &SlotValue, read: ChainRead<'_>) -> Option<PartNormal> {
    let copy = picked_copy(std::slice::from_ref(value), read).ok()?;
    let name = *copy.picked.faces.first()?;
    let body = qymcad_ops::BodyDrawn { built: &copy.drawn.built, lines: &copy.drawn.lines };
    let plane = crate::rim::flat_plane(body, name)?;
    Some(PartNormal { part: copy.picked.part, normal: copy.imported.placed.rotation.apply_unit(plane.normal) })
}

/// THE WAY OF THE EDGE `value` PICKS ON A COPY, in the world: a straight edge from its start to its end, a round one
/// along its axis. `None` for an edge of another shape or of no copy.
fn edge_way(value: &SlotValue, read: ChainRead<'_>) -> Option<Unit3> {
    let copy = picked_copy(std::slice::from_ref(value), read).ok()?;
    let edge = copy.drawn.built.edge_named(copy.picked.edges.first()?)?;
    (edge.is_straight() || edge.is_circular()).then(|| copy.imported.placed.rotation.apply_unit(edge.axis().direction))
}
