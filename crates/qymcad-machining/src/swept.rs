//! Where a part stands under a cut: the highest of its surface - level, sloped or round - over the places the cutter
//! goes, inside the chain of the cut for a pocket, along one side of it for a contour. The one job owned here: how high
//! the part stands there against the chain, so a cut going into it is told before it is made. The simulation tells the
//! same of every cell of the stock (`qymcad_toolpath::BlockLeft::standing`), which takes the whole setup and a thread
//! of its own; here a few hundred places of one cut are asked at every value typed.

use std::sync::Arc;

use qymcad_cam::{ContourSide, PathOf, PathWork, SetupSide};
use qymcad_curve2::{Contour, Winding};
use qymcad_kernel_port::Drawn;
use qymcad_math::{Angle, Box2, Frame3, Length, Placement, Point2, Point3, Unit3, Vec2, tol};
use qymcad_mesh::Triangle3;
use qymcad_toolpath::MoveKind;

use crate::laid::up_in_copy;

/// The part a chain was picked on, as the view draws its copy: what a cut along the chain is held against.
#[derive(Clone, Debug)]
pub(crate) struct PartUnder {
    /// The copy, drawn.
    pub(crate) drawn: Arc<Drawn>,
    /// The plane of the chain, in the frame of the copy.
    pub(crate) plane: Frame3,
    /// Where the copy stands on the table.
    pub(crate) placed: Placement,
}

/// Where a cut goes.
#[derive(Clone, Copy)]
pub(crate) enum Swept<'a> {
    /// Everywhere inside the chain but these islands: a pocket.
    Within(&'a [Contour<u32>]),
    /// Along the chain, on this side of it: a contour.
    Beside(ContourSide),
    /// Over the whole part: a facing of its stock.
    Over,
}

/// A cut along a chain, held against the part.
#[derive(Clone, Copy)]
pub(crate) struct CutOver<'a> {
    pub(crate) chain: &'a Contour<u32>,
    pub(crate) swept: Swept<'a>,
    /// The side of the part its setup cuts from.
    pub(crate) from: SetupSide,
    /// The diameter of the cutter.
    pub(crate) wide: Length,
    /// How far off the walls it goes.
    pub(crate) off: OffWalls,
    /// How high its bottom stands over the chain.
    pub(crate) bottom: Length,
}

/// How far off its walls a cut goes beyond the width of its cutter.
#[derive(Clone, Copy, Debug)]
pub(crate) struct OffWalls {
    /// The layer left on them, which the cutter does not touch.
    pub(crate) near: Length,
    /// How much farther out than that it goes before a finishing pass.
    pub(crate) more: Length,
}

/// The ways of a path onto its walls and off them, held against the part: its leads, the circle of its helix.
#[derive(Clone, Copy)]
pub(crate) struct WaysOver<'a> {
    /// The path.
    pub(crate) path: &'a PathOf,
    /// The kinds of the moves of its ways.
    pub(crate) kinds: &'static [MoveKind],
    /// The side of the part its setup cuts from.
    pub(crate) from: SetupSide,
    /// The radius of the cutter.
    pub(crate) radius: Length,
    /// How far past its walls the cut is asked to go, so far into the part on purpose; zero for none.
    pub(crate) past: Length,
    /// How high its bottom stands over the chain.
    pub(crate) bottom: Length,
}

/// A corner of the part standing over the bottom of a cut: how high over the chain, and where in its plane.
struct Standing {
    height: f64,
    at: Point2,
}

/// How many places along the chain are asked, one more at most for every edge of it.
const MOST_ALONG: u16 = 240;
/// How many places across the inside of the chain are asked along each axis.
const ACROSS: u16 = 32;
/// How many steps of a way and how many rings of the cutter its radius is laid in: 0.75 mm apart under a cutter of 6.
const PER_RADIUS: u32 = 4;
/// How many places a ring of the cutter is laid in.
const ROUND_CUTTER: u32 = 12;
/// How far from the chain the places beside it begin and how far short of the far side of the cutter they end, as a
/// share of its diameter.
const BY_WALL: f64 = 0.05;
/// How far apart the places across the width of the cutter stand at most, in mm: a rail thinner than it may stand
/// between two of them.
const ACROSS_BAND: f64 = 1.0;
/// The most places across the width of the cutter: 1 mm apart under a cutter of 26 mm, farther under a wider one.
const MOST_ACROSS_BAND: u16 = 24;

