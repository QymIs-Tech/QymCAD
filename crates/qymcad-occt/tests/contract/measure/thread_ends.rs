//! HOW A THREAD BEGINS, ENDS AND RUNS: a lead-in at an open end countersinks the mouth and a run-out at a blind end
//! cuts a relief ring to the depth of the thread, each taking more than a bare thread; the relief is an even ring and
//! the thread is at full depth before it; a through nut is countersunk at both mouths and full in the middle; the
//! direction of the axis changes nothing; the first turn takes what every other does; 100 long takes twice what 50
//! does; a thread into a shoulder, 30 to 200 turns, and an auger with or without a fade build sound, the flight flush
//! with the ends of the shaft and fading where asked; a thread is a mesh of reasonable size; degenerate sizes are
//! refused by name.

use std::time::{Duration, Instant};

use qymcad_curve2::thread::{AugerSpec, CustomProfile, ThreadSide, ThreadSpec, ThreadStandard};
use qymcad_curve2::wire::encode_curves;
use qymcad_kernel_port::{
    Answer, BodyKey, BoxReading, Combine, HelixKind, Intent, Question, RefusalReason, SizeName, Validity, Work,
};
use qymcad_math::{Angle, Box3, Length, Point3, Unit3};

use crate::contract::fixture::rod_at;
use crate::contract::fixture::{Ask, Kernel, Lands};
use crate::contract::kit::{
    Along, Eased, Rod, Size, Sleeve, Slice, bare, cut, eased, export_mesh, hand_of, reach, rod, section_reach, sleeve,
    spec, thread_ask,
};

/// The stock.
const STOCK: u64 = 1;
/// The threaded body.
const CUT: u64 = 2;

/// The external spec of `standard` at `size`.
fn outside(standard: ThreadStandard, size: Size) -> ThreadSpec {
    spec(standard, size, ThreadSide::External)
}

/// A shaft of a radius and height threaded from z = 0 up.
#[derive(Clone, Copy)]
struct Shaft {
    radius: f64,
    height: f64,
}

/// What `spec` run by `run` up `shaft` from its lower face takes out of it, or why it was refused.
fn taken_up(spec: &ThreadSpec, shaft: Shaft, run: Eased) -> Result<f64, String> {
    let mut k = Kernel::new();
    rod(&mut k, STOCK, Rod { radius: shaft.radius, height: shaft.height });
    let before = k.volume(STOCK);
    let along = Along { from: Point3::ORIGIN, direction: Unit3::Z, radius: shaft.radius, run: eased(run) };
    cut(&mut k, Lands { body: CUT, from: STOCK }, thread_ask(spec, along))?;
    if let Answer::Validity(Validity::Broken) = k.ask(&Question::Validity { body: BodyKey::from_bits(CUT) }) {
        return Err(String::from("the body is not sound"));
    }
    Ok(before - k.volume(CUT))
}

/// One shaft whose thread is cut bare, with a lead-in at its open start, and with a run-out at its blind end.
struct EndsRow {
    name: &'static str,
    spec: ThreadSpec,
    shaft: Shaft,
    length: f64,
    ease: f64,
}

#[test]
fn a_lead_in_countersinks_the_mouth_and_a_run_out_cuts_a_relief() {
    // the lead-in both cuts the crests with a cone and is the turn's own length, so its share stays small (2 %); the
    // relief is a whole ring of the thread's depth (5 %)
    let rows = [
        EndsRow {
            name: "M30 x 3.5 on R15 x 50, 40 long, 5",
            spec: outside(ThreadStandard::MetricIso, Size { nominal: 30.0, pitch: 3.5, fit: 0.0 }),
            shaft: Shaft { radius: 15.0, height: 50.0 },
            length: 40.0,
            ease: 5.0,
        },
        EndsRow {
            name: "M12 x 1.75 on R6 x 30, 24 long, 3",
            spec: outside(ThreadStandard::MetricIso, Size { nominal: 12.0, pitch: 1.75, fit: 0.0 }),
            shaft: Shaft { radius: 6.0, height: 30.0 },
            length: 24.0,
            ease: 3.0,
        },
    ];
    let mut faults = Vec::new();
    for row in rows {
        let ease = |lead_in: f64, lead_out: f64| Eased { length: row.length, lead_in, lead_out };
        let plain = taken_up(&row.spec, row.shaft, ease(0.0, 0.0));
        let entry = taken_up(&row.spec, row.shaft, ease(row.ease, 0.0));
        let relief = taken_up(&row.spec, row.shaft, ease(0.0, row.ease));
        match (&plain, &entry, &relief) {
            (Ok(plain), Ok(entry), Ok(relief)) => {
                if *entry <= plain * 1.02 {
                    faults.push(format!("{}: the lead-in took {entry:.1} mm^3, the bare thread {plain:.1}", row.name));
                }
                if *relief <= plain * 1.05 {
                    faults.push(format!("{}: the run-out took {relief:.1} mm^3, the bare thread {plain:.1}", row.name));
                }
            }
            _ => faults.push(format!("{}: bare {plain:?}, lead-in {entry:?}, run-out {relief:?}", row.name)),
        }
    }
    assert!(faults.is_empty(), "{}", faults.join("\n"));
}

