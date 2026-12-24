//! A ROOM OF MANY EDGES COSTS THEIR SUM, NOT THEIR PRODUCT, AND IS CUT ALIKE: a pocket by the rest whose walls are laid
//! in four times as many chords measures no more than six times the edges and tries no more than four times the cells,
//! and every quick reading - the runs of a line in a region, how far a place stands from a wall, a block sunk, cut and
//! read under many sweeps at once, the walls an offset is traced to - answers what the plain one does, over seeded
//! inputs.

use proptest::prelude::*;
use qymcad_curve2::Contour;
use qymcad_curve2::arrange::Region;
use qymcad_math::work::{WorkDone, WorkKind, counted};
use qymcad_math::{Box2, Length, Point2, Point3, Span3};
use qymcad_toolpath::{
    BlockAsk, BlockLeft, Bottom, Course, CutterSwept, EndMill, FlatEndMillSize, PocketJob, RestPocket, Stepover, Sweep3,
};

#[expect(dead_code, reason = "each probe of the toolpath takes what it needs of the shared kit")]
#[path = "common/kit.rs"]
mod kit;

/// Half the side of the block the probes stand on, mm.
const HALF: f64 = 25.0;

fn never() -> bool {
    false
}

/// A loop round `centre` waving about its radius, laid in chords.
#[derive(Clone, Copy, Debug)]
struct Waved {
    centre: Point2,
    radius: f64,
    wave: f64,
    lobes: u32,
    chords: u32,
}

impl Waved {
    fn contour(self) -> Contour<usize> {
        let corner = |k: u32| {
            let angle = std::f64::consts::TAU * f64::from(k) / f64::from(self.chords);
            let off = self.radius + self.wave * (f64::from(self.lobes) * angle).sin();
            Point2 { x: self.centre.x + off * angle.cos(), y: self.centre.y + off * angle.sin() }
        };
        kit::polygon(&(0..self.chords).map(corner).collect::<Vec<Point2>>())
    }
}

fn block(cell: f64) -> BlockLeft {
    let span = Span3 { min: Point3 { x: -HALF, y: -HALF, z: -10.0 }, max: Point3 { x: HALF, y: HALF, z: 0.0 } };
    BlockLeft::whole(BlockAsk { span, cell: Length::mm(cell) }).expect("a block")
}

/// The work of a pocket by the rest round an island, both walls laid in `chords`.
fn cleared(chords: u32) -> WorkDone {
    let centre = Point2 { x: 0.0, y: 0.0 };
    let outer = Waved { centre, radius: 20.0, wave: 1.5, lobes: 5, chords }.contour();
    let hole = Waved { centre, radius: 5.0, wave: 0.5, lobes: 3, chords }.contour();
    let regions = [Region { outer, holes: vec![hole] }];
    let size = FlatEndMillSize { diameter: Length::mm(6.0), flutes: 2, flute_length: Length::mm(20.0) };
    let tool = EndMill::new(size).expect("a flat end mill");
    let stepover = Stepover::new(Length::mm(2.0)).expect("a stepover");
    let stock = block(0.1);
    let pocket = PocketJob { tool, ..kit::pocket(&regions, stepover) };
    let rest = RestPocket { pocket, stock: &stock, ignored: Length::mm(0.1) };
    let done = counted(|| rest.toolpath(&never));
    let path = done.answer.expect("a pocket").path;
    assert!(path.moves().len() > usize::try_from(chords).expect("a count"), "GUARD: the chords are not cut");
    done.work
}

#[test]
fn a_room_of_four_times_the_edges_costs_about_four_times_the_work() {
    let (few, many) = (cleared(400), cleared(1600));
    for work in [WorkKind::EdgeMeasured, WorkKind::EdgeCrossed] {
        let (few, many) = (few.of(work), many.of(work));
        assert!(few > 0, "GUARD: no {work:?} counted");
        assert!(many <= 6 * few, "{work:?}: {many} of four times the edges against {few}");
    }
    let (few, many) = (few.of(WorkKind::CellSwept), many.of(WorkKind::CellSwept));
    assert!(many <= 4 * few, "{many} cells tried of four times the edges against {few}");
}

fn waved(reach: f64) -> impl Strategy<Value = Waved> {
    (-reach..reach, -reach..reach, 1.0..12.0f64, 0.0..0.9f64, 1..9u32, 3..300u32).prop_map(
        |(x, y, radius, wave, lobes, chords)| Waved {
            centre: Point2 { x, y },
            radius,
            wave: wave * radius,
            lobes,
            chords,
        },
    )
}

/// A region of any walls: its holes may overlap, and stand partly out of it.
fn region() -> impl Strategy<Value = Region<usize>> {
    (waved(4.0), prop::collection::vec(waved(12.0), 0..5)).prop_map(|(outer, holes)| Region {
        outer: Waved { radius: outer.radius + 8.0, ..outer }.contour(),
        holes: holes.into_iter().map(Waved::contour).collect(),
    })
}

