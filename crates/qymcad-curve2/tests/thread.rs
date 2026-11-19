//! Thread standards: every row of the ISO pitch tables, the diameters of the standard sizes, the groove profile of
//! every standard on a shaft and in a hole, the fit checks and the auger flight.

use qymcad_curve2::thread::{
    AugerSpec, CustomProfile, Pitch, ThreadSide, ThreadSpec, ThreadStandard, iso_261_rows, iso_2904_rows,
    metric_coarse_pitch, tr_coarse_pitch,
};
use qymcad_curve2::{Contour, Curve, TaggedEdge};
use qymcad_math::{Angle, Length, tol};
use qymcad_phrase::MessageKey;

macro_rules! close {
    ($got:expr, $want:expr) => {
        ($got - $want).abs() <= tol::WELD.mm
    };
}

#[test]
fn every_iso_261_row_gives_its_own_coarse_pitch_and_a_size_between_takes_the_smaller() {
    let rows: Vec<_> = iso_261_rows().collect();
    assert_eq!(rows.len(), 40);
    for pair in rows.windows(2) {
        let [this, next] = pair else { continue };
        assert!(close!(metric_coarse_pitch(this.nominal).mm, this.pitch.mm), "M{}", this.nominal.mm);
        let between = Length::mm(f64::midpoint(this.nominal.mm, next.nominal.mm));
        assert!(
            close!(metric_coarse_pitch(between).mm, this.pitch.mm),
            "between M{} and M{}",
            this.nominal.mm,
            next.nominal.mm
        );
    }
    assert!(close!(metric_coarse_pitch(Length::mm(14.0)).mm, 2.0), "M14 is cut at 2, not at the 1.75 of M12");
    assert!(close!(metric_coarse_pitch(Length::mm(0.5)).mm, 0.25), "a size below the table takes the first row");
}

#[test]
fn every_iso_2904_row_gives_its_own_preferred_pitch() {
    let rows: Vec<_> = iso_2904_rows().collect();
    assert_eq!(rows.len(), 55);
    for row in &rows {
        assert!(close!(tr_coarse_pitch(row.nominal).mm, row.pitch.mm), "Tr{}", row.nominal.mm);
    }
    assert!(rows.windows(2).all(|w| matches!(w, [a, b] if a.nominal.mm < b.nominal.mm)), "rows rise");
}

fn spec(standard: ThreadStandard, nominal: f64) -> ThreadSpec {
    ThreadSpec { standard, nominal: Length::mm(nominal), ..ThreadSpec::default() }
}

/// A standard size and the diameters its standard tables give it.
struct SizeRow {
    spec: ThreadSpec,
    pitch: f64,
    pitch_diameter: f64,
    minor: f64,
    depth: f64,
}

#[test]
fn every_standard_size_has_the_diameters_of_its_table() {
    let rows = [
        // ISO 68-1 / ISO 724: M10x1.5 d2 = 9.026, d3 = 8.160, h3 = 0.920.
        SizeRow {
            spec: spec(ThreadStandard::MetricIso, 10.0),
            pitch: 1.5,
            pitch_diameter: 9.025_721_5,
            minor: 8.159_696_5,
            depth: 0.920_151,
        },
        // ISO 2904: Tr8x1.5 d2 = 7.25, d3 = 6.2, h3 = 0.9.
        SizeRow {
            spec: spec(ThreadStandard::TrapezoidalTr, 8.0),
            pitch: 1.5,
            pitch_diameter: 7.25,
            minor: 6.2,
            depth: 0.9,
        },
        // ISO 2904: Tr20x4 d2 = 18, d3 = 15.5, h3 = 2.25.
        SizeRow {
            spec: spec(ThreadStandard::TrapezoidalTr, 20.0),
            pitch: 4.0,
            pitch_diameter: 18.0,
            minor: 15.5,
            depth: 2.25,
        },
        // ISO 2904: Tr40x7 d2 = 36.5, d3 = 32, h3 = 4.
        SizeRow {
            spec: spec(ThreadStandard::TrapezoidalTr, 40.0),
            pitch: 7.0,
            pitch_diameter: 36.5,
            minor: 32.0,
            depth: 4.0,
        },
    ];
    for row in rows {
        let geom = row.spec.geometry();
        let name = format!("{:?} {}", row.spec.standard, row.spec.nominal.mm);
        assert!(close!(geom.pitch.mm, row.pitch), "{name}: pitch {}", geom.pitch.mm);
        assert!(close!(geom.pitch_diameter.mm, row.pitch_diameter), "{name}: d2 {}", geom.pitch_diameter.mm);
        assert!(close!(geom.minor.mm, row.minor), "{name}: d3 {}", geom.minor.mm);
        assert!(close!(geom.depth.mm, row.depth), "{name}: h3 {}", geom.depth.mm);
        assert!(close!(geom.lead.mm, row.pitch), "{name}: one start, lead = pitch");
    }
}

/// The groove as a contour; it must close.
fn groove_contour(curves: &[Curve]) -> Contour<()> {
    let edges = curves.iter().map(|curve| TaggedEdge { curve: curve.clone(), tag: () }).collect();
    Contour::new(edges).expect("the groove is one loop")
}

