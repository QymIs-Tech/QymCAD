//! A BOLT MADE HERE SCREWS INTO A NUT MADE HERE. A thread is a pair: a bolt and a nut of one designation and one fit,
//! the nut screwed onto the bolt by a turn and the travel that goes with it, share less metal than one turn of the
//! thread holds at every twelfth of a revolution, with a run-out of a pitch at each open end (a lead-in cone) and
//! without, metric and of a section of one's own at 30, 60 and 90 deg; the run-out does not leave a plain cylinder at
//! the major diameter at the end; a nut offered at the mouth starts on the first turn and is refused half a pitch out
//! of step; a round-thread pair of fits 0.4 and 0.2 passes at some phase within 0.5 per cent of the bolt; a blind end
//! into a flange is relieved, not walled. Over the sizes and run-outs the released diagnostics swept - M10 x 1.5 20 long
//! with no run-out and with 1.5, 6 long with 1.5 and 2.5, M6 x 1 12 long with 2, M20 x 2.5 30 long with 2.5 - every
//! pair screws together; turned against its helix a pair binds by more than a turn; the bore of a nut keeps no ridge
//! of metal at either end, and the entry of the bolt, like its far end, is no plain cylinder.
//!
//! The metal two bodies share is the kernel's clash answer for two parts ([`qymcad_kernel_port::Question::Clashes`]),
//! zero below 1e-3 mm^3; "could not measure" is a fault, not "clear".

use std::f64::consts::{PI, TAU};

use qymcad_curve2::thread::{CustomProfile, ThreadSide, ThreadSpec, ThreadStandard};
use qymcad_kernel_port::Combine;
use qymcad_kernel_port::Intent;
use qymcad_math::{Angle, Length, Placement, Point3, Unit3, Vec3};

use crate::contract::fixture::rod_at;
use crate::contract::fixture::{Ask, Kernel, Lands};
use crate::contract::kit::{
    Along, Eased, Pair, Rod, Screw, Size, Sleeve, Stand, cut, eased, rod, screwed, shared, sleeve, spec, thread_ask,
};

/// The blank of the bolt.
const BOLT_BLANK: u64 = 1;
/// The bolt.
const BOLT: u64 = 2;
/// The blank of the nut.
const NUT_BLANK: u64 = 3;
/// The nut.
const NUT: u64 = 4;
/// A plain cylinder a body's metal is measured inside.
const PROBE: u64 = 5;

/// A pair of one designation: the spec of the bolt (the nut is its mating thread), the length of both and the
/// run-out at each end.
#[derive(Clone, Copy)]
struct Designation {
    bolt: ThreadSpec,
    length: f64,
    run_out: f64,
}

/// The bolt of `pair` landed as [`BOLT`]: a shaft of the nominal diameter threaded over its whole length from z = 0,
/// both ends open, each with a run-out of `pair.run_out`.
fn bolt(k: &mut Kernel, pair: Designation) -> Result<(), String> {
    let radius = 0.5 * pair.bolt.nominal.mm;
    rod(k, BOLT_BLANK, Rod { radius, height: pair.length });
    let run = eased(Eased { length: pair.length, lead_in: pair.run_out, lead_out: pair.run_out });
    let along = Along { from: Point3::ORIGIN, direction: Unit3::Z, radius, run };
    cut(k, Lands { body: BOLT, from: BOLT_BLANK }, thread_ask(&pair.bolt, along))
        .map_err(|why| format!("the bolt: {why}"))
}

/// The nut of `pair` landed as [`NUT`]: a sleeve of outer radius the nominal diameter bored to the nut's minor
/// diameter (the tap drill: bored to the major there would be nothing to cut), threaded over its length.
fn nut(k: &mut Kernel, pair: Designation) -> Result<(), String> {
    let nut = pair.bolt.mating();
    let bore = 0.5 * nut.geometry().minor.mm;
    sleeve(k, NUT_BLANK, Sleeve { bore, outer: nut.nominal.mm, height: pair.length });
    let run = eased(Eased { length: pair.length, lead_in: pair.run_out, lead_out: pair.run_out });
    let along = Along { from: Point3::ORIGIN, direction: Unit3::Z, radius: bore, run };
    cut(k, Lands { body: NUT, from: NUT_BLANK }, thread_ask(&nut, along)).map_err(|why| format!("the nut: {why}"))
}

