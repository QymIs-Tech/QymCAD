//! Threads and augers from standards: the pitch tables, the diameters of each profile family and the axial profile of
//! the groove as exact curves. The one job owned here is "the plane profile of a thread or a flight"; the kernel sweeps
//! that profile along a helix and knows nothing of standards.
//!
//! A person picks a standard and a size; the diameters, the depth and the rounding come from the profile tables (ISO
//! 68-1, ISO 261, ISO 2901/2904, ACME, DIN 405, buttress), never from typed coefficients.
//!
//! Coordinates of a profile: `x` runs along the axis, the groove centred on `x = 0` within half a pitch either side;
//! `y` is radial, zero on the surface of the stock. A groove of an external thread runs to `y < 0` (into the shaft); an
//! internal one is mirrored to `y > 0` (into the wall of the hole). A flight of an auger stands at `y > 0`.

use serde::{Deserialize, Serialize};

use qymcad_math::{Angle, Length, tol};
use qymcad_phrase::{Phrase, key};

use crate::Curve;

/// The construction of the groove and flight profiles from their sizes.
mod profile;

use profile::groove_profile;

/// How deep an external groove may be cut, of the shaft's radius: the released verdict refused a depth at 0.95 of the
/// radius or past it (`ThreadDepthTooDeep`), a shaft cut nearly through.
pub const DEEPEST_OF_RADIUS: f64 = 0.95;

/// A thread on the cylinder it is cut on: how long the thread runs and how long the cylinder is along its axis.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ThreadOnFace {
    /// The length of the thread.
    pub length: Length,
    /// The length of the cylinder.
    pub face: Length,
}

/// WHETHER A THREAD RUNS PAST ITS CYLINDER, by more than [`tol::PROFILE_WELD`], as the released rebuild refused it
/// (`ThreadLongerThanFace`). What the rebuild refuses a thread by, and what the tool says before Enter, one rule.
#[must_use]
pub fn runs_past(on: ThreadOnFace) -> bool {
    on.length.mm > on.face.mm + tol::PROFILE_WELD.mm
}

/// The profile family of a thread. The angle is the included angle between the flanks in the axial section.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ThreadStandard {
    /// ISO 68-1: 60 deg, `H = P * sqrt(3) / 2`, crest truncated by `H / 8`, root rounded at `R = H / 6`. The
    /// fastening thread.
    MetricIso,
    /// ISO 2901/2904 (Tr): 30 deg; a power thread, and the profile that prints best.
    TrapezoidalTr,
    /// ACME, the imperial power thread: 29 deg, flat crest and root.
    Acme,
    /// DIN 405 (Rd), the round thread: 30 deg with crest and root fully rounded.
    RoundRd,
    /// Buttress: a 7 deg working flank and a 45 deg trailing one.
    Buttress,
    /// A profile whose angle and depth the person types ([`CustomProfile`]).
    Custom,
}

impl ThreadStandard {
    /// Every standard, in the order a list shows them.
    pub const ALL: [ThreadStandard; 6] = [
        ThreadStandard::MetricIso,
        ThreadStandard::TrapezoidalTr,
        ThreadStandard::Acme,
        ThreadStandard::RoundRd,
        ThreadStandard::Buttress,
        ThreadStandard::Custom,
    ];

    /// True when the profile is fixed by a standard and its geometry can be checked against one; a custom profile
    /// is whatever was typed.
    #[must_use]
    pub fn has_fixed_profile(self) -> bool {
        match self {
            ThreadStandard::MetricIso
            | ThreadStandard::TrapezoidalTr
            | ThreadStandard::Acme
            | ThreadStandard::RoundRd
            | ThreadStandard::Buttress => true,
            ThreadStandard::Custom => false,
        }
    }

    /// The included angle of the profile (a custom profile's default; its own is in [`CustomProfile`]).
    #[must_use]
    pub fn angle(self) -> Angle {
        Angle::degrees(match self {
            ThreadStandard::MetricIso | ThreadStandard::Custom => 60.0,
            ThreadStandard::TrapezoidalTr | ThreadStandard::RoundRd => 30.0,
            ThreadStandard::Acme => 29.0,
            // 7 deg + 45 deg
            ThreadStandard::Buttress => 52.0,
        })
    }

