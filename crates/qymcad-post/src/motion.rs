//! Rapids, straight feeds and arcs as blocks: which axis words, which motion word, which feed, the arc centre or
//! radius, the plane word, and an arc cut into pieces or spelt out in lines where the controller asks it.
//!
//! One job: one motion of the toolpath -> one or more motion blocks. Every block goes through [`Run::block`], the one
//! place that applies the modal rules, the distance mode and the tool length word, so a rapid, a line, an arc piece
//! and a step of a spelt-out cycle are written by the same rules.

use std::f64::consts::FRAC_PI_2;

use qymcad_curve2::{Arc2, Curve, Ends2};
use qymcad_math::{Length, Point2, Point3};
use qymcad_toolpath::{ArcTo, Motion};
use qymcad_value::{CountRange, Stride, steps_of};

use crate::PostRefusal;
use crate::emit::{ABSOLUTE, Axis, Due, INCREMENTAL, MotionMode, Run, plane_word};
use crate::number::{Places, Same};
use crate::problem::NumberRole;
use crate::schema::{ArcCentre, ArcFallbackFile, ArcPlane, Distance, FirstMove, Repeat, ToolLength};

/// The most pieces one arc is cut into, by its sweep or spelt out in lines. A whole turn at a sag of a micrometre on
/// a radius of a metre is about 1100 chords; ten thousand refuses only a sag no machine holds.
const MAX_ARC_PIECES: u32 = 10_000;

/// The widest piece of an arc written with `R`. Past a quarter turn the chord nears the diameter and the rounding of
/// the end moves the centre a controller solves for by more than the rounding itself; at a half turn R names two
/// centres alike.
const RADIUS_MAX_SWEEP: f64 = FRAC_PI_2;

/// How each axis of a block is written.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum AxisWord {
    /// Not considered: the axis does not move in this block.
    Skip,
    /// Written when its digits change (or always, where the controller repeats every axis).
    IfChanged,
    /// Written whatever its digits: the end of an arc in its plane.
    Always,
}

/// How the three axes of a block are written.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct AxisRule {
    /// X.
    pub(crate) x: AxisWord,
    /// Y.
    pub(crate) y: AxisWord,
    /// Z.
    pub(crate) z: AxisWord,
}

impl AxisRule {
    /// Every axis written when it changes.
    pub(crate) const ALL: AxisRule =
        AxisRule { x: AxisWord::IfChanged, y: AxisWord::IfChanged, z: AxisWord::IfChanged };
    /// X and Y only.
    pub(crate) const PLAN: AxisRule = AxisRule { x: AxisWord::IfChanged, y: AxisWord::IfChanged, z: AxisWord::Skip };
    /// Z only.
    pub(crate) const HEIGHT: AxisRule = AxisRule { x: AxisWord::Skip, y: AxisWord::Skip, z: AxisWord::IfChanged };

    /// The rule of `axis`.
    const fn of(self, axis: Axis) -> AxisWord {
        match axis {
            Axis::X => self.x,
            Axis::Y => self.y,
            Axis::Z => self.z,
        }
    }
}

/// One motion block before it is spelt.
#[derive(Clone, Debug)]
pub(crate) struct MotionBlock {
    /// The motion.
    pub(crate) mode: MotionMode,
    /// Where it ends, in program units.
    pub(crate) to: Point3,
    /// Which axes are written.
    pub(crate) rule: AxisRule,
    /// Words before the motion word (a plane word).
    pub(crate) prefix: Vec<String>,
    /// Words after the axes (the arc centre or radius).
    pub(crate) tail: Vec<String>,
    /// The feed in program units per minute; none for a rapid.
    pub(crate) feed: Option<f64>,
}

