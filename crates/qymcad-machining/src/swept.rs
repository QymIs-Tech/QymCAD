//! Where a part stands under a cut: the highest of its surface - level, sloped or round - over the places the cutter
//! goes, inside the chain of the cut for a pocket, along one side of it for a contour. The one job owned here: how high
//! the part stands there against the chain, so a cut going into it is told before it is made. The simulation tells the
//! same of every cell of the stock (`qymcad_toolpath::BlockLeft::standing`), which takes the whole setup and a thread
//! of its own; here a few hundred places of one cut are asked at every value typed.

use std::sync::Arc;

use qymcad_cam::{ContourSide, PathOf, PathWork, SetupSide};
use qymcad_curve2::{Contour, Winding};
use qymcad_kernel_port::Drawn;
use qymcad_math::{Angle, Box2, Frame3, Length, Placement, Point2, Point3, Span3, Unit3, Vec2, tol};
use qymcad_mesh::Triangle3;
use qymcad_toolpath::{CutterSwept, MoveKind};

use crate::copy_index::CopyIndex;
use crate::laid::up_in_copy;

/// The part a chain was picked on, as the view draws its copy: what a cut along the chain is held against.
#[derive(Clone, Debug)]
pub(crate) struct PartUnder {
    /// The copy, drawn.
    pub(crate) drawn: Arc<Drawn>,
    /// Its triangles, found by where they stand.
    pub(crate) index: CopyIndex,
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
    /// The cutter.
    pub(crate) cutter: CutterSwept,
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
    /// The cutter.
    pub(crate) cutter: CutterSwept,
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

/// A place the cutter goes over, seen in the plane of the chain, and how high over the bottom of the cut the tip of the
/// cutter passes there: none under its flat.
#[derive(Clone, Copy)]
struct Place {
    at: Point2,
    tip: f64,
}

/// Where the surfaces of a part are looked for.
#[derive(Clone, Copy)]
struct StandsIn {
    /// Reaching over this height over the chain.
    over: f64,
    /// Seen over this box of the plane of the chain.
    seen: Box2,
}

/// How many places along the chain are asked, one more at most for every edge of it.
const MOST_ALONG: u16 = 240;
/// How many places across the inside of the chain are asked along each axis.
const ACROSS: u16 = 32;
/// How many steps of a way and how many rings of the cutter its radius is laid in: 0.75 mm apart under a cutter of 6.
const PER_RADIUS: u32 = 4;
/// How much a surface that hangs looks down, as a share of one looking straight down: the triangles of an upright wall
/// look down by less, two degrees.
const LOOKS_DOWN: f64 = 0.035;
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
    /// round a boss; `None` where the cut goes into nothing - down to a face, in a window, outside the part. Under the
    /// rounding of a tip it is told less by as much as the tip passes higher there: how high a bottom clears the part.
    pub(crate) fn highest(&self, cut: &CutOver<'_>) -> Option<Length> {
        let over = self.over(cut.bottom);
        let up = up_in_copy(self.placed, cut.from);
        let height = |corner: &Point3| self.height(*corner, up);
        let top = self.top_over(over, up)?;
        let strays = self.drawn.strays;
        let seen = match cut.swept {
            // whatever of the part stands over the bottom is cut, wherever it stands
            Swept::Over => return Some(Length::mm(top)),
            Swept::Within(_) => cut.chain.bounds(),
            Swept::Beside(_) => cut.chain.bounds().grown(cut.reach(strays)),
        };
        let surfaces = self.surfaces(StandsIn { over, seen }, up);
        if surfaces.is_empty() {
            return None;
        }
        let corners = surfaces.iter().flat_map(|surface| surface.corners);
        let mut places = cut.places(strays);
        places.sort_by(|a, b| a.at.x.total_cmp(&b.at.x));
        let under = surfaces.iter().flat_map(|surface| self.heights(*surface, &places, up));
        let mut standing: Vec<Standing> = corners
            .map(|corner| Standing { height: height(&corner), at: self.plane.project(corner) })
            .filter(|one| one.height > over)
            .collect();
        standing.sort_by(|a, b| b.height.total_cmp(&a.height));
        let mut highest = under.filter(|height| *height > over).reduce(f64::max);
        // from the highest down: one no higher than what is found already adds nothing, however low the tip passes
        for one in standing {
            if highest.is_some_and(|found| found >= one.height) {
                break;
            }
            let height = cut.cleared(one.at, self.drawn.strays).map(|place| one.height - place.tip);
            highest = height.filter(|height| *height > over).into_iter().chain(highest).reduce(f64::max);
        }
        highest.map(Length::mm)
    }