    /// The name of the standard for the person.
    #[must_use]
    pub fn label(self) -> Phrase {
        Phrase::new(match self {
            ThreadStandard::MetricIso => key!("thread-std-metric"),
            ThreadStandard::TrapezoidalTr => key!("thread-std-trapezoidal"),
            ThreadStandard::Acme => key!("thread-std-acme"),
            ThreadStandard::RoundRd => key!("thread-std-round"),
            ThreadStandard::Buttress => key!("thread-std-buttress"),
            ThreadStandard::Custom => key!("thread-std-custom"),
        })
    }
}

/// Which pitch a thread is cut at.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub enum Pitch {
    /// The coarse (metric) or preferred (trapezoidal) pitch the standard gives the nominal diameter.
    Standard,
    /// A pitch the person chose.
    Given(Length),
}

/// The hand of a helix.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Hand {
    /// A right-hand helix, the usual one.
    Right,
    /// A left-hand helix.
    Left,
}

/// Where a thread is cut.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ThreadSide {
    /// On a shaft.
    External,
    /// In a hole.
    Internal,
}

/// The typed angle and depth of a [`ThreadStandard::Custom`] profile.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct CustomProfile {
    /// The radial depth; `None` takes 0.6 of the pitch.
    pub depth: Option<Length>,
    /// The included angle of the flanks. An angle of 1 deg or less takes the standard's 60 deg.
    pub angle: Angle,
}

/// A thread as a person specifies it: a standard and a size, the rest computed.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct ThreadSpec {
    /// The profile family.
    pub standard: ThreadStandard,
    /// The nominal (major) diameter.
    pub nominal: Length,
    /// The pitch.
    pub pitch: Pitch,
    /// The number of starts; the lead is the pitch times the starts. Zero counts as one.
    pub starts: u32,
    /// The hand of the helix.
    pub hand: Hand,
    /// Shaft or hole.
    pub side: ThreadSide,
    /// The fit clearance per side: an external thread thins and an internal one thickens by it, so a pair screws
    /// together. 0.1 to 0.4 mm suits 3D printing.
    pub fit: Length,
    /// The crest rounding; `None` takes the standard's.
    pub crest_radius: Option<Length>,
    /// The root rounding; `None` takes the standard's.
    pub root_radius: Option<Length>,
    /// The angle and depth of a custom profile; read only for [`ThreadStandard::Custom`].
    pub custom: CustomProfile,
}

impl Default for ThreadSpec {
    fn default() -> ThreadSpec {
        ThreadSpec {
            standard: ThreadStandard::MetricIso,
            nominal: Length::mm(10.0),
            pitch: Pitch::Standard,
            starts: 1,
            hand: Hand::Right,
            side: ThreadSide::External,
            fit: Length::mm(0.0),
            crest_radius: None,
            root_radius: None,
            custom: CustomProfile { depth: None, angle: Angle::degrees(60.0) },
        }
    }
}

/// The computed geometry of a thread.
#[derive(Clone, Debug, PartialEq)]
pub struct ThreadGeom {
    /// The major diameter: over the crests of an external thread, over the roots of an internal one.
    pub major: Length,
    /// The pitch diameter.
    pub pitch_diameter: Length,
    /// The minor diameter: at the root of an external thread, at the crest of an internal one.
    pub minor: Length,
    /// The radial depth of the thread.
    pub depth: Length,
    /// The pitch.
    pub pitch: Length,
    /// The lead per revolution: pitch times starts.
    pub lead: Length,
    /// The included angle of the profile.
    pub angle: Angle,
    /// The diameter of the stock the groove is cut from: major for a shaft, minor for a hole (the tap drill).
    pub stock: Length,
    /// The flat the standard leaves on the crest; what the pitch shares with the groove, so the room for a clearance
    /// is computed from it.
    pub crest_flat: Length,
    /// The axial profile of the groove as exact lines and arcs, one closed loop (see the module comment for axes).
    pub groove: Vec<Curve>,
}

