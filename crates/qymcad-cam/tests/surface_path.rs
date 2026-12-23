//! THE PATH OF A CUT OVER A SURFACE FROM ITS RECORD: over parts of random heights, set up on every side, the cutter of
//! every way never stands in the part deeper than its record lets it - read against the part laid as points, with
//! nothing asked of the strategies; a part not meshed or meshed too coarsely is refused, a path wanted no more is
//! given up wherever it is being laid, and what a path leaves uncut is told beside it.

#[expect(dead_code, reason = "each probe of the section takes what it needs of the shared parts")]
mod common;

use std::cell::Cell;
use std::sync::Arc;

use common::{Brought, SetUp, SurfaceBy, brought, of_every_way, span};
use proptest::prelude::*;
use qymcad_cam::{
    CamOp, CamRefusal, CamTool, CurveRun, Made, OpCopies, OperationInput, OperationKind, OperationParts, PartMesh,
    PathOf, RecordOp, Setup, SetupAsk, SetupSide, SurfaceFault, SurfaceRecord, SurfaceWay, Uncut, apply, laid_path,
};
use qymcad_curve2::{Curve, Segment2};
use qymcad_math::{Length, Point2, Point3, Span3, Vec3, tol};
use qymcad_mesh::{Built, Mesh, Triangle, Triangle3, VertexIndex};
use qymcad_toolpath::{CutterSwept, PencilRefusal, SpindleTurn, WaterlineRefusal};
use qymcad_value::real;

/// How many heights stand along a side of a part.
const HEIGHTS: usize = 6;
/// A side of a part, mm.
const SIDE: f64 = 20.0;
/// How far apart the points a part is laid as stand, mm.
const GRAIN: f64 = 0.4;

/// A part 20 x 20 mm: `heights` over a grid, its walls and its foot.
fn solid(heights: &[f64]) -> Mesh {
    let at = |k: usize| SIDE * real(k) / real(HEIGHTS - 1);
    let mut verts = Vec::new();
    for foot in [false, true] {
        for (place, height) in heights.iter().enumerate() {
            let z = if foot { 0.0 } else { *height };
            verts.push(Point3 { x: at(place % HEIGHTS), y: at(place / HEIGHTS), z });
        }
    }
    let count = HEIGHTS * HEIGHTS;
    let mut faces = Vec::new();
    let mut quad = |corners: [usize; 4]| {
        let [a, b, c, d] = corners.map(|corner| VertexIndex::new(qymcad_value::count32(corner)));
        faces.extend([Triangle { corners: [a, b, c] }, Triangle { corners: [a, c, d] }]);
    };
    for y in 0..HEIGHTS - 1 {
        for x in 0..HEIGHTS - 1 {
            let k = y * HEIGHTS + x;
            quad([k, k + 1, k + HEIGHTS + 1, k + HEIGHTS]);
            quad([count + k, count + k + HEIGHTS, count + k + HEIGHTS + 1, count + k + 1]);
        }
    }
    let last = HEIGHTS * (HEIGHTS - 1);
    for k in 0..HEIGHTS - 1 {
        for [from, to] in [[k, k + 1], [last + k + 1, last + k]] {
            quad([count + from, count + to, to, from]);
        }
        for [from, to] in [[(k + 1) * HEIGHTS, k * HEIGHTS], [k * HEIGHTS + HEIGHTS - 1, (k + 2) * HEIGHTS - 1]] {
            quad([count + from, count + to, to, from]);
        }
    }
    Mesh::new(verts, faces).expect("a mesh")
}

/// One part on one setup with its mesh.
struct Held {
    /// The section with its part and its setup.
    set_up: SetUp,
    /// The mesh.
    mesh: PartMesh,
}

