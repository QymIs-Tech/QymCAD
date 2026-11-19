//! What the thread says on its plate while in hand: the geometry of the size chosen, the diameters it and its mate
//! are cut from, a clearance the pitch has no room for and a groove wider than the pitch at its depth; the auger says
//! where its fields stand. The one job owned here: the words of the plate, read off the values standing in the box.
//!
//! A clearance that does not fit and a groove too wide are said, never refused: the thread is built with the
//! clearance capped at what the pitch holds and the rest taken radially (the rebuild moves the groove by
//! [`ThreadSpec::radial_relief`]), as the released bar said them in red and built. Measured on an M20 x 2.5 cut over
//! the 10 of a shaft of 20 with no run-outs, released and here alike: a clearance of 0 removes 464.8 mm^3, 0.2 removes
//! 645.9 (capped at 0.131, the rest 0.24 off the diameter), 0.4 removes 791.1.

use qymcad_curve2::thread::{CustomProfile, Hand, Pitch, ThreadSide, ThreadSpec, ThreadStandard};
use qymcad_math::{Angle, Length};
use qymcad_notice::Notice;
use qymcad_phrase::{Arg, Phrase, Said, Tone, key};
use qymcad_tool::{FieldKey, Lit, ToolRead, ToolState};

use super::{Helix, fresh};

/// A word of the thread's plate.
enum ThreadSays {
    /// The pitch, the pitch diameter, the minor diameter and the depth of the size chosen.
    Geometry { pitch: Length, pitch_diameter: Length, minor: Length, depth: Length },
    /// The diameter the thread is cut from and the one its mate is cut from.
    Mate { side: ThreadSide, this: Length, mating: Length },
    /// A clearance the pitch has no room for: what was asked, what is used, and what to take off the diameter.
    FitCapped { asked: Length, used: Length, rest: Length },
    /// A groove wider than the pitch at its depth, with the depth and the pitch that would hold it.
    TooWide { width: Length, pitch: Length, deepest: Length, finest: Length },
    /// The auger's fields stand at the geometry.
    AugerFields,
}

/// A length said in millimetres with the person's decimals.
fn said(length: Length) -> Arg {
    Arg::length(length.mm)
}

impl Said for ThreadSays {
    fn phrase(&self) -> Phrase {
        match self {
            ThreadSays::Geometry { pitch, pitch_diameter, minor, depth } => Phrase::new(key!("cmd-thread-geom"))
                .with("pitch", said(*pitch))
                .with("d2", said(*pitch_diameter))
                .with("d3", said(*minor))
                .with("depth", said(*depth)),
            ThreadSays::Mate { side, this, mating } => {
                let words = match side {
                    ThreadSide::Internal => key!("cmd-thread-mate-internal"),
                    ThreadSide::External => key!("cmd-thread-mate-external"),
                };
                Phrase::new(words).with("own", said(*this)).with("mate", said(*mating))
            }
            ThreadSays::FitCapped { asked, used, rest } => Phrase::new(key!("cmd-thread-fit-capped"))
                .with("asked", said(*asked))
                .with("given", said(*used))
                .with("rest", said(*rest)),
            ThreadSays::TooWide { width, pitch, deepest, finest } => Phrase::new(key!("cmd-thread-too-wide"))
                .with("width", said(*width))
                .with("pitch", said(*pitch))
                .with("depth", said(*deepest))
                .with("minpitch", said(*finest)),
            ThreadSays::AugerFields => Phrase::new(key!("cmd-auger-fields-hint")),
        }
    }

    fn tone(&self) -> Tone {
        match self {
            ThreadSays::Geometry { .. } | ThreadSays::Mate { .. } | ThreadSays::AugerFields => Tone::Info,
            ThreadSays::FitCapped { .. } | ThreadSays::TooWide { .. } => Tone::Refusal,
        }
    }
}

impl Helix {
    /// The words of the plate for the values standing in the box; nothing of the thread until its size reads.
    pub(super) fn says(&self, state: &ToolState, read: &ToolRead<'_>) -> Vec<Notice> {
        if state.choice(&self.kind) == Some(&self.auger) {
            return vec![Notice::of(&ThreadSays::AugerFields)];
        }
        let Some(spec) = self.spec_of(state, read) else { return Vec::new() };
        let geometry = spec.geometry();
        let blanks = spec.blank_diameters();
        let mut says = vec![
            ThreadSays::Geometry {
                pitch: geometry.pitch,
                pitch_diameter: geometry.pitch_diameter,
                minor: geometry.minor,
                depth: geometry.depth,
            },
            ThreadSays::Mate { side: spec.side, this: blanks.this, mating: blanks.mating },
        ];
        if let Some(overflow) = spec.fit_overflow() {
            // the rest is a turn of the diameter: the relief is taken off each side
            let rest = Length::mm(2.0 * spec.radial_relief().mm);
            says.push(ThreadSays::FitCapped { asked: overflow.asked, used: overflow.fits, rest });
        }
        if let Some(overflow) = spec.profile_overflow() {
            says.push(ThreadSays::TooWide {
                width: overflow.groove_width,
                pitch: geometry.pitch,
                deepest: overflow.deepest,
                finest: overflow.finest_pitch,
            });
        }
        says.iter().map(|word| Notice::of(word)).collect()
    }

    /// The thread the box describes as it stands; `None` while its size does not read (no cylinder picked yet, or a
    /// formula with no number).
    pub(super) fn spec_of(&self, state: &ToolState, read: &ToolRead<'_>) -> Option<ThreadSpec> {
        let number = |field: &FieldKey| state.input(field).and_then(|input| read.number(input).ok());
        let t = &self.threads;
        let nominal = number(&t.nominal).or_else(|| self.rim_of(state, read).map(|found| 2.0 * found.radius))?;
        let standard = self.standards.of(state.choice(&self.standard));
        // 0 stands for the standard's number, as the released fields read it
        let pitch = match number(&t.pitch).unwrap_or(fresh::PITCH) {
            given if given != 0.0 => Pitch::Given(Length::mm(given)),
            _ => Pitch::Standard,
        };
        let own = |field: &FieldKey| number(field).filter(|radius| *radius != 0.0).map(Length::mm);
        let range = qymcad_value::CountRange { min: 1, max: qymcad_value::Limits::MAX_HELIX_STARTS };
        let starts = qymcad_value::count_of(number(&t.starts).unwrap_or(fresh::STARTS), range).unwrap_or(1);
        Some(ThreadSpec {
            standard,
            nominal: Length::mm(nominal),
            pitch,
            starts,
            hand: match state.lit(&self.left) {
                Lit::On => Hand::Left,
                Lit::Off => Hand::Right,
            },
            side: if state.choice(&self.side) == Some(&self.internal) {
                ThreadSide::Internal
            } else {
                ThreadSide::External
            },
            fit: Length::mm(number(&t.fit).unwrap_or(fresh::FIT)),
            crest_radius: own(&t.crest),
            root_radius: own(&t.root),
            custom: CustomProfile {
                depth: (standard == ThreadStandard::Custom).then(|| number(&t.depth).map(Length::mm)).flatten(),
                angle: Angle::degrees(number(&t.angle).unwrap_or(fresh::PROFILE_ANGLE)),
            },
        })
    }
}
