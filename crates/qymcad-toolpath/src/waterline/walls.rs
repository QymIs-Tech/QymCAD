//! The walls of a waterline: the stretches of its levels that stand under one another, cut from the top down one wall
//! after another, and how each is come to from the one above it. The one job owned here: that order and those ways.

use qymcad_curve2::{Closure, Segment2};
use qymcad_math::{Box2, Length, Point2, Point3};

use super::Level;
use super::stretches::Stretch;
use crate::course::Course;
use crate::cut::Layer;
use crate::lead::{Leading, LedLoop};
use crate::link::Links;
use crate::piece::{begun_at, nearest};
use crate::{CutterSwept, Lead, LeadSize, Leads, SlopeRange, shortest_order};

/// A stretch of a wall at its level.
#[derive(Clone, Debug)]
pub(super) struct Pass {
    layer: Layer,
    stretch: Stretch,
}

/// The stretches of one wall, from the top down, one a level.
#[derive(Clone, Debug, Default)]
pub(super) struct Wall {
    passes: Vec<Pass>,
}

/// A wall still growing down: its place in the list, where its last stretch began and the box it is in.
struct Growing {
    wall: usize,
    bounds: Box2,
}

/// Two stretches that may stand under one another.
struct Under {
    above: usize,
    below: usize,
    apart: f64,
}

/// THE WALLS OF `levels` in the order cut. A stretch belongs to the wall whose stretch at the level above stands
/// nearest to it, no farther than the gentlest wall asked goes out in the step between them and a radius of the cutter
/// over; a stretch under none begins a wall. The walls are cut by the shortest way between their tops.
pub(super) fn of(levels: Vec<Level>, slopes: SlopeRange, form: CutterSwept) -> Vec<Wall> {
    let mut walls: Vec<Wall> = Vec::new();
    let mut growing: Vec<Growing> = Vec::new();
    for Level { layer, stretches } in levels {
        let reach = (layer.above - layer.z) / slopes.gentlest().to_radians().tan() + form.radius.mm;
        let mut pairs = Vec::new();
        for (below, stretch) in stretches.iter().enumerate() {
            let bounds = bounds_of(stretch).grown(Length::mm(reach));
            for (above, over) in growing.iter().enumerate().filter(|(_, over)| over.bounds.meets(bounds)) {
                let last = walls.get(over.wall).and_then(|wall| wall.passes.last());
                if let Some(apart) = last.and_then(|last| stretch.apart_from(&last.stretch)).filter(|far| *far <= reach)
                {
                    pairs.push(Under { above, below, apart });
                }
            }
        }
        pairs.sort_by(|one, other| one.apart.total_cmp(&other.apart));
        // the nearest pairs first, each stretch and each wall once
        let mut wall_of: Vec<Option<usize>> = vec![None; stretches.len()];
        for pair in pairs {
            let Some(wall) = growing.get(pair.above).map(|over| over.wall) else { continue };
            if wall_of.contains(&Some(wall)) {
                continue;
            }
            if let Some(slot @ None) = wall_of.get_mut(pair.below) {
                *slot = Some(wall);
            }
        }
        growing.clear();
        for (stretch, held) in stretches.into_iter().zip(wall_of) {
            let wall = held.unwrap_or(walls.len());
            if held.is_none() {
                walls.push(Wall::default());
            }
            growing.push(Growing { wall, bounds: bounds_of(&stretch) });
            if let Some(wall) = walls.get_mut(wall) {
                wall.passes.push(Pass { layer, stretch });
            }
        }
    }
    ordered(walls)
}

/// The walls by the shortest way from one to the next, from the first level of the first.
fn ordered(walls: Vec<Wall>) -> Vec<Wall> {
    let begins = |wall: &Wall| wall.passes.first()?.stretch.pieces.first().map(|piece| piece.start());
    let places: Vec<Point2> = walls.iter().filter_map(begins).collect();
    let Some(first) = places.first().copied() else { return Vec::new() };
    let mut left: Vec<Option<Wall>> = walls.into_iter().map(Some).collect();
    shortest_order(&places, first).into_iter().filter_map(|at| left.get_mut(at)?.take()).collect()
}

/// The box of a stretch seen from above, by the ends of its pieces.
fn bounds_of(stretch: &Stretch) -> Box2 {
    Box2::of_points(stretch.pieces.iter().flat_map(|piece| [piece.start(), piece.end()]))
}

/// How many places of a stretch are held against another.
const PLACES: usize = 8;

impl Stretch {
    /// How far apart it and the one `above` run: the median of how far eight places of it stand from that one, so two
    /// that only touch at a corner are not one wall.
    fn apart_from(&self, above: &Stretch) -> Option<f64> {
        let every = self.pieces.len().div_ceil(PLACES).max(1);
        let places = self.pieces.iter().step_by(every).map(|piece| piece.start());
        let mut far: Vec<f64> = places.filter_map(|at| nearest(&above.pieces, at)).map(|near| near.distance).collect();
        far.sort_by(f64::total_cmp);
        far.get(far.len() / 2).copied()
    }
}