    /// HOW HIGH THE PART STANDS OVER THE CHAIN where the cutter goes onto its walls and off them, when it stands over
    /// the bottom of the cut there; `None` where the ways go into nothing.
    pub(crate) fn highest_on_ways(&self, ways: &WaysOver<'_>) -> Option<Length> {
        let over = self.over(ways.bottom);
        let up = up_in_copy(self.placed, ways.from);
        let _top = self.top_over(over, up)?;
        let into_copy = self.placed.inverse();
        let in_copy = |at| into_copy.point(ways.path.frame.point(at));
        let mut places: Vec<Place> = Vec::new();
        for centre in ways.centres() {
            let on_chain = self.plane.project(in_copy(centre));
            places.extend(
                ways.under_cutter(self.drawn.strays)
                    .map(|off| Place { at: on_chain + off, tip: ways.cutter.over(off.length()) }),
            );
        }
        places.sort_by(|a, b| a.at.x.total_cmp(&b.at.x));
        let surfaces = self.surfaces(StandsIn { over, seen: seen_by(&places) }, up);
        let under = surfaces.iter().flat_map(|surface| self.heights(*surface, &places, up));
        under.filter(|height| *height > over).reduce(f64::max).map(Length::mm)
    }

    /// WHETHER THE PART HANGS IN THE WAY of the moves `ways` of a path: a surface of it looking away from the spindle
    /// with the cutter under it, or inside it, as it passes. What stands at the level of a cut is kept off by the cut
    /// itself; this is what begins higher up, beside it.
    pub(crate) fn hangs_over(&self, ways: &WaysOver<'_>) -> bool {
        let up = up_in_copy(self.placed, ways.from);
        let looks_down = |triangle: &Triangle3| {
            triangle.area_vector().unit().is_some_and(|normal| normal.get().dot(up.get()) < -LOOKS_DOWN)
        };
        self.met_by(ways, &looks_down)
    }

    /// WHETHER THE PART STANDS UNDER the moves `ways` of a path of another part: any of it reaches over the tip of the
    /// cutter where the cutter passes. Nothing of the path keeps off it, so its walls and its top count as what hangs.
    pub(crate) fn stands_under(&self, ways: &WaysOver<'_>) -> bool {
        self.met_by(ways, &|_| true)
    }

    /// Whether a surface of the part `counts` takes, over the bottom of `ways`, reaches over the tip of the cutter as
    /// it passes along them.
    fn met_by(&self, ways: &WaysOver<'_>, counts: &dyn Fn(&Triangle3) -> bool) -> bool {
        let up = up_in_copy(self.placed, ways.from);
        let over = self.over(ways.bottom);
        if self.top_over(over, up).is_none() {
            return false;
        }
        let into_copy = self.placed.inverse();
        let mut places: Vec<Place> = Vec::new();
        for centre in ways.centres() {
            let centre = into_copy.point(ways.path.frame.point(centre));
            let on_plane = self.plane.project(centre);
            let height = self.height(centre, up);
            places.extend(
                ways.under_cutter(self.drawn.strays)
                    .map(|off| Place { at: on_plane + off, tip: height + ways.cutter.over(off.length()) }),
            );
        }
        places.sort_by(|a, b| a.at.x.total_cmp(&b.at.x));
        let strays = self.over(Length::mm(0.0));
        let surfaces = self.surfaces(StandsIn { over, seen: seen_by(&places) }, up);
        let mut counted = surfaces.iter().filter(|surface| counts(surface));
        counted.any(|surface| self.heights(*surface, &places, up).any(|height| height > strays))
    }

