//! Where the cursor snaps on the sheet while drawing. The one job owned here: [`snap_sheet`], the place a click of a
//! drawing tool lands and the named kind of place it is, from which the tool lays its ties, and [`Snapped::hit`], the
//! hit a drawing tool takes from it.
//!
//! The order:
//! 1. the place a line being drawn touches a curve, when it is nearer than every vertex;
//! 2. a vertex: a point of the sketch (an end, a centre, the origin) or a place two curves meet on a closed contour -
//!    always, since that is topology;
//! 3. with inference on, the nearest of the best rank among the middles of lines, the crossings of two curves, of
//!    curves with the axes and with the centre lines of the circles, the quadrants, the middles of other open curves,
//!    the grid along a line, and the place of a curve or a centre line nearest the pointer;
//!
//! An edge of a body is no place to snap to: it comes into the sketch by the projection alone.
//! 4. with inference on, an axis of the sheet, the coordinate along it still pulled to the grid;
//! 5. with inference on, a node of the grid;
//! 6. the pointer itself.
//!
//! What a drag moves is no target. Reported behaviour: a point led a few pixels a frame stuck to its own place a frame
//! ago and was let go short (measured, 1 mm short of a 7 mm drag), and a rectangle led by its centre caught the
//! middle of its own diagonal (led 12 mm, it came 10.7).

use std::collections::BTreeSet;

use qymcad_curve2::{Curve, MeetReach, Nearby, Segment2};
use qymcad_doc::{EntityRec, Id, SketchPointRec};
use qymcad_math::work::{WorkKind, did};
use qymcad_math::{Best, Length, Point2, tol};

use crate::sheet::{NearCurve, crossings_among, quadrant_side, reach_on_sheet, stands_about};
use crate::touch::{TouchAsk, touch_from};
use crate::{
    CentreLine, CentreWay, EmptyPlace, Hit, PointerAt, Reach, ReachTable, SheetAxis, SheetCurve, SheetScene, SketchHit,
    centre_lines,
};

/// The least step the grid is snapped to, in millimetres: a step typed as nought or below would put a node under
/// every pixel.
const GRID_LEAST: f64 = 0.1;

/// How much farther than the reach of a snap a curve may pass the pointer and still be asked for places, in logical
/// points: every place offered lies on its curve and is taken within the reach of a snap, so a curve farther than
/// that offers nothing. Crossing every pair of 70 000 pieces each frame took 15 s.
pub(crate) const NEAR_MARGIN: f64 = 1.0;

/// How long the pieces of the axes and grid lines crossed with the curves near the pointer are, in reaches of a snap
/// either side of the pointer.
const CROSS_SPAN: f64 = 4.0;

/// Whether a drawing tool ties its points to what they land on.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Ties {
    /// Points snap and are tied.
    #[default]
    Held,
    /// "No ties" on the bar of the tool: the point goes where the pointer is and nothing snaps.
    Free,
}

/// Whether the snaps beyond the points are on: middles, crossings, quadrants, places on curves, the axes, the grid.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Inference {
    /// On.
    On,
    /// Off: only the points and the joints of two curves on a closed contour.
    Off,
}

/// The person's snapping choices.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SnapSettings {
    /// Whether points snap at all.
    pub ties: Ties,
    /// Whether the snaps beyond the points are on.
    pub inference: Inference,
    /// The step of the grid.
    pub grid: Length,
}

/// What a snap is asked.
#[derive(Clone, Debug, PartialEq)]
pub struct SnapAsk {
    /// The pointer.
    pub at: PointerAt,
    /// The person's snapping choices.
    pub settings: SnapSettings,
    /// Where the line being drawn starts, when a line is being drawn: the place it touches a curve is offered first.
    pub drawing_from: Option<Point2>,
    /// The first node of a spline being drawn that a click back on closes it: a vertex, though no point of the sketch.
    pub closes_at: Option<Point2>,
    /// The points a drag moves: they, the places they stand and the curves standing on them are no targets.
    pub moving: Vec<Id<SketchPointRec>>,
}

