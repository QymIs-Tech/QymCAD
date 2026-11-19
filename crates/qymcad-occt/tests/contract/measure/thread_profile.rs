//! A THREAD TAKES OUT EXACTLY ITS SECTION, AN AUGER ADDS EXACTLY ITS FLIGHT: the metal a helical groove removes is the
//! area of its section below the stock's surface times the path of that area's centre (Pappus; the travel of a helix
//! lies in the plane of the section and sweeps nothing), within 2 per cent, for control sections, every standard at
//! several pitches and fits, a section of one's own over the angle and the depth, an internal thread, and an auger's
//! flight within 3 per cent. Two starts at one lead take twice what one does, a left hand as much as a right, the
//! angle and the form weigh on what is taken, at one angle and depth too, every angle building within 2 s in the tier
//! of time of a release build ([`qymcad_math::work::measures_time`]). Each body is a sound solid.

use std::f64::consts::PI;
use std::time::{Duration, Instant};

use qymcad_curve2::thread::{AugerSpec, CustomProfile, Hand as ThreadHand, ThreadSide, ThreadSpec, ThreadStandard};
use qymcad_curve2::wire::encode_curves;
use qymcad_curve2::{Arc2, Curve, Ends2, Segment2, Winding};
use qymcad_kernel_port::{Answer, BodyKey, Hand, HelicalAsk, HelixKind, HelixPitch, Intent, Question, Validity, Work};
use qymcad_math::{Angle, AxisLine, Length, Point2, Point3, Unit3};

use crate::contract::fixture::{Ask, Kernel, Lands};
use crate::contract::kit::{
    Along, Carried, Material, Off, Rod, Size, Sleeve, bare, cut, hand_of, pappus, rod, section, sleeve, spec,
    thread_ask,
};

/// The stock a row is cut from.
const STOCK: u64 = 1;
/// The body the row lands.
const CUT: u64 = 2;

/// How a row's stock is made.
#[derive(Clone, Copy, Debug)]
enum Stock {
    /// A shaft of the radius, its height the run plus 10, the thread cut from its lower face so the overrun of the
    /// first turn goes into the air.
    Shaft,
    /// A sleeve bored to the radius, 15 thick, its height the run plus 10.
    Sleeve,
}

/// One row: a section, its carriage round the helix, the stock, groove or flight, and how far the volume may stand
/// off Pappus.
struct Row {
    /// What a fault is told under.
    name: String,
    /// The section.
    groove: Vec<Curve>,
    /// The carriage of the section.
    carried: Carried,
    /// The stock.
    stock: Stock,
    /// Cut or united.
    kind: HelixKind,
    /// The share off Pappus it may stand, per cent.
    within: f64,
}

/// An arc of a section from `start` to `end` about `centre`, clockwise.
#[derive(Clone, Copy)]
struct ArcOf {
    start: Point2,
    end: Point2,
    centre: Point2,
}

/// The curve of `arc`.
fn arc(arc: ArcOf) -> Curve {
    let ends = Ends2 { start: arc.start, end: arc.end };
    Curve::Round(Arc2::from_ends(arc.centre, ends, Winding::Clockwise).expect("an arc of a control section"))
}

/// A control section and its name.
struct Control {
    name: &'static str,
    groove: Vec<Curve>,
}