impl Run<'_> {
    /// One motion of the toolpath.
    pub(crate) fn motion(&mut self, motion: &Motion) -> Result<(), PostRefusal> {
        match motion {
            Motion::Rapid { to } => self.rapid(self.point_of(*to)),
            Motion::Line { to, feed } => {
                let feed = self.feed_of(*feed)?;
                self.line(self.point_of(*to), feed)
            }
            Motion::Arc { arc, feed } => {
                let feed = self.feed_of(*feed)?;
                self.arc(arc, feed)
            }
        }
    }

    /// A rapid to `to`: the first after a tool change in two blocks, in the order the controller asks.
    pub(crate) fn rapid(&mut self, to: Point3) -> Result<(), PostRefusal> {
        match std::mem::replace(&mut self.first_move, FirstMove::AsWritten) {
            FirstMove::XyThenZ => {
                self.rapid_axes(to, AxisRule::PLAN)?;
                self.rapid_axes(to, AxisRule::HEIGHT)
            }
            FirstMove::ZThenXy => {
                self.rapid_axes(to, AxisRule::HEIGHT)?;
                self.rapid_axes(to, AxisRule::PLAN)
            }
            FirstMove::AsWritten => self.rapid_axes(to, AxisRule::ALL),
        }
    }

    /// A rapid to `to` on the axes `rule` names.
    pub(crate) fn rapid_axes(&mut self, to: Point3, rule: AxisRule) -> Result<(), PostRefusal> {
        let block = MotionBlock { mode: MotionMode::Rapid, to, rule, prefix: Vec::new(), tail: Vec::new(), feed: None };
        self.block(block)
    }

    /// A straight feed to `to` at `feed` program units per minute.
    pub(crate) fn line(&mut self, to: Point3, feed: f64) -> Result<(), PostRefusal> {
        self.first_move = FirstMove::AsWritten;
        let block = MotionBlock {
            mode: MotionMode::Linear,
            to,
            rule: AxisRule::ALL,
            prefix: Vec::new(),
            tail: Vec::new(),
            feed: Some(feed),
        };
        self.block(block)
    }

    /// An arc of the toolpath, in the XY plane (the toolpath turns arcs in no other), at `feed`.
    fn arc(&mut self, arc: &ArcTo, feed: f64) -> Result<(), PostRefusal> {
        self.first_move = FirstMove::AsWritten;
        let plane = ArcPlane::Xy;
        let from = self.place.known().ok_or(PostRefusal::OutOfOrder)?;
        let to = self.point_of(arc.to);
        let ends = Ends2 { start: plan(from), end: plan(to) };
        let turning = Arc2::from_ends(self.plan_of(arc.centre), ends, arc.turn).ok_or(PostRefusal::OutOfOrder)?;
        let controller = self.controller;
        let arcs = &controller.arcs;
        let centre = arcs.centre;
        let writable = centre != ArcCentre::NotWritten && arcs.planes.contains(&plane);
        if !writable {
            return match arcs.fallback {
                ArcFallbackFile::Refuse => Err(PostRefusal::ArcNotWritable { plane }),
                ArcFallbackFile::Lines { sag_mm } => {
                    let sag = self.length_of(sag_mm);
                    self.arc_as_lines(Span { from, to, turning }, Chords { sag, feed })
                }
            };
        }
        let sweep = turning.sweep.radians();
        let widest = match centre {
            ArcCentre::Radius => arcs.max_sweep.min(RADIUS_MAX_SWEEP),
            ArcCentre::Incremental | ArcCentre::Absolute | ArcCentre::NotWritten => arcs.max_sweep,
        };
        let pieces = pieces_of(Stride { span: sweep.abs(), step: widest })?;
        let mode = if sweep > 0.0 { MotionMode::Counter } else { MotionMode::Clockwise };
        for piece in 1..=pieces {
            let end = Span { from, to, turning }.point(PieceOf { piece, pieces });
            let start = plan(self.place.known().ok_or(PostRefusal::OutOfOrder)?);
            let format = self.format(NumberRole::Axis);
            let tail = match centre {
                ArcCentre::Incremental => vec![
                    format!("I{}", self.number(NumberRole::Axis, turning.centre.x - start.x)?),
                    format!("J{}", self.number(NumberRole::Axis, turning.centre.y - start.y)?),
                ],
                ArcCentre::Absolute => vec![
                    format!("I{}", self.number(NumberRole::Axis, format.rounded(turning.centre.x))?),
                    format!("J{}", self.number(NumberRole::Axis, format.rounded(turning.centre.y))?),
                ],
                ArcCentre::Radius => vec![format!("R{}", self.number(NumberRole::Axis, turning.radius)?)],
                ArcCentre::NotWritten => return Err(PostRefusal::ArcNotWritable { plane }),
            };
            let prefix = if self.plane == Some(plane) { Vec::new() } else { vec![plane_word(plane).to_owned()] };
            self.plane = Some(plane);
            let rule = AxisRule { x: AxisWord::Always, y: AxisWord::Always, z: AxisWord::IfChanged };
            self.block(MotionBlock { mode, to: end, rule, prefix, tail, feed: Some(feed) })?;
        }
        Ok(())
    }

    /// An arc spelt out in straight feeds whose chords stand off it by at most `chords.sag`: the arc laid by
    /// [`Curve::polyline`], Z running evenly with the share of the sweep each point stands at.
    fn arc_as_lines(&mut self, span: Span, chords: Chords) -> Result<(), PostRefusal> {
        let Chords { sag, feed } = chords;
        let laid = Curve::Round(span.turning).polyline(Length::mm(sag));
        let most = usize::try_from(MAX_ARC_PIECES).unwrap_or(usize::MAX);
        if laid.len() > most.saturating_add(1) {
            return Err(PostRefusal::ArcTooManyPieces { most: MAX_ARC_PIECES });
        }
        let last = laid.len().saturating_sub(1);
        for (place, point) in laid.iter().enumerate().skip(1) {
            let to = if place == last { span.to } else { span.at(span.turning.share_of(*point)) };
            self.line(to, feed)?;
        }
        Ok(())
    }

    /// One block of `request`: the one place the modal rules, the distance mode and the tool length word apply.
    pub(crate) fn block(&mut self, request: MotionBlock) -> Result<(), PostRefusal> {
        let format = self.format(NumberRole::Axis);
        let incremental = self.controller.distance == Distance::Incremental;
        let unknown =
            Axis::ALL.into_iter().any(|axis| request.rule.of(axis) != AxisWord::Skip && self.place.get(axis).is_none());
        // An incremental program writes a block absolutely where nobody knows where the tool stands: an increment
        // from nowhere is no place. The next block is incremental again.
        let absolute_now = !incremental || unknown;
        let every_axis = self.controller.modal.axes == Repeat::Every;
        let mut axis_words = Vec::new();
        let mut z_written = Due::Done;
        for axis in Axis::ALL {
            let rule = request.rule.of(axis);
            if rule == AxisWord::Skip {
                continue;
            }
            let target = format.rounded(axis.of(request.to));
            let old = self.place.get(axis);
            let changed = old.is_none_or(|old| format.same_digits(Places { old, new: target }) == Same::No);
            if changed || every_axis || rule == AxisWord::Always {
                let value = match old {
                    Some(old) if !absolute_now => target - old,
                    Some(_) | None => target,
                };
                axis_words.push(format!("{}{}", axis.letter(), self.number(NumberRole::Axis, value)?));
                if axis == Axis::Z {
                    z_written = Due::Now;
                }
            }
            self.place.set(axis, target);
        }
        if axis_words.is_empty() && request.tail.is_empty() {
            return Ok(());
        }
        let mut words = request.prefix;
        if absolute_now && incremental {
            words.push(ABSOLUTE.to_owned());
        }
        if self.controller.modal.motion == Repeat::Every || self.motion != Some(request.mode) {
            words.push(self.motion_word(request.mode));
        }
        self.motion = Some(request.mode);
        let mut length_words = Vec::new();
        if z_written == Due::Now
            && let ToolLength::WithFirstZ { code, letter } = &self.controller.tool_change.length
            && let Some(tool) = self.length.take()
        {
            words.push(code.clone());
            length_words.push(format!("{letter}{tool}"));
        }
        words.extend(axis_words);
        words.extend(length_words);
        words.extend(request.tail);
        if let Some(feed) = request.feed {
            let digits = self.number(NumberRole::Feed, feed)?;
            if self.controller.modal.feed == Repeat::Every || self.feed.as_deref() != Some(digits.as_str()) {
                words.push(format!("F{digits}"));
            }
            self.feed = Some(digits);
        }
        self.writer.block(&words)?;
        if absolute_now && incremental {
            self.writer.block(&[INCREMENTAL.to_owned()])?;
        }
        Ok(())
    }

    /// The controller's word of `mode`.
    fn motion_word(&self, mode: MotionMode) -> String {
        let words = &self.controller.motion;
        match mode {
            MotionMode::Rapid => words.rapid.clone(),
            MotionMode::Linear => words.linear.clone(),
            MotionMode::Clockwise => words.clockwise.clone(),
            MotionMode::Counter => words.counter.clone(),
        }
    }
}