/// THE METAL OF ONE TURN OF THE BAND THE TEETH ENGAGE IN: from the bore of the nut to the crest of the bolt, each
/// taken off by the relief the fit asks ([`qymcad_curve2::ThreadSpec::radial_relief`], the diameter turned and bored by
/// it), over one pitch. A nut that can be screwed against its helix must pass through this much metal; at a fit of 0.2
/// on M10 x 1.5 the band is 0.39 of the depth of 0.92, and a turn of the whole depth (39.4 mm^3) is more than the
/// teeth can meet at all over 20 mm.
fn one_engaged_turn(pair: Designation) -> f64 {
    let nut = pair.bolt.mating();
    let crest = 0.5 * pair.bolt.nominal.mm - pair.bolt.radial_relief().mm;
    let bore = 0.5 * nut.geometry().minor.mm + nut.radial_relief().mm;
    PI * (crest * crest - bore * bore).max(0.0) * pair.bolt.geometry().pitch.mm
}

/// The metal of one turn at the thread's depth: the bar a pair is not a pair past.
fn one_turn(pair: Designation) -> f64 {
    let geom = pair.bolt.geometry();
    let r = 0.5 * pair.bolt.nominal.mm;
    PI * (r * r - (r - geom.depth.mm).powi(2)) * geom.pitch.mm
}

/// The worst metal the nut screwed from `base` shares with the bolt over one revolution in twelfths, and the angle.
struct Bind {
    metal: f64,
    at: f64,
}

/// Which way the nut is turned as it travels.
#[derive(Clone, Copy, Debug)]
enum Turned {
    /// With the helix: the way a nut goes on.
    WithTheHelix,
    /// Against it: a right-hand pair screwed left.
    AgainstIt,
}

/// Where the nut is screwed from and which way it is turned.
#[derive(Clone, Copy)]
struct Screwing {
    base: f64,
    turned: Turned,
}

/// The worst bind of the nut screwed as `screwing` says along the bolt of `pair`.
fn worst_bind(k: &Kernel, pair: Designation, screwing: Screwing) -> Result<Bind, String> {
    let rise = pair.bolt.geometry().lead.mm;
    let lead = match screwing.turned {
        Turned::WithTheHelix => rise,
        Turned::AgainstIt => -rise,
    };
    let base = screwing.base;
    let mut worst = Bind { metal: 0.0, at: 0.0 };
    for step in 0..12 {
        let turn = Angle::radians(TAU * f64::from(step) / 12.0);
        let nut = Stand { body: NUT, place: screwed(Screw { turn, lead, base }) };
        let metal = shared(k, Pair { first: Stand { body: BOLT, place: Placement::IDENTITY }, second: nut })?;
        if metal > worst.metal {
            worst = Bind { metal, at: turn.to_degrees() };
        }
    }
    Ok(worst)
}

/// M10 x 1.5 with a fit of 0.2, 20 long, with a run-out of `run_out`.
fn m10(run_out: f64) -> Designation {
    Designation { bolt: iso(M10), length: 20.0, run_out }
}

/// One pair of the table and what it is told under.
struct PairRow {
    name: String,
    pair: Designation,
}

#[test]
fn a_bolt_and_its_nut_of_one_designation_screw_together() {
    let mut rows = vec![
        named(m10(0.0)),
        named(m10(1.5)),
        named(Designation { bolt: iso(M10), length: 6.0, run_out: 1.5 }),
        named(Designation { bolt: iso(M10), length: 6.0, run_out: 2.5 }),
        named(Designation { bolt: iso(M6), length: 12.0, run_out: 2.0 }),
        named(Designation { bolt: iso(M20), length: 30.0, run_out: 2.5 }),
    ];
    for angle in [30.0, 60.0, 90.0] {
        let custom = CustomProfile { depth: Some(Length::mm(0.6 * 1.5)), angle: Angle::degrees(angle) };
        let own = ThreadSpec { standard: ThreadStandard::Custom, custom, ..m10(1.5).bolt };
        // a groove the pitch cannot hold is refused in words before a build: that is the message's
        if own.profile_overflow().is_none() {
            rows.push(PairRow { name: format!("custom {angle} deg"), pair: Designation { bolt: own, ..m10(1.5) } });
        }
    }
    let mut faults = Vec::new();
    for row in rows {
        let mut k = Kernel::new();
        let built = bolt(&mut k, row.pair).and_then(|()| nut(&mut k, row.pair));
        let screwing = Screwing { base: -0.5 * row.pair.length, turned: Turned::WithTheHelix };
        let bind = built.and_then(|()| worst_bind(&k, row.pair, screwing));
        let bar = one_turn(row.pair);
        match bind {
            Ok(bind) if bind.metal < bar => {}
            Ok(bind) => {
                faults.push(format!(
                    "{}: {:.1} mm^3 shared at {:.0} deg, one turn {bar:.1}",
                    row.name, bind.metal, bind.at
                ));
            }
            Err(why) => faults.push(format!("{}: {why}", row.name)),
        }
    }
    assert!(faults.is_empty(), "{}", faults.join("\n"));
}

