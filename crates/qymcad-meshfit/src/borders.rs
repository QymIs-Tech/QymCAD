//! THE BORDERS OF THE SMOOTH WALLS DRAWN SHORT ([`shortened`]): where two regions meet smoothly the triangles beside
//! their border lie on the surfaces of both, and which of them took one is a matter of the seed it grew from.

use std::collections::{BTreeMap, BTreeSet};

use crate::grower::Grower;
use crate::least_cut::{Held, Link, Side, sides};
use crate::partition::Partition;
use crate::prep::Across;
use crate::walls::lies;
use crate::{Stopped, heard_at};

/// How long a border every triangle has with the region holding it, as a share of the way round it: a triangle cut off
/// from both, and one either border is as short with, stays where it is.
const STAYS: f64 = 1e-6;

/// Two regions side by side, the lower place first.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct Beside {
    low: usize,
    high: usize,
}

/// THE BORDER OF EVERY TWO REGIONS MEETING SMOOTHLY, one of them a wall fitted by a spline, as short as it can be among
/// the triangles lying on the surfaces of both; a region lying whole on its neighbour joins it. Reported behaviour: the
/// grooves of a smooth handle, meshed in triangles as long as the groove, came out faces with teeth a millimetre wide
/// and ten long, run into one another.
pub(crate) fn shortened(g: &Grower<'_>, part: &mut Partition) -> Result<(), Stopped> {
    let mut pairs: BTreeSet<Beside> = BTreeSet::new();
    for t in 0..g.count() {
        heard_at(g.stop, t)?;
        let Some(own) = part.owner(t) else { continue };
        for u in g.around(t).filter(|&u| !g.sharp(Across { here: t, there: u })) {
            let Some(other) = part.owner(u).filter(|&o| o != own) else { continue };
            if (part.walled(own) || part.walled(other)) && part.surface(own).is_some() && part.surface(other).is_some()
            {
                pairs.insert(Beside { low: own.min(other), high: own.max(other) });
            }
        }
    }
    for pair in pairs {
        g.heard()?;
        shorten(g, part, pair)?;
    }
    Ok(())
}

/// The border of `pair` drawn short.
fn shorten(g: &Grower<'_>, part: &mut Partition, pair: Beside) -> Result<(), Stopped> {
    let Beside { low, high } = pair;
    let Some(first) = part.surface(low).cloned() else { return Ok(()) };
    let Some(second) = part.surface(high).cloned() else { return Ok(()) };
    let mut place: BTreeMap<usize, usize> = BTreeMap::new();
    let mut free: Vec<usize> = Vec::new();
    for (own, beyond) in [low, high].into_iter().zip([&second, &first]) {
        for (looked, &t) in part.tris(own).iter().enumerate() {
            heard_at(g.stop, looked)?;
            if lies(g, t, beyond) {
                place.insert(t, free.len());
                free.push(t);
            }
        }
    }
    if free.is_empty() {
        return Ok(());
    }
    let mut held = vec![Held::default(); free.len()];
    let mut links: Vec<Link> = Vec::new();
    for (k, &t) in free.iter().enumerate() {
        let corners = g.corners(t);
        let round = corners[0].distance(corners[1]) + corners[1].distance(corners[2]) + corners[2].distance(corners[0]);
        if part.owner(t) == Some(low) {
            held[k].by_first += STAYS * round;
        } else {
            held[k].by_second += STAYS * round;
        }
        for (side, across) in g.p.neighbours[t].iter().enumerate() {
            let Some(u) = *across else { continue };
            let length = corners[side].distance(corners[(side + 1) % 3]);
            if let Some(&other) = place.get(&u) {
                if other > k {
                    links.push(Link { one: k, other, length });
                }
            } else if part.owner(u) == Some(low) {
                held[k].by_first += length;
            } else if part.owner(u) == Some(high) {
                held[k].by_second += length;
            }
        }
    }
    let falls = sides(&held, &links, g.stop)?;
    let taken = |by: Side| -> Vec<usize> {
        free.iter().zip(&falls).filter(|(_, side)| **side == by).map(|(t, _)| *t).collect()
    };
    part.gather(low, &taken(Side::First));
    part.gather(high, &taken(Side::Second));
    // a region left with no triangle on the way lost its surface
    if part.size(low) > 0 {
        part.set_surface(low, Some(first));
    }
    if part.size(high) > 0 {
        part.set_surface(high, Some(second));
    }
    Ok(())
}
