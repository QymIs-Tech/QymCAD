//! A prepared mesh split into regions, each lying on one surface: THE order of the phases, shared by the build and
//! the preview.
//!
//! By the angle between triangles alone it cannot be done. Measured on a bar with every edge rounded (26 faces), the
//! angle across the border of two faces was 0.12 - 6.5 deg while the angle inside a rounding reached 14.3 deg: the
//! faces meet tangent, and any threshold that keeps a rounding whole glues the whole bar into one region. So a region
//! is grown together with its surface: a seed is given a plane, cylinders, cones and spheres in turn; each grows over
//! the neighbours whose corners lie on it; the one that covers the most area is kept. Then neighbours whose union lies
//! on one surface are joined - that is how a torus comes together from its bands - and what is left lying on a larger
//! neighbour's surface joins it; screws, coils, free forms and walls are gathered from their mosaics.

use crate::borders::shortened;
use crate::grower::{Grower, Grown};
use crate::joins::{absorb, merge, merge_walls};
use crate::partition::Partition;
use crate::surface::Kind;
use crate::tiles::{coiled, free_form};
use crate::turning::{coaxial, helical};
use crate::walls::{apart, free_walls, unwind};
use crate::{Stop, Stopped, heard};

/// How much more area a more involved surface must cover than a simpler one to be taken instead. Corners are all that
/// is checked, and a plane face of two triangles has only four: measured on a rounded bar, a 114 mm cylinder through
/// them and the two tangent strips beside them covered 3 % more than the face itself and took it. A rounding's
/// cylinder covers eleven times the plane of one of its strips.
const SIMPLER_WINS: f64 = 1.5;

/// A surface grown wider by less than this share is no wider: two guesses growing over the same triangles differ in
/// area by rounding only.
const WIDER_BY: f64 = 1e-9;

/// Splits the mesh of `g` into regions. Every triangle ends in exactly one. `stop` is asked before every seed and at every region
/// of every later phase.
pub(crate) fn regions(g: &Grower<'_>, stop: &dyn Stop) -> Result<Partition, Stopped> {
    let mut part = seeded(g, stop)?;
    merge(g, &mut part, stop)?;
    absorb(g, &mut part, stop)?;
    coaxial(g, &mut part, stop)?;
    // THE PIECES TURNED ABOUT ONE AXIS ARE JOINED BY A FIT OF THEIR UNION, not by the axis they were turned about:
    // that axis is some one region's, and measured under a sphere set 0.1 mm off a cylinder's axis it stood 0.0009 mm
    // off the true one, so the four pieces of the wall took radii from 9.9993 to 10.0007 and none lay on another's
    merge(g, &mut part, stop)?;
    absorb(g, &mut part, stop)?;
    helical(g, &mut part, stop)?;
    absorb(g, &mut part, stop)?;
    slivers(g, &mut part, stop)?;
    coiled(g, &mut part, stop)?;
    free_form(g, &mut part, stop)?;
    unwind(g, &mut part, stop)?;
    free_walls(g, &mut part, stop)?;
    merge_walls(g, &mut part, stop)?;
    shortened(g, &mut part, stop)?;
    apart(g, &part, stop)
}

/// The regions grown from seeds, the largest triangles first: a plane face is often a couple of large triangles, and
/// a surface is guessed best where it is sampled widest. A seed no surface lies on stands alone.
fn seeded(g: &Grower<'_>, stop: &dyn Stop) -> Result<Partition, Stopped> {
    let count = g.count();
    let area: Vec<f64> = (0..count).map(|t| g.area(t)).collect();
    let mut order: Vec<usize> = (0..count).filter(|&t| !g.sliver(t)).collect();
    order.sort_by(|&a, &b| area[b].total_cmp(&area[a]).then(a.cmp(&b)));
    let mut part = Partition::new(count);
    for seed in order {
        if part.owner(seed).is_some() {
            continue;
        }
        heard(stop)?;
        if let Some(grown) = best_from(g, seed, &part, &area) {
            part.add(&grown.tris, Some(grown.surface));
        } else {
            part.add(&[seed], None);
        }
    }
    Ok(part)
}

/// A grown region with the area it covers.
struct Covered {
    area: f64,
    grown: Grown,
}

/// The widest region a seed grows of each kind, a more involved kind taken only where it covers [`SIMPLER_WINS`]
/// times the area.
pub(crate) fn best_from(g: &Grower<'_>, seed: usize, part: &Partition, area: &[f64]) -> Option<Grown> {
    let mut best: Option<Covered> = None;
    for kind in [Kind::Plane, Kind::Cylinder, Kind::Cone, Kind::Sphere] {
        let mut widest: Option<Covered> = None;
        for guess in g.guesses(seed, kind, part) {
            let Some(grown) = g.grow(seed, guess, kind, part) else { continue };
            let covered: f64 = grown.tris.iter().map(|&t| area[t]).sum();
            if widest.as_ref().is_none_or(|w| covered > w.area * (1.0 + WIDER_BY)) {
                widest = Some(Covered { area: covered, grown });
            }
        }
        if let Some(wide) = widest
            && best.as_ref().is_none_or(|b| wide.area > b.area * SIMPLER_WINS)
        {
            best = Some(wide);
        }
    }
    best.map(|b| b.grown)
}

/// A SLIVER HAS NO NORMAL TO AGREE WITH: it joins a neighbouring region whose surface its corners lie on, or stands
/// alone, unrecognised.
fn slivers(g: &Grower<'_>, part: &mut Partition, stop: &dyn Stop) -> Result<(), Stopped> {
    heard(stop)?;
    // Gathering a sliver sets the owner of that sliver only, so the lone slivers can be listed before the walk.
    let lone: Vec<usize> = (0..g.count()).filter(|&t| g.sliver(t) && part.owner(t).is_none()).collect();
    for s in lone {
        let home = g
            .around(s)
            .filter_map(|u| part.owner(u))
            .find(|&r| part.surface(r).is_some_and(|surface| g.corners_on(s, surface)));
        if let Some(r) = home {
            part.gather(r, &[s]);
        } else {
            part.add(&[s], None);
        }
    }
    Ok(())
}