impl PartUnder {
    /// HOW HIGH THE PART STANDS OVER THE CHAIN where `cut` goes, when it stands over the bottom of it: nothing over the
    /// chain for the face the chain is the outline of, under it for the floor of a pocket of the part or the shelf
    /// round a boss; `None` where the cut goes into nothing - down to a face, in a window, outside the part.
    pub(crate) fn highest(&self, cut: &CutOver<'_>) -> Option<Length> {
        let over = self.over(cut.bottom);
        let up = up_in_copy(self.placed, cut.from);
        let height = |corner: &Point3| self.height(*corner, up);
        let surfaces = self.surfaces(over, up);
        if surfaces.is_empty() {
            return None;
        }
        let corners = surfaces.iter().flat_map(|surface| surface.corners);
        let mut places = match cut.swept {
            // whatever of the part stands over the bottom is cut, wherever it stands
            Swept::Over => return corners.map(|corner| height(&corner)).reduce(f64::max).map(Length::mm),
            Swept::Within(_) => cut.within(self.drawn.strays),
            Swept::Beside(side) => cut.beside(side, cut.wall(self.drawn.strays)),
        };
        places.sort_by(|a, b| a.x.total_cmp(&b.x));
        let under = surfaces.iter().flat_map(|surface| self.heights(*surface, &places, up));
        let mut standing: Vec<Standing> = corners
            .map(|corner| Standing { height: height(&corner), at: self.plane.project(corner) })
            .filter(|one| one.height > over)
            .collect();
        standing.sort_by(|a, b| b.height.total_cmp(&a.height));
        let alone = standing.iter().find(|one| cut.clears(one.at, self.drawn.strays)).map(|one| one.height);
        under.filter(|height| *height > over).chain(alone).reduce(f64::max).map(Length::mm)
    }

    /// HOW HIGH THE PART STANDS OVER THE CHAIN where the cutter goes onto its walls and off them, when it stands over
    /// the bottom of the cut there; `None` where the ways go into nothing.
    pub(crate) fn highest_on_ways(&self, ways: &WaysOver<'_>) -> Option<Length> {
        let over = self.over(ways.bottom);
        let up = up_in_copy(self.placed, ways.from);
        let surfaces = self.surfaces(over, up);
        if surfaces.is_empty() {
            return None;
        }
        let into_copy = self.placed.inverse();
        let in_copy = |at| into_copy.point(ways.path.frame.point(at));
        let mut places: Vec<Point2> = Vec::new();
        for centre in ways.centres() {
            let on_chain = self.plane.project(in_copy(centre));
            places.extend(ways.under_cutter(self.drawn.strays).map(|off| on_chain + off));
        }
        places.sort_by(|a, b| a.x.total_cmp(&b.x));
        let under = surfaces.iter().flat_map(|surface| self.heights(*surface, &places, up));
        under.filter(|height| *height > over).reduce(f64::max).map(Length::mm)
    }

    /// The height over the chain past which the part stands over a bottom `bottom` over it: its triangles stray.
    fn over(&self, bottom: Length) -> f64 {
        bottom.mm + tol::HELD.mm.max(self.drawn.strays.mm)
    }

    /// How high `at` stands over the chain, `up` the way to the spindle.
    fn height(&self, at: Point3, up: Unit3) -> f64 {
        (at - self.plane.origin).dot(up.get())
    }

    /// The triangles of the part that reach over `over`.
    fn surfaces(&self, over: f64, up: Unit3) -> Vec<Triangle3> {
        let reaches = |triangle: &Triangle3| triangle.corners.iter().any(|corner| self.height(*corner, up) > over);
        self.drawn.built.mesh().placed_triangles().filter(reaches).collect()
    }

    /// How high `surface` stands over the chain at those of `places`, in order along X, it is over.
    fn heights(&self, surface: Triangle3, places: &[Point2], up: Unit3) -> impl Iterator<Item = f64> {
        let corners: [Point2; 3] = surface.corners.map(|corner| self.plane.project(corner));
        let seen = Box2::of_points(corners);
        let from = corners.iter().map(|at| at.x).fold(f64::INFINITY, f64::min);
        let to = corners.iter().map(|at| at.x).fold(f64::NEG_INFINITY, f64::max);
        let under = places.iter().skip(places.partition_point(|at| at.x < from)).take_while(move |at| at.x <= to);
        under.filter(move |at| seen.meets(Box2::of_points([**at]))).filter_map(move |at| {
            let on_plane: Point3 = self.plane.lift(*at);
            surface.meets(on_plane, up.get())
        })
    }
}

/// A move of a way seen from above, gone along at every level alike.
#[derive(Clone, Copy, PartialEq)]
struct SeenFromAbove {
    from: Point2,
    to: Point2,
}