#[test]
fn a_blind_end_gets_an_even_relief_ring_to_the_depth_of_the_thread() {
    // M30 x 3.5 up a shaft of R15 x 40, 20 long with a run-out of 7: the thread at full depth 1 before the ring, the
    // ring an even radius within 0.15 reaching 0.8 of the depth, the body less than the blank and more than 0.6 of it
    let spec = outside(ThreadStandard::MetricIso, Size { nominal: 30.0, pitch: 3.5, fit: 0.0 });
    let depth = spec.geometry().depth.mm;
    let radius = 15.0;
    let length = 20.0;
    let run_out = 7.0;
    let mut k = Kernel::new();
    rod(&mut k, STOCK, Rod { radius, height: 40.0 });
    let blank = k.volume(STOCK);
    let along = Along {
        from: Point3::ORIGIN,
        direction: Unit3::Z,
        radius,
        run: eased(Eased { length, lead_in: 0.0, lead_out: run_out }),
    };
    cut(&mut k, Lands { body: CUT, from: STOCK }, thread_ask(&spec, along)).expect("the thread with a run-out");
    let fine = export_mesh(&k, CUT, 0.02);
    let before = reach(&fine, Slice { at: length - run_out - 1.0, half: 0.35 }).expect("vertices before the ring");
    let ring = section_reach(&fine, length - 0.5 * run_out).expect("a section across the ring");
    let mut faults = Vec::new();
    if radius - before.least <= 0.8 * depth {
        faults.push(format!("before the ring the thread is {:.3} deep of {depth:.3}", radius - before.least));
    }
    if ring.most - ring.least >= 0.15 {
        faults.push(format!("the ring runs {:.3}..{:.3}: no even ring", ring.least, ring.most));
    }
    if radius - ring.most <= 0.8 * depth {
        faults.push(format!("the ring is {:.3} deep of {depth:.3}", radius - ring.most));
    }
    let got = k.volume(CUT);
    let drawn = fine.mesh().volume();
    if !(got < blank && got > 0.6 * blank && drawn < blank && drawn > 0.6 * blank) {
        faults.push(format!("the blank {blank:.1} mm^3 threaded is {got:.1}, its mesh {drawn:.1}"));
    }
    assert!(faults.is_empty(), "{}", faults.join("\n"));
}

