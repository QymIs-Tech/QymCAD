//! The tabs of a contour: places along it the cutter does not go down to the bottom, so the part stays held by the
//! stock round it once the cut is through. The one job owned here: where the tabs stand along a course, and the moves
//! over them - the cutter rises to their top, crosses them level and goes down again along the stretch past them, there
//! and back down a slope, never straight down into what is not cut yet.

use std::ops::RangeInclusive;

use qymcad_math::{Length, Point2, Point3, tol};

use crate::cut::{Along, Layer, fed, rapid, run};
use crate::entry::{Descent, plunge, zigzag};
use crate::input::positive;
use crate::piece::{Piece, begun_at, far_along, length_of, nearest, place_at};
use crate::{EndMill, EntrySlope, FeedRef, Heights, InputRefusal, Motion, Move, MoveKind, MoveRefusal, ToolpathWriter};

/// Tabs as asked.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TabsSpec {
    /// How many stand along each loop.
    pub count: u16,
    /// How wide the material of each is left.
    pub width: Length,
    /// How high each stands over the bottom of the cut.
    pub height: Length,
}

/// Tabs left along every course of a contour. Made only by [`Tabs::new`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tabs {
    spec: TabsSpec,
}

impl Tabs {
    /// The tabs of `spec`.
    ///
    /// # Errors
    ///
    /// [`InputRefusal::TabsOfNothing`] for none of them, or for a width or a height not above zero.
    pub fn new(spec: TabsSpec) -> Result<Tabs, InputRefusal> {
        if spec.count > 0 && positive(spec.width.mm) && positive(spec.height.mm) {
            Ok(Tabs { spec })
        } else {
            Err(InputRefusal::TabsOfNothing)
        }
    }

    /// How high their tops stand in a cut of `heights`.
    ///
    /// # Errors
    ///
    /// [`InputRefusal::TabsPastDepth`] for tabs as high as the cut is deep: nothing would be cut under them.
    pub(crate) fn top_in(self, heights: Heights) -> Result<f64, InputRefusal> {
        let height = self.spec.height;
        if height.mm >= heights.depth().mm - tol::SAME_POINT.mm {
            return Err(InputRefusal::TabsPastDepth { height, depth: heights.depth() });
        }
        Ok(heights.bottom() + height.mm)
    }

    /// THE COURSE `pieces` PARTED AT ITS TABS, on its straight pieces where they hold them ([`Tabs::on_straight`]),
    /// else spaced evenly along it ([`Tabs::evenly`]), the material each leaves as wide as asked: the cutter of `cut`
    /// takes its radius off either end, seen straight across, so round a corner and along an arc the cutter runs over
    /// a tab longer. `None` where they leave less than half of the course between them.
    fn along(self, pieces: &[Piece], cut: TabCut) -> Option<Tabbed> {
        let whole = length_of(pieces);
        let space = whole / f64::from(self.spec.count);
        let straight = self.spec.width.mm + 2.0 * cut.tool.radius().mm;
        if straight > space / 2.0 {
            return None;
        }
        let spaced = Spaced { space, half: straight / 2.0 };
        let middles = self.on_straight(pieces, spaced).unwrap_or_else(|| self.evenly(pieces, spaced));
        let mut edges = Vec::new();
        let mut places = Vec::new();
        for middle in middles {
            let half = half_of(pieces, TabAt { middle, spaced })?;
            edges.extend([middle - half, middle + half]);
            places.push(place_at(pieces, middle)?.point);
        }
        parted_at(pieces, &edges).map(|parts| Tabbed { parts, top: cut.top, places })
    }

    /// THE COURSE `pieces` PARTED AT THE TABS STANDING BESIDE IT ([`TabsBeside`]), each as wide as asked; it begins
    /// between two of them ([`begun_off`]). Tabs that run into each other are crossed as one. `None` where they leave
    /// nothing of the course between them.
    fn along_beside(self, pieces: &[Piece], beside: &TabsBeside, cut: TabCut) -> Option<Tabbed> {
        let half = self.spec.width.mm / 2.0 + cut.tool.radius().mm;
        let middles = beside.stations(pieces);
        let space = length_of(pieces) / f64::from(u32::try_from(middles.len()).ok()?.max(1));
        let mut edges: Vec<f64> = Vec::new();
        for middle in middles {
            // a course a little shorter than the one the tabs were spaced along may have no room to bend one longer
            let half = half_of(pieces, TabAt { middle, spaced: Spaced { space, half } }).unwrap_or(half);
            put_after(&mut edges, TabEdges { from: middle - half, to: middle + half });
        }
        let long = length_of(pieces);
        let inside = |edge: &f64| *edge > tol::SAME_POINT.mm && *edge < long - tol::SAME_POINT.mm;
        if !edges.iter().all(inside) {
            return None;
        }
        // another course stands beside the walls, never beside this one: its own places are asked by nobody
        let places = Vec::new();
        parted_at(pieces, &edges).map(|parts| Tabbed { parts, top: cut.top, places })
    }

