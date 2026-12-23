//! THE HOLES OF A BODY ALONG A WAY ARE FOUND AS THEY WERE MADE: generated plates 60 x 40 x 10 with up to five round
//! holes - through, blind with a flat floor, blind with the point of a drill - and bosses standing on the top, saved
//! and drawn as a copy is: looked down at from the top, every hole is found once, at its mouth on the top, of its
//! diameter exactly, its depth and its end, a boss is no hole; looked up at from below, only the holes that come out
//! are found and the blind ones are left out as opening below; looked at along X, every round face is left out as
//! tilted. The holes group by diameter, one group to a diameter, the narrowest first. A countersink is read as the hole
//! under it, a counterbore as two holes, a hole with the floor of a ball left out as an end no drill leaves.

use std::path::PathBuf;
use std::sync::Arc;

use proptest::prelude::*;
use qymcad_kernel_port::{
    BlockSize, BodyKey, BodyOperation, Combine, DiagnosticSink, Drawn, Fineness, GeomQuality, Intent, KernelFactory,
    KernelSession, KernelSettings, NameBook, NeverStop, NoNames, NodeKey, PrimitiveAsk, PrimitiveShape, RoleRecipe,
    RoleSources, Work,
};
use qymcad_math::{Length, Placement, Point2, Point3, Unit3, Vec2, Vec3, tol};
use qymcad_occt::OcctFactory;
use qymcad_ops::{BodyDrawn, HoleEnd, HoleMouth, HoleStep, HolesAsk, HolesFound, LeftOut, holes_along, rods_along};
use qymcad_threads::{ThreadCount, ThreadPool};

/// The plate: its size, mm.
const PLATE: Vec3 = Vec3 { x: 60.0, y: 40.0, z: 10.0 };

/// How a round feature of the plate is made.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Made {
    /// Right through the plate.
    Through,
    /// Down from the top to a flat floor this deep.
    Flat { depth: f64 },
    /// Down from the top this deep, ending in the point of a drill this long.
    Tip { depth: f64, tip: f64 },
    /// A boss standing on the top.
    Boss,
}

/// A round feature drawn: where its axis stands, its radius, how it is made.
#[derive(Clone, Copy, Debug)]
struct Feature {
    at: Point2,
    radius: f64,
    made: Made,
}

fn feature() -> impl Strategy<Value = Feature> {
    let made = prop_oneof![
        Just(Made::Through),
        (2.0..8.0f64).prop_map(|depth| Made::Flat { depth }),
        (2.0..7.0f64, 0.5..1.5f64).prop_map(|(depth, tip)| Made::Tip { depth, tip }),
        Just(Made::Boss),
    ];
    // radii of a small set, so holes of one diameter meet in one group
    let radius = prop_oneof![Just(1.5), Just(2.5), Just(4.0)];
    (8.0..52.0f64, 8.0..32.0f64, radius, made).prop_map(|(x, y, radius, made)| Feature {
        at: Point2 { x, y },
        radius,
        made,
    })
}

/// Up to five features that stand apart: 2 mm of material between any two.
fn features() -> impl Strategy<Value = Vec<Feature>> {
    prop::collection::vec(feature(), 1..6).prop_map(|drawn| {
        let mut kept: Vec<Feature> = Vec::new();
        for one in drawn {
            if kept.iter().all(|other| other.at.distance(one.at) > other.radius + one.radius + 2.0) {
                kept.push(one);
            }
        }
        kept
    })
}

/// A kernel session of its own, the pool it draws threads from kept alive beside it.
struct Kernel {
    session: Box<dyn KernelSession>,
    _pool: ThreadPool,
    body: u64,
}

impl Kernel {
    fn new() -> Kernel {
        let pool = ThreadPool::start(ThreadCount::new(2)).expect("a pool of threads");
        let factory =
            OcctFactory::start(&pool.budget(), &DiagnosticSink::silent()).expect("the kernel starts on this machine");
        let settings = KernelSettings {
            quality: GeomQuality::Normal,
            threads: pool.budget(),
            diagnostics: DiagnosticSink::silent(),
            scratch: PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("occt-scratch"),
        };
        Kernel { session: factory.session(settings), _pool: pool, body: 0 }
    }