/// A clearance asked for that the pitch has no room for.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FitOverflow {
    /// The clearance asked for.
    pub asked: Length,
    /// The largest clearance the groove can take by widening.
    pub fits: Length,
}

/// A groove wider than the pitch at its depth, with what to change.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ProfileOverflow {
    /// The width the groove would need at the surface.
    pub groove_width: Length,
    /// The greatest depth that fits at this angle and pitch.
    pub deepest: Length,
    /// The smallest pitch that holds this depth.
    pub finest_pitch: Length,
}

/// The blank diameters of a thread and of its counterpart.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Blanks {
    /// The diameter this thread is cut from: the shaft, or the drilled hole.
    pub this: Length,
    /// The diameter the mating thread is cut from.
    pub mating: Length,
}

/// A nominal diameter of a standard and the pitch the standard gives it: one row of a table.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct StandardSize {
    /// The nominal diameter.
    pub nominal: Length,
    /// Its pitch.
    pub pitch: Length,
}

impl StandardSize {
    /// WHETHER A HOLE OF `hole` IS DRILLED FOR THIS THREAD: its diameter within half the pitch of the workshop's tap
    /// drill, the nominal less the pitch - the one law [`metric_for_hole`] and the check of a tap in its hole share.
    #[must_use]
    pub fn drilled_by(self, hole: Length) -> bool {
        (self.tap_drill().mm - hole.mm).abs() <= self.pitch.mm / 2.0
    }

    /// THE TAP DRILL of the workshop: the nominal less the pitch.
    #[must_use]
    pub fn tap_drill(self) -> Length {
        Length::mm(self.nominal.mm - self.pitch.mm)
    }
}

/// The nominal diameters of a table that share one pitch, in millimetres.
struct PitchRun {
    pitch: f64,
    nominals: &'static [f64],
}

/// A run of a table.
const fn run(pitch: f64, nominals: &'static [f64]) -> PitchRun {
    PitchRun { pitch, nominals }
}

/// ISO 261: every nominal diameter that has a coarse pitch, of all three choices. A table of the first choice alone
/// gives a second-choice size the pitch of its smaller neighbour: M14 cut at 1.75 instead of 2.
const ISO_261_COARSE: &[PitchRun] = &[
    run(0.25, &[1.0, 1.1, 1.2]),
    run(0.3, &[1.4]),
    run(0.35, &[1.6, 1.8]),
    run(0.4, &[2.0]),
    run(0.45, &[2.2, 2.5]),
    run(0.5, &[3.0]),
    run(0.6, &[3.5]),
    run(0.7, &[4.0]),
    run(0.75, &[4.5]),
    run(0.8, &[5.0]),
    run(1.0, &[6.0, 7.0]),
    run(1.25, &[8.0, 9.0]),
    run(1.5, &[10.0, 11.0]),
    run(1.75, &[12.0]),
    run(2.0, &[14.0, 16.0]),
    run(2.5, &[18.0, 20.0, 22.0]),
    run(3.0, &[24.0, 27.0]),
    run(3.5, &[30.0, 33.0]),
    run(4.0, &[36.0, 39.0]),
    run(4.5, &[42.0, 45.0]),
    run(5.0, &[48.0, 52.0]),
    run(5.5, &[56.0, 60.0]),
    run(6.0, &[64.0, 68.0]),
];