    /// The height over the chain past which the part stands over a bottom `bottom` over it: its triangles stray by as
    /// much as they do from the surface, the circles of its edges across the walls alone.
    fn over(&self, bottom: Length) -> f64 {
        bottom.mm + tol::HELD.mm.max(self.drawn.surface_strays().mm)
    }

    /// How high `at` stands over the chain, `up` the way to the spindle.
    fn height(&self, at: Point3, up: Unit3) -> f64 {
        (at - self.plane.origin).dot(up.get())
    }

    /// How high the highest corner of the part stands over the chain, where it stands over `over`.
    fn top_over(&self, over: f64, up: Unit3) -> Option<f64> {
        self.index.corner_along(up.get()).map(|corner| self.height(corner, up)).filter(|height| *height > over)
    }

    /// The triangles of the part that stand in `within`: some more of them may be given, none left out.
    fn surfaces(&self, within: StandsIn, up: Unit3) -> Vec<Triangle3> {
        let StandsIn { over, seen } = within;
        let reaches = |corners: &[Point3]| corners.iter().any(|corner| self.height(*corner, up) > over);
        let over_seen = |span: &Span3| {
            let corners = span.corners();
            reaches(&corners) && seen.meets(Box2::of_points(corners.map(|corner| self.plane.project(corner))))
        };
        let mut found = Vec::new();
        self.index.near(&over_seen, &mut |triangle| {
            if reaches(&triangle.corners) {
                found.push(triangle);
            }
        });
        found
    }

    /// How high `surface` stands over the chain at those of `places`, in order along X, it is over, less by how high
    /// the tip passes there.
    fn heights(&self, surface: Triangle3, places: &[Place], up: Unit3) -> impl Iterator<Item = f64> {
        let corners: [Point2; 3] = surface.corners.map(|corner| self.plane.project(corner));
        let seen = Box2::of_points(corners);
        let from = corners.iter().map(|at| at.x).fold(f64::INFINITY, f64::min);
        let to = corners.iter().map(|at| at.x).fold(f64::NEG_INFINITY, f64::max);
        let under =
            places.iter().skip(places.partition_point(|one| one.at.x < from)).take_while(move |one| one.at.x <= to);
        under.filter(move |one| seen.meets(Box2::of_points([one.at]))).filter_map(move |one| {
            let on_plane: Point3 = self.plane.lift(one.at);
            surface.meets(on_plane, up.get()).map(|height| height - one.tip)
        })
    }
}

