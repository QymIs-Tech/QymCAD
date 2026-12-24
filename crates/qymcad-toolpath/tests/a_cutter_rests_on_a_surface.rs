//! A CUTTER DROPPED ONTO A PART GOES INTO NO PLACE OF IT AND TOUCHES IT, for every form of a cutter, every leave and
//! any triangles: held against a thousand places of every triangle and a cutter read by its own outline, with none of
//! the formulas of the drop. A height no sampled place goes over, with a place of the part under the cutter at that
//! very height, is the exact one.

use proptest::prelude::*;
use qymcad_math::{Length, Point2, Point3, Span2, Span3, Vec2, Vec3, work};
use qymcad_mesh::Triangle3;
use qymcad_toolpath::{Bottom, CutterSwept, Dropped, FreeAsk, Leave, Surface, SurfaceRefusal};

/// Places along a side of a triangle it is sampled at.
const ALONG: u32 = 40;
/// The most triangles read for the free places of a level round a finely meshed wall: 5.5 million are, 36 million with
/// every way along the wall bent until it is as short as the tolerance.
const MOST_READ: u64 = 10_000_000;
/// The most boxes asked for a point of a line lowered over a fine mesh: 153 are, 903 with every place looked for
/// through all of the part.
const MOST_A_POINT: u64 = 300;
/// Steps the outline of a cutter is laid in.
const OUTLINE: u32 = 3000;

fn mm(size: f64) -> Length {
    Length::mm(size)
}

/// A cutter of any bottom, its sizes as shares of its radius.
fn cutter() -> impl Strategy<Value = CutterSwept> {
    let flat_share = || prop_oneof![Just(0.0), 0.0..0.8];
    (0.5..6.0).prop_flat_map(move |radius: f64| {
        let bottom = prop_oneof![
            2 => Just(Bottom::Flat),
            1 => Just(Bottom::Rounded { corner: mm(radius) }),
            2 => (0.05..1.0).prop_map(move |corner| Bottom::Rounded { corner: mm(corner * radius) }),
            2 => (flat_share(), 0.1..8.0).prop_map(move |(tip, rise)| Bottom::Pointed { tip: mm(tip * radius), rise }),
            2 => (flat_share(), 0.02..0.2, 0.5..15.0).prop_map(move |(flat, corner, rise)| Bottom::Tapered {
                flat: mm(flat * radius),
                corner: mm(corner * radius),
                rise,
            }),
        ];
        bottom.prop_map(move |bottom| CutterSwept { radius: mm(radius), bottom })
    })
}

/// A triangle in a box of 24 x 24 x 12: of any lean, upright, level, or a sliver.
fn triangle() -> impl Strategy<Value = Triangle3> {
    let place = || (-12.0..12.0, -12.0..12.0, -6.0..6.0).prop_map(|(x, y, z)| Point3 { x, y, z });
    let near = |at: Point3, size: f64| {
        (-size..size, -size..size, -size..size).prop_map(move |(x, y, z)| at + Vec3 { x, y, z })
    };
    let any = (place(), 0.05..12.0).prop_flat_map(move |(a, size)| (Just(a), near(a, size), near(a, size)));
    let any = any.prop_map(|(a, b, c)| Triangle3 { corners: [a, b, c] });
    prop_oneof![
        5 => any.clone(),
        1 => any.clone().prop_map(|one| {
            let [a, b, c] = one.corners;
            Triangle3 { corners: [a, b, Point3 { x: a.x, y: a.y, z: c.z }] }
        }),
        1 => any.clone().prop_map(|one| Triangle3 { corners: one.corners.map(|at| Point3 { z: 0.5, ..at }) }),
        1 => any.prop_map(|one| {
            let [a, b, c] = one.corners;
            Triangle3 { corners: [a, b, a.lerp(b, 0.3) + (c - a) * 1e-5] }
        }),
    ]
}

/// The places a triangle is sampled at, its corners and sides among them.
fn sampled(triangle: &Triangle3) -> impl Iterator<Item = Point3> {
    let [a, b, c] = triangle.corners;
    (0..=ALONG).flat_map(move |i| {
        (0..=ALONG - i).map(move |j| {
            let share = |step: u32| f64::from(step) / f64::from(ALONG);
            a + (b - a) * share(i) + (c - a) * share(j)
        })
    })
}