/// How a pass is come to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Comes {
    /// Across at the level above to its start, and down round it: the pass above and it are closed, and the cutter
    /// stands on the wall between them.
    Round,
    /// To its start, low or from above.
    Across,
}

/// A pass ready to be cut.
pub(super) struct Linked {
    /// The loop with its leads.
    pub(super) lap: LedLoop,
    pub(super) layer: Layer,
    pub(super) comes: Comes,
}

/// What the passes of a wall are joined by.
#[derive(Clone, Copy)]
pub(super) struct Linking<'a> {
    pub(super) links: &'a Links<'a>,
    pub(super) leading: Leading,
}

/// THE PASSES OF `wall` WITH THEIR WAYS: a closed one under a closed one begins at the place of it nearest to where the
/// one above began, and where the way there keeps off the part the cutter goes down round it, with no lead between the
/// two; every other is led on and off. `None` never for lines and arcs.
pub(super) fn linked(wall: Wall, linking: &Linking<'_>) -> Option<Vec<Linked>> {
    let mut out: Vec<Linked> = Vec::new();
    for Pass { layer, stretch } in wall.passes {
        let round = out.last().and_then(|last| linking.round(last, &stretch));
        if let Some(pieces) = round {
            // no lead off the one above: the cutter goes on down from where it ends
            if let Some(last) = out.last_mut() {
                last.lap.leads.lead_out = Vec::new();
            }
            let mut lap = linking.led(Stretch { pieces, closure: Closure::Closed }, layer.z, Begun::Here)?;
            lap.leads.lead_in = Vec::new();
            out.push(Linked { lap, layer, comes: Comes::Round });
        } else {
            out.push(Linked { lap: linking.led(stretch, layer.z, Begun::Anywhere)?, layer, comes: Comes::Across });
        }
    }
    Some(out)
}

/// Whether a closed loop may be begun elsewhere for its leads to fit.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Begun {
    /// Where it is begun.
    Here,
    /// At any place of it.
    Anywhere,
}

impl Linking<'_> {
    /// The loop of `stretch` begun beside where `last` began; `None` where the cutter does not go down round it.
    fn round(&self, last: &Linked, stretch: &Stretch) -> Option<Vec<crate::piece::Piece>> {
        let within = self.links.low_within?;
        if stretch.closure == Closure::Open || !last.lap.closes() {
            return None;
        }
        let from = last.lap.start()?;
        let near = nearest(&stretch.pieces, from).filter(|near| near.distance <= within.mm)?;
        let z = last.layer.z;
        let Segment2 { from, to } = Segment2 { from, to: near.place.point };
        let across = Course::Straight { from: Point3::at(from, z), to: Point3::at(to, z) };
        if self.links.over.stays(across) { begun_at(&stretch.pieces, near.place) } else { None }
    }

    /// `stretch` with its leads at the level `z`: as asked where they keep off the part, else half as long, a quarter,
    /// or none - a crevice of a casting has room for less than its walls have.
    fn led(&self, stretch: Stretch, z: f64, begun: Begun) -> Option<LedLoop> {
        let Leading { leads, run, air } = self.leading;
        let clear = |lap: &LedLoop| {
            self.links.over.level(&lap.leads.lead_in, z) && self.links.over.level(&lap.leads.lead_out, z)
        };
        for share in [1.0, 0.5, 0.25] {
            let Some(leads) = scaled(leads, share).filter(|leads| !leads.is_direct()) else { break };
            let leading = Leading { leads, run, air };
            let led = match (stretch.closure, begun) {
                (Closure::Closed, Begun::Anywhere) => leading.fitted(&stretch.pieces, clear),
                (Closure::Closed, Begun::Here) | (Closure::Open, _) => {
                    leading.of_loop(stretch.pieces.clone()).filter(clear)
                }
            };
            if led.is_some() {
                return led;
            }
        }
        Some(LedLoop::bare(stretch.pieces))
    }
}

/// `leads` with every size `share` of itself; `None` for one too small to be laid.
fn scaled(leads: Leads, share: f64) -> Option<Leads> {
    let size = |size: LeadSize| LeadSize::new(Length::mm(size.length().mm * share)).ok();
    let lead = |lead: Lead| {
        Some(match lead {
            Lead::Direct => Lead::Direct,
            Lead::Straight(long) => Lead::Straight(size(long)?),
            Lead::Arc(radius) => Lead::Arc(size(radius)?),
        })
    };
    Some(Leads { lead_in: lead(leads.lead_in)?, lead_out: lead(leads.lead_out)? })
}