fn sweep() -> impl Strategy<Value = Sweep3> {
    let place = || (-22.0..22.0f64, -22.0..22.0f64, -9.0..1.0f64).prop_map(|(x, y, z)| Point3 { x, y, z });
    let bottom = prop_oneof![Just(Bottom::Flat), Just(Bottom::Rounded { corner: Length::mm(0.8) })];
    (place(), place(), 0.0..1.0f64, 1.0..5.0f64, bottom).prop_map(|(from, to, share, radius, bottom)| {
        // from a long slanted move down to a chord of a fraction of a cell
        let course = Course::Straight { from, to: from.lerp(to, share.powi(6)) };
        Sweep3::new(course, CutterSwept { radius: Length::mm(radius), bottom })
    })
}

proptest! {
    #![proptest_config(ProptestConfig { cases: 64, failure_persistence: None, ..ProptestConfig::default() })]

    #[test]
    fn the_runs_of_a_line_hold_what_the_region_holds(
        region in region(),
        y in -22.0..22.0f64,
        xs in prop::collection::vec(-24.0..24.0f64, 40),
    ) {
        // a line through a corner of a wall too: there two edges meet on it
        let edges = region.outer.edges();
        let through = edges[edges.len() / 3].curve.at(0.0);
        for y in [y, through.y] {
            let runs = region.runs_at(y);
            for pair in runs.windows(2) {
                prop_assert!(pair[0].to <= pair[1].from, "runs out of order: {:?}", runs);
            }
            let ends = runs.iter().flat_map(|run| [run.from, run.to]);
            for x in xs.iter().copied().chain([through.x]).chain(ends) {
                let held = runs.iter().any(|run| run.from <= x && x < run.to);
                prop_assert_eq!(held, region.contains(Point2 { x, y }), "at {} {}", x, y);
            }
        }
    }

    #[test]
    fn a_place_stands_from_a_region_as_far_as_from_the_nearest_of_all_its_edges(
        region in region(),
        x in -60.0..60.0f64,
        y in -60.0..60.0f64,
    ) {
        let p = Point2 { x, y };
        let edges = std::iter::once(&region.outer).chain(&region.holes).flat_map(Contour::edges);
        let plain = edges.map(|edge| edge.curve.nearest(p).point.distance(p)).reduce(f64::min);
        prop_assert_eq!(region.distance_to(p), plain);
    }

    #[test]
    fn a_block_sunk_by_rows_is_the_block_sunk_cell_by_cell(region in region(), level in -9.0..-1.0f64) {
        let whole = block(0.5);
        let mut by_rows = whole.clone();
        let Box2::Spanned(over) = region.outer.bounds() else { panic!("a region has a box") };
        let top = by_rows.sink(over, level, |y| region.runs_at(y));
        let mut lowered = 0;
        for at in whole.grid().cells() {
            let inside = region.contains(whole.grid().middle_of(at));
            lowered += u32::from(inside);
            let wanted = if inside { qymcad_math::single(level) } else { 0.0 };
            prop_assert_eq!(by_rows.height(at), Some(wanted), "{:?}", at);
        }
        prop_assert_eq!(top, (lowered > 0).then_some(0.0));
    }

    #[test]
    fn many_sweeps_at_once_cut_and_read_what_they_do_in_turn(
        before in prop::collection::vec(sweep(), 0..4),
        sweeps in prop::collection::vec(sweep(), 1..30),
    ) {
        let mut stands = block(0.5);
        for swept in &before {
            stands.cut(swept);
        }
        let asked: Vec<Option<Sweep3>> = sweeps.iter().copied().map(Some).chain([None]).collect();
        let takes = asked.iter().map(|swept| swept.is_some_and(|swept| stands.met(&swept).lowered > 0));
        prop_assert_eq!(stands.taken_by(&asked), takes.collect::<Vec<bool>>());

        let grid = stands.grid();
        let covered = grid.cells().filter(|at| sweeps.iter().any(|one| one.lowest_over(grid.middle_of(*at)).is_some()));
        let highest = covered.filter_map(|at| stands.height(at)).reduce(f32::max).map(f64::from);
        prop_assert_eq!(stands.highest_under(&sweeps, None), highest);

        let mut at_once = stands.clone();
        at_once.cut_by_all(&sweeps);
        for swept in &sweeps {
            stands.cut(swept);
        }
        for at in at_once.grid().cells() {
            prop_assert_eq!(at_once.height(at), stands.height(at), "{:?}", at);
        }
    }

    #[test]
    fn every_wall_of_a_region_shrunk_carries_the_edge_it_stands_off(region in region(), distance in 0.2..3.0f64) {
        let walls: Vec<_> = std::iter::once(&region.outer).chain(&region.holes).collect();
        // told apart by the wall as well: a tag is the place of an edge in its own loop
        for shrunk in region.shrunk(Length::mm(distance)).expect("a finite distance") {
            for wall in std::iter::once(&shrunk.outer).chain(&shrunk.holes) {
                for edge in wall.edges() {
                    let mid = edge.curve.at(0.5);
                    let off = |wall: &&Contour<usize>| {
                        wall.edges().iter().filter(|one| one.tag == edge.tag)
                            .map(|one| (one.curve.nearest(mid).point.distance(mid) - distance).abs())
                            .fold(f64::INFINITY, f64::min)
                    };
                    let nearest = walls.iter().map(off).fold(f64::INFINITY, f64::min);
                    prop_assert!(nearest <= 1e-3, "{} off the edge {} it carries", nearest, edge.tag);
                }
            }
        }
    }
}