/// What a curve is crossed with.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum CrossedWith {
    /// Another curve.
    Curve(Id<EntityRec>),
    /// An axis of the sheet.
    Axis(SheetAxis),
    /// A centre line of a circle.
    CentreLine {
        /// The circle.
        circle: Id<EntityRec>,
        /// Which of its two lines.
        way: CentreWay,
    },
}

/// The kind of place the cursor snapped to: what the tool ties the point it lays there to.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum SnapKind {
    /// A point of the sketch, the origin among them: the new point is the same point.
    End(Id<SketchPointRec>),
    /// The centre of a circle, an arc or an ellipse.
    Centre(Id<SketchPointRec>),
    /// The place a line being drawn touches a curve.
    Touch {
        /// The curve.
        curve: Id<EntityRec>,
    },
    /// The middle of a line.
    Middle {
        /// The line.
        line: Id<EntityRec>,
    },
    /// A place a curve crosses another curve or an axis.
    Crossing {
        /// The curve.
        curve: Id<EntityRec>,
        /// What it crosses.
        with: CrossedWith,
    },
    /// A quadrant of a circle, an arc or an ellipse.
    Quadrant {
        /// The curve.
        curve: Id<EntityRec>,
    },
    /// The middle of an open curve other than a line, by its length.
    HalfWay {
        /// The curve.
        curve: Id<EntityRec>,
    },
    /// A place on a line where a grid line crosses it.
    GridOnLine {
        /// The line.
        line: Id<EntityRec>,
    },
    /// The place of a curve nearest the pointer.
    OnCurve {
        /// The curve.
        curve: Id<EntityRec>,
    },
    /// The place of a centre line of a circle nearest the pointer, within the line: its ends, a quarter of the radius
    /// past the rim, are no places to snap to.
    OnCentreLine {
        /// The circle.
        circle: Id<EntityRec>,
    },
    /// The first node of a spline being drawn, which a click back on closes.
    Closing,
    /// An axis of the sheet.
    Axis(SheetAxis),
    /// A node of the grid.
    Grid,
    /// Nothing: the pointer itself.
    Free,
}

/// Where the cursor snapped, and to what.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Snapped {
    /// The place, in sketch units.
    pub point: Point2,
    /// What it is.
    pub kind: SnapKind,
}

impl Snapped {
    /// The hit a click of a drawing tool takes where the cursor snapped on the sheet of `scene`: the one door from a
    /// snap to the [`Hit`] a tool reads, so the point the tool lays stands where the snap showed it. A point of the
    /// sketch (an end, a centre, the origin) is that point; the middle of a line and a quadrant are themselves; two
    /// curves crossing are [`SketchHit::Crossing`]; a node of the grid is [`SketchHit::GridNode`]; the touch of a line
    /// being drawn, a crossing with an axis or a centre line, the middle of another curve, the grid along a line and
    /// the nearest place of a curve are a place on that curve. An axis of the sheet, a place on a centre line and the
    /// pointer itself are a place of the sheet where the snap put it: the hit of an axis names no place, so a point
    /// laid from it stood at the pointer, up to the 9 px reach of a snap off the axis. The ties of a point laid there
    /// are read off the geometry by the operation, so a snap that names one curve of two still lands where both pass.
    #[must_use]
    pub fn hit(&self, scene: &SheetScene<'_>) -> Hit {
        let sketch = scene.sketch.sketch;
        let at = self.point;
        let on_sketch = |hit: SketchHit| Hit::Sketch { sketch, hit };
        let on_curve = |curve: Id<EntityRec>| on_sketch(SketchHit::Curve { curve, at });
        let place = Hit::Place { place: EmptyPlace::Sheet { sketch, at } };
        match self.kind {
            SnapKind::End(point) | SnapKind::Centre(point) => on_sketch(SketchHit::Point(point)),
            SnapKind::Middle { line } => on_sketch(SketchHit::Midpoint { line, at }),
            SnapKind::Quadrant { curve } => {
                let side = scene.sketch.curves.iter().find(|c| c.id == curve).and_then(|c| quadrant_side(&c.curve, at));
                match side {
                    Some(side) => on_sketch(SketchHit::Quadrant { curve, side, at }),
                    None => on_curve(curve),
                }
            }
            SnapKind::Crossing { curve, with: CrossedWith::Curve(with) } => {
                on_sketch(SketchHit::Crossing { curve, with, at })
            }
            SnapKind::Crossing {
                curve,
                with: CrossedWith::Axis(_) | CrossedWith::CentreLine { circle: _, way: _ },
            }
            | SnapKind::Touch { curve }
            | SnapKind::HalfWay { curve }
            | SnapKind::GridOnLine { line: curve }
            | SnapKind::OnCurve { curve } => on_curve(curve),
            SnapKind::Grid => on_sketch(SketchHit::GridNode { at }),
            SnapKind::Closing | SnapKind::Axis(_) | SnapKind::OnCentreLine { circle: _ } | SnapKind::Free => place,
        }
    }
}