/// ISO 2904 Table 1: every nominal diameter of a trapezoidal thread and its preferred pitch, of all choices.
const ISO_2904_PREFERRED: &[PitchRun] = &[
    run(1.5, &[8.0]),
    run(2.0, &[9.0, 10.0, 11.0]),
    run(3.0, &[12.0, 14.0]),
    run(4.0, &[16.0, 18.0, 20.0]),
    run(5.0, &[22.0, 24.0, 26.0, 28.0]),
    run(6.0, &[30.0, 32.0, 34.0, 36.0]),
    run(7.0, &[38.0, 40.0, 42.0, 44.0]),
    run(8.0, &[46.0, 48.0, 50.0, 52.0]),
    run(9.0, &[55.0, 60.0]),
    run(10.0, &[65.0, 70.0, 75.0, 80.0]),
    run(12.0, &[85.0, 90.0, 95.0, 100.0, 110.0]),
    run(14.0, &[120.0, 130.0, 140.0]),
    run(16.0, &[150.0, 160.0, 170.0]),
    run(18.0, &[180.0, 190.0, 200.0]),
    run(20.0, &[210.0, 220.0, 230.0]),
    run(22.0, &[240.0, 250.0, 260.0]),
    run(24.0, &[270.0, 280.0, 290.0, 300.0]),
];

/// The rows of a table, smallest nominal diameter first.
fn rows(table: &'static [PitchRun]) -> impl Iterator<Item = StandardSize> {
    table.iter().flat_map(|run| {
        run.nominals.iter().map(move |d| StandardSize { nominal: Length::mm(*d), pitch: Length::mm(run.pitch) })
    })
}

/// The rows of ISO 261 (metric coarse pitches), smallest first.
pub fn iso_261_rows() -> impl Iterator<Item = StandardSize> {
    rows(ISO_261_COARSE)
}

/// The rows of ISO 2904 (trapezoidal preferred pitches), smallest first.
pub fn iso_2904_rows() -> impl Iterator<Item = StandardSize> {
    rows(ISO_2904_PREFERRED)
}

/// The smallest pitch or diameter the arithmetic is run with: a size typed as zero is held at a micrometre, so every
/// division below stays finite. Not a tolerance: it decides no comparison.
const SMALLEST: f64 = 1e-6;

/// The share of the pitch a groove's half-width may reach: past half a pitch neighbouring turns meet and the swept
/// body intersects itself. Two per cent of the pitch is kept as a web; a round Rd with a fit whose crest arcs met
/// exactly sectioned with seven segment crossings and a torn fill.
const HALF_WIDTH_CAP: f64 = 0.49;

/// The narrowest half-width of a groove at the surface, as a share of the pitch.
const HALF_WIDTH_FLOOR: f64 = 0.02;

/// A root radius within this share of the pitch of the full-rounding radius is full rounding: on a metric thread the
/// tabulated `H / 6` equals the limit up to rounding, and treating it as a corner arc left a root flat 1e-17 mm wide.
const FULL_ROOT_SHARE: f64 = 1e-6;

/// The bounds of a flank's half-angle from the radial, in radians: 0.06 deg keeps `tan` above zero for a typed angle
/// of zero, 74.5 deg keeps the flank from lying flat for a typed angle near a half turn.
const BETA_MIN: f64 = 1e-3;

/// See [`BETA_MIN`].
const BETA_MAX: f64 = 1.3;

/// The pitch of the largest tabulated size not above `nominal`: a size between two gets the smaller one's, a size
/// below the table the first one's.
fn tabulated_pitch(table: &'static [PitchRun], nominal: Length) -> Length {
    let first = rows(table).next().map_or(Length::mm(SMALLEST), |r| r.pitch);
    rows(table).take_while(|r| nominal.mm + tol::SAME_POINT.mm >= r.nominal.mm).last().map_or(first, |r| r.pitch)
}

/// The standard coarse pitch of a metric thread (ISO 261) for a nominal diameter.
#[must_use]
pub fn metric_coarse_pitch(nominal: Length) -> Length {
    tabulated_pitch(ISO_261_COARSE, nominal)
}

