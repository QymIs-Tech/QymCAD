//! Where the cursor snaps on the sheet while drawing. The one job owned here: [`snap_sheet`], the place a click of a
//! drawing tool lands and the named kind of place it is, from which the tool lays its ties, and [`Snapped::hit`], the
//! hit a drawing tool takes from it.
//!
//! The order:
//! 1. the place a line being drawn touches a curve, when it is nearer than every vertex;
//! 2. a vertex: a point of the sketch (an end, a centre, the origin), a place two curves meet on a closed contour, or
//!    an end of an edge of a reference body - always, since that is topology;
//! 3. with inference on, the nearest of the best rank among the middles of lines, the crossings of two curves, of
//!    curves with the axes, with the centre lines of the circles and with the edges of the reference bodies, the crossings of those
//!    edges with the axes, the quadrants, the middles of other open curves, the grid along a line or an edge, and the
//!    place of a curve, an edge or a centre line nearest the pointer;
//! 4. with inference on, an axis of the sheet, the coordinate along it still pulled to the grid;
//! 5. with inference on, a node of the grid;
//! 6. the pointer itself.
//!
//! What a drag moves is no target. Reported behaviour: a point led a few pixels a frame stuck to its own place a frame
//! ago and was let go short (measured, 1 mm short of a 7 mm drag), and a rectangle led by its centre caught the
//! middle of its own diagonal (led 12 mm, it came 10.7).

use qymcad_curve2::{Curve, MeetReach, Segment2};
use qymcad_doc::{EntityRec, Id, SketchPointRec};
use qymcad_math::{Best, Length, Point2, tol};
use qymcad_select::SubRef;

use crate::sheet::{crossings_among, quadrant_side};
use crate::touch::{TouchAsk, touch_from};
use crate::{
    CentreLine, CentreWay, EmptyPlace, Hit, PointerAt, Reach, ReachTable, SheetAxis, SheetCurve, SheetReference,
    SheetScene, SketchHit, centre_lines,
};

/// The least step the grid is snapped to, in millimetres: a step typed as nought or below would put a node under
/// every pixel.
const GRID_LEAST: f64 = 0.1;

/// How much farther than the reach of a snap a curve may pass the pointer and still be asked for places, in logical
/// points: every place offered lies on its curve and is taken within the reach of a snap, so a curve farther than
/// that offers nothing. Crossing every pair of 70 000 pieces each frame took 15 s.
const NEAR_MARGIN: f64 = 1.0;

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
    /// Off: only the points, the joints of two curves on a closed contour and the ends of the edges of reference bodies.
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