/// Where the cursor snaps on the sheet.
#[must_use]
pub fn snap_sheet(scene: &SheetScene<'_>, ask: &SnapAsk, reach: &ReachTable) -> Snapped {
    let here = scene.sheet.unproject(ask.at.screen);
    let free = Snapped { point: here, kind: SnapKind::Free };
    if ask.settings.ties == Ties::Free {
        return free;
    }
    let snap = Snapper::new(scene, ask, *reach);
    let vertex = snap.vertex();
    if let Some(from) = ask.drawing_from {
        let touch = snap.touch(from);
        if touch.measure().is_some_and(|off| vertex.beats(off))
            && let Some(found) = touch.found()
        {
            return found;
        }
    }
    if let Some(found) = vertex.found() {
        return found;
    }
    if ask.settings.inference == Inference::Off {
        return free;
    }
    snap.inferred().or_else(|| snap.on_axis()).or_else(|| snap.on_grid()).unwrap_or(free)
}

/// The order of the inferred snaps: the first rank within reach wins, the nearest within a rank.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Rank {
    /// The middle of a line.
    Middle,
    /// A crossing of two curves, a crossing with an axis or a centre line, a quadrant, the middle of another curve, the
    /// grid along a line.
    Marked,
    /// The place of a curve or a centre line nearest the pointer.
    OnCurve,
}

/// Where a curve crosses an axis of the sheet.
struct AxisMeeting {
    axis: SheetAxis,
    at: Point2,
}

/// Where `curve` crosses the pieces of the axes near the pointer.
fn axis_meetings(curve: &Curve, axes: &[Axis]) -> Vec<AxisMeeting> {
    axes.iter()
        .flat_map(|axis| {
            curve
                .meet(&Curve::Line(axis.piece), MeetReach::Stitch)
                .into_iter()
                .map(|meeting| AxisMeeting { axis: axis.axis, at: meeting.at })
        })
        .collect()
}

/// An inferred snap offered.
struct Offer {
    rank: Rank,
    off: f64,
    snapped: Snapped,
}

/// One snap.
struct Snapper<'s, 'a> {
    scene: &'s SheetScene<'a>,
    at: PointerAt,
    here: Point2,
    within: f64,
    /// The square about the pointer a snap is looked for in: the reach of a snap with the margin for asking a curve.
    about: Nearby,
    grid: f64,
    /// The first node of a spline being drawn that a click back on closes it.
    closes_at: Option<Point2>,
    moving: BTreeSet<Id<SketchPointRec>>,
    /// Where the moving points stand, by their x.
    moving_at: Vec<Point2>,
    /// The curves near the pointer that the drag leaves where they are.
    near: Vec<NearCurve<'a>>,
    /// The centre lines passing near the pointer.
    near_centre_lines: Vec<CentreLine>,
}