/// THE METRIC SIZE A HOLE IS DRILLED FOR (ISO 261): the coarse size whose tap drill stands nearest `hole`, within half
/// its pitch; `None` for a hole no tabulated size is drilled for. The tap drill here is the workshop's, the nominal
/// less the pitch, not the basic minor D1 the nut's room is laid from ([`ThreadSpec::geometry_in`]): a hole of 17.5 is
/// the tap drill of M20, not an M17.5.
#[must_use]
pub fn metric_for_hole(hole: Length) -> Option<Length> {
    let off = |row: &StandardSize| (row.tap_drill().mm - hole.mm).abs();
    rows(ISO_261_COARSE)
        .filter(|row| row.drilled_by(hole))
        .min_by(|a, b| off(a).total_cmp(&off(b)))
        .map(|row| row.nominal)
}

/// The preferred pitch of a trapezoidal Tr thread (ISO 2904) for a nominal diameter.
#[must_use]
pub fn tr_coarse_pitch(nominal: Length) -> Length {
    tabulated_pitch(ISO_2904_PREFERRED, nominal)
}

/// ISO 2901: the axial clearance `ac` of a trapezoidal thread by its pitch. Tr8x1.5 gives `h3 = 0.9` and
/// `d3 = 6.2`, as the ISO 2904 table lists.
fn tr_clearance(pitch: f64) -> f64 {
    let up_to = |limit: f64| pitch <= limit + tol::SAME_POINT.mm;
    if up_to(1.5) {
        0.15
    } else if up_to(5.0) {
        0.25
    } else if up_to(12.0) {
        0.5
    } else {
        1.0
    }
}

/// The sizes a standard gives a thread before the fit, in millimetres.
#[derive(Clone, Copy)]
struct StandardDims {
    depth: f64,
    pitch_diameter: f64,
    minor: f64,
    crest_flat: f64,
    root_radius: f64,
    crest_radius: f64,
}

/// What [`ThreadSpec::geometry_in`] reads, in millimetres.
#[derive(Clone, Copy)]
struct Size {
    pitch: f64,
    nominal: f64,
}

/// The cross-section of one turn of the groove.
#[derive(Clone, Copy)]
struct GrooveShape {
    depth: f64,
    angle: Angle,
    crest_flat: f64,
    crest_radius: f64,
    root_radius: f64,
    fit: f64,
}

impl ThreadSpec {
    /// The pitch cut: the one given, or the standard's for this nominal diameter.
    #[must_use]
    pub fn effective_pitch(&self) -> Length {
        match self.pitch {
            Pitch::Given(p) if p.mm > tol::SAME_POINT.mm => p,
            Pitch::Given(_) | Pitch::Standard => match self.standard {
                ThreadStandard::TrapezoidalTr | ThreadStandard::Acme => tr_coarse_pitch(self.nominal),
                ThreadStandard::MetricIso
                | ThreadStandard::RoundRd
                | ThreadStandard::Buttress
                | ThreadStandard::Custom => metric_coarse_pitch(self.nominal),
            },
        }
    }

    /// The geometry of the thread cut on a face of its own nominal size.
    #[must_use]
    pub fn geometry(&self) -> ThreadGeom {
        self.geometry_in(None)
    }

    /// WHETHER THE GROOVE CUTS THE SHAFT NEARLY THROUGH: an external thread whose depth `geom` reaches
    /// [`DEEPEST_OF_RADIUS`] of the shaft's `radius` or past it, as the released verdict refused it
    /// (`ThreadDepthTooDeep`). What the rebuild refuses a thread by, and what the tool says before Enter, one rule.
    #[must_use]
    pub fn cut_too_deep(&self, geom: &ThreadGeom, radius: Length) -> bool {
        self.side == ThreadSide::External && geom.depth.mm >= DEEPEST_OF_RADIUS * radius.mm
    }

    /// WHETHER THE THREAD IS OF THE SIZE OF A FACE of diameter `face`: the face no smaller than the thread's minor and
    /// no larger than its major, within [`tol::PROFILE_WELD`]. What the rebuild refuses a thread by, and what the tool
    /// says at the nominal before Enter, one rule.
    #[must_use]
    pub fn fits_face(&self, face: Length) -> bool {
        let geom = self.geometry_in(Some(face));
        face.mm >= geom.minor.mm - tol::PROFILE_WELD.mm && face.mm <= geom.major.mm + tol::PROFILE_WELD.mm
    }

