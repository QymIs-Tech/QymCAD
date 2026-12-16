//! The tabs of a contour: places along it the cutter does not go down to the bottom, so the part stays held by the
//! stock round it once the cut is through. The one job owned here: where the tabs stand along a course, and the moves
//! over them - the cutter rises to their top, crosses them level and goes down again along the stretch past them, there
//! and back down a slope, never straight down into what is not cut yet.

use std::ops::RangeInclusive;

use qymcad_math::{Length, Point2, Point3, tol};

use crate::cut::{Along, Layer, rapid, run};
use crate::entry::{Descent, plunge, zigzag};
use crate::input::positive;
use crate::piece::Piece;
use crate::{FlatEndMill, Heights, InputRefusal, MoveKind, MoveRefusal, ToolpathWriter};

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

/// Tabs left along every closed loop of a contour. Made only by [`Tabs::new`].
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

    /// THE COURSE `pieces` PARTED AT ITS TABS, spaced evenly along it, the material each leaves as wide as asked: the
    /// cutter of `cut` takes its radius off either end, seen straight across, so round a corner and along an arc the
    /// cutter runs over a tab longer. `None` where they leave less than half of the course between them.
    fn along(self, pieces: &[Piece], cut: TabCut) -> Option<Tabbed> {
        let whole: f64 = pieces.iter().map(|piece| piece.length()).sum();
        let space = whole / f64::from(self.spec.count);
        let straight = self.spec.width.mm + 2.0 * cut.tool.radius().mm;
        if straight > space / 2.0 {
            return None;
        }
        let spaced = Spaced { space, half: straight / 2.0 };
        let shift = self.shift_off_corners(pieces, spaced);
        let mut edges = Vec::new();
        for k in 0..self.spec.count {
            let middle = (f64::from(k) + shift) * space;
            let half = half_of(pieces, TabAt { middle, spaced })?;
            edges.extend([middle - half, middle + half]);
        }
        parted_at(pieces, &edges).map(|parts| Tabbed { parts, top: cut.top })
    }

    /// How far past the start of a course the first of the tabs `spaced` stands, as a share of the space between two:
    /// of [`SHIFTS`] the one that puts the most of them whole on straight pieces, off the corners.
    fn shift_off_corners(self, pieces: &[Piece], spaced: Spaced) -> f64 {
        let Spaced { space, half } = spaced;
        let mut gone = 0.0;
        let mut straight: Vec<RangeInclusive<f64>> = Vec::new();
        for piece in pieces {
            let end = gone + piece.length();
            if matches!(piece, Piece::Line(_)) {
                straight.push(gone + half..=end - half);
            }
            gone = end;
        }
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

/// The shares of the space between two tabs the first of them is tried at, the best liked first. A tab is at most half
/// of a space long, so none of them reaches the start of the course.
const SHIFTS: [f64; 5] = [0.5, 0.4, 0.6, 0.3, 0.7];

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
    let wide = |half: f64| Some(place_at(pieces, middle - half)?.distance(place_at(pieces, middle + half)?));
    let longer = |step: u8| half + (space / 4.0 - half) * f64::from(step) / f64::from(LONGER);
    (0..=LONGER).map(longer).find(|tried| wide(*tried).is_some_and(|wide| wide >= 2.0 * half - tol::SAME_POINT.mm))
}

/// The place `far` along the course `pieces`.
fn place_at(pieces: &[Piece], far: f64) -> Option<Point2> {
    let mut left = far;
    for piece in pieces {
        let long = piece.length();
        if left <= long {
            return Some(piece.curve().at((left / long).clamp(0.0, 1.0)));
        }
        left -= long;
    }
    pieces.last().map(|piece| piece.end())
}

/// The course `pieces` parted at `edges`, how far along it each tab begins and ends in turn: it begins between two
/// tabs.
fn parted_at(pieces: &[Piece], edges: &[f64]) -> Option<Vec<Part>> {
    let mut parts = vec![Part { lies: Lies::Between, pieces: Vec::new() }];
    let mut gone = 0.0;
    let mut ahead = edges.iter().peekable();
    for piece in pieces {
        let mut left = *piece;
        let end = gone + piece.length();
        while let Some(edge) = ahead.next_if(|edge| **edge < end) {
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
#[derive(Clone, Debug)]
struct Part {
    lies: Lies,
    pieces: Vec<Piece>,
}

/// A course parted at its tabs.
#[derive(Clone, Debug)]
pub(crate) struct Tabbed {
    /// Its parts in the order run, the first and the last of them between two tabs.
    parts: Vec<Part>,
    /// The level of the tops of the tabs.
    top: f64,
}

/// A course with its tabs.
pub(crate) struct Held<'a> {
    /// Its pieces as they are.
    free: &'a [Piece],
    /// Its parts; `None` with no tabs.
    tabbed: Option<Tabbed>,
}

/// What a pass runs.
#[derive(Clone, Copy)]
pub(crate) enum Cut<'a> {
    /// The whole course at its level.
    Free(&'a [Piece]),
    /// The course over its tabs.
    OverTabs(&'a Tabbed),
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

    /// What a pass at the level `z` runs: the pieces as they are where it does not go under the tabs.
    pub(crate) fn at(&self, z: f64) -> Cut<'_> {
        let under = self.tabbed.as_ref().filter(|tabbed| z < tabbed.top - tol::SAME_POINT.mm);
        under.map_or(Cut::Free(self.free), Cut::OverTabs)
    }
}

/// What tabs are left by.
#[derive(Clone, Copy)]
pub(crate) struct TabCut {
    /// The cutter.
    pub(crate) tool: FlatEndMill,
    /// The level of their tops.
    pub(crate) top: f64,
}

/// THE MOVES OF A PASS OVER TABS, the cutter over the start of the course at the level `stood`: along every stretch
/// between two tabs there and back down a slope from the level of the pass before - where the material not cut yet
/// begins - to the level of this one, then level along it; up to the top of the tab ahead and level across it.
pub(crate) fn over_tabs(
    writer: &mut ToolpathWriter,
    tabbed: &Tabbed,
    layer: Layer,
    stood: f64,
) -> Result<(), MoveRefusal> {
    let Layer { above, z } = layer;
    let mut stood = stood;
    for Part { lies, pieces } in &tabbed.parts {
        let Some(start) = pieces.first().map(|piece| piece.start()) else { continue };
        match lies {
            Lies::OnTab => {
                if stood < tabbed.top - tol::SAME_POINT.mm {
                    writer.push(rapid(MoveKind::Retract, Point3::at(start, tabbed.top))?)?;
                }
                run(writer, Along { kind: MoveKind::Cut, pieces, z: tabbed.top })?;
                stood = tabbed.top;
            }
            Lies::Between => {
                if stood > above + tol::SAME_POINT.mm {
                    plunge(writer, Point3::at(start, above))?;
                    stood = above;
                }
                zigzag(writer, Descent { course: pieces, above: stood, z })?;
                run(writer, Along { kind: MoveKind::Cut, pieces, z })?;
                stood = z;
            }
        }
    }
    Ok(())
}