impl<'s, 'a> Snapper<'s, 'a> {
    fn new(scene: &'s SheetScene<'a>, ask: &'s SnapAsk, reach: ReachTable) -> Snapper<'s, 'a> {
        let here = scene.sheet.unproject(ask.at.screen);
        let within = reach.px(Reach::Snap);
        let about = Nearby { at: here, within: reach_on_sheet(scene.sheet, within) };
        // a drag of a whole drawing moves every point of it: each is looked up in a set, never walked for
        let moving: BTreeSet<Id<SketchPointRec>> = ask.moving.iter().copied().collect();
        // a place asked against them is within reach, so the moving points farther off are no matter
        let mut moving_at: Vec<Point2> =
            scene.sketch.points_about(about).filter(|p| moving.contains(&p.id)).map(|p| p.at).collect();
        moving_at.sort_by(|one, other| one.x.total_cmp(&other.x));
        let stands = |curve: &SheetCurve| !curve.stands_on.iter().any(|id| moving.contains(id));
        let near = scene.sketch.curves_about(about).filter(|c| stands(c)).filter_map(|c| c.passing(about)).collect();
        // the centre lines of a circle dragged go with it: nothing is snapped to where they stood
        let near_centre_lines = centre_lines(scene.sketch.curves.iter().filter(|c| stands(c)))
            .filter(|line| Curve::Line(line.piece).nearest(here).point.distance(here) <= about.within.mm)
            .collect();
        Snapper {
            scene,
            at: ask.at,
            here,
            within: within.points,
            about,
            grid: ask.settings.grid.mm.max(GRID_LEAST),
            closes_at: ask.closes_at,
            moving,
            moving_at,
            near,
            near_centre_lines,
        }
    }

    /// How far the sheet point `p` lands from the pointer.
    fn off(&self, p: Point2) -> f64 {
        self.scene.sheet.project(p).distance(self.at.screen)
    }

    /// Whether `p` stands where a moving point stands, looked for among those of its x: a drawing of 4 593 points
    /// dragged whole, each place asked against each of them, measured 21 million distances a frame.
    fn moves(&self, p: Point2) -> bool {
        let same = tol::SAME_POINT.mm;
        let from = self.moving_at.partition_point(|q| q.x < p.x - same);
        self.moving_at[from..].iter().take_while(|q| q.x <= p.x + same).any(|q| {
            did(WorkKind::PairTried, 1);
            q.distance(p) <= same
        })
    }

    /// The nearest point of the sketch or joint of two curves on a closed contour within reach.
    fn vertex(&self) -> Best<f64, Snapped> {
        let mut best: Best<f64, Snapped> = Best::least();
        // the first node of a spline being drawn, before the points: the preview of the spline lays a point of its own
        // on the same place, which the tool drawing it does not hold
        if let Some(first) = self.closes_at {
            let off = self.off(first);
            if off <= self.within {
                best.offer(off, Snapped { point: first, kind: SnapKind::Closing });
            }
        }
        for point in self.scene.sketch.points_about(self.about) {
            let off = self.off(point.at);
            if off > self.within || self.moving.contains(&point.id) || self.moves(point.at) {
                continue;
            }
            let centre = self.scene.sketch.curves.iter().any(|c| c.centre == Some(point.id));
            let kind = if centre { SnapKind::Centre(point.id) } else { SnapKind::End(point.id) };
            best.offer(off, Snapped { point: point.at, kind });
        }
        self.joints(&mut best);
        best
    }

    /// Offers `best` the joints of two curves on a closed contour within reach.
    fn joints(&self, best: &mut Best<f64, Snapped>) {
        // WHERE TWO CURVES MEET ON A CLOSED CONTOUR, and nowhere else along it:
        // the end of an edge whose neighbour is cut from another curve. Any other crossing of two curves is an inferred
        // snap, after the middle of a line (`inferred`), as the released sketch ranked it (4 of the inference)
        for contour in &self.scene.sketch.contours {
            let edges = contour.outline.edges();
            for (index, edge) in edges.iter().enumerate() {
                let Some(next) = edges.get((index + 1) % edges.len()) else { continue };
                let Some(ends) = edge.curve.ends() else { continue };
                if next.tag == edge.tag || !stands_about(ends.end, self.about) {
                    continue;
                }
                let off = self.off(ends.end);
                if off <= self.within && !self.moves(ends.end) {
                    let kind = SnapKind::Crossing { curve: edge.tag, with: CrossedWith::Curve(next.tag) };
                    best.offer(off, Snapped { point: ends.end, kind });
                }
            }
        }
    }

