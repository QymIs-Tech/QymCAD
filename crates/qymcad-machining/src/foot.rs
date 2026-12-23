//! THE FOOT A ROUNDED CUTTER LEAVES along the bottom of a wall it cuts through: a ball and a bull nose reach the wall
//! only above the rounding of their tip. The one job owned here: how high it stands and how far under the part the cut
//! has to go to take it away, said before the cut is made.

use qymcad_cam::{CamSection, CurvesTaken, HeightAt, HeightFrom, OperationDraft, OperationKind};
use qymcad_math::{Length, tol};
use qymcad_notice::Notice;
use qymcad_phrase::{Arg, Phrase, Tone, key};

use crate::cuts::{Sides, part_sides};

/// The foot left along the walls of one taking.
struct Foot {
    /// How high it stands over the underside of the part, mm.
    high: f64,
    /// How deep the taking is cut, mm.
    depth: f64,
}

/// WHAT IS SAID OF THE FOOT the cut `op` leaves in `section`: the highest over its curves, of a wall cut down to the
/// underside of its part or past it by less than the corner of the cutter; with the overcut that takes it away, or of
/// a pocket, which has none, the depth. `None` for a flat cutter, a facing, a cut that stays in the part - the
/// rounding along its floor is the one the cutter was chosen for - and one that goes far enough under it.
pub(crate) fn left_by(op: &OperationDraft, section: &CamSection) -> Option<Notice> {
    let cut = op.kind.cut()?;
    let corner = op.tool.mill().ok()?.corner();
    let over_part = |place: usize, curves: &CurvesTaken| {
        let bottom = op.kind.bottom_over(place)?;
        let refs = section.height_refs(op.setup, curves).ok()?;
        let chain = HeightAt { from: HeightFrom::Chain, offset: Length::mm(0.0) };
        let Sides { far, .. } = part_sides(section, op.setup, curves)?;
        let over = refs.level(bottom) - refs.level(chain) - far;
        let foot = Foot { high: over + corner.mm, depth: refs.depth(bottom).mm };
        (over <= tol::HELD.mm && foot.high > tol::HELD.mm).then_some(foot)
    };
    let curves = op.kind.curves().into_iter().enumerate();
    let feet: Vec<Foot> = curves.filter_map(|(place, curves)| over_part(place, curves)).collect();
    let high = feet.iter().map(|foot| foot.high).reduce(f64::max)?;
    let said = match &op.kind {
        OperationKind::Contour(_) | OperationKind::Slot(_) => {
            Phrase::new(key!("cam-cut-leaves-foot")).with("below", Arg::length(cut.overcut.mm + high))
        }
        OperationKind::Pocket(_) => {
            // one depth typed is that of every taking: the deepest of what they ask
            let depth = feet.iter().map(|foot| foot.depth + foot.high).reduce(f64::max)?;
            Phrase::new(key!("cam-pocket-leaves-foot")).with("depth", Arg::length(depth))
        }
        OperationKind::Surface(_)
        | OperationKind::Flats(_)
        | OperationKind::Face(_)
        | OperationKind::Drill(_)
        | OperationKind::Bore(_)
        | OperationKind::Thread(_)
        | OperationKind::Engrave(_)
        | OperationKind::VCarve(_)
        | OperationKind::Chamfer(_) => {
            return None;
        }
    };
    Some(Notice { tone: Tone::Warning, phrase: said.with("high", Arg::length(high)) })
}