    /// The primitive `shape` placed with its base at `at`, landed as the next body from the last by `combine`.
    fn land(&mut self, shape: PrimitiveShape, at: Point3, combine: Combine) {
        let source = (self.body > 0).then(|| BodyKey::from_bits(self.body));
        self.body += 1;
        let intent = match combine {
            Combine::Cut => Intent::RemovesVolumeInside,
            Combine::NewBody | Combine::Add | Combine::Intersect => Intent::AddsVolume,
        };
        let op = BodyOperation {
            body: BodyKey::from_bits(self.body),
            source,
            work: Work::Primitive(PrimitiveAsk { shape, placement: Placement::shift(at.to_vec()), combine }),
            roles: RoleRecipe {
                node: NodeKey::from_bits(self.body),
                book: NameBook::new(Arc::new(NoNames)),
                sources: RoleSources::NodeOnly,
            },
            intent,
        };
        self.session.apply(&op, &NeverStop).expect("the plate is built");
    }

    /// The last body, saved and drawn as a copy a machining keeps is drawn.
    fn drawn(&mut self) -> Drawn {
        let blobs = self.session.save_bodies(&[BodyKey::from_bits(self.body)]).expect("saved");
        self.session.drawn(&blobs.blobs[0].shape, Fineness::View, &NeverStop).expect("drawn")
    }
}

/// The plate with `features` made in it, drawn.
fn plate(features: &[Feature]) -> Drawn {
    let mut kernel = Kernel::new();
    let size = BlockSize { x: Length::mm(PLATE.x), y: Length::mm(PLATE.y), z: Length::mm(PLATE.z) };
    kernel.land(PrimitiveShape::Block { size }, Point3::ORIGIN, Combine::NewBody);
    for one in features {
        let radius = Length::mm(one.radius);
        let rod = |height: f64| PrimitiveShape::Cylinder { radius, height: Length::mm(height) };
        let at = |z: f64| Point3 { x: one.at.x, y: one.at.y, z };
        match one.made {
            Made::Through => kernel.land(rod(PLATE.z + 20.0), at(-10.0), Combine::Cut),
            Made::Flat { depth } => kernel.land(rod(depth + 10.0), at(PLATE.z - depth), Combine::Cut),
            Made::Tip { depth, tip } => {
                kernel.land(rod(depth + 10.0), at(PLATE.z - depth), Combine::Cut);
                let point = PrimitiveShape::Cone { bottom: Length::mm(0.0), top: radius, height: Length::mm(tip) };
                kernel.land(point, at(PLATE.z - depth - tip), Combine::Cut);
            }
            Made::Boss => kernel.land(rod(5.0), at(PLATE.z), Combine::Add),
        }
    }
    kernel.drawn()
}

/// The holes of `drawn` looking along `down`.
fn found(drawn: &Drawn, down: Unit3) -> HolesFound {
    let body = BodyDrawn { built: &drawn.built, lines: &drawn.lines };
    holes_along(HolesAsk { body, kinds: &drawn.faces, down })
}

