//! A RESULT IS A SOUND BODY, CHECKED BEFORE IT LANDS, OR IT IS REFUSED: the door lands nothing it has not found sound,
//! a refusal leaves the body it read as it was and lands nothing in its place, a sound result goes through as before,
//! a boolean that gives no body says so before anything lands, a sheet holds no volume, and soundness is asked of a
//! body once.
//!
//! Reported behaviour: pushing a face gave a body that fails the check of the kernel, 160767 mm^3 where 20019 was
//! expected, and the timeline said nothing; the next operation settled on it and everything after fell apart.

use std::time::{Duration, Instant};

use qymcad_curve2::{BSpline, Closure, Curve, Offset, OffsetSide, SplineThrough};
use qymcad_kernel_port::{
    Answer, BodyKey, BodyKind, BooleanAsk, Combine, EdgeChoice, FaceSet, FilletAsk, FilletRadius, Intent, Joining,
    NameId, PushAsk, Question, RefusalReason, ShellAsk, ShellSide, StitchAsk, Validity, Work,
};
use qymcad_math::{Length, Point2, Point3, Vec3};

use crate::contract::fixture::block_at;
use crate::contract::fixture::{Ask, Kernel, Lands, Within, near};
use crate::contract::invariant::Held;
use crate::contract::kit::{landed_nothing, prism, wire};

/// The first body of a row.
const BASE: u64 = 1;
/// The body a step of the setup lands.
const STEP: u64 = 2;
/// The body the operation under check lands.
const OUT: u64 = 3;
/// A tool or a second sheet.
const TOOL: u64 = 4;
/// The shell with its rim rounded.
const ROUNDED: u64 = 5;

/// Whether `body` is a sound shape.
fn sound(k: &Kernel, body: u64) -> bool {
    matches!(k.ask(&Question::Validity { body: BodyKey::from_bits(body) }), Answer::Validity(Validity::Sound))
}

/// A block of 40 x 30 x 20 shelled inward 2, open at the top and the bottom, landed as `STEP`: 5280 mm^3.
fn through_shell(k: &mut Kernel) {
    let size = Vec3 { x: 40.0, y: 30.0, z: 20.0 };
    k.apply(Ask::new_body(BASE, block_at(size, Point3::ORIGIN, Combine::NewBody))).expect("setup: the block");
    let open: Vec<NameId> =
        k.faces(BASE).into_iter().filter(|f| f.normal.get().z.abs() > 0.9).map(|f| f.name).collect();
    let shell = Work::Shell(ShellAsk {
        reach: qymcad_kernel_port::ChainReach::Asked,
        thickness: Length::mm(2.0),
        side: ShellSide::Inward,
        open,
    });
    k.apply(Ask::on(Lands { body: STEP, from: BASE }, shell, Intent::RemovesVolumeInside)).expect("setup: the shell");
}

/// THE DOOR DOES NOT CHOKE A SOUND RESULT: the outer wall x = 40 of the shell pushed out 3 adds 3 x 30 x 20.
#[test]
fn a_sound_push_still_goes_through() {
    let mut k = Kernel::new();
    through_shell(&mut k);
    let wall = k.face(STEP, Vec3 { x: 1.0, y: 0.0, z: 0.0 }, Point3 { x: 40.0, y: 15.0, z: 10.0 });
    let push = Work::PushFace(PushAsk { face: wall, distance: Length::mm(3.0) });
    k.apply(Ask::on(Lands { body: OUT, from: STEP }, push, Intent::AddsVolume)).expect("a sound push lands");
    let volume = k.volume(OUT);
    let want = Within { expected: 7080.0, tolerance: 1.0 };
    assert!(near(volume, want), "{volume:.1} instead of 7080: the wall went the wrong way");
    assert!(sound(&k, OUT), "the pushed shell is not sound");
}