/// One piece of an arc cut into even pieces: its place, from 1, and how many there are.
#[derive(Clone, Copy, Debug)]
struct PieceOf {
    piece: u32,
    pieces: u32,
}

/// How an arc is spelt out in straight feeds: the most a chord stands off the arc, and the feed per minute.
#[derive(Clone, Copy, Debug)]
struct Chords {
    sag: f64,
    feed: f64,
}

/// An arc between two points of space: the arc seen from above in program units and the ends, Z running evenly
/// with the share of the sweep.
#[derive(Clone, Copy, Debug)]
struct Span {
    from: Point3,
    to: Point3,
    turning: Arc2,
}

impl Span {
    /// The place at `share` of the sweep, 0 at the start and 1 at the end ([`Curve::at`]).
    fn at(self, share: f64) -> Point3 {
        let flat = Curve::Round(self.turning).at(share);
        Point3 { x: flat.x, y: flat.y, z: self.from.z + (self.to.z - self.from.z) * share }
    }

    /// The end of piece `of.piece` of `of.pieces`; the last is the exact end of the arc.
    fn point(self, of: PieceOf) -> Point3 {
        let PieceOf { piece, pieces } = of;
        if piece >= pieces { self.to } else { self.at(f64::from(piece) / f64::from(pieces)) }
    }
}

/// The fewest pieces no wider than `stride.step` an arc of `stride.span` is cut into ([`steps_of`]).
fn pieces_of(stride: Stride) -> Result<u32, PostRefusal> {
    steps_of(stride, CountRange { min: 1, max: MAX_ARC_PIECES })
        .ok_or(PostRefusal::ArcTooManyPieces { most: MAX_ARC_PIECES })
}

/// A point of space seen from above.
const fn plan(point: Point3) -> Point2 {
    Point2 { x: point.x, y: point.y }
}