#[test]
fn the_run_out_takes_the_crest_down_and_leaves_no_plain_cylinder() {
    // the last 1.5 of the M10 x 1.5 bolt at its far end, z 0..1.5, and at its entry, z 18.5..20, each keeps under 0.9
    // of a plain cylinder of the major diameter
    let pair = m10(1.5);
    let mut k = Kernel::new();
    bolt(&mut k, pair).expect("the bolt");
    rod(&mut k, PROBE, Rod { radius: 5.0, height: 1.5 });
    let solid = PI * 25.0 * 1.5;
    let mut faults = Vec::new();
    for base in [0.0, pair.length - 1.5] {
        let probe = Stand { body: PROBE, place: Placement::shift(Vec3 { x: 0.0, y: 0.0, z: base }) };
        let kept = shared(&k, Pair { first: Stand { body: BOLT, place: Placement::IDENTITY }, second: probe });
        match kept {
            Ok(kept) if kept / solid < 0.9 => {}
            Ok(kept) => faults.push(format!(
                "the run-out from z = {base} left {:.0} % of a plain cylinder: a plug no nut passes",
                100.0 * kept / solid
            )),
            Err(why) => faults.push(format!("from z = {base}: {why}")),
        }
    }
    assert!(faults.is_empty(), "{}", faults.join("\n"));
}

/// The metric bolt of `size`.
fn iso(size: Size) -> ThreadSpec {
    spec(ThreadStandard::MetricIso, size, ThreadSide::External)
}

/// `pair` under its designation, length and run-out.
fn named(pair: Designation) -> PairRow {
    let geom = pair.bolt.geometry();
    PairRow {
        name: format!("M{} x {}, {} long, run-out {}", pair.bolt.nominal.mm, geom.pitch.mm, pair.length, pair.run_out),
        pair,
    }
}

/// M10 x 1.5 with a fit of 0.2.
const M10: Size = Size { nominal: 10.0, pitch: 1.5, fit: 0.2 };
/// M6 x 1 with a fit of 0.2.
const M6: Size = Size { nominal: 6.0, pitch: 1.0, fit: 0.2 };
/// M20 x 2.5 with a fit of 0.2.
const M20: Size = Size { nominal: 20.0, pitch: 2.5, fit: 0.2 };

#[test]
fn a_pair_turned_against_its_helix_binds() {
    // half a pitch out of step a quarter turn in, the nut over the whole bolt shares more than a turn of the band the
    // teeth engage in (M10 at a fit of 0.2: 34.8 mm^3 against 17.0; turned with its helix it shares nothing)
    let mut faults = Vec::new();
    for row in [named(m10(1.5)), named(Designation { bolt: iso(M20), length: 30.0, run_out: 2.5 })] {
        let mut k = Kernel::new();
        let screwing = Screwing { base: 0.0, turned: Turned::AgainstIt };
        let bind = bolt(&mut k, row.pair)
            .and_then(|()| nut(&mut k, row.pair))
            .and_then(|()| worst_bind(&k, row.pair, screwing));
        let bar = one_engaged_turn(row.pair);
        match bind {
            Ok(bind) if bind.metal > bar => {}
            Ok(bind) => faults.push(format!(
                "{}: turned against its helix it shares only {:.1} mm^3, one engaged turn {bar:.1}",
                row.name, bind.metal
            )),
            Err(why) => faults.push(format!("{}: {why}", row.name)),
        }
    }
    assert!(faults.is_empty(), "{}", faults.join("\n"));
}