    /// THE MIDDLES OF THE TABS ON THE STRAIGHT PIECES of the course `pieces` alone: the room of each piece is it less
    /// the half of a tab at either end, and the tabs share the rooms laid end to end evenly, so a tab is crossed whole
    /// along one straight piece, off the corners, and the places hang on the shape of the course alone. `None` where
    /// the rooms do not hold the tabs with as much cut between two as one is long: the course is then mostly round.
    fn on_straight(self, pieces: &[Piece], spaced: Spaced) -> Option<Vec<f64>> {
        let half = spaced.half;
        let rooms = straight_rooms(pieces, half);
        let held: f64 = rooms.iter().map(|room| room.end() - room.start()).sum();
        let each = held / f64::from(self.spec.count);
        if each < 4.0 * half {
            return None;
        }
        let mut middles = Vec::new();
        let mut before = 0.0;
        let mut wanted = (0..self.spec.count).map(|k| (f64::from(k) + 0.5) * each).peekable();
        for room in rooms {
            let long = room.end() - room.start();
            while let Some(at) = wanted.next_if(|at| *at <= before + long) {
                middles.push(room.start() + (at - before));
            }
            before += long;
        }
        if middles.len() != usize::from(self.spec.count) {
            return None;
        }
        // all on one flat of a course mostly round (a D) they would hold the part from one side: spread over the
        // whole of it instead, as evenly
        let whole = length_of(pieces);
        let first = middles.first().copied().unwrap_or(0.0);
        let last = middles.last().copied().unwrap_or(whole);
        let round = whole - last + first;
        let widest = middles.windows(2).filter_map(|pair| Some(pair.get(1)? - pair.first()?)).fold(round, f64::max);
        (widest <= SPREAD * spaced.space).then_some(middles)
    }

    /// The middles of the tabs `spaced` evenly along the whole course `pieces`, shifted off its corners as far as
    /// they go ([`Tabs::shift_off_corners`]).
    fn evenly(self, pieces: &[Piece], spaced: Spaced) -> Vec<f64> {
        let shift = self.shift_off_corners(pieces, spaced);
        (0..self.spec.count).map(|k| (f64::from(k) + shift) * spaced.space).collect()
    }

    /// How far past the start of a course the first of the tabs `spaced` stands, as a share of the space between two:
    /// of [`SHIFTS`] the one that puts the most of them whole on straight pieces, off the corners.
    fn shift_off_corners(self, pieces: &[Piece], spaced: Spaced) -> f64 {
        let Spaced { space, half } = spaced;
        let straight = straight_rooms(pieces, half);
        let whole_on_straight = |shift: f64| {
            let middles = (0..self.spec.count).map(|k| (f64::from(k) + shift) * space);
            middles.filter(|middle| straight.iter().any(|piece| piece.contains(middle))).count()
        };
        // of equals the first of the list stays
        SHIFTS.into_iter().rev().max_by_key(|shift| whole_on_straight(*shift)).unwrap_or(0.5)
    }

    /// As many of these tabs as the course `pieces` holds; `None` where it holds not one.
    fn fitted(self, pieces: &[Piece], cut: TabCut) -> Option<Tabbed> {
        let of = |count| Tabs { spec: TabsSpec { count, ..self.spec } };
        (1..=self.spec.count).rev().find_map(|count| of(count).along(pieces, cut))
    }
}

/// THE ROOM OF THE MIDDLE OF A TAB ON EACH STRAIGHT PIECE of the course `pieces`, how far along it: the piece less
/// `half` at either end, so a tab whose middle stands there is crossed whole along it; none on a piece too short.
fn straight_rooms(pieces: &[Piece], half: f64) -> Vec<RangeInclusive<f64>> {
    let mut rooms = Vec::new();
    let mut gone = 0.0;
    for piece in pieces {
        let end = gone + piece.length();
        if matches!(piece, Piece::Line(_)) && end - gone > 2.0 * half {
            rooms.push(gone + half..=end - half);
        }
        gone = end;
    }
    rooms
}