/// The lowest and highest radial place of the groove, from its laid points.
struct Extent {
    lowest: f64,
    highest: f64,
    widest: f64,
}

fn extent(contour: &Contour<()>) -> Extent {
    let points = contour.points(tol::SAG_MIN);
    Extent {
        lowest: points.iter().map(|p| p.y).fold(f64::INFINITY, f64::min),
        highest: points.iter().map(|p| p.y).fold(f64::NEG_INFINITY, f64::max),
        widest: points.iter().map(|p| p.x.abs()).fold(0.0, f64::max),
    }
}

#[test]
fn every_groove_closes_within_half_a_pitch_and_cuts_to_its_depth_on_the_side_asked() {
    let mut failures = Vec::new();
    for standard in ThreadStandard::ALL {
        for side in [ThreadSide::External, ThreadSide::Internal] {
            for fit in [0.0, 0.1] {
                let thread = ThreadSpec { side, fit: Length::mm(fit), ..spec(standard, 20.0) };
                let geom = thread.geometry();
                let name = format!("{standard:?} {side:?} fit {fit}");
                let contour = groove_contour(&geom.groove);
                let reach = extent(&contour);
                let depth = geom.depth.mm + fit;
                let cut = match side {
                    ThreadSide::External => -reach.lowest,
                    ThreadSide::Internal => reach.highest,
                };
                if (cut - depth).abs() > tol::SAG_MIN.mm {
                    failures.push(format!("{name}: cut {cut} against depth {depth}"));
                }
                if reach.widest > 0.49 * geom.pitch.mm + tol::SAG_MIN.mm {
                    failures.push(format!("{name}: {} wide at a pitch of {}", reach.widest, geom.pitch.mm));
                }
            }
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

#[test]
fn an_iso_nut_is_cut_from_the_basic_minor_diameter() {
    let nut = ThreadSpec { side: ThreadSide::Internal, ..spec(ThreadStandard::MetricIso, 10.0) };
    let geom = nut.geometry();
    let basic_minor = 10.0 - 1.082_532 * 1.5;
    assert!(close!(geom.stock.mm, basic_minor), "{}", geom.stock.mm);
    assert!(close!(geom.depth.mm, (10.0 - basic_minor) / 2.0), "{}", geom.depth.mm);
    let blanks = spec(ThreadStandard::MetricIso, 10.0).blank_diameters();
    assert!(close!(blanks.this.mm, 10.0) && close!(blanks.mating.mm, basic_minor), "{blanks:?}");
    assert_eq!(nut.mating().side, ThreadSide::External);
}

#[test]
fn a_clearance_the_pitch_has_no_room_for_is_named_with_the_room_there_is() {
    let tight = ThreadSpec { fit: Length::mm(0.4), ..spec(ThreadStandard::MetricIso, 20.0) };
    let overflow = tight.fit_overflow().expect("0.4 does not fit a pitch of 2.5");
    // 0.49 x 2.5 - (2.5 - 2.5 / 8) / 2 = 0.13125
    assert!(close!(overflow.fits.mm, 0.131_25), "{}", overflow.fits.mm);
    assert!(close!(overflow.asked.mm, 0.4));
    assert!(tight.radial_relief().mm > 0.0);
    let loose = ThreadSpec { fit: Length::mm(0.1), ..spec(ThreadStandard::MetricIso, 20.0) };
    assert!(loose.fit_overflow().is_none());
    assert!(close!(loose.radial_relief().mm, 0.0));
}

#[test]
fn a_groove_deeper_than_its_pitch_holds_is_named_with_what_to_change() {
    let deep = ThreadSpec {
        pitch: Pitch::Given(Length::mm(1.0)),
        custom: CustomProfile { depth: Some(Length::mm(5.0)), angle: Angle::degrees(60.0) },
        ..spec(ThreadStandard::Custom, 20.0)
    };
    let overflow = deep.profile_overflow().expect("a groove 5 deep does not fit a pitch of 1");
    assert!(overflow.deepest.mm < 5.0 && overflow.finest_pitch.mm > 1.0, "{overflow:?}");
    assert!(spec(ThreadStandard::MetricIso, 10.0).profile_overflow().is_none());
}

#[test]
fn every_standard_has_a_name_of_its_own() {
    let mut keys: Vec<String> = ThreadStandard::ALL
        .iter()
        .map(|s| match s.label().key {
            MessageKey::Builtin(key) => key.as_str().to_string(),
            MessageKey::Plugin(key) => panic!("{key:?}"),
        })
        .collect();
    assert!(keys.iter().all(|k| k.is_ascii()));
    keys.sort();
    keys.dedup();
    assert_eq!(keys.len(), ThreadStandard::ALL.len());
}

#[test]
fn an_auger_flight_is_one_counter_clockwise_loop_as_tall_as_the_flight() {
    for edge_radius in [0.0, 1.0] {
        let auger = AugerSpec { edge_radius: Length::mm(edge_radius), starts: 2, ..AugerSpec::default() };
        let contour = groove_contour(&auger.flight_profile());
        assert!(contour.signed_area() > 0.0);
        assert!(close!(extent(&contour).highest, auger.flight_height().mm));
        assert!(close!(auger.lead().mm, 40.0));
    }
}