#[test]
fn the_bore_of_a_nut_keeps_no_ridge_at_either_end() {
    // an internal thread has its crest at the bore: a run-out the wrong way would leave a ridge into it; a disc 0.1
    // thick 0.05 inside the bore at each end shares no metal with the nut, with a run-out and without
    let mut faults = Vec::new();
    for run_out in [0.0, 1.5] {
        let pair = m10(run_out);
        let mut k = Kernel::new();
        if let Err(why) = nut(&mut k, pair) {
            faults.push(format!("run-out {run_out}: {why}"));
            continue;
        }
        let bore = 0.5 * pair.bolt.mating().geometry().minor.mm;
        rod(&mut k, PROBE, Rod { radius: bore - 0.05, height: 0.1 });
        for base in [0.0, pair.length - 0.1] {
            let probe = Stand { body: PROBE, place: Placement::shift(Vec3 { x: 0.0, y: 0.0, z: base }) };
            match shared(&k, Pair { first: Stand { body: NUT, place: Placement::IDENTITY }, second: probe }) {
                Ok(metal) if metal < 1e-3 => {}
                Ok(metal) => {
                    faults.push(format!("run-out {run_out}: a ridge of {metal:.4} mm^3 in the bore from z = {base}"));
                }
                Err(why) => faults.push(format!("run-out {run_out}, from z = {base}: {why}")),
            }
        }
    }
    assert!(faults.is_empty(), "{}", faults.join("\n"));
}

/// A SLAB ONE PITCH THICK OF THE BOLT HOLDS THE SAME METAL AT EVERY HEIGHT: away from the run-outs a thread repeats
/// itself, so a disc of R50 one pitch thick shares the same metal with the M10 x 1.5 bolt wherever along it it stands;
/// over 24 heights 0.5 apart from a pitch past the run-out the spread stays under 2 %, which is the error of the
/// measure and not the bolt, and every slab holds more than the bare core and less than the blank.
/// Where a ring is measured, radially, from the face the thread is cut from.
#[derive(Clone, Copy, Debug)]
enum RingAt {
    /// Between the face turned down (bored up) by the rest of the fit and the face of the stock, less 0.01 at the
    /// turned face: no metal is left there.
    Turned,
    /// 0.04 deep from the face turned down (bored up) into the metal: only the crest lands of the thread (2 to 25 % of
    /// the ring for a metric one, the groove's half-width capped at 0.49 pitch), never a skin over the grooves.
    UnderTurned,
}

/// The share of a ring one pitch high in the middle of the thread `size` cut on `cut_in` that is metal.
fn ring_share(size: Size, cut_in: ThreadSide, at: RingAt) -> Result<f64, String> {
    let shaft = iso(size);
    let pair = Designation { bolt: shaft, length: 12.0, run_out: 0.0 };
    let pitch = shaft.geometry().pitch.mm;
    let mut k = Kernel::new();
    let (body, bore, outer) = match cut_in {
        ThreadSide::External => {
            bolt(&mut k, pair)?;
            let face = 0.5 * size.nominal;
            let turned = face - shaft.radial_relief().mm;
            match at {
                RingAt::Turned => (BOLT, turned + 0.01, face),
                RingAt::UnderTurned => (BOLT, turned - 0.04, turned),
            }
        }
        ThreadSide::Internal => {
            nut(&mut k, pair)?;
            let face = 0.5 * shaft.mating().geometry().minor.mm;
            let turned = face + shaft.mating().radial_relief().mm;
            match at {
                RingAt::Turned => (NUT, face, turned - 0.01),
                RingAt::UnderTurned => (NUT, turned, turned + 0.04),
            }
        }
    };
    if outer - bore < 1e-3 {
        return Ok(0.0);
    }
    sleeve(&mut k, PROBE, Sleeve { bore, outer, height: pitch });
    let ring = PI * (outer.powi(2) - bore.powi(2)) * pitch;
    let probe = Stand { body: PROBE, place: Placement::shift(Vec3 { x: 0.0, y: 0.0, z: 5.0 }) };
    shared(&k, Pair { first: Stand { body, place: Placement::IDENTITY }, second: probe }).map(|metal| metal / ring)
}