fn found_as_made(features: &[Feature]) -> Result<(), TestCaseError> {
    let drawn = plate(features);
    let down = Unit3::Z.reversed();
    let from_top = found(&drawn, down);
    let holes: Vec<&Feature> = features.iter().filter(|one| one.made != Made::Boss).collect();
    prop_assert_eq!(from_top.holes.len(), holes.len(), "from the top: {:?}", from_top);
    for one in &holes {
        let hole = from_top
            .holes
            .iter()
            .find(|hole| hole.top.flat().distance(one.at) <= tol::HELD.mm)
            .ok_or_else(|| TestCaseError::fail(format!("{one:?} not found")))?;
        prop_assert!((hole.top.z - PLATE.z).abs() <= tol::HELD.mm, "{:?}: its mouth at {}", one, hole.top.z);
        prop_assert!((hole.diameter.mm - 2.0 * one.radius).abs() <= tol::HELD.mm, "{:?}: {:?}", one, hole.diameter);
        let (depth, end) = match one.made {
            Made::Through => (PLATE.z, None),
            Made::Flat { depth } => (depth, Some(HoleEnd::Flat)),
            Made::Tip { depth, .. } => (depth, None),
            Made::Boss => (0.0, None),
        };
        prop_assert!((hole.depth.mm - depth).abs() <= tol::HELD.mm, "{:?}: depth {:?}", one, hole.depth);
        match (one.made, hole.end) {
            (Made::Through, HoleEnd::Through) | (Made::Flat { .. }, HoleEnd::Flat) => {}
            (Made::Tip { tip, .. }, HoleEnd::Tip { length }) => {
                prop_assert!((length.mm - tip).abs() <= tol::HELD.mm, "{:?}: a point of {:?}", one, length);
            }
            (made, other) => prop_assert!(false, "{:?} ends {:?}, wanted {:?}", made, other, end),
        }
    }
    prop_assert!(from_top.left.is_empty(), "from the top, left out: {:?}", from_top.left);
    // the bosses are the rods: each 5 high on the top of the plate, from below under it, hanging from its shoulder
    let body = BodyDrawn { built: &drawn.built, lines: &drawn.lines };
    let rods = rods_along(HolesAsk { body, kinds: &drawn.faces, down });
    let bosses: Vec<&Feature> = features.iter().filter(|one| one.made == Made::Boss).collect();
    prop_assert_eq!(rods.holes.len(), bosses.len(), "the rods from the top: {:?}", rods);
    for one in bosses {
        let near = |rod: &&qymcad_ops::RoundHole| rod.top.flat().distance(one.at) <= tol::HELD.mm;
        let rod = rods.holes.iter().find(near).ok_or_else(|| TestCaseError::fail(format!("{one:?} not found")))?;
        prop_assert!((rod.top.z - PLATE.z - 5.0).abs() <= tol::HELD.mm, "{:?}: its top at {}", one, rod.top.z);
        prop_assert!((rod.diameter.mm - 2.0 * one.radius).abs() <= tol::HELD.mm, "{:?}: {:?}", one, rod.diameter);
        prop_assert!((rod.depth.mm - 5.0).abs() <= tol::HELD.mm, "{:?}: {:?} long", one, rod.depth);
        prop_assert_eq!(rod.end, HoleEnd::Flat, "{:?} stands on the plate", one);
    }
    let hanging = rods_along(HolesAsk { body, kinds: &drawn.faces, down: Unit3::Z });
    prop_assert!(hanging.holes.is_empty(), "a boss is reached through the plate: {:?}", hanging.holes);
    // from below: the holes that come out, nothing of the blind ones
    let from_below = found(&drawn, Unit3::Z);
    let through = features.iter().filter(|one| one.made == Made::Through).count();
    prop_assert_eq!(from_below.holes.len(), through, "from below: {:?}", from_below);
    let blind = features.iter().filter(|one| matches!(one.made, Made::Flat { .. } | Made::Tip { .. })).count();
    let opening_below = from_below.left.iter().filter(|left| left.why == LeftOut::FromBelow).count();
    prop_assert_eq!(opening_below, blind, "from below, left out: {:?}", from_below.left);
    // along X: every round face tilted
    let along_x = found(&drawn, Unit3::X);
    prop_assert!(along_x.holes.is_empty(), "along X: {:?}", along_x.holes);
    prop_assert!(along_x.left.iter().all(|left| left.why == LeftOut::Tilted), "along X: {:?}", along_x.left);
    prop_assert_eq!(along_x.left.is_empty(), features.is_empty(), "along X nothing is left out");
    // the groups: one to a diameter, every hole once
    let groups = from_top.by_diameter();
    let grouped: usize = groups.iter().map(|group| group.holes.len()).sum();
    prop_assert_eq!(grouped, from_top.holes.len());
    for pair in groups.windows(2) {
        prop_assert!(
            pair[1].diameter.mm - pair[0].diameter.mm > tol::HELD.mm,
            "two groups of one diameter, or out of order"
        );
    }
    let mut radii: Vec<u64> = holes.iter().map(|one| (one.radius * 10.0).round().to_bits()).collect();
    radii.sort_unstable();
    radii.dedup();
    prop_assert_eq!(groups.len(), radii.len(), "not a group to a diameter");
    for group in &groups {
        for place in &group.holes {
            let hole = &from_top.holes[*place];
            prop_assert!((hole.diameter.mm - group.diameter.mm).abs() <= tol::HELD.mm, "a hole in another group");
        }
    }
    Ok(())
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(16))]

    #[test]
    fn every_hole_of_a_plate_is_found_from_the_top_as_it_was_made_and_none_of_its_bosses(features in features()) {
        found_as_made(&features)?;
    }
}

/// The middle of the plate.
const MIDDLE: Point2 = Point2 { x: 30.0, y: 20.0 };

/// The plate with `cuts` made in it, each a primitive and where its base stands.
fn plate_cut(cuts: &[Cut]) -> Drawn {
    plate_worked(Worked { cuts, filled: &[] })
}

/// What is done to the plate: the primitives cut out of it, then those put on it.
#[derive(Clone, Copy, Debug)]
struct Worked<'a> {
    cuts: &'a [Cut],
    filled: &'a [Cut],
}