/// How far a place - off the axis along X, over the tip along Y - stands from a cutter: below zero inside it. By the
/// nearest of the points its outline is laid by, its wall going up without end.
fn apart(cutter: CutterSwept, place: Point2) -> f64 {
    let Point2 { x: off, y: up } = place;
    let radius = cutter.radius.mm;
    let inside = off <= radius && up >= cutter.over(off);
    let bottom = (0..=OUTLINE).map(|step| {
        let at = radius * f64::from(step) / f64::from(OUTLINE);
        (off - at).hypot(up - cutter.over(at))
    });
    let wall = (off - radius).hypot((cutter.over(radius) - up).max(0.0));
    let least = bottom.fold(wall, f64::min);
    if inside { -least } else { least }
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(400))]

    /// Nothing left: no sampled place stands over the bottom of the cutter, and the touch told is a place of the part
    /// at the very height of the bottom over it.
    #[test]
    fn no_place_of_the_part_stands_in_the_cutter_and_one_touches_it(
        triangles in prop::collection::vec(triangle(), 1..14),
        cutter in cutter(),
        x in -10.0..10.0, y in -10.0..10.0,
    ) {
        let surface = Surface::of(&triangles).expect("triangles");
        let dropped = Dropped::new(&surface, cutter, Leave::NONE).expect("a cutter");
        let at = Point2 { x, y };
        let under = |place: &Point3| place.flat().distance(at) <= cutter.radius.mm - 1e-9;
        let highest = triangles.iter().flat_map(sampled).filter(under)
            .map(|place| place.z - cutter.over(place.flat().distance(at)))
            .reduce(f64::max);
        match dropped.rest(at) {
            None => prop_assert!(highest.is_none(), "a part under the cutter was not seen"),
            Some(rest) => {
                let highest = highest.unwrap_or(f64::NEG_INFINITY);
                prop_assert!(rest.z >= highest - 1e-7, "the cutter stands in the part by {}", highest - rest.z);
                let bottom = rest.z + cutter.over(rest.touch.flat().distance(at));
                prop_assert!((bottom - rest.touch.z).abs() < 1e-7, "it touches nothing: {}", bottom - rest.touch.z);
                let of_part = triangles.iter().any(|one| one.holds(rest.touch, 1e-6) || on_side(one, rest.touch));
                prop_assert!(of_part, "the touch is no place of the part");
                prop_assert!(rest.normal.get().z >= -1e-12);
            }
        }
    }

    /// The same leave everywhere is an offset of the surface: no place of the part nearer the cutter than it, the
    /// touch just as near. Under zero the cutter goes in as deep and no deeper.
    #[test]
    fn a_leave_keeps_the_cutter_as_far_off_the_part_on_every_slope(
        triangles in prop::collection::vec(triangle(), 1..6),
        cutter in cutter(),
        share in prop_oneof![0.02..1.0, -0.3..-0.01],
        x in -8.0..8.0, y in -8.0..8.0,
    ) {
        let surface = Surface::of(&triangles).expect("triangles");
        let leave = share * cutter.radius.mm;
        let dropped = Dropped::new(&surface, cutter, Leave::even(mm(leave))).expect("a cutter");
        let at = Point2 { x, y };
        if let Some(rest) = dropped.rest(at) {
            // a chord of the outline laid is 1/3000 of the radius long, steeper on a flank
            let blur = 0.01 * cutter.radius.mm;
            for place in triangles.iter().flat_map(sampled).step_by(7) {
                let off = place.flat().distance(at);
                if off < cutter.radius.mm + leave.max(0.0) + 0.1 {
                    let apart = apart(cutter, Point2 { x: off, y: place.z - rest.z });
                    prop_assert!(apart >= leave - blur, "left {apart} of {leave}");
                }
            }
            let touch = apart(cutter, Point2 { x: rest.touch.flat().distance(at), y: rest.touch.z - rest.z });
            prop_assert!((touch - leave).abs() <= blur, "the touch stands {touch} off, not {leave}");
        }
    }

    /// Which way the triangles wind, and in what order they come, changes nothing.
    #[test]
    fn the_windings_and_the_order_of_a_mesh_do_not_matter(
        triangles in prop::collection::vec(triangle(), 1..14),
        cutter in cutter(),
        x in -8.0..8.0, y in -8.0..8.0,
    ) {
        let turned: Vec<Triangle3> = triangles.iter().rev()
            .map(|one| { let [a, b, c] = one.corners; Triangle3 { corners: [a, c, b] } }).collect();
        let height = |triangles: &[Triangle3]| {
            let surface = Surface::of(triangles).expect("triangles");
            let dropped = Dropped::new(&surface, cutter, Leave::NONE).expect("a cutter");
            dropped.rest(Point2 { x, y }).map(|rest| rest.z)
        };
        match (height(&triangles), height(&turned)) {
            (Some(one), Some(other)) => prop_assert!((one - other).abs() < 1e-9),
            (one, other) => prop_assert_eq!(one.is_some(), other.is_some()),
        }
    }
}