/// The box of `places` seen in the plane of the chain.
fn seen_by(places: &[Place]) -> Box2 {
    Box2::of_points(places.iter().map(|place| place.at))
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
        let stepped = self.cutter.radius.mm / f64::from(PER_RADIUS);
        // from the last move back: of those seen alike from above the lowest is kept
        let legs: Vec<_> = path.legs().filter(|leg| self.kinds.contains(&leg.step.kind())).collect();
        for leg in legs.into_iter().rev() {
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
        let reach = (self.cutter.radius.mm * (1.0 - 2.0 * BY_WALL) - strays.mm - self.past.mm).max(0.0);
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
    /// The places the cut goes over; none for a facing, which goes over the whole part.
    fn places(&self, strays: Length) -> Vec<Place> {
        match self.swept {
            Swept::Within(_) => self.within(strays),
            Swept::Beside(side) => self.beside(side, self.wall(strays)),
            Swept::Over => Vec::new(),
        }
    }

    /// How far from its chain a contour goes: the farthest of its places.
    fn reach(&self, strays: Length) -> Length {
        let wall = self.wall(strays);
        Length::mm(self.across_band(wall).into_iter().fold(wall, f64::max))
    }

    /// How near the chain or an island a place asked may stand: the layer left on the wall and a twentieth of the
    /// cutter past `strays`, as far as the triangles of a round wall stray to either side of it.
    fn wall(&self, strays: Length) -> f64 {
        strays.mm + self.off.near.mm + BY_WALL * 2.0 * self.cutter.radius.mm
    }

    /// The place `at` as a pocket takes it away - inside the chain and outside its islands, clear of their walls: the
    /// flat of the cutter everywhere it comes, the rounding of its tip nearer a wall. `None` for one it does not take.
    /// A contour is held at its places alone: what stands past an inner corner it does not enter is none of it.
    fn cleared(&self, at: Point2, strays: Length) -> Option<Place> {
        let Swept::Within(islands) = self.swept else { return None };
        // the box first: most of a part stands outside the pocket
        let inside = self.chain.bounds().meets(Box2::of_points([at]))
            && self.chain.contains(at)
            && !islands.iter().any(|island| island.contains(at));
        if !inside {
            return None;
        }
        let walls = std::iter::once(self.chain).chain(islands);
        let off = walls.filter_map(|wall| wall.distance_to(at)).fold(f64::INFINITY, f64::min);
        (off >= self.wall(strays)).then(|| Place { at, tip: self.tip_over(off) })
    }

    /// How high over the bottom the tip passes `off` from a wall, of every way the cutter runs along it: its axis goes
    /// no nearer the wall than its radius past the layer left there.
    fn tip_over(&self, off: f64) -> f64 {
        self.cutter.over((self.off.near.mm + self.cutter.radius.mm - off).max(0.0))
    }

    /// The places a pocket goes over, seen in the plane of the chain, none nearer a wall than
    /// [`CutOver::wall`].
    fn within(&self, strays: Length) -> Vec<Place> {
        let wall = self.wall(strays);
        let Box2::Spanned(span) = self.chain.bounds() else { return Vec::new() };
        let share = |k: u16| (f64::from(k) + 0.5) / f64::from(ACROSS);
        let size = span.max - span.min;
        let across = (0..ACROSS).flat_map(|row| {
            (0..ACROSS).map(move |column| span.min + Vec2 { x: size.x * share(column), y: size.y * share(row) })
        });
        let beside = self.beside(ContourSide::Inside, wall).into_iter().map(|place| place.at);
        across.chain(beside).filter_map(|at| self.cleared(at, strays)).collect()
    }

    /// The places beside the chain on `side` of it, over the width of the cutter, the first `wall` from it. One nearer
    /// another stretch of the chain than its own lies past an inner corner the cutter does not enter.
    fn beside(&self, side: ContourSide, wall: f64) -> Vec<Place> {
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
                    clear.then(|| Place { at, tip: self.tip_beside(off) })
                }));
            }
        }
        places
    }

    /// How high over the bottom the tip of the cutter of a contour passes `off` from the chain: its axis goes from its
    /// radius past the layer left there to as much farther as the passes before a finishing one go.
    fn tip_beside(&self, off: f64) -> f64 {
        let farthest = self.off.near.mm + self.off.more.mm + self.cutter.radius.mm;
        self.tip_over(off).max(self.cutter.over((off - farthest).max(0.0)))
    }

    /// How far from the chain the places across the width of the cutter stand: from `wall` to the far side of the
    /// cutter where it goes farthest out.
    fn across_band(&self, wall: f64) -> Vec<f64> {
        let off = self.off.near.mm + self.off.more.mm;
        let far = (off + 2.0 * self.cutter.radius.mm * (1.0 - BY_WALL)).max(wall);
        let steps = (1..MOST_ACROSS_BAND).find(|steps| wall + f64::from(*steps) * ACROSS_BAND >= far);
        let steps = steps.unwrap_or(MOST_ACROSS_BAND);
        (0..=steps).map(|k| wall + (far - wall) * f64::from(k) / f64::from(steps)).collect()
    }
}