/// The part of `mesh`, its facets `strays` off it at most.
fn held(mesh: Mesh, strays: f64) -> Held {
    let Brought { section, parts } = brought(&[span(Point3::ORIGIN, Vec3 { x: SIDE, y: SIDE, z: 12.0 })]);
    let ask = SetupAsk::plain(Setup::of(parts.clone()));
    let applied = apply(&section, &CamOp::Record(RecordOp::AddSetup(Box::new(ask)))).expect("a setup");
    let Made::Setup(setup) = applied.made else { panic!("a setup made") };
    let built = Arc::new(Built::new(mesh, Vec::new(), Vec::new()).expect("a body"));
    let mesh = PartMesh { part: parts[0], built, strays: Length::mm(strays) };
    Held { set_up: SetUp { section: applied.section, parts, setups: vec![setup] }, mesh }
}

/// How a path is asked.
#[derive(Clone, Copy)]
struct Asked<'a> {
    /// The side cut from.
    side: SetupSide,
    /// The mesh given.
    mesh: Option<&'a PartMesh>,
    /// Whether it is wanted no more.
    stopped: &'a dyn Fn() -> bool,
}

/// A path wanted to its end.
const WANTED: &dyn Fn() -> bool = &|| false;

/// The path of `cut` over the part of `held`.
fn path(held: &Held, cut: &SurfaceBy, asked: Asked<'_>) -> Result<PathOf, CamRefusal> {
    let section = &held.set_up.section;
    let mut setup = section.setup(held.set_up.setups[0]).expect("the setup").clone();
    setup.side = asked.side;
    let kind = OperationKind::Surface(cut.record.clone());
    let parts = OperationParts::of(section, &kind).meshed(asked.mesh.cloned().into_iter().collect());
    let setup = section.measured(&setup).expect("measured");
    let input = OperationInput { kind: &kind, tool: &cut.tool, setup, parts: &parts, turn: SpindleTurn::Clockwise };
    laid_path(input, &OpCopies::One, asked.stopped)
}

/// `triangle` as points [`GRAIN`] apart at most.
fn points(triangle: Triangle3) -> impl Iterator<Item = Point3> {
    let [a, b, c] = triangle.corners;
    let (along, across) = (b - a, c - a);
    let long = along.length().max(across.length());
    let steps = (1..100_000).find(|steps| real(*steps) * GRAIN >= long).unwrap_or(1);
    (0..=steps).flat_map(move |i| {
        (0..=steps - i).map(move |j| {
            let share = |k: usize| real(k) / real(steps);
            a + along * share(i) + across * share(j)
        })
    })
}

/// How many places the outline of a cutter is laid by, 0.015 mm apart on one of 6 mm.
const OUTLINE: usize = 200;

/// How deep a place - off the axis of the cutter `form` along X, over its tip along Y - stands in it: the shortest way out of it;
/// under zero out of it, by how far it stands under the bottom there.
fn inside(form: CutterSwept, place: Point2) -> f64 {
    let Point2 { x: off, y: up } = place;
    let under = up - form.over(off);
    if under <= 0.0 {
        return under;
    }
    let bottom = (0..=OUTLINE).map(|k| {
        let at = form.radius.mm * real(k) / real(OUTLINE);
        (off - at).hypot(up - form.over(at))
    });
    bottom.fold(under.min(form.radius.mm - off), f64::min)
}

/// THE DEEPEST THE CUTTER of `cut` stands in the part along `path`, mm; under zero where it stays off it.
fn deepest(held: &Held, cut: &SurfaceBy, path: &PathOf) -> f64 {
    let part = held.set_up.section.parts().find(|one| one.id == held.mesh.part).expect("the part").part.placed;
    let back = path.frame.inverse();
    let solid: Vec<Point3> = held.mesh.built.mesh().placed_triangles().flat_map(points).collect();
    let solid: Vec<Point3> = solid.into_iter().map(|p| back.point(part.point(p))).collect();
    let form = cut.tool.record.shape.swept();
    let mut deepest = f64::NEG_INFINITY;
    for run in path.drawn(tol::SAG_MIN) {
        for tip in run.points {
            for p in &solid {
                let off = (p.flat() - tip.flat()).length();
                if off < form.radius.mm {
                    deepest = deepest.max(inside(form, Point2 { x: off, y: p.z - tip.z }));
                }
            }
        }
    }
    deepest
}