/// Whether `at` stands on a side of `triangle`: a sliver has no plane to hold a place on.
fn on_side(triangle: &Triangle3, at: Point3) -> bool {
    let [a, b, c] = triangle.corners;
    let on = |from: Point3, to: Point3| {
        let way = to - from;
        let share = if way.length() > 0.0 { ((at - from).dot(way) / way.dot(way)).clamp(0.0, 1.0) } else { 0.0 };
        from.lerp(to, share).distance(at) < 1e-6
    };
    on(a, b) || on(b, c) || on(c, a)
}

/// The sides of a block as triangles.
fn block(span: Span3) -> Vec<Triangle3> {
    let mesh = qymcad_mesh::Mesh::cuboid(span).expect("a block");
    mesh.placed_triangles().collect()
}

/// A plate of 60 x 40, 10 deep, a pocket in it 40 x 24 down to -8 with an island and a rib `rib` wide.
fn pocketed(rib: f64) -> Vec<Triangle3> {
    let blocks = [
        [0.0, 0.0, 60.0, 40.0, -8.0],
        [0.0, 0.0, 10.0, 40.0, 0.0],
        [50.0, 0.0, 60.0, 40.0, 0.0],
        [10.0, 0.0, 50.0, 8.0, 0.0],
        [10.0, 32.0, 50.0, 40.0, 0.0],
        [20.0, 17.0, 25.0, 23.0, -1.0],
        [38.0, 8.0, 38.0 + rib, 32.0, -2.0],
    ];
    let laid = blocks.iter().flat_map(|[x, y, to_x, to_y, top]| {
        block(Span3 { min: Point3 { x: *x, y: *y, z: -10.0 }, max: Point3 { x: *to_x, y: *to_y, z: *top } })
    });
    laid.collect()
}

