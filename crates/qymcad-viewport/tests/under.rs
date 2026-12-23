//! WHAT A TOOL THAT TAKES PLACES OF THE SHEET IS GIVEN under the pointer: the place the cursor snapped to, with nothing
//! worked out that gives way to it.

use qymcad_curve2::{BSpline, Closure, Curve, SplineThrough};
use qymcad_doc::{EntityUse, IdAlloc};
use qymcad_math::work::{WorkKind, counted};
use qymcad_math::{Frame3, Length, Point2};
use qymcad_pick::{
    Hit, Inference, PickScope, PlaceKind, PointRole, PointerAt, ReachTable, SheetCurve, SheetPoint, SheetScene,
    SheetSketch, Showing, SketchHit, SketchKind, SnapSettings, Ties, WantKind, Wants,
};
use qymcad_select::Modifiers;
use qymcad_settings::PickPrecision;
use qymcad_view::{Scale, ScreenPoint, ScreenRect, Sheet, SheetTurn};
use qymcad_viewport::{Picker, SheetSnap};

/// How many splines run out of one point.
const FAN: u32 = 24;

#[test]
fn a_drawing_tool_over_a_point_many_splines_run_from_takes_it_and_meets_none_of_them() {
    let mut ids = IdAlloc::past(1, None);
    let hub = ids.fresh();
    let curves = (0..FAN)
        .map(|k| {
            let turn = f64::from(k) * core::f64::consts::TAU / f64::from(FAN);
            let out = |r: f64, lean: f64| Point2 { x: r * (turn + lean).cos(), y: r * (turn + lean).sin() };
            let nodes = vec![Point2::ORIGIN, out(10.0, 0.05), out(20.0, 0.0)];
            let through = SplineThrough { nodes, handles: Vec::new(), closure: Closure::Open };
            SheetCurve {
                id: ids.fresh(),
                curve: Curve::Spline(BSpline::through(&through).expect("a spline through three nodes")),
                usage: EntityUse::Geometry,
                stands_on: vec![hub],
                centre: None,
            }
        })
        .collect();
    let sketch = SheetSketch {
        sketch: ids.fresh(),
        points: vec![SheetPoint { id: hub, at: Point2::ORIGIN, role: PointRole::Drawn }],
        curves,
        texts: Vec::new(),
        contours: Vec::new(),
        references: Vec::new(),
        axes: Showing::Shown,
    };
    let scale = Scale { px_per_mm: 4.0 };
    let sheet = Sheet {
        centre: Point2::ORIGIN,
        scale,
        framed_at: scale,
        viewport: ScreenRect { min: ScreenPoint { x: 0.0, y: 0.0 }, max: ScreenPoint { x: 900.0, y: 700.0 } },
        frame: Frame3::WORLD,
        turn: SheetTurn::Square,
    };
    let snap = SheetSnap {
        settings: SnapSettings { ties: Ties::Held, inference: Inference::On, grid: Length::mm(1.0) },
        drawing_from: None,
        closes_at: None,
        moving: &[],
    };
    let kinds = [SketchKind::Point, SketchKind::Curve, SketchKind::Crossing].map(WantKind::Sketch);
    let kinds = kinds.into_iter().chain([WantKind::Place(PlaceKind::Sheet)]).collect();
    let wants = Wants { kinds, scope: PickScope::InContext };
    let picker =
        Picker::Sheet { scene: SheetScene { sketch: &sketch, sheet: &sheet, layouts: &[] }, snap: Some(&snap) };
    let at = PointerAt { screen: sheet.project(Point2 { x: 0.5, y: 0.3 }), modifiers: Modifiers::NONE };
    let asked = counted(|| picker.hit(at, &wants, &ReachTable { precision: PickPrecision::Normal }));
    assert_eq!(asked.answer.hit, Some(Hit::Sketch { sketch: sketch.sketch, hit: SketchHit::Point(hub) }));
    assert_eq!(asked.work.of(WorkKind::CurveLaid), 0, "curves laid to be met for an answer the snap gives");
}