/// A RIM EATEN TO TWO STRIPS IS PUSHED SOUND, OR THE PUSH IS REFUSED AND THE PART IS LEFT ALONE: a rounding R1 of the
/// four long edges of the top rim (outer 40, inner 36) eats the 2 mm wall through, the rim falls into strips, and one
/// strip is pushed up 5. A sound result grows by less than the 3000 mm^3 the inconsistent orientation gave; a refusal
/// leaves the rounded shell byte for byte, sound, and lands nothing.
#[test]
fn a_push_of_a_rim_eaten_to_strips_lands_sound_or_leaves_the_part_alone() {
    let mut k = Kernel::new();
    through_shell(&mut k);
    let long: Vec<NameId> = k
        .edges(STEP)
        .into_iter()
        .filter(|e| {
            let on_top = |p: Point3| (p.z - 20.0).abs() < 1e-6;
            on_top(e.edge.start) && on_top(e.edge.end) && e.edge.start.distance(e.edge.end) > 35.0
        })
        .map(|e| e.edge.name)
        .collect();
    assert!(!long.is_empty(), "setup: the long rim edges");
    let rounding = Work::Fillet(FilletAsk {
        spans: Vec::new(),
        partial: qymcad_kernel_port::FilletPartial::Whole,
        overflow: qymcad_kernel_port::BlendOverflow::KeepEdge,
        edges: EdgeChoice::Named { edges: long },
        radius: FilletRadius::Constant { radius: Length::mm(1.0) },
        chain: qymcad_kernel_port::ChainReach::Tangent,
        corner: qymcad_kernel_port::FilletCorner::Ball,
        section: qymcad_kernel_port::FilletSection::Circular,
        turned: Vec::new(),
    });
    k.apply(Ask::on(Lands { body: ROUNDED, from: STEP }, rounding, Intent::ChangesFaces)).expect("setup: the rounding");
    let before = k.volume(ROUNDED);
    let faces = k.faces(ROUNDED);
    let top = faces.iter().filter(|f| f.normal.get().z > 0.9).map(|f| f.at.z).fold(f64::MIN, f64::max);
    let rim =
        faces.iter().find(|f| f.normal.get().z > 0.9 && (f.at.z - top).abs() < 1e-6).expect("setup: the rim").name;
    let held = Held::read(&mut k, &[ROUNDED]);
    let push = Work::PushFace(PushAsk { face: rim, distance: Length::mm(5.0) });
    let mut faults = Vec::new();
    if let Err(refusal) = k.apply(Ask::on(Lands { body: OUT, from: ROUNDED }, push, Intent::AddsVolume)) {
        faults.extend(held.changed(&mut k));
        faults.extend(landed_nothing(&mut k, OUT));
        if !sound(&k, ROUNDED) {
            faults.push(format!("refused {:?}, and the source is no longer sound", refusal.reason));
        }
        let after = k.volume(ROUNDED);
        if (after - before).abs() > 1e-6 {
            faults.push(format!("refused, and the source went from {before:.3} to {after:.3}"));
        }
    } else {
        faults.extend(held.changed(&mut k));
        if !sound(&k, OUT) {
            faults.push(String::from("the pushed body is not sound"));
        }
        let grown = k.volume(OUT) - before;
        if grown <= 0.0 || grown >= 3000.0 {
            faults.push(format!("the push grew the body by {grown:.1} mm^3"));
        }
    }
    assert!(faults.is_empty(), "{}", faults.join("\n"));
}

/// A SOLID PUSHED TO NOTHING IS REFUSED: the top of a plate 60 x 40 x 12 pushed in by its whole thickness collapses
/// the solid, and nothing lands in its place.
#[test]
fn a_solid_pushed_to_nothing_is_refused_and_lands_nothing() {
    let mut k = Kernel::new();
    let size = Vec3 { x: 60.0, y: 40.0, z: 12.0 };
    k.apply(Ask::new_body(BASE, block_at(size, Point3::ORIGIN, Combine::NewBody))).expect("setup: the plate");
    let top = k.face(BASE, Vec3 { x: 0.0, y: 0.0, z: 1.0 }, Point3 { x: 30.0, y: 20.0, z: 12.0 });
    let held = Held::read(&mut k, &[BASE]);
    let push = Work::PushFace(PushAsk { face: top, distance: Length::mm(-12.0) });
    let landed = k.apply(Ask::on(Lands { body: OUT, from: BASE }, push, Intent::RemovesVolumeInside));
    let mut faults: Vec<String> = Vec::new();
    match landed {
        Ok(_) => faults.push(format!("a collapsed solid landed, {:.6} mm^3", k.volume(OUT))),
        Err(refusal) if matches!(refusal.reason, RefusalReason::KernelFault) => {
            faults.push(format!("refused as a fault of the kernel: {:?}", k.notes()));
        }
        Err(_) => faults.extend(landed_nothing(&mut k, OUT)),
    }
    faults.extend(held.changed(&mut k));
    assert!(faults.is_empty(), "{}", faults.join("\n"));
}

/// What a boolean of the block of 10 with a tool block is to come to.
#[derive(Clone, Copy, Debug)]
enum BooleanWant {
    /// A body of this volume.
    Lands {
        /// The volume, mm^3.
        volume: f64,
    },
    /// Refused: the two share no volume.
    NothingInCommon,
    /// Refused: the cut took nothing out.
    NothingRemoved,
}