/// Whether some place within `aside` of `at` holds by `holds`: tried round three circles.
fn near(at: Point2, aside: f64, holds: impl Fn(Point2) -> bool) -> bool {
    holds(at)
        || [0.35, 0.7, 1.0].into_iter().any(|share| {
            (0..32).any(|step| {
                let angle = f64::from(step) * std::f64::consts::TAU / 32.0;
                let off = share * aside;
                holds(Point2 { x: at.x + off * angle.cos(), y: at.y + off * angle.sin() })
            })
        })
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(12))]

    /// A place answered free is free, or stands no deeper in the part than the tolerance, sideways or in height; one
    /// not answered is stopped, or stands as near a stopped one. A rib a hundredth of a millimetre wide is no gap.
    #[test]
    fn the_free_places_are_those_the_cutter_may_stand_at(
        cutter in cutter(),
        rib in prop_oneof![0.005..0.05, 0.05..3.0],
        z in -9.0..0.5,
        tolerance in prop_oneof![Just(0.01), 0.02..0.2],
        seed in any::<u64>(),
    ) {
        let surface = Surface::of(&pocketed(rib)).expect("a plate");
        let dropped = Dropped::new(&surface, cutter, Leave::NONE).expect("a cutter");
        let over = Span2 { min: Point2 { x: -9.0, y: -9.0 }, max: Point2 { x: 69.0, y: 49.0 } };
        let regions = dropped.free_at(FreeAsk { z, over, tolerance: mm(tolerance) }, &|| false).expect("free places");
        let height = |at: Point2| dropped.rest(at).map_or(f64::NEG_INFINITY, |rest| rest.z);
        let mut state = seed | 1;
        let mut next = || {
            state ^= state << 13;
            state ^= state >> 7;
            state ^= state << 17;
            f64::from(u32::try_from(state >> 32).expect("half of it")) / f64::from(u32::MAX)
        };
        for _ in 0..400 {
            let at = Point2 { x: -8.9 + 77.8 * next(), y: -8.9 + 57.8 * next() };
            let answered = regions.iter().any(|region| region.contains(at));
            if answered && height(at) > z + 1.1 * tolerance {
                prop_assert!(near(at, 1.1 * tolerance, |at| height(at) <= z), "{at:?} is in the part");
            }
            if !answered && height(at) <= z - 1.1 * tolerance {
                prop_assert!(near(at, 1.6 * tolerance, |at| height(at) > z), "{at:?} is free and not answered");
            }
        }
    }

    /// Every point of a line lowered onto any triangles stands where the cutter rests by itself, or over it where it
    /// goes straight up before a wall: no triangle that holds it is missed for being looked for along the line.
    #[test]
    fn no_point_of_a_line_lowered_onto_any_triangles_is_in_them(
        triangles in prop::collection::vec(triangle(), 1..24),
        cutter in cutter(),
        ends in (-14.0..14.0, -14.0..14.0, -14.0..14.0, -14.0..14.0),
        tolerance in 0.002..0.05,
    ) {
        let surface = Surface::of(&triangles).expect("triangles");
        let dropped = Dropped::new(&surface, cutter, Leave::NONE).expect("a cutter");
        let line = [Point2 { x: ends.0, y: ends.1 }, Point2 { x: ends.2, y: ends.3 }];
        let runs = dropped.lowered(&line, dropped.followed(mm(tolerance)).expect("a tolerance"));
        let mut on = 0_usize;
        for at in runs.iter().flatten() {
            let rest = dropped.rest(at.flat()).map_or(f64::NEG_INFINITY, |rest| rest.z);
            prop_assert!(at.z >= rest - 1e-9, "{at:?} is {} in the part", rest - at.z);
            on += usize::from(at.z <= rest + 1e-9);
        }
        prop_assert!(2 * on >= runs.iter().map(Vec::len).sum::<usize>(), "{on} points on the part of {runs:?}");
    }

    /// Between any two points of a line lowered the straight way stands on the part within the tolerance.
    #[test]
    fn a_line_lowered_follows_the_part(
        cutter in cutter(),
        rib in 0.01..3.0,
        from_y in 1.0..39.0, to_y in 1.0..39.0,
        tolerance in 0.01..0.1,
    ) {
        let surface = Surface::of(&pocketed(rib)).expect("a plate");
        let dropped = Dropped::new(&surface, cutter, Leave::NONE).expect("a cutter");
        let line = [Point2 { x: -20.0, y: from_y }, Point2 { x: 80.0, y: to_y }];
        let runs = dropped.lowered(&line, dropped.followed(mm(tolerance)).expect("a tolerance"));
        prop_assert_eq!(runs.len(), 1);
        let height = |at: Point2| dropped.rest(at).map_or(f64::NEG_INFINITY, |rest| rest.z);
        for ends in runs.iter().flat_map(|run| run.windows(2)) {
            for step in 0..=10 {
                let at = ends[0].lerp(ends[1], f64::from(step) / 10.0);
                let stands = |on: Point2| (height(on) - at.z).abs() <= 1.1 * tolerance;
                let level = height(at.flat());
                if level > at.z + 1.1 * tolerance {
                    prop_assert!(near(at.flat(), 1.1 * tolerance, |on| height(on) <= at.z + 1e-6), "in the part at {at:?}");
                } else if level < at.z - 1.1 * tolerance {
                    prop_assert!(near(at.flat(), 1.1 * tolerance, |on| stands(on) || height(on) >= at.z), "off it at {at:?}");
                }
            }
        }
    }
}

#[test]
fn a_flat_cutter_keeps_its_radius_off_every_wall_and_corners_stay_sharp() {
    let surface = Surface::of(&pocketed(0.02)).expect("a plate");
    let cutter = CutterSwept { radius: mm(3.0), bottom: Bottom::Flat };
    let dropped = Dropped::new(&surface, cutter, Leave::NONE).expect("a cutter");
    let over = Span2 { min: Point2 { x: 0.0, y: 0.0 }, max: Point2 { x: 60.0, y: 40.0 } };
    let regions = dropped.free_at(FreeAsk { z: -5.0, over, tolerance: mm(0.01) }, &|| false).expect("free places");
    // left of the rib 28 - 6 by 24 - 6 round the island grown by 3, right of it 11.98 - 6 by 24 - 6
    let grown = 5.0 * 6.0 + 2.0 * 3.0 * (5.0 + 6.0) + std::f64::consts::PI * 9.0;
    let mut areas: Vec<f64> = regions.iter().map(qymcad_curve2::arrange::Region::area).collect();
    areas.sort_by(f64::total_cmp);
    assert_eq!(areas.len(), 2);
    assert!((areas[0] - 5.98 * 18.0).abs() < 0.05, "{areas:?}");
    assert!((areas[1] - (22.0 * 18.0 - grown)).abs() < 0.25, "{areas:?}");
}