/// What a curve or an edge of a reference body is crossed with.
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
    /// An edge of a reference body laid on the sheet.
    Reference(SubRef),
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
    /// An end of an edge of a reference body: a corner of the outline of the part the sketch is drawn against.
    ReferenceEnd {
        /// The edge.
        edge: SubRef,
    },
    /// A place an edge of a reference body crosses an axis of the sheet or a centre line.
    ReferenceCrossing {
        /// The edge.
        edge: SubRef,
        /// What it crosses.
        with: CrossedWith,
    },
    /// A place on an edge of a reference body where a grid line crosses it.
    GridOnReference {
        /// The edge.
        edge: SubRef,
    },
    /// The place of an edge of a reference body nearest the pointer.
    OnReference {
        /// The edge.
        edge: SubRef,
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
    /// the nearest place of a curve are a place on that curve. An end of an edge of a reference body, a place along
    /// it, where it crosses an axis, a centre line or the grid are [`SketchHit::OnEdge`]: a place only, the edge
    /// taken into the sketch by the projection alone. An axis of the sheet, a
    /// place on a centre line and the pointer itself are a place of the sheet where the snap put it: the hit of an axis
    /// names no place, so a point laid from it stood at the pointer, up to the 9 px reach of a snap off the axis. The
    /// ties of a point laid there are read off the geometry by the operation, so a snap that names one curve of two
    /// still lands where both pass.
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
                with: CrossedWith::Axis(_) | CrossedWith::CentreLine { circle: _, way: _ } | CrossedWith::Reference(_),
            }
            | SnapKind::Touch { curve }
            | SnapKind::HalfWay { curve }
            | SnapKind::GridOnLine { line: curve }
            | SnapKind::OnCurve { curve } => on_curve(curve),
            SnapKind::Grid => on_sketch(SketchHit::GridNode { at }),
            SnapKind::ReferenceEnd { edge }
            | SnapKind::ReferenceCrossing { edge, with: _ }
            | SnapKind::GridOnReference { edge }
            | SnapKind::OnReference { edge } => on_sketch(SketchHit::OnEdge { edge, at }),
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
    /// A crossing of two curves, a crossing with an axis, a centre line or an edge of a reference body, a quadrant, the
    /// middle of another curve, the grid along a line or an edge.
    Marked,
    /// The place of a curve, an edge or a centre line nearest the pointer.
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
    /// The reach of a snap in sketch units, with the margin for asking a curve.
    reach_mm: f64,
    grid: f64,
    /// The first node of a spline being drawn that a click back on closes it.
    closes_at: Option<Point2>,
    moving: &'s [Id<SketchPointRec>],
    /// Where the moving points stand.
    moving_at: Vec<Point2>,
    /// The curves near the pointer that the drag leaves where they are.
    near: Vec<&'s SheetCurve>,
    /// The edges of the reference bodies passing near the pointer.
    near_references: Vec<&'s SheetReference>,
    /// The centre lines passing near the pointer.
    near_centre_lines: Vec<CentreLine>,
}

impl<'s, 'a> Snapper<'s, 'a> {
    fn new(scene: &'s SheetScene<'a>, ask: &'s SnapAsk, reach: ReachTable) -> Snapper<'s, 'a> {
        let here = scene.sheet.unproject(ask.at.screen);
        let within = reach.px(Reach::Snap).points;
        let scale = scene.sheet.scale.px_per_mm.max(tol::DIRECTION);
        let reach_mm = (within + NEAR_MARGIN) / scale;
        let moving_at: Vec<Point2> =
            scene.sketch.points.iter().filter(|p| ask.moving.contains(&p.id)).map(|p| p.at).collect();
        let near = scene
            .sketch
            .curves
            .iter()
            .filter(|c| !c.stands_on.iter().any(|id| ask.moving.contains(id)))
            .filter(|c| c.curve.nearest(here).point.distance(here) <= reach_mm)
            .collect();
        let near_references = scene
            .sketch
            .references
            .iter()
            .filter(|r| r.nearest(here).is_some_and(|n| n.on_sheet.distance(here) <= reach_mm))
            .collect();
        let near_centre_lines = centre_lines(scene.sketch)
            .into_iter()
            .filter(|line| Curve::Line(line.piece).nearest(here).point.distance(here) <= reach_mm)
            .collect();
        Snapper {
            scene,
            at: ask.at,
            here,
            within,
            reach_mm,
            grid: ask.settings.grid.mm.max(GRID_LEAST),
            closes_at: ask.closes_at,
            moving: &ask.moving,
            moving_at,
            near,
            near_references,
            near_centre_lines,
        }
    }

    /// How far the sheet point `p` lands from the pointer.
    fn off(&self, p: Point2) -> f64 {
        self.scene.sheet.project(p).distance(self.at.screen)
    }

    /// Whether `p` stands where a moving point stands.
    fn moves(&self, p: Point2) -> bool {
        self.moving_at.iter().any(|q| q.distance(p) <= tol::SAME_POINT.mm)
    }