/// One boolean of the block of 10 at the origin with a block of 10 at x.
struct BooleanRow {
    /// Where the tool block stands along X.
    x: f64,
    /// How it meets the block.
    joining: Joining,
    /// What the boolean means to do.
    intent: Intent,
    /// What it is to come to.
    want: BooleanWant,
}

/// A BOOLEAN THAT GIVES NO BODY SAYS SO BEFORE ANYTHING LANDS: OCCT answers the common of two blocks that only touch
/// with a valid, empty compound, which landed as a body of nothing.
#[test]
fn touching_bodies_have_nothing_in_common_and_overlapping_ones_do() {
    let rows = [
        BooleanRow {
            x: 10.0,
            joining: Joining::Intersect,
            intent: Intent::KeepsVolumeInside,
            want: BooleanWant::NothingInCommon,
        },
        BooleanRow {
            x: 20.0,
            joining: Joining::Intersect,
            intent: Intent::KeepsVolumeInside,
            want: BooleanWant::NothingInCommon,
        },
        BooleanRow {
            x: 20.0,
            joining: Joining::Cut,
            intent: Intent::RemovesVolumeInside,
            want: BooleanWant::NothingRemoved,
        },
        BooleanRow {
            x: 5.0,
            joining: Joining::Intersect,
            intent: Intent::KeepsVolumeInside,
            want: BooleanWant::Lands { volume: 500.0 },
        },
        BooleanRow {
            x: 5.0,
            joining: Joining::Cut,
            intent: Intent::RemovesVolumeInside,
            want: BooleanWant::Lands { volume: 500.0 },
        },
        BooleanRow {
            x: 10.0,
            joining: Joining::Add,
            intent: Intent::AddsVolume,
            want: BooleanWant::Lands { volume: 2000.0 },
        },
    ];
    let mut faults = Vec::new();
    for row in rows {
        let mut k = Kernel::new();
        k.block(BASE, 10.0, Point3::ORIGIN);
        k.block(TOOL, 10.0, Point3 { x: row.x, y: 0.0, z: 0.0 });
        let work = Work::Boolean(BooleanAsk {
            tool: BodyKey::from_bits(TOOL),
            joining: row.joining,
            carry: qymcad_math::Placement::IDENTITY,
        });
        let got = k.apply(Ask::on(Lands { body: OUT, from: BASE }, work, row.intent)).map(|_| k.volume(OUT));
        let same = match (&got, row.want) {
            (Ok(got), BooleanWant::Lands { volume }) => (got - volume).abs() < 1e-3,
            (Err(r), BooleanWant::NothingInCommon) => matches!(r.reason, RefusalReason::NothingInCommon),
            (Err(r), BooleanWant::NothingRemoved) => matches!(r.reason, RefusalReason::NothingRemoved { .. }),
            (Ok(_) | Err(_), _) => false,
        };
        if !same {
            faults.push(format!("the tool at x = {}, {:?}: {got:?}, want {:?}", row.x, row.joining, row.want));
        }
        if got.is_err() {
            faults.extend(landed_nothing(&mut k, OUT));
        }
    }
    assert!(faults.is_empty(), "{}", faults.join("\n"));
}

/// What a rounding is to come to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Expected {
    /// A sound body.
    Sound,
    /// Refused, nothing landed.
    Refused,
}

/// One rounding of every edge of a body.
struct OversizeRow {
    /// The body, as the name a fault is told under.
    name: &'static str,
    /// The body, landed as `STEP`.
    body: fn(&mut Kernel),
    /// The radius.
    radius: f64,
    /// What it is to come to.
    expected: Expected,
}

/// A tube of 40 x 40 x 40 with walls of 2, open at both ends, landed as `STEP`.
fn thin_wall(k: &mut Kernel) {
    k.block(BASE, 40.0, Point3::ORIGIN);
    let inner = Vec3 { x: 36.0, y: 36.0, z: 40.0 };
    let core = block_at(inner, Point3 { x: 2.0, y: 2.0, z: 0.0 }, Combine::NewBody);
    k.apply(Ask::new_body(TOOL, core)).expect("setup: the core");
    let cut = Work::Boolean(BooleanAsk {
        tool: BodyKey::from_bits(TOOL),
        joining: Joining::Cut,
        carry: qymcad_math::Placement::IDENTITY,
    });
    k.apply(Ask::on(Lands { body: STEP, from: BASE }, cut, Intent::RemovesVolumeInside)).expect("setup: the tube");
}

