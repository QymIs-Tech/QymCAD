//! How many regions a mesh splits into, foreseen from a few of its triangles: what tells a free form from a part before
//! the minutes its recognition would take.

use qymcad_value::{count32, real};

use crate::geometry::round_count;
use crate::grower::Grower;
use crate::partition::Partition;
use crate::split::best_from;
use crate::{Stop, Stopped, heard};

/// How many triangles are asked, evenly over the mesh. The regions of a relief of 176 807 triangles held 15 triangles
/// in the mean: 400 of them tell that mean to a tenth.
const ASKED: usize = 400;

/// How many errors of the mean the least number of regions stands under the number foreseen: of the numbers told so,
/// one in forty is too high by chance.
const ERRORS_UNDER: f64 = 2.0;

/// The regions a mesh splits into, as a few of its triangles tell it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Foreseen {
    /// About how many.
    pub(crate) about: u32,
    /// So many at the least: one triangle standing alone among those asked of a mesh of a million foretells 2500
    /// regions by itself, and three of them no more than that there may be some.
    pub(crate) at_least: u32,
}

/// About how many regions the mesh of `g` splits into. A region of `n` triangles is met by one triangle in every `n`, so the sum
/// over all triangles of one over the size of their region is the number of regions; the mean of it over the triangles
/// asked, times the number of triangles, foresees it. A triangle inside a region grown already is answered by that
/// region.
pub(crate) fn regions_foreseen(g: &Grower<'_>, stop: &dyn Stop) -> Result<Foreseen, Stopped> {
    let count = g.count();
    let every = count.div_ceil(ASKED).max(1);
    let area: Vec<f64> = (0..count).map(|t| g.area(t)).collect();
    let mut part = Partition::new(count);
    let mut shares = 0.0;
    let mut squares = 0.0;
    let mut asked = 0_usize;
    for seed in (0..count).step_by(every).filter(|&t| !g.sliver(t)) {
        heard(stop)?;
        let region = if let Some(region) = part.owner(seed) {
            region
        } else {
            match best_from(g, seed, &part, &area) {
                Some(grown) => part.add(&grown.tris, Some(grown.surface)),
                None => part.add(&[seed], None),
            }
        };
        let share = 1.0 / real(part.size(region).max(1));
        shares += share;
        squares += share * share;
        asked += 1;
    }
    if asked == 0 {
        return Ok(Foreseen { about: 0, at_least: 0 });
    }
    let mean = shares / real(asked);
    // the error of the mean of a sample: none when every triangle was asked
    let unasked = (1.0 - real(asked) / real(count)).max(0.0);
    let error = ((squares / real(asked) - mean * mean).max(0.0) / real(asked) * unasked).sqrt();
    let regions = |share: f64| count32(round_count(share.max(0.0) * real(count)));
    Ok(Foreseen { about: regions(mean), at_least: regions(mean - ERRORS_UNDER * error) })
}