    /// The geometry of the thread cut on a face of diameter `face`. An ISO nut is cut from the wall of the hole as
    /// drilled: the room of the bolt's tooth cut off there, a hole drilled under the basic minor diameter D1 cut from
    /// D1.
    #[must_use]
    pub fn geometry_in(&self, face: Option<Length>) -> ThreadGeom {
        let size = Size { pitch: self.effective_pitch().mm.max(SMALLEST), nominal: self.nominal.mm.max(SMALLEST) };
        let angle = match self.standard {
            ThreadStandard::Custom if self.custom.angle.to_degrees() > 1.0 => self.custom.angle,
            ThreadStandard::Custom
            | ThreadStandard::MetricIso
            | ThreadStandard::TrapezoidalTr
            | ThreadStandard::Acme
            | ThreadStandard::RoundRd
            | ThreadStandard::Buttress => self.standard.angle(),
        };
        let standard = self.standard_dims(size);
        let dims = match (self.side, self.standard) {
            (ThreadSide::Internal, ThreadStandard::MetricIso) => nut_room(size, standard, face),
            (ThreadSide::Internal | ThreadSide::External, _) => standard,
        };
        let fit = self.fit.mm.max(0.0);
        // The fit acts along the axis and radially: with axial clearance alone the crest of the bolt pressed against
        // the root of the nut, both at the nominal diameter, and a printed pair of 20 mm with fits of 0.2 and 0.4 did
        // not screw together. The groove deepens by the same amount.
        let shape = GrooveShape {
            depth: dims.depth + fit,
            angle,
            crest_flat: dims.crest_flat,
            crest_radius: self.crest_radius.map_or(dims.crest_radius, |r| r.mm).max(0.0),
            root_radius: self.root_radius.map_or(dims.root_radius, |r| r.mm).max(0.0),
            fit,
        };
        let groove = groove_profile(size.pitch, shape, self.side);
        let stock = match self.side {
            ThreadSide::External => size.nominal,
            ThreadSide::Internal => dims.minor,
        };
        ThreadGeom {
            major: Length::mm(size.nominal),
            pitch_diameter: Length::mm(dims.pitch_diameter),
            minor: Length::mm(dims.minor),
            depth: Length::mm(dims.depth),
            pitch: Length::mm(size.pitch),
            lead: Length::mm(size.pitch * f64::from(self.starts.max(1))),
            angle,
            stock: Length::mm(stock),
            crest_flat: Length::mm(dims.crest_flat),
            groove,
        }
    }