/// A FIT TOO WIDE FOR THE GROOVE IS TAKEN OFF THE DIAMETER: the shaft is turned down (the nut's bore bored up) by the
/// rest of the fit, and no skin is left over the grooves. Reported behaviour: a thread with a fit left a thin wall
/// around it on the shaft. Measured before the fix: the ring 0.04 under the face was all metal on M6 x 1 at 0.2,
/// M10 x 1.5 at 0.3, M20 x 2.5 at 0.4 and the M6 nut at 0.3.
#[test]
fn a_fit_too_wide_for_the_groove_is_taken_off_the_diameter() {
    let rows = [
        (M6, ThreadSide::External),
        (Size { fit: 0.3, ..M10 }, ThreadSide::External),
        (Size { fit: 0.4, ..M20 }, ThreadSide::External),
        (Size { fit: 0.3, ..M6 }, ThreadSide::Internal),
    ];
    let mut faults = Vec::new();
    for (size, cut_in) in rows {
        let name = format!("M{} x {} at a fit of {}, {cut_in:?}", size.nominal, size.pitch, size.fit);
        for (at, most) in [(RingAt::Turned, 0.01), (RingAt::UnderTurned, 0.5)] {
            match ring_share(size, cut_in, at) {
                Ok(share) if share < most => {}
                Ok(share) => faults.push(format!("{name}: the ring {at:?} is {:.0} % metal", 100.0 * share)),
                Err(why) => faults.push(format!("{name}: {why}")),
            }
        }
    }
    assert!(faults.is_empty(), "{}", faults.join("\n"));
}

#[test]
fn a_slab_one_pitch_thick_of_the_bolt_holds_the_same_metal_at_every_height() {
    let pair = m10(1.5);
    let geom = pair.bolt.geometry();
    let pitch = geom.pitch.mm;
    let mut k = Kernel::new();
    bolt(&mut k, pair).expect("the bolt");
    rod(&mut k, PROBE, Rod { radius: 50.0, height: pitch });
    let mut metals = Vec::new();
    let mut faults = Vec::new();
    for step in 0..24 {
        let z = pair.run_out + 1.0 + 0.5 * f64::from(step);
        let slab = Stand { body: PROBE, place: Placement::shift(Vec3 { x: 0.0, y: 0.0, z }) };
        match shared(&k, Pair { first: Stand { body: BOLT, place: Placement::IDENTITY }, second: slab }) {
            Ok(metal) => metals.push(metal),
            Err(why) => faults.push(format!("the slab at z = {z}: {why}")),
        }
    }
    let floor = PI * (0.5 * geom.minor.mm).powi(2) * pitch;
    let ceiling = PI * (0.5 * geom.stock.mm).powi(2) * pitch;
    let outside: Vec<f64> = metals.iter().copied().filter(|metal| *metal <= floor || *metal >= ceiling).collect();
    let low = metals.iter().copied().fold(f64::INFINITY, f64::min);
    let high = metals.iter().copied().fold(0.0, f64::max);
    let spread = (high - low) / high;
    assert!(faults.is_empty(), "{}", faults.join("\n"));
    assert!(outside.is_empty(), "slabs sharing {outside:?} mm^3, outside {floor:.3}..{ceiling:.3}");
    assert!(spread < 0.02, "the same slab of the bolt holds {low:.3} to {high:.3} mm^3, a spread of {spread:.4}");
}