#[test]
fn a_flat_cutter_goes_straight_up_before_a_wall_and_a_floor_is_one_move() {
    let surface = Surface::of(&pocketed(1.0)).expect("a plate");
    let cutter = CutterSwept { radius: mm(3.0), bottom: Bottom::Flat };
    let dropped = Dropped::new(&surface, cutter, Leave::NONE).expect("a cutter");
    let line = [Point2 { x: -2.0, y: 28.0 }, Point2 { x: 62.0, y: 28.0 }];
    let runs = dropped.lowered(&line, dropped.followed(mm(0.01)).expect("a tolerance"));
    let run = runs.first().expect("a run");
    let jumps: Vec<f64> = run
        .windows(2)
        .filter(|ends| (ends[0].z - ends[1].z).abs() > 1.0)
        .map(|ends| ends[0].flat().distance(ends[1].flat()))
        .collect();
    assert_eq!(jumps.len(), 4, "down into the pocket, over the rib, out of it: {run:?}");
    assert!(jumps.iter().all(|aside| *aside <= 0.0025), "{jumps:?}");
    assert!(run.iter().all(|at| dropped.rest(at.flat()).is_some_and(|rest| rest.z <= at.z + 1e-9)), "{run:?}");
    assert!(run.len() <= 16, "{} points", run.len());
}

#[test]
fn a_slot_a_hair_wider_than_the_cutter_is_gone_down_into() {
    let slot = |wide: f64| {
        let walls = [[0.0, 20.0], [20.0 + wide, 40.0]].into_iter().flat_map(|[from, to]| {
            block(Span3 { min: Point3 { x: from, y: 0.0, z: -10.0 }, max: Point3 { x: to, y: 30.0, z: 0.0 } })
        });
        Surface::of(&walls.collect::<Vec<_>>()).expect("walls")
    };
    let cutter = CutterSwept { radius: mm(3.0), bottom: Bottom::Flat };
    let over = Span2 { min: Point2 { x: 4.3, y: 5.0 }, max: Point2 { x: 36.1, y: 25.0 } };
    let area = |wide: f64| {
        let surface = slot(wide);
        let dropped = Dropped::new(&surface, cutter, Leave::NONE).expect("a cutter");
        let regions = dropped.free_at(FreeAsk { z: -5.0, over, tolerance: mm(0.01) }, &|| false).expect("free places");
        regions.iter().map(qymcad_curve2::arrange::Region::area).sum::<f64>()
    };
    assert!((area(6.05) - 0.05 * 20.0).abs() < 0.05, "a slot of 6.05: {}", area(6.05));
    assert!(area(5.99) == 0.0, "a slot of 5.99");
}

#[test]
fn a_leave_of_a_wall_and_of_a_floor_apart_keeps_each() {
    let surface = Surface::of(&pocketed(1.0)).expect("a plate");
    for bottom in [Bottom::Flat, Bottom::Rounded { corner: mm(1.0) }, Bottom::Rounded { corner: mm(3.0) }] {
        let cutter = CutterSwept { radius: mm(3.0), bottom };
        let leave = Leave { side: mm(0.4), floor: mm(0.1) };
        let dropped = Dropped::new(&surface, cutter, leave).expect("a cutter");
        let height = |x: f64| dropped.rest(Point2 { x, y: 28.0 }).map(|rest| rest.z);
        assert!((height(30.0).expect("the floor") - -7.9).abs() < 1e-9);
        assert!((height(13.4 + 1e-6).expect("beside the wall") - -7.9).abs() < 3e-3, "{bottom:?}");
        assert!(height(13.38).expect("in the leave") > -7.0, "{bottom:?}");
    }
}