impl WaysOver<'_> {
    /// Where the centre of the cutter goes along the ways, in the frame of the path.
    fn centres(&self) -> Vec<Point3> {
        let PathWork::Moves(path) = &self.path.work else { return Vec::new() };
        let mut gone: Vec<SeenFromAbove> = Vec::new();
        let mut centres = Vec::new();
        let stepped = self.radius.mm / f64::from(PER_RADIUS);
        for leg in path.legs().filter(|leg| self.kinds.contains(&leg.step.kind())) {
            let Some(course) = leg.course() else { continue };
            let seen = SeenFromAbove { from: course.at(0.0).flat(), to: course.at(1.0).flat() };
            if gone.contains(&seen) {
                continue;
            }
            gone.push(seen);
            let steps = (1..u32::from(MOST_ALONG)).find(|steps| f64::from(*steps) * stepped >= course.length());
            let steps = steps.unwrap_or(u32::from(MOST_ALONG));
            centres.extend((0..=steps).map(|k| course.at(f64::from(k) / f64::from(steps))));
        }
        centres
    }

    /// The places under the cutter about its centre, clear of the wall it cuts by its own radius, by as much as the
    /// triangles of the wall stray.
    fn under_cutter(&self, strays: Length) -> impl Iterator<Item = Vec2> {
        let reach = (self.radius.mm * (1.0 - 2.0 * BY_WALL) - strays.mm - self.past.mm).max(0.0);
        (0..=PER_RADIUS).flat_map(move |ring| {
            let off = reach * f64::from(ring) / f64::from(PER_RADIUS);
            (0..ROUND_CUTTER).map(move |k| {
                let way = Angle::degrees(360.0 * f64::from(k) / f64::from(ROUND_CUTTER));
                Vec2 { x: way.cos() * off, y: way.sin() * off }
            })
        })
    }
}

impl CutOver<'_> {
    /// How near the chain or an island a place asked may stand: the layer left on the wall and a twentieth of the
    /// cutter past `strays`, as far as the triangles of a round wall stray to either side of it.
    fn wall(&self, strays: Length) -> f64 {
        strays.mm + self.off.near.mm + BY_WALL * self.wide.mm
    }

    /// Whether a pocket takes the place `at` away: inside the chain and outside its islands, clear of their walls. A
    /// contour is held at its places alone: what stands past an inner corner it does not enter is none of it.
    fn clears(&self, at: Point2, strays: Length) -> bool {
        let Swept::Within(islands) = self.swept else { return false };
        let wall = self.wall(strays);
        let off = |contour: &Contour<u32>| contour.distance_to(at).is_none_or(|far| far >= wall);
        // the box first: most of a part stands outside the pocket
        self.chain.bounds().meets(Box2::of_points([at]))
            && self.chain.contains(at)
            && off(self.chain)
            && islands.iter().all(|island| !island.contains(at) && off(island))
    }

    /// The places a pocket goes over, seen in the plane of the chain, none nearer a wall than
    /// [`CutOver::wall`].
    fn within(&self, strays: Length) -> Vec<Point2> {
        let wall = self.wall(strays);
        let Box2::Spanned(span) = self.chain.bounds() else { return Vec::new() };
        let share = |k: u16| (f64::from(k) + 0.5) / f64::from(ACROSS);
        let size = span.max - span.min;
        let across = (0..ACROSS).flat_map(|row| {
            (0..ACROSS).map(move |column| span.min + Vec2 { x: size.x * share(column), y: size.y * share(row) })
        });
        let mut places: Vec<Point2> = across.chain(self.beside(ContourSide::Inside, wall)).collect();
        places.retain(|at| self.clears(*at, strays));
        places
    }

    /// The places beside the chain on `side` of it, over the width of the cutter, the first `wall` from it. One nearer
    /// another stretch of the chain than its own lies past an inner corner the cutter does not enter.
    fn beside(&self, side: ContourSide, wall: f64) -> Vec<Point2> {
        // the inside of a chain run counter-clockwise lies on its left
        let left = match (side, Winding::of_signed(self.chain.signed_area())) {
            (ContourSide::Inside, Winding::CounterClockwise) | (ContourSide::Outside, Winding::Clockwise) => 1.0,
            (ContourSide::Inside, Winding::Clockwise) | (ContourSide::Outside, Winding::CounterClockwise) => -1.0,
        };
        let step = (self.chain.length() / f64::from(MOST_ALONG)).max(tol::WELD.mm);
        let across = self.across_band(wall);
        let mut places = Vec::new();
        for edge in self.chain.edges() {
            let curve = &edge.curve;
            let range = curve.range();
            let count = (1..=MOST_ALONG).find(|count| f64::from(*count) * step >= curve.length()).unwrap_or(MOST_ALONG);
            for k in 0..count {
                let t = range.from + (range.to - range.from) * (f64::from(k) + 0.5) / f64::from(count);
                let Some(way) = curve.tangent(t) else { continue };
                let aside = way.left().get() * left;
                places.extend(across.iter().filter_map(|&off| {
                    let at = curve.at(t) + aside * off;
                    let clear = self.chain.distance_to(at).is_some_and(|from| from >= off - tol::WELD.mm);
                    clear.then_some(at)
                }));
            }
        }
        places
    }

    /// How far from the chain the places across the width of the cutter stand: from `wall` to the far side of the
    /// cutter where it goes farthest out.
    fn across_band(&self, wall: f64) -> Vec<f64> {
        let off = self.off.near.mm + self.off.more.mm;
        let far = (off + self.wide.mm * (1.0 - BY_WALL)).max(wall);
        let steps = (1..MOST_ACROSS_BAND).find(|steps| wall + f64::from(*steps) * ACROSS_BAND >= far);
        let steps = steps.unwrap_or(MOST_ACROSS_BAND);
        (0..=steps).map(|k| wall + (far - wall) * f64::from(k) / f64::from(steps)).collect()
    }
}
