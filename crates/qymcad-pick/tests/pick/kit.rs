//! The bench the ported checks of the pick stand on: the sheet of one sketch laid out as the viewport lays it for the
//! pick (only what is drawn listed, each curve with the points it stands on and its centre), seen square on at 4 px
//! per mm as the released sheet probes were, and the questions a check asks of a snap.

use qymcad_curve2::Curve;
use qymcad_doc::{EntityRec, EntityUse, Id, IdAlloc, SketchPointRec};
use qymcad_math::{Frame3, Length, Point2, tol};
use qymcad_pick::{
    EmptyPlace, Hit, Inference, PickScope, PointRole, PointerAt, ReachTable, SheetCurve, SheetPoint, SheetScene,
    SheetSketch, Showing, SketchHit, SketchKind, SnapAsk, SnapKind, SnapSettings, Ties, WantKind, Wants, snap_sheet,
};
use qymcad_select::Modifiers;
use qymcad_settings::PickPrecision;
use qymcad_view::{Scale, ScreenPoint, ScreenRect, Sheet, SheetTurn};

/// The scale of the sheet: 4 px per mm, the zoom the released snap probes held (`View2d { scale: 4.0 }`).
pub(crate) const PX_PER_MM: f64 = 4.0;

/// How close a snapped place must stand to the place meant: the released probes read 1e-6 mm.
pub(crate) const SAME_PLACE: f64 = 1e-6;

/// The sheet of one sketch as a frame shows it: what the sketch shows and how the sheet lies on a 900 x 700 view.
pub(crate) struct Board {
    ids: IdAlloc,
    /// What the sketch shows.
    pub(crate) sketch: SheetSketch,
    /// How the sheet lies on the screen.
    pub(crate) sheet: Sheet,
}

impl Board {
    /// An empty sheet, its centre at the zero of the sketch in the middle of the view, the axes drawn.
    pub(crate) fn new() -> Board {
        let mut ids = IdAlloc::past(1, None);
        let sketch = SheetSketch {
            sketch: ids.fresh(),
            points: Vec::new(),
            curves: Vec::new(),
            texts: Vec::new(),
            contours: Vec::new(),
            references: Vec::new(),
            axes: Showing::Shown,
        };
        let scale = Scale { px_per_mm: PX_PER_MM };
        let sheet = Sheet {
            centre: Point2::ORIGIN,
            scale,
            framed_at: scale,
            viewport: ScreenRect { min: ScreenPoint { x: 0.0, y: 0.0 }, max: ScreenPoint { x: 900.0, y: 700.0 } },
            frame: Frame3::WORLD,
            turn: SheetTurn::Square,
        };
        Board { ids, sketch, sheet }
    }

    /// A fresh id of the sheet's own allocator: a record laid on the sheet by hand (a contour).
    pub(crate) fn fresh<T>(&mut self) -> Id<T> {
        self.ids.fresh()
    }

    /// The origin of the sketch at its zero, as every sketch shows it.
    pub(crate) fn origin(&mut self) -> Id<SketchPointRec> {
        let id = self.ids.fresh();
        self.sketch.points.push(SheetPoint { id, at: Point2::ORIGIN, role: PointRole::Origin });
        id
    }

    /// The drawn point standing at `at`, laid there when none stands: two curves drawn to one place share it, as the
    /// auto constraints of a drawing tool leave them.
    pub(crate) fn point(&mut self, at: Point2) -> Id<SketchPointRec> {
        if let Some(id) = self.stands_at(at) {
            return id;
        }
        let id = self.ids.fresh();
        self.sketch.points.push(SheetPoint { id, at, role: PointRole::Drawn });
        id
    }

    /// The drawn point standing at `at`, if one does.
    pub(crate) fn stands_at(&self, at: Point2) -> Option<Id<SketchPointRec>> {
        self.sketch
            .points
            .iter()
            .find(|p| p.role == PointRole::Drawn && p.at.distance(at) <= tol::SAME_POINT.mm)
            .map(|p| p.id)
    }

    /// `curve` drawn as `usage`: its centre and its ends laid as points of the sketch (shared with a point already
    /// standing there), the curve standing on them.
    pub(crate) fn curve(&mut self, curve: Curve, usage: EntityUse) -> Id<EntityRec> {
        let centre = match &curve {
            Curve::Round(arc) => Some(arc.centre),
            Curve::Oval(oval) => Some(oval.centre),
            Curve::Line(_) | Curve::Spline(_) => None,
        }
        .map(|at| self.point(at));
        let mut stands_on: Vec<Id<SketchPointRec>> = centre.into_iter().collect();
        if let Some(ends) = curve.ends() {
            stands_on.push(self.point(ends.start));
            stands_on.push(self.point(ends.end));
        }
        let id = self.ids.fresh();
        self.sketch.curves.push(SheetCurve { id, curve, usage, stands_on, centre });
        id
    }