/// A field of waves of `n` x `n` squares over 100 x 100 mm.
fn waves(n: u32) -> Surface {
    let at = |i: u32, j: u32| {
        let along = |step: u32| 100.0 * f64::from(step) / f64::from(n);
        let (x, y) = (along(i), along(j));
        Point3 { x, y, z: (0.4 * x).sin() * (0.3 * y).cos() }
    };
    let square = |i: u32, j: u32| {
        let (near, far) = (at(i, j), at(i + 1, j + 1));
        [Triangle3 { corners: [near, at(i + 1, j), far] }, Triangle3 { corners: [near, far, at(i, j + 1)] }]
    };
    let triangles: Vec<Triangle3> = (0..n).flat_map(|i| (0..n).flat_map(move |j| square(i, j))).collect();
    Surface::of(&triangles).expect("waves")
}

#[test]
fn a_drop_reads_as_many_triangles_of_a_fine_mesh_as_a_few_times_those_of_a_coarse_one() {
    let read = |surface: &Surface| {
        let cutter = CutterSwept { radius: mm(1.0), bottom: Bottom::Rounded { corner: mm(1.0) } };
        let dropped = Dropped::new(surface, cutter, Leave::NONE).expect("a cutter");
        let done = work::counted(|| {
            (0..1000)
                .filter_map(|step| {
                    let step = f64::from(step);
                    dropped.rest(Point2 { x: (step * 0.617) % 100.0, y: (step * 0.271) % 100.0 })
                })
                .count()
        });
        assert_eq!(done.answer, 1000);
        done.work.of(work::WorkKind::TriangleTouched)
    };
    let (coarse, fine) = (read(&waves(100)), read(&waves(400)));
    // 16 times the triangles; without the boxes 160 times the work of a thousand drops
    assert!(fine < coarse * 8, "{fine} triangles read against {coarse}");
    assert!(fine < 60_000, "{fine} triangles read by a thousand drops");
}

#[test]
fn the_free_places_round_a_finely_meshed_wall_are_found_by_no_more_drops_than_it_asks() {
    // a post of 200 sides, its wall in bands 0.2 mm high: 40 000 triangles
    let at = |side: u32, band: u32| {
        let turn = std::f64::consts::TAU * f64::from(side % 200) / 200.0;
        Point3 { x: 20.0 * turn.cos(), y: 20.0 * turn.sin(), z: -20.0 + 0.2 * f64::from(band) }
    };
    let square = |side: u32, band: u32| {
        let (near, far) = (at(side, band), at(side + 1, band + 1));
        [Triangle3 { corners: [near, at(side + 1, band), far] }, Triangle3 { corners: [near, far, at(side, band + 1)] }]
    };
    let wall: Vec<Triangle3> = (0..200).flat_map(|side| (0..100).flat_map(move |band| square(side, band))).collect();
    let surface = Surface::of(&wall).expect("a wall");
    let cutter = CutterSwept { radius: mm(3.0), bottom: Bottom::Rounded { corner: mm(3.0) } };
    let dropped = Dropped::new(&surface, cutter, Leave::NONE).expect("a cutter");
    let over = Span2 { min: Point2 { x: -30.13, y: -30.07 }, max: Point2 { x: 30.11, y: 30.17 } };
    let done = work::counted(|| {
        dropped.free_at(FreeAsk { z: -10.0, over, tolerance: mm(0.005) }, &|| false).expect("free places")
    });
    let read = done.work.of(work::WorkKind::TriangleTouched);
    assert!(read < MOST_READ, "{read} triangles read");
}

