//! The groove of a thread by the standards, over the range the released program was checked on: every standard with a
//! fixed profile, diameter 30, pitches 0.5 to 8, a shaft and a hole, clearances 0 to 0.4. The groove closes; every
//! arc takes the short way round, at most 180 deg; it stays within half a pitch and leaves a web between neighbouring
//! turns; it is simple; it reaches its depth and no deeper; a round Rd thread has four real arcs, not dust; a
//! clearance widens the groove and never consumes the thread; a hole is cut from the minor diameter, a shaft from the
//! major; three starts of 2.5 lead 7.5; a degenerate size still lays a groove; a crest radius adds an arc each side;
//! an internal groove goes into the wall, the mirror of the external one (the ISO nut 5H/8 deep); the counterpart is
//! the same thread on the other side; the blanks are the shaft and the drill near the standard's D1; a groove the
//! pitch has no room for is named, and a clearance it has no room for is taken off the crest by e tan(beta); a profile
//! of one's own is described by the depth typed for it, its mate's hole too.

use qymcad_curve2::thread::{
    AugerSpec, CustomProfile, Hand, Pitch, ThreadGeom, ThreadSide, ThreadSpec, ThreadStandard,
};
use qymcad_curve2::{Arc2, Contour, Curve, MeetReach, Meeting, Segment2, Sweep, TaggedEdge};
use qymcad_math::{Angle, Box2, Length, Point2, Span2, tol};

#[expect(dead_code, reason = "each probe of the curves takes what it needs of the shared kit")]
#[path = "common/kit.rs"]
mod kit;
use kit::corners;

/// The pitches the profile was checked at.
const PITCHES: [f64; 4] = [0.5, 1.5, 3.5, 8.0];

/// Every standard whose profile is fixed, walked from the full list.
fn standards() -> Vec<ThreadStandard> {
    ThreadStandard::ALL.into_iter().filter(|s| s.has_fixed_profile()).collect()
}

/// A thread of `standard` at `nominal` and the pitch given.
struct Size {
    standard: ThreadStandard,
    nominal: f64,
    pitch: f64,
}

/// An ISO metric size: a nominal diameter and its pitch, written as the standard writes them, M10 x 1.5.
macro_rules! iso_size {
    ($nominal:expr, $pitch:expr) => {
        Size { standard: ThreadStandard::MetricIso, nominal: $nominal, pitch: $pitch }
    };
}

/// The thread of `size`, every other choice the default.
fn spec(size: &Size) -> ThreadSpec {
    ThreadSpec {
        standard: size.standard,
        nominal: Length::mm(size.nominal),
        pitch: Pitch::Given(Length::mm(size.pitch)),
        ..ThreadSpec::default()
    }
}

/// The thread of `thread` on `side`.
fn at(thread: &Size, side: ThreadSide) -> ThreadSpec {
    ThreadSpec { side, ..spec(thread) }
}

/// The places along the groove, laid within the finest sag.
fn laid(groove: &[Curve]) -> Vec<Point2> {
    groove.iter().flat_map(|curve| curve.polyline(tol::SAG_MIN)).collect()
}

/// How far the groove reaches across the axis at its widest.
fn widest(groove: &[Curve]) -> f64 {
    laid(groove).iter().map(|p| p.x.abs()).fold(0.0, f64::max)
}

/// The arcs of the groove.
fn arcs(groove: &[Curve]) -> Vec<Arc2> {
    groove
        .iter()
        .filter_map(|c| match c {
            Curve::Round(arc) => Some(*arc),
            Curve::Line(_) | Curve::Oval(_) | Curve::Spline(_) => None,
        })
        .collect()
}

/// The gap between the end of each curve and the start of the next, round the loop, at its worst.
fn worst_break(groove: &[Curve]) -> f64 {
    (0..groove.len())
        .map(|k| {
            let end = groove[k].ends().map_or(Point2::ORIGIN, |e| e.end);
            let next = groove[(k + 1) % groove.len()].ends().map_or(Point2::ORIGIN, |e| e.start);
            end.distance(next)
        })
        .fold(0.0, f64::max)
}