/// The plate as it stands after `worked`.
fn plate_worked(worked: Worked<'_>) -> Drawn {
    let mut kernel = Kernel::new();
    let size = BlockSize { x: Length::mm(PLATE.x), y: Length::mm(PLATE.y), z: Length::mm(PLATE.z) };
    kernel.land(PrimitiveShape::Block { size }, Point3::ORIGIN, Combine::NewBody);
    for (shapes, combine) in [(worked.cuts, Combine::Cut), (worked.filled, Combine::Add)] {
        for one in shapes {
            kernel.land(one.shape, Point3 { x: one.at.x, y: one.at.y, z: one.base }, combine);
        }
    }
    kernel.drawn()
}

/// A primitive cut out of the plate, its base at the height `base` over `at`.
#[derive(Clone, Copy, Debug)]
struct Cut {
    shape: PrimitiveShape,
    at: Point2,
    base: f64,
}

/// A cylinder along +Z: its radius and its height, mm.
#[derive(Clone, Copy, Debug)]
struct Rod {
    radius: f64,
    height: f64,
}

fn rod(rod: Rod) -> PrimitiveShape {
    PrimitiveShape::Cylinder { radius: Length::mm(rod.radius), height: Length::mm(rod.height) }
}

#[test]
fn a_countersink_a_counterbore_and_a_ball_floor_are_read_as_a_drill_meets_them() {
    let down = Unit3::Z.reversed();
    // a countersink 1 deep over a hole of radius 3 right through: the hole under it, its mouth at its foot
    let cone = PrimitiveShape::Cone { bottom: Length::mm(3.0), top: Length::mm(5.0), height: Length::mm(2.0) };
    let sunk = found(
        &plate_cut(&[
            Cut { shape: rod(Rod { radius: 3.0, height: 30.0 }), at: MIDDLE, base: -10.0 },
            Cut { shape: cone, at: MIDDLE, base: 9.0 },
        ]),
        down,
    );
    assert_eq!(sunk.holes.len(), 1, "{sunk:?}");
    assert!((sunk.holes[0].top.z - 9.0).abs() <= tol::HELD.mm, "the mouth of the hole under the countersink");
    assert_eq!(sunk.holes[0].end, HoleEnd::Through);
    // a counterbore of radius 5, 3 deep, over a hole of radius 3 right through: two holes
    let bored = found(
        &plate_cut(&[
            Cut { shape: rod(Rod { radius: 3.0, height: 30.0 }), at: MIDDLE, base: -10.0 },
            Cut { shape: rod(Rod { radius: 5.0, height: 10.0 }), at: MIDDLE, base: 7.0 },
        ]),
        down,
    );
    let mut ends: Vec<f64> = bored.holes.iter().map(|hole| hole.diameter.mm).collect();
    ends.sort_by(f64::total_cmp);
    assert_eq!(bored.holes.len(), 2, "{bored:?}");
    assert!((ends[0] - 6.0).abs() <= tol::HELD.mm && (ends[1] - 10.0).abs() <= tol::HELD.mm, "{ends:?}");
    let wide = bored.holes.iter().find(|hole| hole.diameter.mm > 8.0).expect("the counterbore");
    assert_eq!(wide.end, HoleEnd::Flat, "the counterbore has a floor");
    let narrow = bored.holes.iter().find(|hole| hole.diameter.mm < 8.0).expect("the hole");
    assert!((narrow.top.z - 7.0).abs() <= tol::HELD.mm, "the hole opens on the floor of the counterbore");
    assert_eq!(narrow.mouth, HoleMouth::UnderStep { across: wide.diameter }, "the hole opens under the step");
    assert_eq!(wide.step, HoleStep::OverNarrower, "the counterbore is the step over the hole");
    assert_eq!(narrow.step, HoleStep::Alone, "nothing opens in the floor of the hole");
    assert!(sunk.holes.iter().all(|hole| hole.step == HoleStep::Alone), "no step under a countersink");
    // a blind hole whose floor is a ball: no end a drill leaves
    let ball = PrimitiveShape::Sphere { radius: Length::mm(3.0) };
    let balled = found(
        &plate_cut(&[
            Cut { shape: rod(Rod { radius: 3.0, height: 10.0 }), at: MIDDLE, base: 5.0 },
            Cut { shape: ball, at: MIDDLE, base: 5.0 },
        ]),
        down,
    );
    assert!(balled.holes.is_empty(), "{balled:?}");
    assert!(balled.left.iter().any(|left| left.why == LeftOut::UnreadEnd), "{:?}", balled.left);
}

/// A round wall of the plate that does not go all the way round, and how many holes a drill would make there.
struct Partly {
    named: &'static str,
    cuts: Vec<Cut>,
    /// What is put back into them: the flats of a bore.
    filled: Vec<Cut>,
    holes: usize,
}