/// The control sections of the released check, their answer known exactly: a rectangle, the same with its root
/// rounded at the corners, a semicircular root, a trapezoid; on a shaft of R15, 25 long at a lead of 5.
fn control_rows() -> Vec<Row> {
    let x = 0.5;
    let top = 0.25;
    let bottom = -1.75;
    let r = 0.25;
    let controls = [
        Control {
            name: "a rectangle",
            groove: vec![
                Curve::Line(Segment2 { from: Point2 { x, y: top }, to: Point2 { x, y: bottom } }),
                Curve::Line(Segment2 { from: Point2 { x, y: bottom }, to: Point2 { x: -x, y: bottom } }),
                Curve::Line(Segment2 { from: Point2 { x: -x, y: bottom }, to: Point2 { x: -x, y: top } }),
                Curve::Line(Segment2 { from: Point2 { x: -x, y: top }, to: Point2 { x, y: top } }),
            ],
        },
        Control {
            name: "a root rounded at the corners",
            groove: vec![
                Curve::Line(Segment2 { from: Point2 { x, y: top }, to: Point2 { x, y: bottom + r } }),
                arc(ArcOf {
                    start: Point2 { x, y: bottom + r },
                    end: Point2 { x: x - r, y: bottom },
                    centre: Point2 { x: x - r, y: bottom + r },
                }),
                Curve::Line(Segment2 { from: Point2 { x: x - r, y: bottom }, to: Point2 { x: -(x - r), y: bottom } }),
                arc(ArcOf {
                    start: Point2 { x: -(x - r), y: bottom },
                    end: Point2 { x: -x, y: bottom + r },
                    centre: Point2 { x: -(x - r), y: bottom + r },
                }),
                Curve::Line(Segment2 { from: Point2 { x: -x, y: bottom + r }, to: Point2 { x: -x, y: top } }),
                Curve::Line(Segment2 { from: Point2 { x: -x, y: top }, to: Point2 { x, y: top } }),
            ],
        },
        Control {
            name: "a semicircular root",
            groove: vec![
                Curve::Line(Segment2 { from: Point2 { x, y: top }, to: Point2 { x, y: bottom } }),
                arc(ArcOf {
                    start: Point2 { x, y: bottom },
                    end: Point2 { x: -x, y: bottom },
                    centre: Point2 { x: 0.0, y: bottom },
                }),
                Curve::Line(Segment2 { from: Point2 { x: -x, y: bottom }, to: Point2 { x: -x, y: top } }),
                Curve::Line(Segment2 { from: Point2 { x: -x, y: top }, to: Point2 { x, y: top } }),
            ],
        },
        Control {
            name: "a trapezoid",
            groove: vec![
                Curve::Line(Segment2 { from: Point2 { x: 1.531, y: 0.525 }, to: Point2 { x: 1.531, y: 0.0 } }),
                Curve::Line(Segment2 { from: Point2 { x: 1.531, y: 0.0 }, to: Point2 { x: 0.438, y: -2.147 } }),
                Curve::Line(Segment2 { from: Point2 { x: 0.438, y: -2.147 }, to: Point2 { x: -0.438, y: -2.147 } }),
                Curve::Line(Segment2 { from: Point2 { x: -0.438, y: -2.147 }, to: Point2 { x: -1.531, y: 0.0 } }),
                Curve::Line(Segment2 { from: Point2 { x: -1.531, y: 0.0 }, to: Point2 { x: -1.531, y: 0.525 } }),
                Curve::Line(Segment2 { from: Point2 { x: -1.531, y: 0.525 }, to: Point2 { x: 1.531, y: 0.525 } }),
            ],
        },
    ];
    controls
        .into_iter()
        .map(|control| Row {
            name: control.name.to_string(),
            groove: control.groove,
            carried: Carried { radius: 15.0, length: 25.0, lead: 5.0, starts: 1 },
            stock: Stock::Shaft,
            kind: HelixKind::Groove,
            within: 2.0,
        })
        .collect()
}

/// The row of `spec` on its stock, 20 long on a shaft and 30 in a sleeve.
fn thread_row(name: String, spec: &ThreadSpec, stock: Stock) -> Row {
    let geom = spec.geometry();
    let length = match stock {
        Stock::Shaft => 20.0,
        Stock::Sleeve => 30.0,
    };
    Row {
        name,
        groove: geom.groove,
        carried: Carried { radius: 0.5 * geom.stock.mm, length, lead: geom.lead.mm, starts: 1 },
        stock,
        kind: HelixKind::Groove,
        within: 2.0,
    }
}

/// Every standard of a fixed profile at M30 x 3.5, M30 x 5 with a fit of 0.2 and M12 x 1.75 with 0.15; a section of
/// one's own at M30 x 5 over 30..90 deg and 1..3 deep, those whose groove the pitch cannot hold left to the message
/// that refuses them before a build; an internal ACME M30 x 5 with a fit of 0.2 in a sleeve.
fn standard_rows() -> Vec<Row> {
    let mut rows = Vec::new();
    let standards = [
        ThreadStandard::MetricIso,
        ThreadStandard::TrapezoidalTr,
        ThreadStandard::Acme,
        ThreadStandard::RoundRd,
        ThreadStandard::Buttress,
    ];
    let sizes = [
        Size { nominal: 30.0, pitch: 3.5, fit: 0.0 },
        Size { nominal: 30.0, pitch: 5.0, fit: 0.2 },
        Size { nominal: 12.0, pitch: 1.75, fit: 0.15 },
    ];
    for standard in standards {
        for size in sizes {
            let spec = spec(standard, size, ThreadSide::External);
            let name = format!("{standard:?} M{} x {}, fit {}", size.nominal, size.pitch, size.fit);
            rows.push(thread_row(name, &spec, Stock::Shaft));
        }
    }
    for angle in [30.0, 45.0, 60.0, 90.0] {
        for depth in [1.0, 2.0, 3.0] {
            let custom = CustomProfile { depth: Some(Length::mm(depth)), angle: Angle::degrees(angle) };
            let size = Size { nominal: 30.0, pitch: 5.0, fit: 0.0 };
            let spec = ThreadSpec { custom, ..spec(ThreadStandard::Custom, size, ThreadSide::External) };
            if spec.profile_overflow().is_none() {
                rows.push(thread_row(format!("custom {angle} deg, {depth} deep"), &spec, Stock::Shaft));
            }
        }
    }
    let acme = spec(ThreadStandard::Acme, Size { nominal: 30.0, pitch: 5.0, fit: 0.2 }, ThreadSide::Internal);
    rows.push(thread_row(String::from("internal ACME M30 x 5, fit 0.2"), &acme, Stock::Sleeve));
    rows
}