#[test]
fn a_through_nut_is_countersunk_at_both_mouths_and_full_in_the_middle() {
    // an internal Rd 20 x 5 with a fit of 0.2 through a sleeve of R20 x 20 bored to its stock: bare, each mouth is the
    // bore within 0.2; with a lead-in and a run-out of 2, each mouth opens to the root diameter within 0.3 and the
    // middle stays the bore within 0.2. Measured at the face in a band of 0.06, a cone narrowing 1.25 a millimetre.
    let nut = ThreadSpec {
        side: ThreadSide::Internal,
        ..outside(ThreadStandard::RoundRd, Size { nominal: 20.0, pitch: 5.0, fit: 0.2 })
    };
    let geom = nut.geometry();
    let bore = 0.5 * geom.stock.mm;
    let height = 20.0;
    let mouth = |k: &Kernel, z: f64| {
        let fine = export_mesh(k, CUT, 0.02);
        reach(&fine, Slice { at: z, half: 0.06 }).map_or(f64::NAN, |r| 2.0 * r.least)
    };
    let build = |ease: f64| {
        let mut k = Kernel::new();
        sleeve(&mut k, STOCK, Sleeve { bore, outer: 20.0, height });
        let along = Along {
            from: Point3::ORIGIN,
            direction: Unit3::Z,
            radius: bore,
            run: eased(Eased { length: height, lead_in: ease, lead_out: ease }),
        };
        cut(&mut k, Lands { body: CUT, from: STOCK }, thread_ask(&nut, along)).expect("the through nut");
        k
    };
    let plain = build(0.0);
    let both = build(2.0);
    let stock = geom.stock.mm;
    let root = stock + 2.0 * geom.depth.mm;
    let mut faults = Vec::new();
    for z in [0.0, height] {
        let bare_mouth = mouth(&plain, z);
        if (bare_mouth - stock).abs() >= 0.2 {
            faults.push(format!("bare, the mouth at z {z} is {bare_mouth:.2} across, the bore {stock:.2}"));
        }
        let eased_mouth = mouth(&both, z);
        if eased_mouth <= root - 0.3 {
            faults.push(format!("eased, the mouth at z {z} is {eased_mouth:.2} across, not countersunk to {root:.2}"));
        }
    }
    let middle = mouth(&both, 0.5 * height);
    if (middle - stock).abs() >= 0.2 {
        faults.push(format!("eased, the middle is {middle:.2} across, the bore {stock:.2}"));
    }
    assert!(faults.is_empty(), "{}", faults.join("\n"));
}

#[test]
fn a_thread_takes_as_much_with_its_axis_either_way() {
    // Rd 30 x 5 with a fit of 0.2, 100 long on a shaft of R15 x 200, from its lower face up and from its upper face
    // down, bare and with a lead-in and a run-out of 1.5: both cut over 1000 mm^3 and within 1 per cent of each other
    let spec = outside(ThreadStandard::RoundRd, Size { nominal: 30.0, pitch: 5.0, fit: 0.2 });
    let mut faults = Vec::new();
    for ease in [0.0, 1.5] {
        let run = Eased { length: 100.0, lead_in: ease, lead_out: ease };
        let way = |from: Point3, direction: Unit3| -> Result<f64, String> {
            let mut k = Kernel::new();
            rod(&mut k, STOCK, Rod { radius: 15.0, height: 200.0 });
            let before = k.volume(STOCK);
            let along = Along { from, direction, radius: 15.0, run: eased(run) };
            cut(&mut k, Lands { body: CUT, from: STOCK }, thread_ask(&spec, along))?;
            Ok(before - k.volume(CUT))
        };
        let up = way(Point3::ORIGIN, Unit3::Z);
        let down = way(Point3 { x: 0.0, y: 0.0, z: 200.0 }, Unit3::Z.reversed());
        let fine = matches!((&up, &down), (Ok(u), Ok(d)) if *u > 1000.0 && *d > 1000.0 && (*u - *d).abs() < 0.01 * *u);
        if !fine {
            faults.push(format!("eased {ease}: up {up:?}, down {down:?}"));
        }
    }
    assert!(faults.is_empty(), "{}", faults.join("\n"));
}

#[test]
fn the_first_turn_takes_what_every_other_does() {
    // one, two and three turns up a shaft of 60 from its lower face: the first turn within 6 per cent of a settled
    // one (three less two), the second too
    let sizes = [
        outside(ThreadStandard::MetricIso, Size { nominal: 30.0, pitch: 3.5, fit: 0.2 }),
        outside(ThreadStandard::RoundRd, Size { nominal: 30.0, pitch: 5.0, fit: 0.2 }),
        outside(ThreadStandard::TrapezoidalTr, Size { nominal: 30.0, pitch: 5.0, fit: 0.2 }),
    ];
    let mut faults = Vec::new();
    for spec in sizes {
        let geom = spec.geometry();
        let shaft = Shaft { radius: 0.5 * geom.stock.mm, height: 60.0 };
        let turns = |n: f64| taken_up(&spec, shaft, Eased { length: geom.lead.mm * n, lead_in: 0.0, lead_out: 0.0 });
        let one = turns(1.0);
        let two = turns(2.0);
        let three = turns(3.0);
        let told = format!("{:?} x {}", spec.standard, geom.pitch.mm);
        if let (Ok(one), Ok(two), Ok(three)) = (&one, &two, &three) {
            let steady = three - two;
            if (one - steady).abs() >= 0.06 * steady || (two - one - steady).abs() >= 0.06 * steady {
                faults.push(format!("{told}: turns take {one:.1}, {:.1}, {steady:.1} mm^3", two - one));
            }
        } else {
            faults.push(format!("{told}: one {one:?}, two {two:?}, three {three:?}"));
        }
    }
    assert!(faults.is_empty(), "{}", faults.join("\n"));
}

