//! THE STEP BACK OF AN OPERATION WITH A SIZE. OCCT fails exactly at the boundary of degeneracy: a blend whose edge
//! lands exactly on another edge or face - a chamfer of 4 on an edge 4 from a step, a fillet of a radius equal to half
//! a 10 mm cube - is refused, while a value a hair smaller builds. A person drawing to a dimension lands there on
//! purpose, so a limiting case the operation builds exactly is built so first, and only then is the work retried a
//! hair short, the landing saying so in yellow.

use qymcad_kernel_port::RefusalReason;
use qymcad_math::Length;

use crate::bridge::{BlendCame, Refused, Shape};
use crate::ops::{CRACK, SizeTaken};

/// The factors on the size after the asked one, finest first. A fillet of R5 on a 10 mm cube took at 1 - 2e-8
/// (4.9999999); a chamfer needs the coarser step: a leg of 1.99999999 failed where 1.99998 worked, so 1 - 1e-5.
const STEPS: &[f64] = &[1.0 - 2e-8, 1.0 - 1e-5];

/// A size asked and the largest the faces it lands on hold.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Against {
    /// The size asked.
    pub(crate) asked: Length,
    /// The largest held.
    pub(crate) largest: Length,
}

/// Whether the size asked lands within the largest as the door builds it: at the size, or at one of its steps back - a
/// rounding a hair past what its faces hold is built a hair short, as the person drew it.
pub(crate) fn steps_within(size: Against) -> bool {
    let Against { asked, largest } = size;
    asked.mm <= largest.mm || STEPS.iter().any(|f| asked.mm * f <= largest.mm)
}

/// Whether the size asked stands at the largest its faces hold, within the coarsest step back: the limiting case, where
/// a body the kernel builds not sound is built sound a hair short - a rounding R2 of the four corners at the ends of a
/// slot 4 wide, its faces holding 1.9999999999999996, comes out with a wire left open on the face beside it at R2 and
/// sound at 2 x (1 - 2e-8): 5447.918 mm^3, as the released program built it stepped back (5447.9).
pub(crate) fn at_the_limit(size: Against) -> bool {
    let coarsest = STEPS.iter().copied().fold(1.0, f64::min);
    (size.largest.mm - size.asked.mm).abs() <= size.asked.mm.abs() * (1.0 - coarsest)
}

/// How many times the step back a strip it leaves is wide at most: the width of a crack the door takes out of a
/// stepped-back result allows four steps.
const STRIP_STEPS: f64 = 4.0;

/// A work with a size: the work at a factor on its size (1.0 first; it scales every length of the operation by the
/// factor and nothing else - an angle stays an angle), and the exact construction of its limiting case, where it has
/// one.
pub(crate) struct Sized<'a> {
    /// The largest length the work scales: a radius, a leg.
    pub(crate) size: Length,
    /// The work at a factor.
    pub(crate) work: &'a dyn Fn(f64) -> Result<Shape, Refused>,
    /// The exact construction of the limiting case.
    pub(crate) limit: Option<&'a dyn Fn() -> Result<Shape, Refused>>,
    /// Whether the size stands at the limit its faces hold ([`at_the_limit`]), asked only of a body built not sound;
    /// none where the work measures no faces.
    pub(crate) held: Option<&'a dyn Fn() -> bool>,
}

/// What an attempt built, and at what size.
pub(crate) struct Attempted {
    /// The shape.
    pub(crate) shape: Shape,
    /// The size it was built at.
    pub(crate) size: SizeTaken,
    /// The width under which a face of it is a crack.
    pub(crate) sliver: Length,
}

impl Attempted {
    /// `shape` built at the size asked, the strips of a crack cleaned.
    pub(crate) fn as_asked(shape: Shape) -> Attempted {
        Attempted { shape, size: SizeTaken::AsAsked, sliver: CRACK }
    }
}

/// THE STRIPS A STEP BACK LEAVES. The asked size eats a face whole - a chamfer of 10 x 30 across the top of a step 30
/// deep and 10 high - and is refused; a hair smaller it builds and leaves that face standing as a strip as wide as the
/// step: 3e-4 mm at 1 - 1e-5 of 30. Such a strip is no face: nameless after no history, renamed by every rebuild, it
/// lit a preview of the next tool all over the part, and a rounding beside it took no radius. Taken out, its
/// neighbours meet where the asked size put them.
fn strip(size: Length, factor: f64) -> Length {
    Length::mm((STRIP_STEPS * size.mm.abs() * (1.0 - factor)).max(CRACK.mm))
}

/// The work at the asked size; refused there, the exact limiting construction; refused again, the work at each step
/// back in turn. The refusal told is the one at the asked size: a step back is the door's business, the person asked
/// for the size. A stop is told as it is, never stepped back over, and so is a refusal no size mends ([`told_as_is`]).
/// A tolerance past the ceiling tries the exact construction and no step back: the kernel's flat corner of a convex
/// and a concave edge left 0.024 mm at a leg of 0.5 and 0.109 at 2, the exact bevels none.
pub(crate) fn attempt(sized: &Sized<'_>) -> Result<Attempted, Refused> {
    let first = match (sized.work)(1.0) {
        Ok(shape) => return Ok(Attempted::as_asked(shape)),
        Err(refused) => refused,
    };
    let over_ceiling = matches!(
        first.reason(),
        RefusalReason::ToleranceOverCeiling { .. }
            | RefusalReason::BlendNotBuilt { stage: qymcad_kernel_port::BlendStage::OverCeiling, .. }
    );
    if told_as_is(&first.reason()) {
        return Err(first);
    }
    if let Some(Ok(shape)) = sized.limit.map(|limit| limit()) {
        return Ok(Attempted::as_asked(shape));
    }
    // a body the kernel built that is not sound, or past the ceiling of a tolerance, is no landing at a limit: a hair
    // smaller builds it again (a rounding of 165 edges of a plate, 3.1 s a try, stepped back twice for nothing) - but
    // where the size stands at the limit its faces hold, the kernel's degenerate case, it is stepped back over
    let at_its_limit = || sized.held.is_some_and(|held| held());
    if over_ceiling || (first.came == BlendCame::NotSound && !at_its_limit()) {
        return Err(first);
    }
    for factor in STEPS {
        if let Ok(shape) = (sized.work)(*factor) {
            return Ok(Attempted {
                shape,
                size: SizeTaken::SteppedBack { factor: *factor },
                sliver: strip(sized.size, *factor),
            });
        }
    }
    Err(first)
}

/// Whether `reason` is told as it is, never tried at the limit or stepped back over: a stop, and a refusal of what was
/// asked that no size mends - a reference face apart from the edges, an angle past the faces of an edge, faces meeting
/// smoothly under a chord, two radii along one chain of tangent edges (every radius stepped back by one factor stays
/// apart). Tried at its limit, a bevel from a face apart is built by the axes, as if no face were named.
fn told_as_is(reason: &RefusalReason) -> bool {
    matches!(
        reason,
        RefusalReason::Stopped
            | RefusalReason::ChamferReferenceApart { .. }
            | RefusalReason::ChamferAngleOpen { .. }
            | RefusalReason::ChordFacesTangent
            | RefusalReason::ChordTiltPastFaces
            | RefusalReason::FilletRadiiAlongOneChain
            | RefusalReason::ChamferSizesAlongOneChain
    )
}

#[cfg(test)]
mod tests;