#[test]
fn a_nut_starts_on_the_first_turn_and_refuses_a_wrong_phase() {
    // the nut offered three pitches from the mouth (past the lead-in cone, where nothing catches): screwed in, under a
    // quarter of a turn's metal shared; turned in place half a pitch out of step, over 2 per cent of it (measured 2.7
    // mm^3 against 0.0 in step; with the first turn erased it shared 0.0 out of step too)
    let pair = m10(1.5);
    let mut k = Kernel::new();
    bolt(&mut k, pair).and_then(|()| nut(&mut k, pair)).expect("the pair");
    let pitch = 1.5;
    let base = pair.length - 3.0 * pitch;
    let bar = one_turn(pair);
    let mut along = 0.0_f64;
    let mut off_phase = 0.0_f64;
    for step in 0..12 {
        let turn = Angle::radians(TAU * f64::from(step) / 12.0);
        let bolt_stand = Stand { body: BOLT, place: Placement::IDENTITY };
        let in_step = Stand { body: NUT, place: screwed(Screw { turn, lead: pitch, base }) };
        let out_of_step = Stand { body: NUT, place: screwed(Screw { turn, lead: 0.0, base: base + 0.5 * pitch }) };
        along = along.max(shared(&k, Pair { first: bolt_stand, second: in_step }).expect("in step"));
        off_phase = off_phase.max(shared(&k, Pair { first: bolt_stand, second: out_of_step }).expect("out of step"));
    }
    let mut faults = Vec::new();
    if along >= 0.25 * bar {
        faults.push(format!(
            "screwed on at the mouth the pair shares {along:.1} mm^3, a quarter turn is {:.1}",
            0.25 * bar
        ));
    }
    if off_phase <= 0.02 * bar {
        faults.push(format!(
            "half a pitch out of step the nut shares only {off_phase:.1} mm^3: the first turn is missing"
        ));
    }
    assert!(faults.is_empty(), "{}", faults.join("\n"));
}

#[test]
fn a_round_thread_pair_passes_at_some_phase() {
    // Rd 20 x 5, two turns 10 long, bare: the bolt of fit 0.4 on a shaft 20 high, the nut of fit 0.2 in a sleeve of
    // R14 bored to its stock, 20 high; shifted along the axis by quarters of the pitch, the least metal shared is under
    // 0.5 per cent of the bolt
    let size = |fit: f64| Size { nominal: 20.0, pitch: 5.0, fit };
    let bolt_spec = spec(ThreadStandard::RoundRd, size(0.4), ThreadSide::External);
    let nut_spec = spec(ThreadStandard::RoundRd, size(0.2), ThreadSide::Internal);
    let mut k = Kernel::new();
    let bolt_radius = 0.5 * bolt_spec.geometry().stock.mm;
    rod(&mut k, BOLT_BLANK, Rod { radius: bolt_radius, height: 20.0 });
    let run = eased(Eased { length: 10.0, lead_in: 0.0, lead_out: 0.0 });
    let along = Along { from: Point3::ORIGIN, direction: Unit3::Z, radius: bolt_radius, run };
    cut(&mut k, Lands { body: BOLT, from: BOLT_BLANK }, thread_ask(&bolt_spec, along)).expect("the bolt");
    let bore = 0.5 * nut_spec.geometry().stock.mm;
    rod(&mut k, NUT_BLANK + 10, Rod { radius: 14.0, height: 20.0 });
    let drill = rod_at(Rod { radius: bore, height: 40.0 }, Point3 { x: 0.0, y: 0.0, z: -10.0 }, Combine::Cut);
    k.apply(Ask::on(Lands { body: NUT_BLANK, from: NUT_BLANK + 10 }, drill, Intent::RemovesVolumeInside))
        .expect("the sleeve");
    let along = Along { from: Point3::ORIGIN, direction: Unit3::Z, radius: bore, run };
    cut(&mut k, Lands { body: NUT, from: NUT_BLANK }, thread_ask(&nut_spec, along)).expect("the nut");
    let bolt_volume = k.volume(BOLT);
    let mut least = f64::INFINITY;
    for quarter in 0..4 {
        let shift = Screw { turn: Angle::radians(0.0), lead: 0.0, base: 5.0 * f64::from(quarter) / 4.0 };
        let nut = Stand { body: NUT, place: screwed(shift) };
        let metal = shared(&k, Pair { first: Stand { body: BOLT, place: Placement::IDENTITY }, second: nut });
        least = least.min(metal.expect("the metal shared"));
    }
    assert!(
        least < 0.005 * bolt_volume,
        "the pair jams at every phase: {least:.2} mm^3 at best of a bolt of {bolt_volume:.1}"
    );
}

