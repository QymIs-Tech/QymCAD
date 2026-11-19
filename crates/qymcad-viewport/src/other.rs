//! "SELECT OTHER" IN THE 3D VIEW, as the professional systems offer it: over a point where faces lie one behind
//! another, Alt with the wheel - or the keys of its rows of the general keys - steps through them nearest first, the
//! one stepped to lit as the hover and taken by the click. The step is kept where the pointer stands; the pointer moved
//! past a few points lets it go, and the nearest face is the hover again.

use qymcad_pick::space::{SpaceScene, faces_under};
use qymcad_pick::{Hit, PointerAt, ReachTable, Wants};
use qymcad_view::{PointerInput, ScreenPoint};

/// How far the pointer may move, logical points, and keep the face stepped to.
const KEPT_WITHIN: f64 = 4.0;

/// The way one step of "Select other" goes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OtherStep {
    /// To the face behind.
    Behind,
    /// To the face before.
    Before,
}

/// A step asked by a key, numbered so the view takes each asking once.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct OtherAsked {
    /// The how-many-th asking it is.
    pub number: u64,
    /// Its way; `None` before any asking.
    pub step: Option<OtherStep>,
}

/// Where the stepping stands: the point it began at and how many faces in from the nearest.
#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub(crate) struct Stepped {
    at: Option<ScreenPoint>,
    index: i64,
    /// The asking by a key last taken.
    asked: u64,
}

/// Whether the wheel of this frame stepped through the faces (and so turns no zoom).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Wheel {
    /// It stepped.
    Stepped,
    /// It is the view's.
    View,
}

impl Stepped {
    /// The step of this frame: Alt with the wheel, or a key's asking not taken yet; the pointer gone from where the
    /// stepping began lets it go first.
    pub(crate) fn follow(&mut self, input: &PointerInput, keys: egui::Modifiers, asked: OtherAsked) -> Wheel {
        if self.at.is_some_and(|at| at.distance(input.at) > KEPT_WITHIN) {
            *self = Stepped { asked: self.asked, ..Stepped::default() };
        }
        let by_wheel = if keys.alt && input.wheel != 0.0 {
            Some(if input.wheel < 0.0 { OtherStep::Behind } else { OtherStep::Before })
        } else {
            None
        };
        let by_key = (asked.number != self.asked).then_some(asked.step).flatten();
        self.asked = asked.number;
        let Some(step) = by_wheel.or(by_key) else { return Wheel::View };
        self.at.get_or_insert(input.at);
        self.index += match step {
            OtherStep::Behind => 1,
            OtherStep::Before => -1,
        };
        if by_wheel.is_some() { Wheel::Stepped } else { Wheel::View }
    }

    /// The face stepped to under `at`, when stepping stands there.
    pub(crate) fn chosen(
        &self,
        scene: &SpaceScene<'_>,
        at: PointerAt,
        wants: &Wants,
        reach: ReachTable,
    ) -> Option<Hit> {
        self.at?;
        let faces = faces_under(scene, at, wants, &reach);
        let count = i64::try_from(faces.len()).ok().filter(|count| *count > 0)?;
        let index = usize::try_from(self.index.rem_euclid(count)).ok()?;
        faces.get(index).copied()
    }
}