    /// The sheet as a frame stands, nothing laid over it.
    pub(crate) fn scene(&self) -> SheetScene<'_> {
        SheetScene { sketch: &self.sketch, sheet: &self.sheet, layouts: &[] }
    }

    /// The pointer standing over the sheet point `at`, no key held.
    pub(crate) fn pointer(&self, at: Point2) -> PointerAt {
        PointerAt { screen: self.sheet.project(at), modifiers: Modifiers::NONE }
    }
}

/// The wish of a tool that takes the sketch kinds `kinds` on the sheet.
pub(crate) fn sheet_wants(kinds: &[SketchKind]) -> Wants {
    Wants { kinds: kinds.iter().map(|kind| WantKind::Sketch(*kind)).collect(), scope: PickScope::InContext }
}

/// The radii at the ordinary precision.
pub(crate) const NORMAL: ReachTable = ReachTable { precision: PickPrecision::Normal };

/// The snap asked at `pointer` with the person's choices as a fresh program has them: points tied, inference on, a
/// grid of 1 mm; `from` is where the line being drawn starts, when one is.
pub(crate) fn snap_ask(pointer: PointerAt, from: Option<Point2>) -> SnapAsk {
    SnapAsk {
        at: pointer,
        settings: SnapSettings { ties: Ties::Held, inference: Inference::On, grid: Length::mm(1.0) },
        drawing_from: from,
        closes_at: None,
        moving: Vec::new(),
    }
}

/// A place the pointer is held at while drawing, where the line being drawn starts if one is, and what the snap must
/// give there.
pub(crate) struct SnapRow {
    /// What the row is, for the report.
    pub(crate) what: &'static str,
    /// Where the pointer stands, in sketch units.
    pub(crate) pointer: Point2,
    /// Where the line being drawn starts.
    pub(crate) from: Option<Point2>,
    /// The kind of place the snap must name.
    pub(crate) kind: SnapKind,
    /// Where the snap must put the point.
    pub(crate) point: Point2,
}

/// Every row of `rows` the snap over `board` answers otherwise, said in words.
pub(crate) fn snap_faults(board: &Board, rows: &[SnapRow]) -> Vec<String> {
    let scene = board.scene();
    rows.iter()
        .filter_map(|row| {
            let got = snap_sheet(&scene, &snap_ask(board.pointer(row.pointer), row.from), &NORMAL);
            let right = got.kind == row.kind && got.point.distance(row.point) <= SAME_PLACE;
            (!right).then(|| format!("{}: snapped {got:?}, want {:?} at {:?}", row.what, row.kind, row.point))
        })
        .collect()
}

/// Where a hit a drawing tool takes lays its point: on a point of the sketch, on a curve (its line, a quadrant, a
/// middle, a crossing with it), at a place of the sheet no record holds, or elsewhere.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Lands {
    /// The point itself.
    Point(Id<SketchPointRec>),
    /// On the curve.
    OnCurve(Id<EntityRec>),
    /// A place of the sheet.
    Sheet,
    /// Anything else.
    Elsewhere,
}

/// Where `hit` lays the point of a drawing tool.
pub(crate) fn lands(hit: &Hit) -> Lands {
    match hit {
        Hit::Sketch { sketch: _, hit } => match *hit {
            SketchHit::Point(point) => Lands::Point(point),
            SketchHit::Curve { curve, at: _ }
            | SketchHit::Quadrant { curve, side: _, at: _ }
            | SketchHit::Crossing { curve, with: _, at: _ }
            | SketchHit::Midpoint { line: curve, at: _ } => Lands::OnCurve(curve),
            SketchHit::GridNode { at: _ } => Lands::Sheet,
            SketchHit::Text(_)
            | SketchHit::Note(_)
            | SketchHit::Dimension(_)
            | SketchHit::Badge(_)
            | SketchHit::SizeCaption(_)
            | SketchHit::Handle { .. }
            | SketchHit::Axis(_) => Lands::Elsewhere,
        },
        Hit::Place { place: EmptyPlace::Sheet { sketch: _, at: _ } } => Lands::Sheet,
        Hit::Place { place: EmptyPlace::Space { at: _ } }
        | Hit::Face { .. }
        | Hit::Edge { .. }
        | Hit::Corner { .. }
        | Hit::Body { .. }
        | Hit::Plane { .. }
        | Hit::Axis { .. }
        | Hit::DatumPoint { .. }
        | Hit::Contour { .. }
        | Hit::Glyph { .. }
        | Hit::Handle { .. }
        | Hit::Row { .. } => Lands::Elsewhere,
    }
}