/// The auger of the released check: a flight 3 thick from a shaft of 10 to 30 at a pitch of 20, its outer edges
/// rounded R0.8, 60 long.
fn auger_row() -> Row {
    let auger = AugerSpec {
        shaft: Length::mm(10.0),
        outer: Length::mm(30.0),
        pitch: Length::mm(20.0),
        thickness: Length::mm(3.0),
        edge_radius: Length::mm(0.8),
        ..AugerSpec::default()
    };
    Row {
        name: String::from("an auger flight 10 to 30 at a pitch of 20"),
        groove: auger.flight_profile(),
        carried: Carried { radius: 5.0, length: 60.0, lead: auger.lead().mm, starts: 1 },
        stock: Stock::Shaft,
        kind: HelixKind::Rib,
        within: 3.0,
    }
}

/// The metal a row took out (or added, for a flight) by the exact volumes, and what Pappus says.
struct Measured {
    got: f64,
    want: f64,
}

/// What Pappus says of `row`: below the surface of a shaft, above the surface of a hole and of a flight; a flight is
/// laid from the end face on, so it runs the length less its own width.
fn pappus_of(row: &Row) -> f64 {
    let material = match (row.stock, row.kind) {
        (Stock::Shaft, HelixKind::Groove) => Material::Below,
        (Stock::Sleeve, _) | (Stock::Shaft, HelixKind::Rib) => Material::Above,
    };
    let part = section(&row.groove, material);
    let carried = match row.kind {
        HelixKind::Groove => row.carried,
        HelixKind::Rib => Carried { length: row.carried.length - part.width, ..row.carried },
    };
    pappus(part, carried)
}

/// `row` built in a session of its own.
fn measure(row: &Row) -> Result<Measured, String> {
    let mut k = Kernel::new();
    let c = row.carried;
    let height = c.length + 10.0;
    match row.stock {
        Stock::Shaft => rod(&mut k, STOCK, Rod { radius: c.radius, height }),
        Stock::Sleeve => sleeve(&mut k, STOCK, Sleeve { bore: c.radius, outer: c.radius + 15.0, height }),
    }
    let before = k.volume(STOCK);
    let ask = HelicalAsk {
        axis: AxisLine { origin: Point3::ORIGIN, direction: Unit3::Z },
        radius: Length::mm(c.radius),
        profile: encode_curves(&row.groove),
        pitch: HelixPitch { lead: Length::mm(c.lead), starts: c.starts, hand: Hand::Right },
        run: bare(c.length),
        kind: row.kind,
        crest_relief: Length::mm(0.0),
    };
    let intent = match row.kind {
        HelixKind::Groove => Intent::RemovesVolumeInside,
        HelixKind::Rib => Intent::AddsVolume,
    };
    let lands = Lands { body: CUT, from: STOCK };
    k.apply(Ask::on(lands, Work::Helical(ask), intent)).map_err(|r| format!("refused {:?}", r.reason))?;
    if let Answer::Validity(Validity::Broken) = k.ask(&Question::Validity { body: BodyKey::from_bits(CUT) }) {
        return Err(String::from("the body is not sound"));
    }
    Ok(Measured { got: (k.volume(CUT) - before).abs(), want: pappus_of(row) })
}