    /// The diameters and roundings of the standard, before the fit.
    fn standard_dims(&self, size: Size) -> StandardDims {
        let Size { pitch, nominal } = size;
        match self.standard {
            ThreadStandard::MetricIso => {
                // ISO 68-1: H = P sqrt(3) / 2, crest truncation H / 8, root rounded at H / 6, h3 = 0.6134 P.
                let height = pitch * 3f64.sqrt() / 2.0;
                StandardDims {
                    depth: 0.613_434 * pitch,
                    pitch_diameter: nominal - 0.649_519 * pitch,
                    minor: nominal - 1.226_869 * pitch,
                    crest_flat: pitch / 8.0,
                    root_radius: height / 6.0,
                    crest_radius: 0.0,
                }
            }
            ThreadStandard::TrapezoidalTr => {
                // ISO 2901: H1 = 0.5 P, h3 = 0.5 P + ac, d2 = d - 0.5 P, d3 = d - 2 h3; R1 = 0.5 ac, R2 = ac.
                let clearance = tr_clearance(pitch);
                let depth = 0.5 * pitch + clearance;
                StandardDims {
                    depth,
                    pitch_diameter: nominal - 0.5 * pitch,
                    minor: nominal - 2.0 * depth,
                    crest_flat: 0.366 * pitch,
                    root_radius: clearance,
                    crest_radius: 0.5 * clearance,
                }
            }
            ThreadStandard::Acme => {
                // ACME: h = 0.5 P plus backlash, crest and root flats of 0.3707 P.
                let depth = 0.51 * pitch;
                StandardDims {
                    depth,
                    pitch_diameter: nominal - 0.5 * pitch,
                    minor: nominal - 2.0 * depth,
                    crest_flat: 0.3707 * pitch,
                    root_radius: 0.05 * pitch,
                    crest_radius: 0.05 * pitch,
                }
            }
            ThreadStandard::RoundRd => {
                // DIN 405: 30 deg, crest and root rounded at R = 0.24 P, h = 0.5 P. The crest flat follows from the
                // radius, since the arcs of neighbouring grooves meet at the crest: a flat of zero let the groove take
                // the whole pitch and squeezed the radius to 0.03 mm, and the round thread came out straight.
                let (radius, half) = (0.24 * pitch, Angle::degrees(15.0));
                let depth = 0.5 * pitch;
                StandardDims {
                    depth,
                    pitch_diameter: nominal - 0.5 * pitch,
                    minor: nominal - 2.0 * depth,
                    crest_flat: 2.0 * radius * (1.0 / half.cos() - half.sin() / half.cos()),
                    root_radius: radius,
                    crest_radius: radius,
                }
            }
            ThreadStandard::Buttress => {
                let depth = 0.75 * pitch;
                StandardDims {
                    depth,
                    pitch_diameter: nominal - 0.75 * pitch,
                    minor: nominal - 2.0 * depth,
                    crest_flat: 0.25 * pitch,
                    root_radius: 0.1 * pitch,
                    crest_radius: 0.05 * pitch,
                }
            }
            ThreadStandard::Custom => {
                let depth = self.custom.depth.map_or(0.6 * pitch, |d| d.mm).max(SMALLEST);
                StandardDims {
                    depth,
                    pitch_diameter: nominal - depth,
                    minor: nominal - 2.0 * depth,
                    crest_flat: 0.1 * pitch,
                    root_radius: 0.05 * pitch,
                    crest_radius: 0.05 * pitch,
                }
            }
        }
    }

    /// The clearance asked for when the pitch has no room for it, with the clearance that fits; `None` when it fits.
    ///
    /// The clearance widens the groove, whose half-width is capped at 0.49 of the pitch; a metric profile sits at
    /// 0.4375 of it with no clearance, so about 0.05 of the pitch is left: 0.13 mm at a pitch of 2.5. Measured: at
    /// M20x2.5 fits of 0.2 and 0.4 gave bit-identical bodies, both binding the mating part by 264.3 mm^3.
    #[must_use]
    pub fn fit_overflow(&self) -> Option<FitOverflow> {
        if self.fit.mm <= 0.0 {
            return None;
        }
        let geom = self.geometry();
        let pitch = geom.pitch.mm;
        let bare = (pitch - geom.crest_flat.mm) * 0.5;
        let room = (HALF_WIDTH_CAP * pitch - bare).max(0.0);
        (self.fit.mm > room + tol::SAME_POINT.mm).then_some(FitOverflow { asked: self.fit, fits: Length::mm(room) })
    }

    /// How far the profile must move radially to give the clearance the groove has no room for; zero when it fits.
    ///
    /// Widening the groove by `w` gives `w cos(beta)` of room along a flank's normal, moving the profile radially by
    /// `e` gives `e sin(beta)`; matching them gives `e = missing / tan(beta)`.
    #[must_use]
    pub fn radial_relief(&self) -> Length {
        let Some(overflow) = self.fit_overflow() else {
            return Length::mm(0.0);
        };
        let half = Angle::radians(self.geometry().angle.to_radians() * 0.5);
        let slope = half.sin() / half.cos();
        if slope <= tol::DIRECTION {
            return Length::mm(0.0);
        }
        Length::mm(((overflow.asked.mm - overflow.fits.mm) / slope).max(0.0))
    }

