//! The holder of a cutter as a library and a document keep it: a body turned about the axis of the spindle, told in
//! steps from its bottom up, each a cone from one diameter to another over its height. The one job owned here: the
//! shape of the holder and its check, so a file of a library, a copy in a document and the check of a path hold the
//! same law.

use qymcad_math::Length;
use serde::{Deserialize, Serialize};

use crate::records::not_above_zero;
use crate::{InputRefusal, RecordName};

/// The most steps a holder is told in: a collet chuck of a nut, a body, a taper and a flange is four; sixteen holds a
/// shrink-fit holder drawn finely.
const MOST_STEPS: usize = 16;

/// One step of a holder: a cone from the diameter at its bottom to that at its top over its height; a cylinder where
/// the two are one.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct HolderStep {
    /// How tall it is.
    pub height: Length,
    /// Its diameter at its bottom.
    pub bottom: Length,
    /// Its diameter at its top.
    pub top: Length,
}

/// A HOLDER: its name and its steps from the face the cutter stands out of, up to the spindle.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Holder {
    /// Its name.
    pub name: RecordName,
    /// Its steps, the lowest first.
    pub steps: Vec<HolderStep>,
}

/// A step of a holder as it stands over the tip of the cutter: how high its bottom is and the step.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct StepOver {
    /// How high its bottom stands over the tip: the stick-out and the steps under it.
    pub lift: Length,
    /// The step.
    pub step: HolderStep,
}

impl Holder {
    /// The most steps a holder is told in.
    pub const MOST_STEPS: usize = MOST_STEPS;

    /// WHY IT IS NO HOLDER, or `None`: no step, more than sixteen, or a size of a step that is not above zero.
    #[must_use]
    pub fn refused(&self) -> Option<InputRefusal> {
        steps_refused(&self.steps)
    }

    /// EVERY STEP AS IT STANDS OVER THE TIP of a cutter that stands `stickout` out of it, the lowest first.
    #[must_use]
    pub fn over_tip(&self, stickout: Length) -> Vec<StepOver> {
        steps_over(&self.steps, stickout)
    }

    /// How tall it is, all its steps.
    #[must_use]
    pub fn height(&self) -> Length {
        Length::mm(self.steps.iter().map(|step| step.height.mm).sum())
    }
}

/// THE NOSE OF A SPINDLE over the holder, as the maker of the machine tells it: steps of the same law as a holder's,
/// from the face the holder stands out of up. Made only by [`SpindleNose::of`], so every one holds steps a holder
/// could.
#[derive(Clone, Debug, PartialEq)]
pub struct SpindleNose {
    steps: Vec<HolderStep>,
}

impl SpindleNose {
    /// The nose of the steps `steps`, the lowest first.
    ///
    /// # Errors
    ///
    /// No step, more than sixteen, or a size of a step that is not above zero.
    pub fn of(steps: Vec<HolderStep>) -> Result<SpindleNose, InputRefusal> {
        match steps_refused(&steps) {
            Some(refusal) => Err(refusal),
            None => Ok(SpindleNose { steps }),
        }
    }

    /// Its steps, the lowest first.
    #[must_use]
    pub fn steps(&self) -> &[HolderStep] {
        &self.steps
    }

    /// Every step as it stands over the tip of a cutter whose holder ends `under` over it, the lowest first.
    #[must_use]
    pub fn over_tip(&self, under: Length) -> Vec<StepOver> {
        steps_over(&self.steps, under)
    }
}

/// Why `steps` are not the steps of a turned body, or `None`: none, more than sixteen, or a size that is not above
/// zero - the one law of the steps of a holder and of a spindle nose.
fn steps_refused(steps: &[HolderStep]) -> Option<InputRefusal> {
    if steps.is_empty() {
        return Some(InputRefusal::HolderEmpty);
    }
    if steps.len() > MOST_STEPS {
        let most = u32::try_from(MOST_STEPS).unwrap_or(u32::MAX);
        let count = u32::try_from(steps.len()).unwrap_or(u32::MAX);
        return Some(InputRefusal::HolderTooManySteps { count, most });
    }
    steps
        .iter()
        .flat_map(|step| [step.height, step.bottom, step.top])
        .find(|size| not_above_zero(*size))
        .map(|size| InputRefusal::HolderStepNotPositive { size })
}

/// Every step of `steps` as it stands over the tip, the lowest with its bottom `from` over it.
fn steps_over(steps: &[HolderStep], from: Length) -> Vec<StepOver> {
    let mut lift = from.mm;
    steps
        .iter()
        .map(|step| {
            let over = StepOver { lift: Length::mm(lift), step: *step };
            lift += step.height.mm;
            over
        })
        .collect()
}