#[test]
fn every_section_is_taken_out_or_added_as_pappus_says() {
    let mut rows = control_rows();
    rows.extend(standard_rows());
    rows.push(auger_row());
    let mut faults = Vec::new();
    for row in &rows {
        match measure(row) {
            Ok(Measured { got, want }) => {
                let err = Off { got, want }.percent();
                if err.abs() >= row.within {
                    faults.push(format!("{}: {got:.2} mm^3 against Pappus {want:.2} ({err:+.2} %)", row.name));
                }
            }
            Err(why) => faults.push(format!("{}: {why}", row.name)),
        }
    }
    assert!(faults.is_empty(), "{} of {} sections off:\n{}", faults.len(), rows.len(), faults.join("\n"));
}

/// How a thread on the shaft of R10 x 30 is started: how many starts, which hand.
#[derive(Clone, Copy, Debug)]
struct Started {
    starts: u32,
    hand: ThreadHand,
}

/// What `spec` started by `started` takes out of a shaft of R10 x 30, 24 long from z = 3.
fn taken(spec: &ThreadSpec, started: Started) -> Result<f64, String> {
    let mut k = Kernel::new();
    rod(&mut k, STOCK, Rod { radius: 10.0, height: 30.0 });
    let before = k.volume(STOCK);
    let along = Along { from: Point3 { x: 0.0, y: 0.0, z: 3.0 }, direction: Unit3::Z, radius: 10.0, run: bare(24.0) };
    let mut ask = thread_ask(spec, along);
    ask.pitch.starts = started.starts;
    ask.pitch.hand = hand_of(started.hand);
    cut(&mut k, Lands { body: CUT, from: STOCK }, ask)?;
    Ok(before - k.volume(CUT))
}

#[test]
fn two_starts_at_one_lead_take_twice_and_a_left_hand_as_much() {
    // Tr20 x 4 of two starts: its lead of 8 asked of one start and of two
    let size = Size { nominal: 20.0, pitch: 4.0, fit: 0.0 };
    let tr = ThreadSpec { starts: 2, ..spec(ThreadStandard::TrapezoidalTr, size, ThreadSide::External) };
    let one = taken(&tr, Started { starts: 1, hand: ThreadHand::Right });
    let two = taken(&tr, Started { starts: 2, hand: ThreadHand::Right });
    let left = taken(&tr, Started { starts: 2, hand: ThreadHand::Left });
    let mut faults = Vec::new();
    if let (Ok(one), Ok(two), Ok(left)) = (&one, &two, &left) {
        if *two <= 1.5 * *one {
            faults.push(format!("two starts took {two:.1} mm^3, one {one:.1}"));
        }
        if (*left - *two).abs() >= 0.05 * *two {
            faults.push(format!("the left hand took {left:.1} mm^3, the right {two:.1}"));
        }
    } else {
        faults.push(format!("one start {one:?}, two {two:?}, left {left:?}"));
    }
    assert!(faults.is_empty(), "{}", faults.join("\n"));
}

/// A shaft cut from its top face down by a section of one's own, mm.
#[derive(Clone, Copy)]
struct OwnCut {
    radius: f64,
    height: f64,
    length: f64,
    pitch: f64,
    depth: f64,
}

/// What a section of one's own of `angle` takes out of the shaft of `at`.
fn own_taken(at: OwnCut, angle: f64) -> Result<f64, String> {
    let custom = CustomProfile { depth: Some(Length::mm(at.depth)), angle: Angle::degrees(angle) };
    let size = Size { nominal: 2.0 * at.radius, pitch: at.pitch, fit: 0.0 };
    let spec = ThreadSpec { custom, ..spec(ThreadStandard::Custom, size, ThreadSide::External) };
    let mut k = Kernel::new();
    rod(&mut k, STOCK, Rod { radius: at.radius, height: at.height });
    let before = k.volume(STOCK);
    let top = Point3 { x: 0.0, y: 0.0, z: at.height };
    let along = Along { from: top, direction: Unit3::Z.reversed(), radius: at.radius, run: bare(at.length) };
    cut(&mut k, Lands { body: CUT, from: STOCK }, thread_ask(&spec, along))?;
    Ok(before - k.volume(CUT))
}

/// A standard of a fixed profile at M10 x 1.5 and the clearance it is cut with.
#[derive(Clone, Copy)]
struct Formed {
    standard: ThreadStandard,
    fit: f64,
}

/// What `formed` takes out of a shaft of R5 x 20, 16 from its lower face.
fn form_taken(formed: Formed) -> Result<f64, String> {
    let spec = spec(formed.standard, Size { nominal: 10.0, pitch: 1.5, fit: formed.fit }, ThreadSide::External);
    let mut k = Kernel::new();
    rod(&mut k, STOCK, Rod { radius: 5.0, height: 20.0 });
    let before = k.volume(STOCK);
    let along = Along { from: Point3::ORIGIN, direction: Unit3::Z, radius: 5.0, run: bare(16.0) };
    cut(&mut k, Lands { body: CUT, from: STOCK }, thread_ask(&spec, along))?;
    Ok(before - k.volume(CUT))
}