/// A cube of 20 landed as `STEP`.
fn cube(k: &mut Kernel) {
    k.block(STEP, 20.0, Point3::ORIGIN);
}

/// AN OVERSIZE ROUNDING IS REFUSED, A SMALL ONE LANDS SOUND: R5 on walls of 2 and R15 on a cube of 20 (more than half
/// of it) give self-crossing solids; R0.5 and R3 are sound.
#[test]
fn an_oversize_rounding_is_refused_and_a_small_one_lands_sound() {
    let rows = [
        OversizeRow { name: "the tube of 2 mm walls", body: thin_wall, radius: 0.5, expected: Expected::Sound },
        OversizeRow { name: "the tube of 2 mm walls", body: thin_wall, radius: 5.0, expected: Expected::Refused },
        OversizeRow { name: "the cube of 20", body: cube, radius: 3.0, expected: Expected::Sound },
        OversizeRow { name: "the cube of 20", body: cube, radius: 15.0, expected: Expected::Refused },
    ];
    let mut faults = Vec::new();
    for row in rows {
        let mut k = Kernel::new();
        (row.body)(&mut k);
        let held = Held::read(&mut k, &[STEP]);
        let rounding = Work::Fillet(FilletAsk {
            spans: Vec::new(),
            partial: qymcad_kernel_port::FilletPartial::Whole,
            overflow: qymcad_kernel_port::BlendOverflow::KeepEdge,
            edges: EdgeChoice::Every,
            radius: FilletRadius::Constant { radius: Length::mm(row.radius) },
            chain: qymcad_kernel_port::ChainReach::Tangent,
            corner: qymcad_kernel_port::FilletCorner::Ball,
            section: qymcad_kernel_port::FilletSection::Circular,
            turned: Vec::new(),
        });
        let landed = k.apply(Ask::on(Lands { body: OUT, from: STEP }, rounding, Intent::ChangesFaces));
        let what = format!("{}, R{}", row.name, row.radius);
        match (row.expected, landed) {
            (Expected::Sound, Ok(_)) if sound(&k, OUT) => {}
            (Expected::Sound, Ok(_)) => faults.push(format!("{what}: landed broken")),
            (Expected::Sound, Err(r)) => faults.push(format!("{what}: refused {:?}", r.reason)),
            (Expected::Refused, Ok(_)) => faults.push(format!("{what}: landed, sound: {}", sound(&k, OUT))),
            (Expected::Refused, Err(r)) if matches!(r.reason, RefusalReason::KernelFault) => {
                faults.push(format!("{what}: refused as a fault of the kernel"));
            }
            (Expected::Refused, Err(_)) => {
                faults.extend(landed_nothing(&mut k, OUT).map(|w| format!("{what}: {w}")));
            }
        }
        faults.extend(held.changed(&mut k).map(|w| format!("{what}: {w}")));
    }
    assert!(faults.is_empty(), "{}", faults.join("\n"));
}

/// A SHEET HOLDS NO VOLUME: the top and the front of a block 40 x 30 x 10, copied into sheets and stitched along the
/// edge they share, are a sheet of volume zero. The release weighed it 2000 mm^3, the open shell measured as if closed,
/// and the part with the block counted 14000 instead of 12000.
#[test]
fn two_faces_stitched_along_an_edge_are_a_sheet_of_no_volume() {
    let mut k = Kernel::new();
    let size = Vec3 { x: 40.0, y: 30.0, z: 10.0 };
    k.apply(Ask::new_body(BASE, block_at(size, Point3::ORIGIN, Combine::NewBody))).expect("setup: the block");
    assert!(near(k.volume(BASE), Within { expected: 12000.0, tolerance: 1e-6 }), "setup: the block holds 12000");
    let top = k.face(BASE, Vec3 { x: 0.0, y: 0.0, z: 1.0 }, Point3 { x: 20.0, y: 15.0, z: 10.0 });
    let front = k.face(BASE, Vec3 { x: 0.0, y: -1.0, z: 0.0 }, Point3 { x: 20.0, y: 0.0, z: 5.0 });
    for copied in [Lands { body: STEP, from: BASE }, Lands { body: TOOL, from: BASE }] {
        let face = if copied.body == STEP { top } else { front };
        let copy = Work::CopyFaces(FaceSet { faces: vec![face] });
        k.apply(Ask::on(copied, copy, Intent::ChangesFaces)).expect("setup: a face copied");
    }
    let sheets = vec![BodyKey::from_bits(STEP), BodyKey::from_bits(TOOL)];
    let stitch = Work::Stitch(StitchAsk { sheets, gap: Length::mm(1e-6) });
    k.apply(Ask { intent: Intent::ChangesFaces, ..Ask::new_body(OUT, stitch) }).expect("the two faces stitch");
    let kind = k.ask(&Question::Kind { body: BodyKey::from_bits(OUT) });
    assert!(matches!(kind, Answer::Kind(BodyKind::Sheet)), "two faces stitched are {kind:?}, not a sheet");
    let volume = k.volume(OUT);
    assert!(volume.abs() < 1e-9, "two faces stitched hold {volume} mm^3");
}