/// The share of the ring from the root radius out to the boss that stands in a slab 0.3 high just above the
/// shoulder of a boss of R20 x 26 on a flange of R35 x 6, threaded 20 down from the top of the boss with a run-out of
/// `run_out`: 60 deg, 2.5 deep at a pitch of 5, sharp crest and root.
fn metal_above_the_shoulder(run_out: f64) -> Result<f64, String> {
    let custom = CustomProfile { depth: Some(Length::mm(2.5)), angle: Angle::degrees(60.0) };
    let thread = ThreadSpec {
        custom,
        crest_radius: Some(Length::mm(0.0)),
        root_radius: Some(Length::mm(0.0)),
        ..spec(ThreadStandard::Custom, Size { nominal: 40.0, pitch: 5.0, fit: 0.0 }, ThreadSide::External)
    };
    let boss = 20.0;
    let flange = 6.0;
    let mut k = Kernel::new();
    rod(&mut k, BOLT_BLANK + 10, Rod { radius: 35.0, height: flange });
    let shaft = rod_at(Rod { radius: boss, height: 26.0 }, Point3::ORIGIN, Combine::Add);
    k.apply(Ask::on(Lands { body: BOLT_BLANK, from: BOLT_BLANK + 10 }, shaft, Intent::AddsVolume))
        .map_err(|r| format!("the boss: {:?}", r.reason))?;
    let run = eased(Eased { length: 20.0, lead_in: run_out, lead_out: run_out });
    let along = Along { from: Point3 { x: 0.0, y: 0.0, z: 26.0 }, direction: Unit3::Z.reversed(), radius: boss, run };
    cut(&mut k, Lands { body: BOLT, from: BOLT_BLANK }, thread_ask(&thread, along))?;
    let root = boss - thread.geometry().depth.mm;
    let slab = 0.3;
    let base = flange + 0.05;
    let inside = |k: &mut Kernel, radius: f64| -> Result<f64, String> {
        k.session().drop_body(qymcad_kernel_port::BodyKey::from_bits(PROBE));
        let work = rod_at(Rod { radius, height: slab }, Point3 { x: 0.0, y: 0.0, z: base }, Combine::NewBody);
        k.apply(Ask::new_body(PROBE, work)).map_err(|r| format!("the probe: {:?}", r.reason))?;
        let at = |body| Stand { body, place: Placement::IDENTITY };
        shared(k, Pair { first: at(BOLT), second: at(PROBE) })
    };
    let outside = inside(&mut k, boss)? - inside(&mut k, root)?;
    Ok(outside / (PI * (boss * boss - root * root) * slab))
}

#[test]
fn a_blind_end_is_relieved_not_walled() {
    // with no run-out the metal stands up to the shoulder (over 30 % of the ring: the guard that the check sees a
    // wall); with a run-out of 2 the relief leaves under 15 %, and less than half of the bare share
    let bare = metal_above_the_shoulder(0.0);
    let relieved = metal_above_the_shoulder(2.0);
    let fine = matches!((&bare, &relieved), (Ok(b), Ok(r)) if *b > 0.3 && *r < 0.15 && *b > 2.0 * *r);
    assert!(fine, "above the shoulder: {bare:?} of the ring with no run-out, {relieved:?} with one");
}

/// A THREAD WITH A FIT AND A LEAD-IN AT ITS OPEN END IS A SOUND SOLID: an M16 x 2 at a fit of 0.2 cut 20 down from the
/// top of a shaft 16 across and 60 high, with a lead-in of 1.5 at the top, a run-out of 1.5 at its blind end, or both.
/// Measured before the turned ring was cut last: `BrokenSolid` with the lead-in, the cone cut after the turned ring.
#[test]
fn a_thread_with_a_fit_and_a_lead_in_at_its_open_end_is_a_sound_solid() {
    let mut faults = Vec::new();
    for (lead_in, lead_out) in [(1.5, 0.0), (0.0, 1.5), (1.5, 1.5)] {
        let mut k = Kernel::new();
        rod(&mut k, BOLT_BLANK, Rod { radius: 8.0, height: 60.0 });
        let run = eased(Eased { length: 20.0, lead_in, lead_out });
        let along =
            Along { from: Point3 { x: 0.0, y: 0.0, z: 60.0 }, direction: Unit3::Z.reversed(), radius: 8.0, run };
        let m16 = iso(Size { nominal: 16.0, pitch: 2.0, fit: 0.2 });
        if let Err(why) = cut(&mut k, Lands { body: BOLT, from: BOLT_BLANK }, thread_ask(&m16, along)) {
            faults.push(format!("a lead-in of {lead_in} and a run-out of {lead_out}: {why}"));
        }
    }
    assert!(faults.is_empty(), "{faults:#?}");
}