/// The tabs of a wall beside which another course runs: where their middles stand, and how far from the course one may
/// stand to be crossed by it.
pub(crate) struct TabsBeside {
    /// The middles.
    pub(crate) places: Vec<Point2>,
    /// The farthest, mm.
    pub(crate) within: f64,
}

impl TabsBeside {
    /// How far along the course `pieces` each of them stands, in the order run.
    fn stations(&self, pieces: &[Piece]) -> Vec<f64> {
        let near = self.places.iter().filter_map(|place| nearest(pieces, *place));
        let mut found: Vec<f64> =
            near.filter(|one| one.distance <= self.within).map(|one| far_along(pieces, one.place)).collect();
        found.sort_by(f64::total_cmp);
        found
    }
}

/// The closed course `pieces` BEGUN OFF THE TABS beside it: half way from the last of them to the first; as it is with
/// none. `None` never for a line or an arc.
pub(crate) fn begun_off(pieces: &[Piece], beside: &TabsBeside) -> Option<Vec<Piece>> {
    let stations = beside.stations(pieces);
    let (Some(first), Some(last)) = (stations.first(), stations.last()) else { return Some(pieces.to_vec()) };
    let long = length_of(pieces);
    let middle = f64::midpoint(*last, first + long);
    let start = if middle < long { middle } else { middle - long };
    begun_at(pieces, place_at(pieces, start)?)
}

/// The shares of the space between two tabs the first of them is tried at, the best liked first. A tab is at most half
/// of a space long, so none of them reaches the start of the course.
const SHIFTS: [f64; 5] = [0.5, 0.4, 0.6, 0.3, 0.7];

/// How many spaces of an even spread the widest gap between two tabs laid on the straight pieces may span before they
/// are spread evenly along the whole course instead: an even spread leaves 1 space between two; the half circle of a D
/// of radius r is pi r of a course of (2 + pi) r, 2.4 spaces of four tabs, so four tabs all on its flat are refused.
const SPREAD: f64 = 2.0;

/// In how many steps a tab bent round a corner is made longer, up to half of the space: each a fortieth of it at most.
const LONGER: u8 = 20;

/// Tabs along a course of a known length.
#[derive(Clone, Copy)]
struct Spaced {
    /// From the middle of one to the middle of the next.
    space: f64,
    /// Half of the length the cutter crosses one over, along a straight course.
    half: f64,
}

/// One of the tabs along a course.
#[derive(Clone, Copy)]
struct TabAt {
    /// How far along the course its middle stands.
    middle: f64,
    /// The tabs it is one of.
    spaced: Spaced,
}

/// Half of the length the cutter crosses the tab `at` over: the least that leaves its ends as far apart, seen
/// straight, as they stand along a straight course. `None` where half of the space is not enough.
fn half_of(pieces: &[Piece], at: TabAt) -> Option<f64> {
    let TabAt { middle, spaced: Spaced { space, half } } = at;
    let wide =
        |half: f64| Some(place_at(pieces, middle - half)?.point.distance(place_at(pieces, middle + half)?.point));
    let longer = |step: u8| half + (space / 4.0 - half) * f64::from(step) / f64::from(LONGER);
    (0..=LONGER).map(longer).find(|tried| wide(*tried).is_some_and(|wide| wide >= 2.0 * half - tol::SAME_POINT.mm))
}

/// The course `pieces` parted at `edges`, how far along it each tab begins and ends in turn: it begins between two
/// tabs. An edge at the end of a piece is the start of the next: no piece of no length is left before it.
fn parted_at(pieces: &[Piece], edges: &[f64]) -> Option<Vec<Part>> {
    let mut parts = vec![Part { lies: Lies::Between, pieces: Vec::new() }];
    let mut gone = 0.0;
    let mut ahead = edges.iter().peekable();
    for piece in pieces {
        let mut left = *piece;
        let end = gone + piece.length();
        while let Some(edge) = ahead.next_if(|edge| **edge < end - tol::SAME_POINT.mm) {
            if edge - gone > tol::SAME_POINT.mm {
                let halves = left.parted((edge - gone) / left.length())?;
                parts.last_mut()?.pieces.push(halves.first);
                left = halves.second;
                gone = *edge;
            }
            let lies = if parts.last()?.lies == Lies::Between { Lies::OnTab } else { Lies::Between };
            parts.push(Part { lies, pieces: Vec::new() });
        }
        parts.last_mut()?.pieces.push(left);
        gone = end;
    }
    Some(parts)
}