#[test]
fn every_groove_closes_and_every_arc_takes_the_short_way() {
    let mut failures = Vec::new();
    for standard in standards() {
        for pitch in PITCHES {
            for side in [ThreadSide::External, ThreadSide::Internal] {
                let g = at(&Size { standard, nominal: 30.0, pitch }, side).geometry();
                let name = format!("{standard:?} P{pitch} {side:?}");
                let gap = worst_break(&g.groove);
                if gap > 1e-9 {
                    failures.push(format!("{name}: the groove breaks by {gap:e}"));
                }
                if Contour::new(g.groove.iter().map(|c| TaggedEdge { curve: c.clone(), tag: () }).collect()).is_err() {
                    failures.push(format!("{name}: the groove is no loop"));
                }
                for arc in arcs(&g.groove) {
                    let sweep = match arc.sweep {
                        Sweep::Whole => core::f64::consts::TAU,
                        Sweep::Part(angle) => angle.to_radians().abs(),
                    };
                    if sweep > core::f64::consts::PI + 1e-9 || arc.radius <= 1e-9 {
                        let degrees = sweep.to_degrees();
                        failures.push(format!("{name}: an arc of {degrees} deg and radius {}", arc.radius));
                    }
                }
            }
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

#[test]
fn every_groove_fits_within_half_a_pitch_and_leaves_a_web_between_turns() {
    let mut failures = Vec::new();
    for standard in standards() {
        for pitch in [0.5, 1.5, 3.5, 5.0, 8.0] {
            for fit in [0.0, 0.2, 0.4] {
                let thread = ThreadSpec { fit: Length::mm(fit), ..spec(&Size { standard, nominal: 30.0, pitch }) };
                let g = thread.geometry();
                let reach = widest(&g.groove);
                let land = g.pitch.mm - 2.0 * reach;
                if reach > 0.5 * g.pitch.mm + 1e-9 || land <= 0.005 * g.pitch.mm {
                    failures.push(format!("{standard:?} P{pitch} fit {fit}: {reach:.4} wide, a web of {land:.4}"));
                }
            }
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

#[test]
fn every_groove_is_simple() {
    let mut failures = Vec::new();
    for standard in standards() {
        for pitch in [1.5, 3.5, 8.0] {
            for side in [ThreadSide::External, ThreadSide::Internal] {
                let g = at(&Size { standard, nominal: 30.0, pitch }, side).geometry();
                let pts = laid(&g.groove);
                let n = pts.len();
                let span = |k: usize| Curve::Line(Segment2 { from: pts[k], to: pts[k + 1] });
                // a crossing inside both spans, off the ends of each
                let off_ends = |m: &Meeting, span: &Curve| {
                    span.ends().is_some_and(|e| m.at.distance(e.start) > 1e-9 && m.at.distance(e.end) > 1e-9)
                };
                let crossing = (0..n - 1).any(|i| {
                    (i + 2..n - 1).filter(|j| !(i == 0 && *j == n - 2)).any(|j| {
                        let one = span(i);
                        let other = span(j);
                        one.meet(&other, MeetReach::Stitch).iter().any(|m| off_ends(m, &one) && off_ends(m, &other))
                    })
                });
                if crossing {
                    failures.push(format!("{standard:?} P{pitch} {side:?}: the groove crosses itself"));
                }
            }
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

#[test]
fn every_groove_reaches_exactly_the_standard_depth() {
    let mut failures = Vec::new();
    for standard in standards() {
        for pitch in PITCHES {
            let g = spec(&Size { standard, nominal: 30.0, pitch }).geometry();
            let lowest = laid(&g.groove).iter().map(|p| p.y).fold(0.0, f64::min);
            if lowest < -g.depth.mm - 1e-6 || lowest > -0.85 * g.depth.mm {
                let depth = g.depth.mm;
                let reached = -lowest;
                failures.push(format!("{standard:?} P{pitch}: the groove reaches {reached:.4}, its depth {depth:.4}"));
            }
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

#[test]
fn round_rd_has_real_radii_not_dust() {
    for pitch in [1.5, 3.5, 8.0] {
        let g = spec(&Size { standard: ThreadStandard::RoundRd, nominal: 30.0, pitch }).geometry();
        let radii: Vec<f64> = arcs(&g.groove).iter().map(|a| a.radius).collect();
        assert_eq!(radii.len(), 4, "Rd P{pitch}: the crest and the root rounded, four arcs, not {radii:?}");
        assert!(radii.iter().all(|r| *r > 0.15 * pitch), "Rd P{pitch}: radii {radii:?} are dust");
        assert!(widest(&g.groove) < 0.48 * pitch, "Rd P{pitch}: the groove took the whole pitch");
    }
}

#[test]
fn rounded_forms_use_real_arcs_and_zero_radii_none() {
    let rd = spec(&Size { standard: ThreadStandard::RoundRd, nominal: 20.0, pitch: 2.5 }).geometry();
    assert!(arcs(&rd.groove).len() >= 3, "round Rd has the root and the crest rounded: {:?}", rd.groove);
    let m12 = Size { standard: ThreadStandard::MetricIso, nominal: 12.0, pitch: 1.75 };
    let root = ThreadSpec { root_radius: Some(Length::mm(0.3)), ..spec(&m12) }.geometry();
    assert!(!arcs(&root.groove).is_empty(), "a given root radius makes an arc");
    let zero = Some(Length::mm(0.0));
    let sharp = ThreadSpec { root_radius: zero, crest_radius: zero, ..spec(&m12) }.geometry();
    assert!(sharp.groove.iter().all(|c| matches!(c, Curve::Line(_))), "zero radii leave no arcs: {:?}", sharp.groove);
    let crest = ThreadSpec { root_radius: zero, crest_radius: Some(Length::mm(0.25)), ..spec(&m12) }.geometry();
    assert_eq!(arcs(&crest.groove).len(), 2, "a crest radius gives one arc each side of the groove");
    assert!(worst_break(&crest.groove) < 1e-9, "the rounded groove is closed");
}

#[test]
fn a_clearance_widens_the_groove_and_never_consumes_the_thread() {
    let width = |fit: f64| {
        let m10 = Size { standard: ThreadStandard::MetricIso, nominal: 10.0, pitch: 1.5 };
        widest(&ThreadSpec { fit: Length::mm(fit), ..spec(&m10) }.geometry().groove)
    };
    let none = width(0.0);
    let some = width(0.2);
    let more = width(0.4);
    assert!(some > none, "the clearance widens the groove: {none} -> {some}");
    assert!(more >= some, "and never narrows it back: {some} -> {more}");
    assert!(more < 0.75 * 1.5 && width(5.0) < 0.75 * 1.5, "the web between turns remains even at 5 mm of clearance");
}

#[test]
fn a_hole_is_cut_from_the_minor_diameter_and_a_shaft_from_the_major() {
    let m10 = Size { standard: ThreadStandard::MetricIso, nominal: 10.0, pitch: 1.5 };
    let shaft = at(&m10, ThreadSide::External).geometry();
    let hole = at(&m10, ThreadSide::Internal).geometry();
    assert!((shaft.stock.mm - shaft.major.mm).abs() < 1e-9, "a shaft is cut from the major diameter");
    assert!((hole.stock.mm - hole.minor.mm).abs() < 1e-9, "a hole is cut from the minor diameter");
    assert!(hole.minor.mm < hole.major.mm);
    let m20 = Size { standard: ThreadStandard::MetricIso, nominal: 20.0, pitch: 2.5 };
    let three = ThreadSpec { starts: 3, ..spec(&m20) };
    assert!((three.geometry().lead.mm - 7.5).abs() < 1e-9, "three starts of 2.5 lead 7.5");
}

#[test]
fn degenerate_specs_are_sane() {
    let nothing =
        ThreadSpec { nominal: Length::mm(0.0), pitch: Pitch::Given(Length::mm(-1.0)), ..ThreadSpec::default() };
    let g = nothing.geometry();
    assert!(g.pitch.mm > 0.0 && g.depth.mm > 0.0 && g.groove.len() >= 3, "a degenerate input lays a groove: {g:?}");
    let thick = AugerSpec { shaft: Length::mm(30.0), outer: Length::mm(10.0), ..AugerSpec::default() };
    assert!(thick.flight_height().mm.abs() < 1e-12, "a flight is never negative: {:?}", thick.flight_height());
}

#[test]
fn an_auger_flight_is_added_outwards_with_rounded_edges() {
    let auger = AugerSpec { edge_radius: Length::mm(1.0), ..AugerSpec::default() };
    assert!((auger.flight_height().mm - 10.0).abs() < 1e-9, "the flight is (30 - 10) / 2 high");
    let profile = auger.flight_profile();
    let ys: Vec<f64> = laid(&profile).iter().map(|p| p.y).collect();
    assert!(ys.iter().copied().fold(f64::MIN, f64::max) > 0.0, "the flight runs outwards from the shaft");
    assert!(ys.iter().copied().fold(f64::MAX, f64::min) < 0.0, "the foot of the flight is sunk into the shaft");
    assert!(arcs(&profile).len() >= 2, "the edges of the flight are rounded");
    assert!((auger.lead().mm - 20.0).abs() < 1e-9);
    let sharp = AugerSpec { edge_radius: Length::mm(0.0), ..auger }.flight_profile();
    assert!(sharp.iter().all(|c| matches!(c, Curve::Line(_))), "without rounding it is a rectangle");
}

/// The box of a groove: its lowest and highest radial place in `min.y` and `max.y`.
fn reach(g: &ThreadGeom) -> Span2 {
    corners(Box2::of_points(laid(&g.groove)))
}

#[test]
fn an_internal_groove_goes_into_the_wall_and_an_external_into_the_shaft() {
    let mut failures = Vec::new();
    let standards =
        [ThreadStandard::MetricIso, ThreadStandard::TrapezoidalTr, ThreadStandard::Acme, ThreadStandard::RoundRd];
    for standard in standards {
        let size = Size { standard, nominal: 30.0, pitch: 5.0 };
        let ext = reach(&at(&size, ThreadSide::External).geometry());
        let int = reach(&at(&size, ThreadSide::Internal).geometry());
        if !(ext.min.y < 0.0 && ext.max.y > 0.0 && int.max.y > 0.0 && int.min.y < 0.0) {
            failures.push(format!("{standard:?}: a groove on the wrong side of the surface"));
        }
        // the mirror of each other, but the ISO nut, cut to the room of the bolt's tooth, 5H/8 deep from D1
        let depth_fine = if standard == ThreadStandard::MetricIso {
            (int.max.y - 0.625 * 5.0 * 3.0_f64.sqrt() / 2.0).abs() < 1e-5
        } else {
            (int.max.y + ext.min.y).abs() < 1e-9
        };
        if !depth_fine || (int.min.y + ext.max.y).abs() > 1e-9 {
            let inside = format!("{:.4} .. {:.4}", int.min.y, int.max.y);
            let outside = format!("{:.4} .. {:.4}", ext.min.y, ext.max.y);
            failures.push(format!("{standard:?}: inside {inside}, outside {outside}"));
        }
    }
    let rd30 = Size { standard: ThreadStandard::RoundRd, nominal: 30.0, pitch: 5.0 };
    let rd = at(&rd30, ThreadSide::Internal).geometry();
    if worst_break(&rd.groove) > 1e-9 {
        failures.push("mirroring broke the round groove of a hole".to_string());
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

/// The thread of `size` with a fit of `fit` mm.
fn metric(size: &Size, fit: f64) -> ThreadSpec {
    ThreadSpec { fit: Length::mm(fit), ..spec(size) }
}

#[test]
fn the_counterpart_differs_only_by_its_side() {
    let m12 = Size { standard: ThreadStandard::MetricIso, nominal: 12.0, pitch: 1.75 };
    let a = ThreadSpec { starts: 2, hand: Hand::Left, ..metric(&m12, 0.15) };
    let b = a.mating();
    assert_eq!(b.side, ThreadSide::Internal, "the counterpart of an external thread is an internal one");
    assert_eq!(ThreadSpec { side: a.side, ..b }, a, "the counterpart differs by its side alone");
    assert_eq!(b.mating().side, ThreadSide::External, "the counterpart of the counterpart is the thread itself");
}

#[test]
fn the_blank_diameters_are_the_shaft_and_the_drill() {
    let m10 = Size { standard: ThreadStandard::MetricIso, nominal: 10.0, pitch: 1.5 };
    let ext = metric(&m10, 0.2);
    let blanks = ext.blank_diameters();
    assert!((blanks.this.mm - ext.geometry().major.mm).abs() < 1e-12, "a shaft at the major diameter");
    let drill = ext.mating().geometry().minor.mm;
    assert!((blanks.mating.mm - drill).abs() < 1e-12, "its counterpart in a hole at the minor diameter");
    assert!(blanks.mating.mm < blanks.this.mm, "the drill is smaller than the shaft");
    let int = ThreadSpec { side: ThreadSide::Internal, ..ext };
    let other = int.blank_diameters();
    assert!((other.this.mm - blanks.mating.mm).abs() < 1e-12 && (other.mating.mm - blanks.this.mm).abs() < 1e-12);
    for size in [iso_size!(10.0, 1.5), iso_size!(8.0, 1.25), iso_size!(6.0, 1.0), iso_size!(5.0, 0.8)] {
        let hole = metric(&size, 0.0).blank_diameters().mating.mm;
        let iso_d1 = size.nominal - 1.0825 * size.pitch;
        let m = size.nominal;
        assert!((hole - iso_d1).abs() < 0.25, "M{m}: the hole {hole:.3} against the standard's D1 = {iso_d1:.3}");
    }
}

#[test]
fn a_groove_wider_than_the_pitch_is_refused() {
    let reported = ThreadSpec {
        custom: CustomProfile { depth: Some(Length::mm(3.6)), angle: Angle::degrees(80.0) },
        ..spec(&Size { standard: ThreadStandard::Custom, nominal: 40.0, pitch: 5.0 })
    };
    let over = reported.profile_overflow().expect("this profile does not fit and must say so");
    assert!((over.groove_width.mm - 6.04).abs() < 0.05, "the V would be {} across, about 6.04", over.groove_width.mm);
    assert!((over.deepest.mm - 2.68).abs() < 0.05, "the depth reaches {}, about 2.68", over.deepest.mm);
    assert!(over.finest_pitch.mm > 5.0, "a pitch of {} is offered", over.finest_pitch.mm);
    let shallower = CustomProfile { depth: Some(Length::mm(2.5)), angle: Angle::degrees(80.0) };
    let fits = ThreadSpec { custom: shallower, ..reported };
    assert!(fits.profile_overflow().is_none(), "a depth of 2.5 fits at a pitch of 5");
    for size in [iso_size!(10.0, 1.5), iso_size!(20.0, 2.5), iso_size!(6.0, 1.0), iso_size!(40.0, 4.5)] {
        assert!(spec(&size).profile_overflow().is_none(), "M{} was refused, an ordinary thread", size.nominal);
    }
}

#[test]
fn a_clearance_that_does_not_fit_is_named_and_taken_off_the_crest() {
    let m20 = Size { standard: ThreadStandard::MetricIso, nominal: 20.0, pitch: 2.5 };
    let over = metric(&m20, 0.2).fit_overflow().expect("0.2 does not fit a pitch of 2.5");
    let honest = (over.asked.mm - 0.2).abs() < 1e-12 && over.fits.mm < 0.2;
    assert!(honest && (over.fits.mm - 0.131).abs() < 0.01, "{over:?}");
    let wide = metric(&m20, 0.4).fit_overflow().map(|o| o.fits);
    assert_eq!(wide, Some(over.fits), "two overflowing clearances end at one ceiling");
    assert!(metric(&m20, 0.05).fit_overflow().is_none(), "0.05 fits at a pitch of 2.5");
    let m10 = Size { standard: ThreadStandard::MetricIso, nominal: 10.0, pitch: 1.5 };
    let tight = metric(&m10, 0.2);
    let over = tight.fit_overflow().expect("0.2 does not fit at a pitch of 1.5");
    let e = tight.radial_relief().mm;
    let missing = over.asked.mm - over.fits.mm;
    let t = Angle::degrees(30.0).sin() / Angle::degrees(30.0).cos();
    let along = e * t;
    assert!(e > 0.0 && (along - missing).abs() < 1e-9, "the crest comes down by {e}, worth {along}, {missing} missing");
    assert!(metric(&m10, 0.05).radial_relief().mm.abs() < 1e-12, "a clearance that fits takes nothing off the crest");
    assert!(metric(&m10, 0.0).radial_relief().mm.abs() < 1e-12);
}

/// A THREAD WITH NO PITCH GIVEN TAKES THE ONE OF ITS STANDARD: an M10 with the pitch of its standard is cut at the
/// coarse 1.5, a Tr20 at the preferred 4.
#[test]
fn a_thread_with_no_pitch_given_takes_the_one_of_its_standard() {
    let m10 = ThreadSpec {
        standard: ThreadStandard::MetricIso,
        nominal: Length::mm(10.0),
        pitch: Pitch::Standard,
        ..ThreadSpec::default()
    };
    let tr20 = ThreadSpec {
        standard: ThreadStandard::TrapezoidalTr,
        nominal: Length::mm(20.0),
        pitch: Pitch::Standard,
        ..ThreadSpec::default()
    };
    let m = m10.geometry().pitch.mm;
    let tr = tr20.geometry().pitch.mm;
    assert!((m - 1.5).abs() < 1e-9, "M10 with the pitch of its standard is cut at {m}, not 1.5");
    assert!((tr - 4.0).abs() < 1e-9, "Tr20 with the pitch of its standard is cut at {tr}, not 4");
}

/// Reported behaviour: a bolt and a nut of a profile of one's own did not go together - the bar said a hole of 14.00
/// for a thread of 20 x 5 cut 2.5 deep, its depth taken as 0.6 of the pitch, where the hole is 15.00.
#[test]
fn a_profile_of_ones_own_is_described_by_the_depth_typed_for_it() {
    let own = ThreadSpec {
        custom: CustomProfile { depth: Some(Length::mm(2.5)), angle: Angle::degrees(40.0) },
        ..spec(&Size { standard: ThreadStandard::Custom, nominal: 20.0, pitch: 5.0 })
    };
    let geometry = own.geometry();
    let blanks = own.blank_diameters();
    let mut faults = Vec::new();
    if (geometry.depth.mm - 2.5).abs() > 1e-12 || (geometry.minor.mm - 15.0).abs() > 1e-12 {
        faults.push(format!(
            "the profile is {} deep to a minor of {}, not 2.5 and 15",
            geometry.depth.mm, geometry.minor.mm
        ));
    }
    if (blanks.this.mm - 20.0).abs() > 1e-12 || (blanks.mating.mm - 15.0).abs() > 1e-12 {
        faults.push(format!("the shaft is {} and the hole {}, not 20 and 15", blanks.this.mm, blanks.mating.mm));
    }
    if own.profile_overflow().is_some() {
        faults.push("a groove 2.5 deep at 40 deg was taken as too wide for a pitch of 5".to_owned());
    }
    assert!(faults.is_empty(), "{faults:#?}");
}