/// Whether `refused` says that the part has nothing of what the way cuts.
fn nothing_there(refused: &CamRefusal) -> bool {
    let CamRefusal::Surface { fault } = refused else { return false };
    matches!(
        fault,
        SurfaceFault::Waterline { refusal: WaterlineRefusal::NothingSteep { .. } }
            | SurfaceFault::Pencil { refusal: PencilRefusal::NoJoint { .. } }
    )
}

/// The ways, cut with cutters of 3 mm and coarse enough for a probe: what is held is their safety, not their finish.
fn coarse(held: &Held) -> Vec<SurfaceBy> {
    let mut all = of_every_way(held.set_up.parts[0]);
    for one in &mut all {
        one.record.tolerance = Length::mm(0.05);
        // down to the foot of the part: the bottom of a fresh record stands at its highest corner until its tool puts it
        one.record.heights.bottom = SurfaceRecord::bottom_under(Length::mm(held.mesh.built.mesh().bounds().size().z));
        match &mut one.record.way {
            SurfaceWay::Rough(_) | SurfaceWay::Pencil(_) => {}
            SurfaceWay::Waterline(way) => way.step = qymcad_cam::SurfaceStep::Fixed(Length::mm(2.0)),
            SurfaceWay::Parallel(way) => way.step = qymcad_cam::SurfaceStep::Fixed(Length::mm(2.0)),
            SurfaceWay::Project(way) => way.depth = Length::mm(0.3),
        }
    }
    all
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(6))]

    #[test]
    fn no_way_over_a_part_of_any_heights_cuts_deeper_into_it_than_its_record_lets_it(
        heights in prop::collection::vec(2.0..12.0_f64, HEIGHTS * HEIGHTS),
        side in prop::sample::select(vec![SetupSide::Top, SetupSide::Bottom]),
    ) {
        let held = held(solid(&heights), 0.0);
        for cut in coarse(&held) {
            let asked = Asked { side, mesh: Some(&held.mesh), stopped: WANTED };
            let path = match path(&held, &cut, asked) {
                Ok(path) => path,
                Err(refused) if nothing_there(&refused) => continue,
                Err(refused) => return Err(TestCaseError::fail(format!("{:?}: {refused:?}", cut.record.way))),
            };
            let under = match &cut.record.way {
                SurfaceWay::Project(way) => way.depth.mm,
                SurfaceWay::Rough(_) | SurfaceWay::Waterline(_) | SurfaceWay::Parallel(_) | SurfaceWay::Pencil(_) => {
                    -cut.record.leave.mm
                }
            };
            let deepest = deepest(&held, &cut, &path);
            let most = under + cut.record.tolerance.mm + tol::SAG_MIN.mm;
            prop_assert!(deepest <= most, "{deepest} mm into the part, {most} let: {:?}", cut.record.way);
        }
    }
}

/// A part of one hill on a level foot: its foot is an inner corner.
fn hill() -> Mesh {
    let middle = |place: usize| (2..HEIGHTS - 2).contains(&place);
    let heights: Vec<f64> =
        (0..HEIGHTS * HEIGHTS).map(|k| if middle(k % HEIGHTS) && middle(k / HEIGHTS) { 12.0 } else { 4.0 }).collect();
    solid(&heights)
}

#[test]
fn every_way_over_a_hill_gives_a_path_and_is_given_up_wherever_it_is_being_laid() {
    let held = held(hill(), 0.0);
    for cut in coarse(&held) {
        let asks = Cell::new(0_u32);
        let counted = || {
            asks.set(asks.get() + 1);
            false
        };
        let asked = Asked { side: SetupSide::Top, mesh: Some(&held.mesh), stopped: &counted };
        let laid = path(&held, &cut, asked).unwrap_or_else(|refused| panic!("{:?}: {refused:?}", cut.record.way));
        assert!(!laid.drawn(tol::SAG_MAX).is_empty(), "{:?}", cut.record.way);
        let every = asks.get();
        assert!(every >= 2, "{:?}: asked {every} times", cut.record.way);
        for place in [1, every / 2, every] {
            let left = Cell::new(place);
            let stopped = || {
                left.set(left.get().saturating_sub(1));
                left.get() == 0
            };
            let given_up = path(&held, &cut, Asked { stopped: &stopped, ..asked }).err();
            assert_eq!(given_up, Some(CamRefusal::Stopped), "{:?} at ask {place} of {every}", cut.record.way);
        }
    }
}