#[test]
fn what_is_no_surface_or_no_cutter_is_refused() {
    let flat = Triangle3 {
        corners: [Point3::ORIGIN, Point3 { x: 1.0, ..Point3::ORIGIN }, Point3 { y: 1.0, ..Point3::ORIGIN }],
    };
    assert_eq!(Surface::of(&[]).err(), Some(SurfaceRefusal::NoTriangles));
    let mut broken = flat;
    broken.corners[1].z = f64::NAN;
    assert_eq!(Surface::of(&[flat, broken]).err(), Some(SurfaceRefusal::NotFinite { triangle: 1 }));
    let surface = Surface::of(&[flat]).expect("a triangle");
    let cutter = CutterSwept { radius: mm(3.0), bottom: Bottom::Flat };
    assert_eq!(Dropped::new(&surface, cutter, Leave::even(mm(-3.0))).err(), Some(SurfaceRefusal::NoCutter));
    let dropped = Dropped::new(&surface, cutter, Leave::NONE).expect("a cutter");
    let over = Span2 { min: Point2::ORIGIN, max: Point2 { x: 1.0, y: 1.0 } };
    let ask = FreeAsk { z: 0.0, over, tolerance: mm(0.0) };
    assert_eq!(dropped.free_at(ask, &|| false).err(), Some(SurfaceRefusal::NoTolerance));
    let ask = FreeAsk { over: Span2 { min: over.max, max: over.min }, tolerance: mm(0.01), ..ask };
    assert_eq!(dropped.free_at(ask, &|| false).err(), Some(SurfaceRefusal::NoBox));
    let ask = FreeAsk { over: Span2 { max: Point2 { x: 1e7, y: 1e7 }, ..over }, tolerance: mm(1e-6), ..ask };
    assert!(matches!(dropped.free_at(ask, &|| false), Err(SurfaceRefusal::TooFine { .. })));
}

#[test]
fn a_line_lowered_over_a_fine_mesh_looks_through_its_boxes_once_a_stretch() {
    let surface = waves(400);
    let cutter = CutterSwept { radius: mm(3.0), bottom: Bottom::Rounded { corner: mm(3.0) } };
    let dropped = Dropped::new(&surface, cutter, Leave::NONE).expect("a cutter");
    let line = [Point2 { x: 5.0, y: 47.3 }, Point2 { x: 95.0, y: 51.9 }];
    let followed = dropped.followed(mm(0.002)).expect("a tolerance");
    let done = work::counted(|| dropped.lowered(&line, followed).iter().map(Vec::len).sum::<usize>());
    let points = u64::try_from(done.answer).expect("a count");
    let read = done.work.of(work::WorkKind::BoxAsked);
    assert!(points > 300, "GUARD: {points} points of a line over waves");
    assert!(read < points * MOST_A_POINT, "{read} boxes asked for {points} points");
}

/// A floor of 80 x 80 mm at nothing and a wall 10 mm high over the line through the origin at `turn`, 40 mm of it.
fn floor_and_wall(turn: f64) -> Vec<Triangle3> {
    let along = Vec2 { x: turn.cos(), y: turn.sin() };
    let on = |by: f64, z: f64| Point3::at(Point2::ORIGIN + along * by, z);
    let corner = |x: f64, y: f64| Point3 { x, y, z: 0.0 };
    let quad = |[a, b, c, d]: [Point3; 4]| [Triangle3 { corners: [a, b, c] }, Triangle3 { corners: [a, c, d] }];
    let floor = quad([corner(-40.0, -40.0), corner(40.0, -40.0), corner(40.0, 40.0), corner(-40.0, 40.0)]);
    let wall = quad([on(-20.0, 0.0), on(20.0, 0.0), on(20.0, 10.0), on(-20.0, 10.0)]);
    floor.into_iter().chain(wall).collect()
}

#[test]
fn a_line_with_the_rim_of_the_cutter_along_a_wall_is_one_run_on_the_part() {
    for leave in [-0.5, 0.0, 0.3] {
        for turn in 0..300 {
            let turn = 0.0209 * f64::from(turn);
            let surface = Surface::of(&floor_and_wall(turn)).expect("a floor and a wall");
            let cutter = CutterSwept { radius: mm(3.0), bottom: Bottom::Flat };
            let dropped = Dropped::new(&surface, cutter, Leave::even(mm(leave))).expect("a cutter");
            let (along, off) = (Vec2 { x: turn.cos(), y: turn.sin() }, Vec2 { x: -turn.sin(), y: turn.cos() });
            for aside in [-4e-16, 0.0, 4e-16, 1e-12] {
                let at = |by: f64| Point2::ORIGIN + along * by + off * (3.0 + leave + aside);
                let runs = dropped.lowered(&[at(-15.0), at(15.0)], dropped.followed(mm(0.01)).expect("a tolerance"));
                assert_eq!(runs.len(), 1, "turned {turn}, {aside} aside, leave {leave}: {runs:?}");
                for at in runs.iter().flatten() {
                    let rest = dropped.rest(at.flat()).expect("the floor").z;
                    assert!(at.z >= rest - 1e-9, "turned {turn}, {aside} aside, leave {leave}: {at:?} under {rest}");
                }
            }
        }
    }
}
