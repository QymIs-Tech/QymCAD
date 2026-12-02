//! A VOLUME READ IS EXACT, AND COUNTED ONCE: the volume a person reads of a block with an edge rounded is the exact one
//! to a millionth; the volume of a body loaded fresh from its bytes asked a second time is the same to the bit and
//! answered from what the session knows, at most a tenth of the first ask; a cut near a touch is judged on exact
//! volumes by the one rule, a real cut of 3 mm^3 out of four million taken, a sliver of 0.1 out of a tool of 300 not.

use std::time::{Duration, Instant};

use qymcad_curve2::thread::{ThreadSide, ThreadStandard};
use qymcad_kernel_port::{
    BodyKey, Combine, EdgeChoice, FilletAsk, FilletRadius, Intent, PieceCount, RefusalReason, ToolVolume, Volume,
    VolumeChange, VolumeReading, Work, judge_intent,
};
use qymcad_math::{Length, Point3, Unit3, Vec3};

use crate::contract::fixture::{Ask, Kernel, Lands};
use crate::contract::kit::{Along, Rod, Size, bare, cut, rod, spec, thread_ask};

#[test]
fn the_volume_read_of_a_rounded_block_is_exact() {
    // 40 x 30 x 10 with its long top front edge rounded R3: 12000 less the corner square and its quarter disc along 40
    let mut k = Kernel::new();
    let block =
        crate::contract::fixture::block_at(Vec3 { x: 40.0, y: 30.0, z: 10.0 }, Point3::ORIGIN, Combine::NewBody);
    k.apply(Ask::new_body(1, block)).expect("the block");
    let edge = k.edge(1, Point3 { x: 20.0, y: 0.0, z: 10.0 });
    let round = Work::Fillet(FilletAsk {
        spans: Vec::new(),
        partial: qymcad_kernel_port::FilletPartial::Whole,
        overflow: qymcad_kernel_port::BlendOverflow::KeepEdge,
        edges: EdgeChoice::Named { edges: vec![edge] },
        radius: FilletRadius::Constant { radius: Length::mm(3.0) },
        chain: qymcad_kernel_port::ChainReach::Tangent,
        corner: qymcad_kernel_port::FilletCorner::Ball,
        section: qymcad_kernel_port::FilletSection::Circular,
        turned: Vec::new(),
    });
    k.apply(Ask::on(Lands { body: 2, from: 1 }, round, Intent::ChangesFaces)).expect("R3 on a block 10 high");
    let want = 12_000.0 - (9.0 - std::f64::consts::PI * 9.0 / 4.0) * 40.0;
    let got = k.volume(2);
    assert!((got - want).abs() < 1e-6 * want, "the volume read is {got}, not the exact {want}");
}

#[test]
fn a_volume_asked_again_is_the_same_and_answered_from_what_is_known() {
    // a shaft M30 x 3.5 threaded 30 (helical faces, the dearest volume to integrate) saved to bytes and loaded into a
    // session of its own, as a trial reads it: nothing known of it yet
    let thread = spec(ThreadStandard::MetricIso, Size { nominal: 30.0, pitch: 3.5, fit: 0.0 }, ThreadSide::External);
    let mut k = Kernel::new();
    rod(&mut k, 1, Rod { radius: 15.0, height: 40.0 });
    let along = Along { from: Point3::ORIGIN, direction: Unit3::Z, radius: 15.0, run: bare(30.0) };
    cut(&mut k, Lands { body: 2, from: 1 }, thread_ask(&thread, along)).expect("the threaded shaft");
    let bytes = k.session().save_bodies(&[BodyKey::from_bits(2)]).expect("the shaft saved");
    let mut fresh = Kernel::new();
    fresh.session().load_bodies(&bytes).expect("the shaft loaded");
    let timed = |k: &Kernel| {
        let started = Instant::now();
        let volume = k.volume(2);
        Timed { volume, took: started.elapsed() }
    };
    let first = timed(&fresh);
    let second = timed(&fresh);
    assert_eq!(first.volume.to_bits(), second.volume.to_bits(), "asked again: {first:?} then {second:?}");
    assert!(second.took * 10 <= first.took, "the volume was counted again: {first:?} then {second:?}");
}

/// A volume and how long its ask took.
#[derive(Debug)]
struct Timed {
    volume: f64,
    took: Duration,
}

/// The exact volumes of a cut, mm^3: the body before, after, and the tool it brought.
struct CutVolumes {
    before: f64,
    after: f64,
    tool: f64,
}

/// One case of the released rule and what the one rule answers on exact volumes.
struct Row {
    case: &'static str,
    volumes: CutVolumes,
    want: Result<(), RefusalReason>,
}

#[test]
fn a_cut_near_a_touch_is_judged_on_exact_volumes() {
    let nothing = |volumes: &CutVolumes| {
        Err(RefusalReason::NothingRemoved { before: Volume::mm3(volumes.before), after: Volume::mm3(volumes.after) })
    };
    let rows = [
        Row {
            case: "a cut of 100 by a tool of 300",
            volumes: CutVolumes { before: 1000.0, after: 900.0, tool: 300.0 },
            want: Ok(()),
        },
        Row {
            case: "a cut of 50 by a tool of 300",
            volumes: CutVolumes { before: 1000.0, after: 950.0, tool: 300.0 },
            want: Ok(()),
        },
        Row {
            case: "a touch of 0.1 by a tool of 300",
            volumes: CutVolumes { before: 1000.0, after: 999.9, tool: 300.0 },
            want: nothing(&CutVolumes { before: 1000.0, after: 999.9, tool: 300.0 }),
        },
        Row {
            case: "a tool of 8 taking 3 out of four million",
            volumes: CutVolumes { before: 4.0e6, after: 4.0e6 - 3.0, tool: 8.0 },
            want: Ok(()),
        },
        // the released rule let a body of no volume pass: a sheet has nothing to refuse
        Row {
            case: "a sheet cut by a tool of 300",
            volumes: CutVolumes { before: 0.0, after: 0.0, tool: 300.0 },
            want: Ok(()),
        },
    ];
    let mut faults = Vec::new();
    for row in rows {
        let v = &row.volumes;
        let before = VolumeReading {
            volume: Volume::mm3(v.before),
            pieces: PieceCount::ONE,
            tool: ToolVolume::Of(Volume::mm3(v.tool)),
        };
        let after = VolumeReading { volume: Volume::mm3(v.after), pieces: PieceCount::ONE, tool: ToolVolume::NoTool };
        let got = judge_intent(Intent::RemovesVolumeInside, VolumeChange { before, after });
        if got != row.want {
            faults.push(format!("{}: {got:?}, want {:?}", row.case, row.want));
        }
    }
    assert!(faults.is_empty(), "{}", faults.join("\n"));
}