/// The internal ACME M30 x 5 with a fit of 0.2 of the reported sleeve: R30 bored to R15, 110 high, the thread from
/// z = 5 up, and what it took out and how long it took.
#[derive(Debug)]
struct Sleeved {
    taken: f64,
    took: Duration,
}

/// The thread of the reported sleeve run by `run`.
fn in_the_sleeve(run: Eased) -> Result<Sleeved, String> {
    let acme = ThreadSpec {
        side: ThreadSide::Internal,
        ..outside(ThreadStandard::Acme, Size { nominal: 30.0, pitch: 5.0, fit: 0.2 })
    };
    let mut k = Kernel::new();
    sleeve(&mut k, STOCK, Sleeve { bore: 15.0, outer: 30.0, height: 110.0 });
    let before = k.volume(STOCK);
    let along = Along { from: Point3 { x: 0.0, y: 0.0, z: 5.0 }, direction: Unit3::Z, radius: 15.0, run: eased(run) };
    let started = Instant::now();
    cut(&mut k, Lands { body: CUT, from: STOCK }, thread_ask(&acme, along))?;
    let took = started.elapsed();
    if let Answer::Validity(Validity::Broken) = k.ask(&Question::Validity { body: BodyKey::from_bits(CUT) }) {
        return Err(String::from("the body is not sound"));
    }
    Ok(Sleeved { taken: before - k.volume(CUT), took })
}

#[test]
fn a_long_internal_thread_is_uniform_cuts_the_wall_and_is_not_glacial() {
    let mut faults = Vec::new();
    let half = in_the_sleeve(Eased { length: 50.0, lead_in: 0.0, lead_out: 0.0 });
    let full = in_the_sleeve(Eased { length: 100.0, lead_in: 0.0, lead_out: 0.0 });
    match (&half, &full) {
        (Ok(half), Ok(full)) if (full.taken / half.taken - 2.0).abs() < 0.05 => {}
        _ => faults.push(format!("50 long {half:?}, 100 long {full:?}: turns lost or doubled")),
    }
    // twenty turns eased at both ends: into the wall, between 0.2 and 1.2 of the ring of the thread's depth, under
    // 40 s in the tier of time of a release build (it took 160 s and failed before its tools stopped overlapping)
    let depth = ThreadSpec {
        side: ThreadSide::Internal,
        ..outside(ThreadStandard::Acme, Size { nominal: 30.0, pitch: 5.0, fit: 0.2 })
    }
    .geometry()
    .depth
    .mm;
    let ring = std::f64::consts::PI * ((15.0 + depth).powi(2) - 15.0_f64.powi(2)) * 100.0;
    match in_the_sleeve(Eased { length: 100.0, lead_in: 1.5, lead_out: 1.5 }) {
        Ok(eased)
            if eased.taken > 0.2 * ring
                && eased.taken < 1.2 * ring
                && (!qymcad_math::work::measures_time() || eased.took < Duration::from_secs(40)) => {}
        other => faults.push(format!("100 long eased 1.5: {other:?} against a ring of {ring:.1} mm^3")),
    }
    assert!(faults.is_empty(), "{}", faults.join("\n"));
}

/// A long fine thread: its size and its length.
#[derive(Clone, Copy, Debug)]
struct Long {
    size: Size,
    length: f64,
}