/// Where a part of a course lies.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Lies {
    /// Between two tabs: cut to the level of the pass.
    Between,
    /// Over a tab: cut to its top.
    OnTab,
}

/// A part of a course parted at its tabs.
#[derive(Clone, Debug, PartialEq)]
struct Part {
    lies: Lies,
    pieces: Vec<Piece>,
}

/// A course parted at its tabs.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Tabbed {
    /// Its parts in the order run, the first and the last of them between two tabs.
    parts: Vec<Part>,
    /// The level of the tops of the tabs.
    top: f64,
    /// Where the middles of the tabs stand.
    places: Vec<Point2>,
}

impl Tabbed {
    /// Whether a pass at the level `z` goes under the tops of the tabs.
    pub(crate) fn under(&self, z: f64) -> bool {
        z < self.top - tol::SAME_POINT.mm
    }

    /// How far along the course each tab begins and ends in turn.
    fn edges(&self) -> Vec<f64> {
        let mut gone = 0.0;
        let parts = self.parts.iter().take(self.parts.len().saturating_sub(1));
        parts
            .map(|part| {
                gone += length_of(&part.pieces);
                gone
            })
            .collect()
    }

    /// THE SAME TABS ON THE LINE OF THE PART `line`, told in place of the course they part: every edge at the foot of
    /// its place on the line, the radius off it, where the controller stands told that foot. `None` where the feet do
    /// not run along the line in the order of the course.
    fn on(&self, line: &[Piece]) -> Option<Tabbed> {
        let mut edges: Vec<f64> = Vec::new();
        for part in self.parts.iter().take(self.parts.len().saturating_sub(1)) {
            let foot = far_along(line, nearest(line, part.pieces.last()?.end())?.place);
            if edges.last().is_some_and(|before| foot <= *before) {
                return None;
            }
            edges.push(foot);
        }
        let parts = parted_at(line, &edges)?;
        let held = parts.len() == self.parts.len() && parts.iter().all(|part| !part.pieces.is_empty());
        held.then(|| Tabbed { parts, top: self.top, places: self.places.clone() })
    }
}

/// A course with its tabs.
#[derive(Clone)]
pub(crate) struct Held<'a> {
    /// Its pieces as they are.
    free: &'a [Piece],
    /// Its parts; `None` with no tabs.
    tabbed: Option<Tabbed>,
}

/// A course and the tabs of the wall it runs beside.
#[derive(Clone, Copy)]
pub(crate) struct CourseBeside<'a> {
    /// Its pieces, a closed course begun off the tabs ([`begun_off`]).
    pub(crate) pieces: &'a [Piece],
    /// The tabs.
    pub(crate) beside: &'a TabsBeside,
}

/// What a pass runs.
#[derive(Clone, Copy)]
pub(crate) enum Cut<'a> {
    /// The whole course at its level.
    Free(&'a [Piece]),
    /// The course over its tabs.
    OverTabs(&'a Tabbed),
}

impl Cut<'_> {
    /// Where it begins.
    pub(crate) fn start(self) -> Option<Point2> {
        let first = match self {
            Cut::Free(pieces) => pieces.first(),
            Cut::OverTabs(tabbed) => tabbed.parts.first().and_then(|part| part.pieces.first()),
        };
        first.map(|piece| piece.start())
    }
}