/// A WALL ROUND BY HALF A TURN OR LESS IS NO HOLE: a notch in a side, the rounded corner of the plate cut away, the
/// ends of a slot and the corners of a pocket; a hole that breaks out through a side by less than half of it is one,
/// and one with a keyway beside it. A bore with one, two or four flats in it is none, however far its arcs go round: a
/// drill of its circle would cut the flats away. Looked at from aside, only the two holes are left out.
#[test]
fn a_notch_the_ends_of_a_slot_and_the_rounded_corners_of_a_pocket_are_no_holes() {
    let at = |x: f64, y: f64| Point2 { x, y };
    let bore = |at: Point2| Cut { shape: rod(Rod { radius: 4.0, height: 30.0 }), at, base: -10.0 };
    let slab = |corner: Point2, x: f64, y: f64| {
        let size = BlockSize { x: Length::mm(x), y: Length::mm(y), z: Length::mm(30.0) };
        Cut { shape: PrimitiveShape::Block { size }, at: corner, base: 4.0 }
    };
    let pocket = {
        let corners = [at(14.0, 14.0), at(40.0, 14.0), at(40.0, 28.0), at(14.0, 28.0)];
        let mut cuts: Vec<Cut> = corners.iter().map(|one| Cut { base: 4.0, ..bore(*one) }).collect();
        cuts.extend([slab(at(10.0, 14.0), 34.0, 14.0), slab(at(14.0, 10.0), 26.0, 22.0)]);
        cuts
    };
    // a flat of the bore in the middle: a slab 2 thick and as high as the plate, its inner side 3.2 from the axis
    let flat = |side: Vec2| {
        let half = Vec2 { x: 1.0 + 3.0 * side.y.abs(), y: 1.0 + 3.0 * side.x.abs() };
        let size = BlockSize { x: Length::mm(2.0 * half.x), y: Length::mm(2.0 * half.y), z: Length::mm(PLATE.z) };
        Cut { shape: PrimitiveShape::Block { size }, at: MIDDLE + side * 4.2 - half, base: 0.0 }
    };
    let ways = [Vec2 { x: 0.0, y: 1.0 }, Vec2 { x: 0.0, y: -1.0 }, Vec2 { x: 1.0, y: 0.0 }, Vec2 { x: -1.0, y: 0.0 }];
    let bore_with_flats = |count: usize| ways.iter().take(count).copied().map(flat).collect::<Vec<Cut>>();
    let keyed = vec![bore(MIDDLE), Cut { base: -10.0, ..slab(at(29.0, 20.0), 2.0, 6.0) }];
    let cases = [
        Partly { named: "a bore with a flat", cuts: vec![bore(MIDDLE)], filled: bore_with_flats(1), holes: 0 },
        Partly { named: "a bore with two flats", cuts: vec![bore(MIDDLE)], filled: bore_with_flats(2), holes: 0 },
        Partly { named: "a bore with four flats", cuts: vec![bore(MIDDLE)], filled: bore_with_flats(4), holes: 0 },
        Partly { named: "a hole with a keyway", cuts: keyed, filled: Vec::new(), holes: 1 },
        Partly { named: "a notch in a side", cuts: vec![bore(at(30.0, 0.0))], filled: Vec::new(), holes: 0 },
        Partly { named: "a corner cut away", cuts: vec![bore(at(0.0, 0.0))], filled: Vec::new(), holes: 0 },
        Partly {
            named: "a slot",
            cuts: vec![
                Cut { base: 4.0, ..bore(at(20.0, 20.0)) },
                Cut { base: 4.0, ..bore(at(40.0, 20.0)) },
                slab(at(20.0, 16.0), 20.0, 8.0),
            ],
            filled: Vec::new(),
            holes: 0,
        },
        Partly { named: "a pocket with rounded corners", cuts: pocket, filled: Vec::new(), holes: 0 },
        Partly {
            named: "a hole broken out through a side",
            cuts: vec![bore(at(30.0, 2.0))],
            filled: Vec::new(),
            holes: 1,
        },
    ];
    let mut faults = Vec::new();
    for Partly { named, cuts, filled, holes } in cases {
        let drawn = plate_worked(Worked { cuts: &cuts, filled: &filled });
        let above = found(&drawn, Unit3::Z.reversed());
        if above.holes.len() != holes || !above.left.is_empty() {
            faults.push(format!("{named} from above: {above:?}"));
        }
        let aside = found(&drawn, Unit3::X);
        if !aside.holes.is_empty() || aside.left.len() != holes {
            faults.push(format!("{named} from aside: {aside:?}"));
        }
    }
    assert!(faults.is_empty(), "{faults:#?}");
}