#[test]
fn long_threads_and_a_thread_into_a_shoulder_build_sound() {
    let mut faults = Vec::new();
    // 30 and 50 turns at a pitch of 1, 0.6 deep at 60 deg on R5, bare and eased 1.5: a spine of one edge tore past 30
    let custom = CustomProfile { depth: Some(Length::mm(0.6)), angle: Angle::degrees(60.0) };
    let own = ThreadSpec { custom, ..outside(ThreadStandard::Custom, Size { nominal: 10.0, pitch: 1.0, fit: 0.0 }) };
    for run in [
        Eased { length: 30.0, lead_in: 0.0, lead_out: 0.0 },
        Eased { length: 50.0, lead_in: 0.0, lead_out: 0.0 },
        Eased { length: 30.0, lead_in: 1.5, lead_out: 1.5 },
    ] {
        match taken_up(&own, Shaft { radius: 5.0, height: run.length + 4.0 }, run) {
            Ok(taken) if taken > 0.0 => {}
            other => faults.push(format!("{run:?} at a pitch of 1: {other:?}")),
        }
    }
    // M6 x 1 over 70 and 200, M10 x 1.5 over 150, eased 2 at each end: a single-edge spine was refused from about 60
    // turns
    for long in [
        Long { size: Size { nominal: 6.0, pitch: 1.0, fit: 0.0 }, length: 70.0 },
        Long { size: Size { nominal: 10.0, pitch: 1.5, fit: 0.0 }, length: 150.0 },
        Long { size: Size { nominal: 6.0, pitch: 1.0, fit: 0.0 }, length: 200.0 },
    ] {
        let iso = outside(ThreadStandard::MetricIso, long.size);
        let shaft = Shaft { radius: 0.5 * long.size.nominal, height: long.length + 10.0 };
        match taken_up(&iso, shaft, Eased { length: long.length, lead_in: 2.0, lead_out: 2.0 }) {
            Ok(taken) if taken > 0.0 => {}
            other => faults.push(format!("{long:?}: {other:?}")),
        }
    }
    // a shaft of R15 x 40 standing through a flange of R20 x 10, threaded 30 down from its top at a pitch of 3, 1.8
    // deep, eased 3: the shoulder used to come out broken
    let mut k = Kernel::new();
    rod(&mut k, 10, Rod { radius: 20.0, height: 10.0 });
    k.apply(Ask::on(
        Lands { body: STOCK, from: 10 },
        rod_at(Rod { radius: 15.0, height: 40.0 }, Point3::ORIGIN, Combine::Add),
        Intent::AddsVolume,
    ))
    .expect("the shaft through its flange");
    let before = k.volume(STOCK);
    let own = ThreadSpec {
        custom: CustomProfile { depth: Some(Length::mm(1.8)), angle: Angle::degrees(60.0) },
        ..outside(ThreadStandard::Custom, Size { nominal: 30.0, pitch: 3.0, fit: 0.0 })
    };
    let along = Along {
        from: Point3 { x: 0.0, y: 0.0, z: 40.0 },
        direction: Unit3::Z.reversed(),
        radius: 15.0,
        run: eased(Eased { length: 30.0, lead_in: 3.0, lead_out: 3.0 }),
    };
    match cut(&mut k, Lands { body: CUT, from: STOCK }, thread_ask(&own, along)) {
        Ok(()) => {
            let after = k.volume(CUT);
            let solids = k.ask(&Question::SolidCount { body: BodyKey::from_bits(CUT) });
            if !(after > 0.0 && after < before && matches!(solids, Answer::SolidCount(1))) {
                faults.push(format!("into the shoulder: {before:.1} -> {after:.1} mm^3, {solids:?}"));
            }
        }
        Err(why) => faults.push(format!("into the shoulder: {why}")),
    }
    assert!(faults.is_empty(), "{}", faults.join("\n"));
}