impl<'a> Held<'a> {
    /// The course `pieces` with no tab along it.
    pub(crate) fn free(pieces: &'a [Piece]) -> Held<'a> {
        Held { free: pieces, tabbed: None }
    }

    /// The course `pieces` with every one of `tabs`; `None` where it does not hold them ([`Tabs::along`]).
    pub(crate) fn whole(tabs: Tabs, pieces: &'a [Piece], cut: TabCut) -> Option<Held<'a>> {
        Some(Held { free: pieces, tabbed: Some(tabs.along(pieces, cut)?) })
    }

    /// The course `pieces` with as many of `tabs` as it holds, none along one too short for a single tab.
    pub(crate) fn fitted(tabs: Tabs, pieces: &'a [Piece], cut: TabCut) -> Held<'a> {
        Held { free: pieces, tabbed: tabs.fitted(pieces, cut) }
    }

    /// The course `pieces` with the tabs standing beside it ([`Tabs::along_beside`]); `None` where it does not hold
    /// them.
    pub(crate) fn beside(tabs: Tabs, course: CourseBeside<'a>, cut: TabCut) -> Option<Held<'a>> {
        let CourseBeside { pieces, beside } = course;
        Some(Held { free: pieces, tabbed: Some(tabs.along_beside(pieces, beside, cut)?) })
    }

    /// Where the middles of its tabs stand.
    pub(crate) fn places(&self) -> &[Point2] {
        self.tabbed.as_ref().map_or(&[], |tabbed| &tabbed.places)
    }

    /// What a pass at the level `z` runs: the pieces as they are where it does not go under the tabs.
    pub(crate) fn at(&self, z: f64) -> Cut<'_> {
        let under = self.tabbed.as_ref().filter(|tabbed| tabbed.under(z));
        under.map_or(Cut::Free(self.free), Cut::OverTabs)
    }

    /// THE COURSE AND THE LINE OF THE PART `line` TOLD IN ITS PLACE, over the same tabs. Every place of an arc of the
    /// course round a sharp corner of the line stands over that one corner, where a controller stands at the start of
    /// the arc whatever place is told: an edge on such an arc is carried off it, a tab only longer. `None` where a tab
    /// carried so runs past the place the course begins at.
    pub(crate) fn told_on(&self, line: &[Piece]) -> Option<ToldTabs<'a>> {
        let Some(tabbed) = &self.tabbed else { return Some(ToldTabs { held: self.clone(), on_line: None }) };
        let corners = self.corners_over(line);
        let mut edges: Vec<f64> = Vec::new();
        for [from, to] in tabbed.edges().as_chunks::<2>().0 {
            // corner after corner: an edge carried off one arc onto the next is carried on
            let back = |at: f64, corner: &RangeInclusive<f64>| if corner.contains(&at) { *corner.start() } else { at };
            let on = |at: f64, corner: &RangeInclusive<f64>| if corner.contains(&at) { *corner.end() } else { at };
            let from = corners.iter().rev().fold(*from, back);
            put_after(&mut edges, TabEdges { from, to: corners.iter().fold(*to, on) });
        }
        let inside = edges.first().is_none_or(|first| *first > tol::SAME_POINT.mm)
            && edges.last().is_none_or(|last| *last < length_of(self.free) - tol::SAME_POINT.mm);
        let parts = inside.then(|| parted_at(self.free, &edges)).flatten()?;
        let tabbed = Tabbed { parts, top: tabbed.top, places: tabbed.places.clone() };
        let on_line = Some(tabbed.on(line)?);
        Some(ToldTabs { held: Held { free: self.free, tabbed: Some(tabbed) }, on_line })
    }

    /// The stretches of the course over the corners of `line`, in the order run, each [`OFF_CORNER`] longer at either
    /// end: its arcs about a sharp corner of the line, or about an arc of it no wider than that.
    fn corners_over(&self, line: &[Piece]) -> Vec<RangeInclusive<f64>> {
        let mut corners = Vec::new();
        let mut gone = 0.0;
        for piece in self.free {
            let end = gone + piece.length();
            let corner = match piece {
                // the foot of its middle on the line is what it turns about: a round wall has it a radius away
                Piece::Arc(arc) => nearest(line, piece.curve().at(0.5))
                    .is_some_and(|near| near.place.point.distance(arc.centre) <= OFF_CORNER),
                Piece::Line(_) => false,
            };
            if corner {
                corners.push(gone - OFF_CORNER..=end + OFF_CORNER);
            }
            gone = end;
        }
        corners
    }
}

/// What tabs are left by.
#[derive(Clone, Copy)]
pub(crate) struct TabCut {
    /// The cutter.
    pub(crate) tool: EndMill,
    /// The level of their tops.
    pub(crate) top: f64,
}

/// Where the cutter stands as it comes onto a course, and how steep it goes down from there.
#[derive(Clone, Copy)]
pub(crate) struct Stood {
    /// The level.
    pub(crate) level: f64,
    /// The slope.
    pub(crate) slope: EntrySlope,
    /// How it goes over the tabs.
    pub(crate) way: TabWay,
}

/// How far off a corner of the line told the edge of a tab is carried: the cutter then stands over a straight stretch
/// of it, and the controller rises and goes down square to that stretch.
const OFF_CORNER: f64 = 0.1;

/// Where a tab begins and ends along a course.
#[derive(Clone, Copy)]
struct TabEdges {
    /// Where it begins.
    from: f64,
    /// Where it ends.
    to: f64,
}

/// The tab `tab` put after those of `edges`, how far along the course each begins and ends in turn; one that runs into
/// the last of them is crossed as one with it.
fn put_after(edges: &mut Vec<f64>, tab: TabEdges) {
    match edges.last_mut() {
        Some(end) if tab.from <= *end => *end = end.max(tab.to),
        Some(_) | None => edges.extend([tab.from, tab.to]),
    }
}

/// A course with its tabs, and the line of the part told in its place with the same tabs.
pub(crate) struct ToldTabs<'a> {
    /// The course.
    pub(crate) held: Held<'a>,
    /// The line told; `None` with no tabs.
    pub(crate) on_line: Option<Tabbed>,
}

/// How a pass goes over its tabs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum TabWay {
    /// Up at the rapid, across, and down past each tab there and back along a slope: no compensation is on, so the
    /// motion may turn back on itself.
    ThereAndBack,
    /// Compensation is on: the motion never turns back, as a controller offsets a reversed move to the other side of
    /// it, and between two moves in the plane stands at most one move along Z alone, as a controller looks one move
    /// ahead in the plane: fed up onto a tab, across, straight down past it to the level at the plunge feed.
    Forward,
}

