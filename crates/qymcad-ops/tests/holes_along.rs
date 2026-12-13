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
    BlockSize, BodyKey, BodyOperation, Combine, DiagnosticSink, Drawn, GeomQuality, Intent, KernelFactory,
    KernelSession, KernelSettings, NameBook, NeverStop, NoNames, NodeKey, PrimitiveAsk, PrimitiveShape, RoleRecipe,
    RoleSources, Work,
};
use qymcad_math::{Length, Placement, Point2, Point3, Unit3, Vec3, tol};
use qymcad_occt::OcctFactory;
use qymcad_ops::{BodyDrawn, HoleEnd, HolesAsk, HolesFound, LeftOut, holes_along};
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
        self.session.drawn(&blobs.blobs[0].shape).expect("drawn")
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
            .find(|hole| Point2 { x: hole.top.x, y: hole.top.y }.distance(one.at) <= tol::HELD.mm)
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

/// The plate with one hole of radius 3 at (30, 20) made by `cuts`, each a primitive and where its base stands.
fn plate_cut(cuts: &[Cut]) -> Drawn {
    let mut kernel = Kernel::new();
    let size = BlockSize { x: Length::mm(PLATE.x), y: Length::mm(PLATE.y), z: Length::mm(PLATE.z) };
    kernel.land(PrimitiveShape::Block { size }, Point3::ORIGIN, Combine::NewBody);
    for cut in cuts {
        kernel.land(cut.shape, Point3 { x: 30.0, y: 20.0, z: cut.base }, Combine::Cut);
    }
    kernel.drawn()
}

/// A primitive cut out of the plate, its base at the height `base` over (30, 20).
#[derive(Clone, Copy, Debug)]
struct Cut {
    shape: PrimitiveShape,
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
            Cut { shape: rod(Rod { radius: 3.0, height: 30.0 }), base: -10.0 },
            Cut { shape: cone, base: 9.0 },
        ]),
        down,
    );
    assert_eq!(sunk.holes.len(), 1, "{sunk:?}");
    assert!((sunk.holes[0].top.z - 9.0).abs() <= tol::HELD.mm, "the mouth of the hole under the countersink");
    assert_eq!(sunk.holes[0].end, HoleEnd::Through);
    // a counterbore of radius 5, 3 deep, over a hole of radius 3 right through: two holes
    let bored = found(
        &plate_cut(&[
            Cut { shape: rod(Rod { radius: 3.0, height: 30.0 }), base: -10.0 },
            Cut { shape: rod(Rod { radius: 5.0, height: 10.0 }), base: 7.0 },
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
    // a blind hole whose floor is a ball: no end a drill leaves
    let ball = PrimitiveShape::Sphere { radius: Length::mm(3.0) };
    let balled = found(
        &plate_cut(&[Cut { shape: rod(Rod { radius: 3.0, height: 10.0 }), base: 5.0 }, Cut { shape: ball, base: 5.0 }]),
        down,
    );
    assert!(balled.holes.is_empty(), "{balled:?}");
    assert!(balled.left.iter().any(|left| left.why == LeftOut::UnreadEnd), "{:?}", balled.left);
}