#[test]
fn a_thread_is_a_mesh_of_reasonable_size() {
    // 30 long at 30 x 3.5 from z = 5 on a shaft of its stock, 40 high: over 500 and under 60 000 triangles. A crest
    // arc walked the wrong way (312 deg for 48) once gave one face 113 000 and the thread 437 000.
    let mut faults = Vec::new();
    for standard in
        [ThreadStandard::MetricIso, ThreadStandard::TrapezoidalTr, ThreadStandard::Acme, ThreadStandard::RoundRd]
    {
        let spec = outside(standard, Size { nominal: 30.0, pitch: 3.5, fit: 0.0 });
        let radius = 0.5 * spec.geometry().stock.mm;
        let mut k = Kernel::new();
        rod(&mut k, STOCK, Rod { radius, height: 40.0 });
        let along = Along { from: Point3 { x: 0.0, y: 0.0, z: 5.0 }, direction: Unit3::Z, radius, run: bare(30.0) };
        let work = Work::Helical(thread_ask(&spec, along));
        match k.apply(Ask::on(Lands { body: CUT, from: STOCK }, work, Intent::RemovesVolumeInside)) {
            Ok(landed) => {
                let triangles = landed.built.mesh().triangles().len();
                if !(500..60_000).contains(&triangles) {
                    faults.push(format!("{standard:?}: {triangles} triangles"));
                }
            }
            Err(refusal) => faults.push(format!("{standard:?}: refused {:?}", refusal.reason)),
        }
    }
    assert!(faults.is_empty(), "{}", faults.join("\n"));
}

#[test]
fn an_auger_flight_is_flush_with_the_shaft_and_fades_where_asked() {
    // a flight 5 thick from R10 to R12.5 at a pitch of 10, its edges rounded R2, 190 long down a shaft of 200 from its
    // top: within the shaft's ends by 0.05 bare and faded 10 at each end; faded, full height in the middle within 0.2
    // and under 0.3 of it a millimetre from each end of the flight
    let auger = AugerSpec {
        shaft: Length::mm(20.0),
        outer: Length::mm(25.0),
        pitch: Length::mm(10.0),
        thickness: Length::mm(5.0),
        edge_radius: Length::mm(2.0),
        ..AugerSpec::default()
    };
    let shaft = 10.0;
    let height = 200.0;
    let length = 190.0;
    let mut faults = Vec::new();
    for fade in [0.0, 10.0] {
        let mut k = Kernel::new();
        rod(&mut k, STOCK, Rod { radius: shaft, height });
        let ask = qymcad_kernel_port::HelicalAsk {
            axis: qymcad_math::AxisLine {
                origin: Point3 { x: 0.0, y: 0.0, z: height },
                direction: Unit3::Z.reversed(),
            },
            radius: Length::mm(shaft),
            profile: encode_curves(&auger.flight_profile()),
            pitch: qymcad_kernel_port::HelixPitch { lead: auger.lead(), starts: 1, hand: hand_of(auger.hand) },
            run: eased(Eased { length, lead_in: fade, lead_out: fade }),
            kind: HelixKind::Rib,
            crest_relief: Length::mm(0.0),
        };
        if let Err(refusal) = k.apply(Ask::on(Lands { body: CUT, from: STOCK }, Work::Helical(ask), Intent::AddsVolume))
        {
            faults.push(format!("faded {fade}: refused {:?}", refusal.reason));
            continue;
        }
        match k.ask(&Question::Bounds { body: BodyKey::from_bits(CUT), reading: BoxReading::Exact }) {
            Answer::Bounds(Box3::Spanned(span)) if span.min.z >= -0.05 && span.max.z <= height + 0.05 => {}
            other @ (Answer::Clashes(_)
            | Answer::FaceAxis(_)
            | Answer::Edges(_)
            | Answer::FaceEdges(_)
            | Answer::BlendChain(_)
            | Answer::EdgeCurvature(_)
            | Answer::BlendRibbon(_)
            | Answer::ChamferLegs(_)
            | Answer::Validity(_)
            | Answer::Volume(_)
            | Answer::Solids(_)
            | Answer::SolidCount(_)
            | Answer::Tolerance(_)
            | Answer::Faces(_)
            | Answer::Kind(_)
            | Answer::Topology(_)
            | Answer::Bounds(_)
            | Answer::BlendKept
            | Answer::Marks(_)
            | Answer::ExportMesh(_)) => {
                faults.push(format!("faded {fade}: the flight stands past the shaft's ends: {other:?}"));
            }
        }
        if fade > 0.0 {
            let fine = export_mesh(&k, CUT, 0.1);
            let rise = |z: f64| reach(&fine, Slice { at: z, half: 1.0 }).map_or(f64::NAN, |r| r.most - shaft);
            let full = auger.flight_height().mm;
            let start = rise(height - 1.0);
            let middle = rise(0.5 * height);
            let end = rise(height - length + 1.0);
            if (middle - full).abs() >= 0.2 || start >= 0.3 * middle || end >= 0.3 * middle {
                faults.push(format!("faded: {start:.2} at the start, {middle:.2} in the middle, {end:.2} at the end"));
            }
        }
    }
    assert!(faults.is_empty(), "{}", faults.join("\n"));
}