/// THE MOVES OF A PASS OVER TABS, the cutter over the start of the course as it `stood`. There and back
/// ([`TabWay::ThereAndBack`]): along every stretch between two tabs down a slope from the level of the pass before -
/// where the material not cut yet begins - to the level of this one, then level along it; up to the top of the tab
/// ahead at the rapid and level across it. Forward ([`TabWay::Forward`]): the moves of [`forward_over`].
pub(crate) fn over_tabs(
    writer: &mut ToolpathWriter,
    tabbed: &Tabbed,
    layer: Layer,
    stood: Stood,
) -> Result<(), MoveRefusal> {
    let Layer { above, z } = layer;
    let Stood { level: mut stood, slope, way } = stood;
    if way == TabWay::Forward {
        let moves = forward_over(tabbed, Forward { stood, z })?;
        return moves.into_iter().try_for_each(|step| writer.push(step));
    }
    for Part { lies, pieces } in &tabbed.parts {
        let Some(start) = pieces.first().map(|piece| piece.start()) else { continue };
        match lies {
            Lies::OnTab => {
                if stood < tabbed.top - tol::SAME_POINT.mm {
                    writer.push(rapid(MoveKind::Retract, Point3::at(start, tabbed.top))?)?;
                }
                stood = tabbed.top;
            }
            Lies::Between => {
                if stood > above + tol::SAME_POINT.mm {
                    plunge(writer, Point3::at(start, above))?;
                    stood = above;
                }
                zigzag(writer, Descent { course: pieces, above: stood, z, slope })?;
                stood = z;
            }
        }
        run(writer, Along { kind: MoveKind::Cut, pieces, z: stood })?;
    }
    Ok(())
}

/// The levels of a pass over tabs that goes forward only.
#[derive(Clone, Copy)]
pub(crate) struct Forward {
    /// Where the cutter stands as it comes onto the course.
    pub(crate) stood: f64,
    /// The level of the pass between the tabs.
    pub(crate) z: f64,
}

/// THE MOVES OF A PASS OVER TABS THAT NEVER TURNS BACK: over a tab one fed move up to its top, then level across; past
/// it one move straight down to the level of the pass at the plunge feed - one step down into the material, as a
/// rectangular tab is cut under compensation - then level along. The centre and the line of the part told in its place
/// are both written by it, so the controller rises and goes down where the centre does.
pub(crate) fn forward_over(tabbed: &Tabbed, levels: Forward) -> Result<Vec<Move>, MoveRefusal> {
    let Forward { stood: mut level, z } = levels;
    let mut out = Vec::new();
    for Part { lies, pieces } in &tabbed.parts {
        let Some(start) = pieces.first().map(|piece| piece.start()) else { continue };
        let onto = match lies {
            Lies::OnTab => tabbed.top,
            Lies::Between => z,
        };
        let to = Point3::at(start, onto);
        if onto > level + tol::SAME_POINT.mm {
            out.push(Move::new(MoveKind::Cut, Motion::Line { to, feed: FeedRef::Cut })?);
        } else if onto < level - tol::SAME_POINT.mm {
            out.push(Move::new(MoveKind::Plunge, Motion::Line { to, feed: FeedRef::Plunge })?);
        }
        level = onto;
        for piece in pieces {
            out.push(fed(MoveKind::Cut, *piece, level)?);
        }
    }
    Ok(out)
}