    /// The nearest point of the sketch, joint of two curves on a closed contour or end of a reference edge within reach.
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
        for point in &self.scene.sketch.points {
            if self.moving.contains(&point.id) || self.moves(point.at) {
                continue;
            }
            let off = self.off(point.at);
            if off > self.within {
                continue;
            }
            let centre = self.scene.sketch.curves.iter().any(|c| c.centre == Some(point.id));
            let kind = if centre { SnapKind::Centre(point.id) } else { SnapKind::End(point.id) };
            best.offer(off, Snapped { point: point.at, kind });
        }
        // WHERE TWO CURVES MEET ON A CLOSED CONTOUR, and nowhere else along it:
        // the end of an edge whose neighbour is cut from another curve. Any other crossing of two curves is an inferred
        // snap, after the middle of a line (`inferred`), as the released sketch ranked it (4 of the inference)
        for contour in &self.scene.sketch.contours {
            let edges = contour.outline.edges();
            for (index, edge) in edges.iter().enumerate() {
                let Some(next) = edges.get((index + 1) % edges.len()) else { continue };
                let Some(ends) = edge.curve.ends() else { continue };
                if next.tag == edge.tag || self.moves(ends.end) {
                    continue;
                }
                let off = self.off(ends.end);
                if off <= self.within {
                    let kind = SnapKind::Crossing { curve: edge.tag, with: CrossedWith::Curve(next.tag) };
                    best.offer(off, Snapped { point: ends.end, kind });
                }
            }
        }
        for reference in &self.near_references {
            for end in reference.ends() {
                let off = self.off(end);
                if off <= self.within {
                    best.offer(off, Snapped { point: end, kind: SnapKind::ReferenceEnd { edge: reference.edge } });
                }
            }
        }
        best
    }

    /// The nearest place within reach where the line drawn from `from` touches a curve near the pointer.
    fn touch(&self, from: Point2) -> Best<f64, Snapped> {
        let mut best: Best<f64, Snapped> = Best::least();
        for item in &self.near {
            let Some(at) = touch_from(&item.curve, TouchAsk { from, near: self.here }) else { continue };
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
        for item in &self.near {
            self.on_curve(item, &axes, &mut offers);
        }
        for found in crossings_among(&self.near) {
            let kind = SnapKind::Crossing { curve: found.first.id, with: CrossedWith::Curve(found.second.id) };
            self.offer(&mut offers, Rank::Marked, Snapped { point: found.meeting.at, kind });
        }
        self.on_references(&axes, &mut offers);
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
        let span = CROSS_SPAN * self.reach_mm;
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
    fn on_curve(&self, item: &SheetCurve, axes: &[Axis], offers: &mut Vec<Offer>) {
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
        let nearest = curve.nearest(self.here).point;
        self.offer(offers, Rank::OnCurve, Snapped { point: nearest, kind: SnapKind::OnCurve { curve: id } });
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
        for reference in &self.near_references {
            for piece in reference.pieces() {
                for meeting in curve.meet(&piece.line(), MeetReach::Stitch) {
                    let with = CrossedWith::Reference(reference.edge);
                    self.offer(
                        offers,
                        Rank::Marked,
                        Snapped { point: meeting.at, kind: SnapKind::Crossing { curve: id, with } },
                    );
                }
            }
        }
    }

    /// The places the reference edges near the pointer offer: their crossings with the axes, the grid on them, and
    /// the place on them nearest the pointer.
    fn on_references(&self, axes: &[Axis], offers: &mut Vec<Offer>) {
        for reference in &self.near_references {
            let edge = reference.edge;
            for piece in reference.pieces() {
                let line = piece.line();
                for axis in axes {
                    for meeting in line.meet(&Curve::Line(axis.piece), MeetReach::Stitch) {
                        let kind = SnapKind::ReferenceCrossing { edge, with: CrossedWith::Axis(axis.axis) };
                        self.offer(offers, Rank::Marked, Snapped { point: meeting.at, kind });
                    }
                }
                for at in self.grid_on(&line) {
                    self.offer(offers, Rank::Marked, Snapped { point: at, kind: SnapKind::GridOnReference { edge } });
                }
            }
            if let Some(near) = reference.nearest(self.here) {
                self.offer(
                    offers,
                    Rank::OnCurve,
                    Snapped { point: near.on_sheet, kind: SnapKind::OnReference { edge } },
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
        let span = CROSS_SPAN * self.reach_mm;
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