/// A degenerate ask and the refusal it gets.
struct Degenerate {
    name: &'static str,
    ask: qymcad_kernel_port::HelicalAsk,
    want: Option<RefusalReason>,
}

#[test]
fn a_degenerate_helix_is_refused_by_name() {
    // a zero radius, a zero length and a zero lead are refused naming the size; an empty section is refused (no
    // particular reason named by the released check, which only asked for no body)
    let spec = ThreadSpec::default();
    let base = thread_ask(&spec, Along { from: Point3::ORIGIN, direction: Unit3::Z, radius: 5.0, run: bare(10.0) });
    let rows = [
        Degenerate {
            name: "a zero radius",
            ask: qymcad_kernel_port::HelicalAsk { radius: Length::mm(0.0), ..base.clone() },
            want: Some(RefusalReason::NotAboveZero { size: SizeName::SurfaceRadius }),
        },
        Degenerate {
            name: "a zero length",
            ask: qymcad_kernel_port::HelicalAsk { run: bare(0.0), ..base.clone() },
            want: Some(RefusalReason::NotAboveZero { size: SizeName::Length }),
        },
        Degenerate {
            name: "a zero lead",
            ask: {
                let mut ask = base.clone();
                ask.pitch.lead = Length::mm(0.0);
                ask
            },
            want: Some(RefusalReason::NotAboveZero { size: SizeName::Lead }),
        },
        Degenerate {
            name: "an empty section",
            ask: qymcad_kernel_port::HelicalAsk { profile: encode_curves(&[]), ..base.clone() },
            want: None,
        },
    ];
    let mut faults = Vec::new();
    for row in rows {
        let mut k = Kernel::new();
        rod(&mut k, STOCK, Rod { radius: 5.0, height: 20.0 });
        let got =
            k.apply(Ask::on(Lands { body: CUT, from: STOCK }, Work::Helical(row.ask), Intent::RemovesVolumeInside));
        match (got, &row.want) {
            (Err(refusal), Some(want)) if refusal.reason == *want => {}
            (Err(_), None) => {}
            (got, want) => faults.push(format!("{}: {:?}, want a refusal {want:?}", row.name, got.map(|l| l.body))),
        }
    }
    assert!(faults.is_empty(), "{}", faults.join("\n"));
}

/// THE CREST OF A THREAD WITH A RELIEF IS ONE FACE: M30 x 3.5 up a shaft of R15 x 40, 20 long with a run-out of 7 at
/// its blind end - the crest, on the cylinder of radius 15 below the relief ring, comes out as one face, the pieces the
/// groove and the ring left of it merged at the last cut, as a person picking the crest picks one face.
#[test]
fn the_crest_of_a_thread_with_a_relief_is_one_face() {
    let spec = outside(ThreadStandard::MetricIso, Size { nominal: 30.0, pitch: 3.5, fit: 0.0 });
    let radius = 15.0;
    let mut k = Kernel::new();
    rod(&mut k, STOCK, Rod { radius, height: 40.0 });
    let along = Along {
        from: Point3::ORIGIN,
        direction: Unit3::Z,
        radius,
        run: eased(Eased { length: 20.0, lead_in: 0.0, lead_out: 7.0 }),
    };
    cut(&mut k, Lands { body: CUT, from: STOCK }, thread_ask(&spec, along)).expect("the thread with a run-out");
    let crests: Vec<Point3> = k
        .faces(CUT)
        .into_iter()
        .filter(|face| face.kind == qymcad_kernel_port::SurfaceKind::Cylinder)
        .filter(|face| (face.at.x.hypot(face.at.y) - radius).abs() < 1e-3)
        // the plain shaft above the relief ring, z 20 to 40, is a face of its own: the ring parts it from the crest
        .filter(|face| face.at.z < 20.0)
        .map(|face| face.at)
        .collect();
    assert_eq!(crests.len(), 1, "the faces on the crest cylinder stand at {crests:?}");
}