    /// The nearest place within reach where the line drawn from `from` touches a curve near the pointer.
    fn touch(&self, from: Point2) -> Best<f64, Snapped> {
        let mut best: Best<f64, Snapped> = Best::least();
        for NearCurve { item, foot } in &self.near {
            let Some(at) = touch_from(&item.curve, TouchAsk { from, start: foot.t }) else { continue };
            let off = self.off(at);
            if off <= self.within {
                best.offer(off, Snapped { point: at, kind: SnapKind::Touch { curve: item.id } });
            }
        }
        best
    }

    /// The best inferred place within reach: the place of the best rank, the nearest of that rank.
    fn inferred(&self) -> Option<Snapped> {
        let mut offers: Vec<Offer> = Vec::new();
        let axes = self.axes();
        for near in &self.near {
            self.on_curve(near, &axes, &mut offers);
        }
        let curves: Vec<&SheetCurve> = self.near.iter().map(|near| near.item).collect();
        for found in crossings_among(&curves, self.about) {
            let kind = SnapKind::Crossing { curve: found.first.id, with: CrossedWith::Curve(found.second.id) };
            self.offer(&mut offers, Rank::Marked, Snapped { point: found.meeting.at, kind });
        }
        self.on_centre_lines(&mut offers);
        offers
            .into_iter()
            .min_by(|one, other| one.rank.cmp(&other.rank).then(one.off.total_cmp(&other.off)))
            .map(|best| best.snapped)
    }

    /// `snapped` offered at `rank` when it stands within reach of the pointer.
    fn offer(&self, offers: &mut Vec<Offer>, rank: Rank, snapped: Snapped) {
        let off = self.off(snapped.point);
        if off <= self.within {
            offers.push(Offer { rank, off, snapped });
        }
    }

    /// The two axes of the sheet as pieces of line across the pointer, as far as a crossing is looked for.
    fn axes(&self) -> [Axis; 2] {
        let span = CROSS_SPAN * self.about.within.mm;
        [
            Axis {
                axis: SheetAxis::X,
                piece: Segment2 {
                    from: Point2 { x: self.here.x - span, y: 0.0 },
                    to: Point2 { x: self.here.x + span, y: 0.0 },
                },
            },
            Axis {
                axis: SheetAxis::Y,
                piece: Segment2 {
                    from: Point2 { x: 0.0, y: self.here.y - span },
                    to: Point2 { x: 0.0, y: self.here.y + span },
                },
            },
        ]
    }

    /// The places a curve near the pointer offers: its middle or half way, the grid on a line, its crossings with
    /// the axes, the centre lines and the reference edges, its quadrants, and the place on it nearest the pointer.
    fn on_curve(&self, near: &NearCurve<'_>, axes: &[Axis], offers: &mut Vec<Offer>) {
        let NearCurve { item, foot } = near;
        let curve = &item.curve;
        let id = item.id;
        // where the line crosses an axis the crossing is the snap, not a node of the grid that falls on it: the
        // cursor names the crossing, as the released snap did
        let crossings = axis_meetings(curve, axes);
        if let Curve::Line(_) = curve {
            self.offer(
                offers,
                Rank::Middle,
                Snapped { point: curve.half_way().point, kind: SnapKind::Middle { line: id } },
            );
            for at in self.grid_on(curve) {
                if crossings.iter().all(|crossing| crossing.at.distance(at) > tol::SAME_POINT.mm) {
                    self.offer(offers, Rank::Marked, Snapped { point: at, kind: SnapKind::GridOnLine { line: id } });
                }
            }
        } else if !curve.is_closed() {
            self.offer(
                offers,
                Rank::Marked,
                Snapped { point: curve.half_way().point, kind: SnapKind::HalfWay { curve: id } },
            );
        }
        for crossing in &crossings {
            let kind = SnapKind::Crossing { curve: id, with: CrossedWith::Axis(crossing.axis) };
            self.offer(offers, Rank::Marked, Snapped { point: crossing.at, kind });
        }
        for found in curve.quadrants() {
            self.offer(offers, Rank::Marked, Snapped { point: found.point, kind: SnapKind::Quadrant { curve: id } });
        }
        self.offer(offers, Rank::OnCurve, Snapped { point: foot.point, kind: SnapKind::OnCurve { curve: id } });
        for line in self.near_centre_lines.iter().filter(|line| line.circle != id) {
            for meeting in curve.meet(&Curve::Line(line.piece), MeetReach::Stitch) {
                let with = CrossedWith::CentreLine { circle: line.circle, way: line.way };
                self.offer(
                    offers,
                    Rank::Marked,
                    Snapped { point: meeting.at, kind: SnapKind::Crossing { curve: id, with } },
                );
            }
        }
    }