    /// What to change when the groove is wider than the pitch at its depth; `None` when the profile fits.
    ///
    /// The half-width is the builder's own: what the pitch leaves after the crest flat, plus the clearance, capped so
    /// that neighbouring grooves keep a web. A check against the V's own width at full depth refused ordinary threads.
    #[must_use]
    pub fn profile_overflow(&self) -> Option<ProfileOverflow> {
        let geom = self.geometry();
        let half = Angle::radians(geom.angle.to_radians() * 0.5);
        let slope = half.sin() / half.cos();
        let pitch = geom.pitch.mm;
        if slope <= tol::DIRECTION || pitch <= tol::SAME_POINT.mm {
            return None;
        }
        let surface_half =
            ((pitch - geom.crest_flat.mm) * 0.5 + self.fit.mm).clamp(HALF_WIDTH_FLOOR * pitch, HALF_WIDTH_CAP * pitch);
        let deepest = surface_half / slope;
        let depth = geom.depth.mm;
        (depth > deepest + tol::SAME_POINT.mm).then(|| ProfileOverflow {
            groove_width: Length::mm(2.0 * depth * slope),
            deepest: Length::mm(deepest),
            finest_pitch: Length::mm(depth * slope / HALF_WIDTH_CAP),
        })
    }

    /// The counterpart thread: everything the same but the side. The fit carries over, so one value gives the pair
    /// its clearance.
    #[must_use]
    pub fn mating(&self) -> ThreadSpec {
        let side = match self.side {
            ThreadSide::External => ThreadSide::Internal,
            ThreadSide::Internal => ThreadSide::External,
        };
        ThreadSpec { side, ..*self }
    }

    /// The blank diameters of this thread and its counterpart: the shaft, and the drilled hole (the tap drill).
    #[must_use]
    pub fn blank_diameters(&self) -> Blanks {
        Blanks { this: self.geometry().stock, mating: self.mating().geometry().stock }
    }
}

/// An ISO nut cut to the room of the bolt's tooth: from the basic minor diameter `D1 = d - 1.082532 P`, where the
/// room is 3/4 of the pitch wide, out to the major one, where the bolt's crest flat of P/8 is left; a depth of 5H/8
/// with a flat root. The bolt's own groove (0.6134 P deep) cut M10 in a hole of 8.5 at 1.55 times the standard's
/// volume.
fn nut_room(size: Size, standard: StandardDims, face: Option<Length>) -> StandardDims {
    let Size { pitch, nominal } = size;
    let basic_minor = nominal - 1.082_532 * pitch;
    let wall = face.map_or(basic_minor, |f| f.mm.max(basic_minor)).min(nominal - tol::PROFILE_WELD.mm);
    let width = pitch * (0.75 - 0.625 * (wall - basic_minor) / (nominal - basic_minor));
    StandardDims {
        depth: (nominal - wall) * 0.5,
        minor: basic_minor,
        crest_flat: pitch - width,
        root_radius: 0.0,
        crest_radius: 0.0,
        ..standard
    }
}

/// An auger (screw conveyor): a helical flight welded onto a shaft, not a groove cut into it.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct AugerSpec {
    /// The shaft (inner) diameter.
    pub shaft: Length,
    /// The outer diameter of the flight.
    pub outer: Length,
    /// The pitch: the advance per revolution of one start.
    pub pitch: Length,
    /// The thickness of the flight along the axis.
    pub thickness: Length,
    /// The number of starts. Zero counts as one.
    pub starts: u32,
    /// The hand of the helix.
    pub hand: Hand,
    /// The rounding of the outer edges of the flight; zero leaves them sharp.
    pub edge_radius: Length,
}

impl Default for AugerSpec {
    fn default() -> AugerSpec {
        AugerSpec {
            shaft: Length::mm(10.0),
            outer: Length::mm(30.0),
            pitch: Length::mm(20.0),
            thickness: Length::mm(3.0),
            starts: 1,
            hand: Hand::Right,
            edge_radius: Length::mm(0.0),
        }
    }
}