/// Whether `more` took more than `less` by over `margin` mm^3, both built.
struct Weighs<'a> {
    more: &'a Result<f64, String>,
    less: &'a Result<f64, String>,
    margin: f64,
}

/// Whether `weighs` holds.
fn holds(weighs: &Weighs<'_>) -> bool {
    matches!((weighs.more, weighs.less), (Ok(more), Ok(less)) if *more > *less + weighs.margin)
}

#[test]
fn the_angle_and_the_form_weigh_on_what_is_taken() {
    let mut faults = Vec::new();
    // at one depth the flanks of a narrow angle stay steep and take more: 30 deg against 90 at 0.9 deep, M10 x 1.5
    let small = OwnCut { radius: 5.0, height: 20.0, length: 16.0, pitch: 1.5, depth: 0.9 };
    let narrow = own_taken(small, 30.0);
    let wide = own_taken(small, 90.0);
    if !holds(&Weighs { more: &narrow, less: &wide, margin: 1.0 }) {
        faults.push(format!("M10 x 1.5, 0.9 deep: 30 deg took {narrow:?}, 90 deg {wide:?}"));
    }
    // every angle up to 120 deg builds within 2 s, and 30 takes far more than 120: R15, 12 down from the top at a
    // pitch of 2
    let large = OwnCut { radius: 15.0, height: 20.0, length: 12.0, pitch: 2.0, depth: 1.0 };
    let budget = Duration::from_secs(2);
    let mut by_angle = Vec::new();
    for angle in [30.0, 60.0, 90.0, 120.0] {
        let start = Instant::now();
        by_angle.push(own_taken(large, angle));
        let took = start.elapsed();
        if qymcad_math::work::measures_time() && took > budget {
            faults.push(format!("R15 at a pitch of 2, {angle} deg: built in {took:?}, budget {budget:?}"));
        }
    }
    if by_angle.iter().any(Result::is_err) || !holds(&Weighs { more: &by_angle[0], less: &by_angle[3], margin: 20.0 }) {
        faults.push(format!("R15 at a pitch of 2: 30, 60, 90, 120 deg took {by_angle:?}"));
    }
    // the form is the standard's: a round crest and root take another amount than a sharp metric one
    let round = form_taken(Formed { standard: ThreadStandard::RoundRd, fit: 0.0 });
    let sharp = form_taken(Formed { standard: ThreadStandard::MetricIso, fit: 0.0 });
    let apart = matches!((&round, &sharp), (Ok(round), Ok(sharp)) if (*round - *sharp).abs() > 15.0);
    if !apart {
        faults.push(format!("M10 x 1.5: the round form took {round:?}, the metric {sharp:?}"));
    }
    // at one angle and one depth the form still weighs: the metric groove of 60 deg with its flat root takes more than
    // a sharp V of 60 deg as deep
    let depth = spec(ThreadStandard::MetricIso, Size { nominal: 10.0, pitch: 1.5, fit: 0.0 }, ThreadSide::External)
        .geometry()
        .depth
        .mm;
    let vee = own_taken(OwnCut { depth, ..small }, 60.0);
    // a section of one's own has a crest flat of a tenth of the pitch, the metric form one of an eighth: of one depth and
    // angle, the narrower flat takes more, as in the released program (Pappus: 232 against 221.5 mm^3)
    if !holds(&Weighs { more: &vee, less: &sharp, margin: 5.0 }) {
        faults.push(format!(
            "M10 x 1.5 at 60 deg, {depth:.3} deep: a section of one's own took {vee:?}, the metric form {sharp:?}"
        ));
    }
    // the round form with a clearance of 0.1 a side cuts a groove and leaves the shaft whole: over 20 mm^3 taken of a
    // shaft of 1 571, under half of it
    let fitted = form_taken(Formed { standard: ThreadStandard::RoundRd, fit: 0.1 });
    if !matches!(fitted, Ok(taken) if taken > 20.0 && taken < 0.5 * PI * 25.0 * 20.0) {
        faults.push(format!("M10 x 1.5 round with a fit of 0.1: took {fitted:?}"));
    }
    assert!(faults.is_empty(), "{}", faults.join("\n"));
}