    /// The place on a centre line nearest the pointer, between its ends.
    fn on_centre_lines(&self, offers: &mut Vec<Offer>) {
        for line in &self.near_centre_lines {
            let along = Curve::Line(line.piece);
            let found = along.nearest(self.here);
            let range = along.range();
            if found.t > range.from && found.t < range.to {
                let kind = SnapKind::OnCentreLine { circle: line.circle };
                self.offer(offers, Rank::OnCurve, Snapped { point: found.point, kind });
            }
        }
    }

    /// The places where the grid lines nearest the pointer's place on `line` cross it: across it the point sticks to
    /// the line, along it to the nearest grid line, so the crossing of a line and the grid can be hit exactly.
    fn grid_on(&self, line: &Curve) -> Vec<Point2> {
        let on = line.nearest(self.here).point;
        let span = CROSS_SPAN * self.about.within.mm;
        let gx = self.to_grid(on.x);
        let gy = self.to_grid(on.y);
        let across = [
            Segment2 { from: Point2 { x: gx, y: on.y - span }, to: Point2 { x: gx, y: on.y + span } },
            Segment2 { from: Point2 { x: on.x - span, y: gy }, to: Point2 { x: on.x + span, y: gy } },
        ];
        across
            .into_iter()
            .flat_map(|piece| line.meet(&Curve::Line(piece), MeetReach::Stitch))
            .map(|meeting| meeting.at)
            .collect()
    }

    /// The nearest grid coordinate.
    fn to_grid(&self, v: f64) -> f64 {
        (v / self.grid).round() * self.grid
    }

    /// An axis of the sheet within reach: across it the coordinate becomes nought, along it it goes to the grid when
    /// a grid line is within reach.
    fn on_axis(&self) -> Option<Snapped> {
        let sheet = self.scene.sheet;
        let at = self.at.screen;
        // how far the pointer stands from its foot on each axis and on each line of the grid, on the screen: the view
        // may be turned, the X axis up the screen
        let off = |p: Point2| sheet.project(p).distance(at);
        let off_upright = off(Point2 { x: 0.0, y: self.here.y });
        let off_level = off(Point2 { x: self.here.x, y: 0.0 });
        if off_upright > self.within && off_level > self.within {
            return None;
        }
        let gx = self.to_grid(self.here.x);
        let gy = self.to_grid(self.here.y);
        let x = if off_upright <= self.within {
            0.0
        } else if off(Point2 { x: gx, y: self.here.y }) <= self.within {
            gx
        } else {
            self.here.x
        };
        let y = if off_level <= self.within {
            0.0
        } else if off(Point2 { x: self.here.x, y: gy }) <= self.within {
            gy
        } else {
            self.here.y
        };
        let axis = if off_upright <= off_level { SheetAxis::Y } else { SheetAxis::X };
        Some(Snapped { point: Point2 { x, y }, kind: SnapKind::Axis(axis) })
    }

    /// A node of the grid within reach.
    fn on_grid(&self) -> Option<Snapped> {
        let node = Point2 { x: self.to_grid(self.here.x), y: self.to_grid(self.here.y) };
        (self.off(node) <= self.within).then_some(Snapped { point: node, kind: SnapKind::Grid })
    }
}

/// A piece of an axis of the sheet near the pointer, crossed with the curves.
struct Axis {
    axis: SheetAxis,
    piece: Segment2,
}