/// A block with a pit through it, a square of the side `pit` in its middle.
fn pitted(pit: f64) -> Mesh {
    let (near, far) = ((SIDE - pit) / 2.0, f64::midpoint(SIDE, pit));
    let wall = |min: Point3, max: Point3| Mesh::cuboid(Span3 { min, max }).expect("a wall");
    let at = |x: f64, y: f64, z: f64| Point3 { x, y, z };
    let walls = [
        wall(at(0.0, 0.0, 0.0), at(near, SIDE, 12.0)),
        wall(at(far, 0.0, 0.0), at(SIDE, SIDE, 12.0)),
        wall(at(near, 0.0, 0.0), at(far, near, 12.0)),
        wall(at(near, far, 0.0), at(far, SIDE, 12.0)),
    ];
    Mesh::joined(&walls).expect("a block with a pit")
}

#[test]
fn a_pit_the_cutter_only_just_enters_is_told_beside_the_path_and_a_wide_one_is_not() {
    let roughed = |pit: f64| {
        let held = held(pitted(pit), 0.0);
        let mut cuts = coarse(&held);
        let mut cut = cuts.remove(0);
        cut.record.leave = Length::mm(0.0);
        let asked = Asked { side: SetupSide::Top, mesh: Some(&held.mesh), stopped: WANTED };
        path(&held, &cut, asked).expect("a path").uncut
    };
    let narrow = roughed(CamTool::fresh_end_mill().diameter().mm + 0.6);
    assert!(matches!(narrow, Some(Uncut::Rooms { count }) if count > 0), "{narrow:?}");
    assert_eq!(roughed(14.0), None);
}

#[test]
fn a_drawing_past_the_part_is_cut_over_it_and_the_rest_of_it_told() {
    let held = held(hill(), 0.0);
    let all = coarse(&held);
    let [_, _, _, project, _] = <[SurfaceBy; 5]>::try_from(all).unwrap_or_else(|_| panic!("five ways"));
    let asked = Asked { side: SetupSide::Top, mesh: Some(&held.mesh), stopped: WANTED };
    assert_eq!(path(&held, &project, asked).expect("a path").uncut, None, "the drawing lies on the part whole");
    let mut past = project;
    let SurfaceWay::Project(way) = &mut past.record.way else { panic!("a drawing") };
    let along = |x: f64| Point2 { x, y: 10.0 };
    way.curves.runs = vec![CurveRun { curves: vec![Curve::Line(Segment2 { from: along(10.0), to: along(40.0) })] }];
    let told = path(&held, &past, asked).expect("a path").uncut;
    // 30 long, 10 of it over the part, and the foot of the cutter past the edge
    assert!(matches!(told, Some(Uncut::OffPart { length }) if (17.0..20.1).contains(&length.mm)), "{told:?}");
}

#[test]
fn a_part_not_meshed_or_meshed_coarser_than_the_tolerance_is_refused() {
    let held = held(hill(), 0.05);
    for cut in coarse(&held) {
        let asked = Asked { side: SetupSide::Top, mesh: None, stopped: WANTED };
        let refused = path(&held, &cut, asked).err();
        assert_eq!(refused, Some(CamRefusal::Surface { fault: SurfaceFault::NotMeshed }), "{:?}", cut.record.way);

        let asked = Asked { mesh: Some(&held.mesh), ..asked };
        let refused = path(&held, &cut, asked).err();
        let coarse = SurfaceFault::Coarse { strays: Length::mm(0.05), tolerance: Length::mm(0.05) };
        assert_eq!(refused, Some(CamRefusal::Surface { fault: coarse }), "{:?}", cut.record.way);
    }
}