/// The nodes of a closed spline: 40 places round a circle of 200, waved by 40 five times and by 10 nine times.
fn wavy_nodes() -> Vec<Point2> {
    (0..40)
        .map(|k| {
            let t = std::f64::consts::TAU * f64::from(k) / 40.0;
            let r = 200.0 + 40.0 * (5.0 * t).sin() + 10.0 * (9.0 * t).cos();
            Point2 { x: r * t.cos(), y: r * t.sin() }
        })
        .collect()
}

/// SOUNDNESS IS ASKED OF A BODY ONCE: the ring between a closed spline of 40 nodes some 500 mm across and its offset 5
/// inside it, pushed 10 up, its top edge along the spline rounded R1, read back from its bytes into another session
/// (nothing known of it), is asked twice whether it is sound; the second answer costs a tenth of the first at most.
/// Measured: a check run three times over on every blend took 100 ms a time on a body of 80 faces.
#[test]
fn a_body_read_back_is_checked_sound_once() {
    let mut k = Kernel::new();
    let spline =
        BSpline::through(&SplineThrough { nodes: wavy_nodes(), handles: Vec::new(), closure: Closure::Closed })
            .expect("setup: the spline");
    let source = Curve::Spline(spline);
    let inside = source
        .offset(Offset { distance: Length::mm(5.0), side: OffsetSide::Left })
        .expect("setup: the offset inside the spline");
    let ring = wire(std::slice::from_ref(&source), &[inside]);
    k.apply(Ask::new_body(BASE, prism(ring, 10.0, Combine::NewBody))).expect("setup: the ring");
    let on_spline = |at: Point3| {
        let flat = Point2 { x: at.x, y: at.y };
        source.nearest(flat).point.distance(flat) < 0.05
    };
    let rim: Vec<NameId> = k
        .edges(BASE)
        .into_iter()
        .filter(|e| e.edge.middle.z > 9.9 && e.junction.is_sharp() && on_spline(e.edge.middle))
        .map(|e| e.edge.name)
        .collect();
    assert!(!rim.is_empty(), "setup: no edge of the top along the spline");
    let rounding = Work::Fillet(FilletAsk {
        spans: Vec::new(),
        partial: qymcad_kernel_port::FilletPartial::Whole,
        overflow: qymcad_kernel_port::BlendOverflow::KeepEdge,
        edges: EdgeChoice::Named { edges: rim },
        radius: FilletRadius::Constant { radius: Length::mm(1.0) },
        chain: qymcad_kernel_port::ChainReach::Tangent,
        corner: qymcad_kernel_port::FilletCorner::Ball,
        section: qymcad_kernel_port::FilletSection::Circular,
        turned: Vec::new(),
    });
    k.apply(Ask::on(Lands { body: OUT, from: BASE }, rounding, Intent::ChangesFaces)).expect("setup: the rounding");
    let blobs = k.session().save_bodies(&[BodyKey::from_bits(OUT)]).expect("setup: the bytes of the rounded ring");
    let mut fresh = k.beside();
    fresh.session().load_bodies(&blobs).expect("setup: the rounded ring read back");
    let timed = |k: &Kernel| {
        let start = Instant::now();
        let is_sound = sound(k, OUT);
        TimedAnswer { sound: is_sound, took: start.elapsed() }
    };
    let first = timed(&fresh);
    let second = timed(&fresh);
    assert!(first.sound && second.sound, "the rounded ring is not a sound solid");
    assert!(
        second.took * 10 <= first.took,
        "the body checked sound was checked again: {:?} the first time, {:?} the second",
        first.took,
        second.took
    );
}

/// An answer of soundness and how long it took.
struct TimedAnswer {
    /// Whether the body is sound.
    sound: bool,
    /// The time of the question.
    took: Duration,
}
