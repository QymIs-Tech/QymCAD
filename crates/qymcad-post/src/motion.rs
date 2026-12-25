//! Rapids, straight feeds and arcs as blocks: which axis words, which motion word, which feed, the arc centre or
//! radius, the plane word, and an arc cut into pieces or spelt out in lines where the controller asks it.
//!
//! One job: one motion of the toolpath -> one or more motion blocks. Every block goes through [`Run::block`], the one
//! place that applies the modal rules, the distance mode and the tool length word, so a rapid, a line, an arc piece
//! and a step of a spelt-out cycle are written by the same rules.

use std::f64::consts::{FRAC_PI_2, PI};

use qymcad_curve2::Curve;
use qymcad_math::{Length, Point2, Point3, tol};
use qymcad_toolpath::{ArcTo, Helix, Motion};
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

/// The longest chord of an arc written as a straight feed, in units of the last digit. The ends of an arc are rounded
/// by half a unit each, so a controller reading a chord of a unit or two may find no travel, or a hair of it backwards,
/// and go round a whole turn; past ten units the travel is the arc's own.
const STRAIGHT_UNITS: f64 = 10.0;

/// The farthest an arc written as a straight feed stands off its chord, in units of the last digit: no farther than its
/// ends are rounded by. A short arc standing off farther turns by an eighth of a turn or more, which no rounding
/// undoes.
const STRAIGHT_OFF_UNITS: f64 = 1.0;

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
        // compensation goes on and off along a straight feed alone
        if !self.compensation.is_empty() && !matches!(motion, Motion::Line { .. }) {
            return Err(PostRefusal::OutOfOrder);
        }
        let from = self.laid.take().or(self.place.known());
        self.laid = Some(self.point_of(motion.to()));
        match motion {
            Motion::Rapid { to } => self.rapid(self.point_of(*to)),
            Motion::Line { to, feed } => {
                let feed = self.feed_of(*feed)?;
                self.line(self.point_of(*to), feed)
            }
            Motion::Arc { arc, feed } => {
                let feed = self.feed_of(*feed)?;
                self.arc(ArcFrom { from: from.ok_or(PostRefusal::OutOfOrder)?, arc: *arc }, feed)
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
            prefix: std::mem::take(&mut self.compensation),
            tail: Vec::new(),
            feed: Some(feed),
        };
        self.block(block)
    }

    /// An arc of the toolpath, in the XY plane (the toolpath turns arcs in no other), at `feed`. How far it turns is
    /// read from where the toolpath starts it, not from the rounded place the controller stands at: past the end of a
    /// short arc that place would turn it a whole circle.
    fn arc(&mut self, asked: ArcFrom, feed: f64) -> Result<(), PostRefusal> {
        let ArcFrom { from, arc } = asked;
        self.first_move = FirstMove::AsWritten;
        let plane = ArcPlane::Xy;
        let to = self.point_of(arc.to);
        let asked = ArcTo { to, centre: self.plan_of(arc.centre), turn: arc.turn };
        let helix = Helix::new(from, &asked).ok_or(PostRefusal::OutOfOrder)?;
        let turning = helix.round();
        let controller = self.controller;
        let arcs = &controller.arcs;
        let centre = arcs.centre;
        let writable = centre != ArcCentre::NotWritten && arcs.planes.contains(&plane);
        if !writable {
            return match arcs.fallback {
                ArcFallbackFile::Refuse => Err(PostRefusal::ArcNotWritable { plane }),
                ArcFallbackFile::Lines { sag_mm } => {
                    let sag = self.length_of(sag_mm);
                    self.arc_as_lines(helix, Chords { sag, feed })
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
            let end = end_of(helix, PieceOf { piece, pieces });
            let start = self.place.known().ok_or(PostRefusal::OutOfOrder)?.flat();
            let piece =
                PieceArc { start, end: end.flat(), radius: turning.radius, sweep: sweep.abs() / f64::from(pieces) };
            if self.goes_straight(piece) {
                self.line(end, feed)?;
                continue;
            }
            let tail =
                self.centre_words(centre, CentreFrom { start, centre: turning.centre, radius: turning.radius })?;
            let prefix = if self.plane == Some(plane) { Vec::new() } else { vec![plane_word(plane).to_owned()] };
            self.plane = Some(plane);
            let rule = AxisRule { x: AxisWord::Always, y: AxisWord::Always, z: AxisWord::IfChanged };
            self.block(MotionBlock { mode, to: end, rule, prefix, tail, feed: Some(feed) })?;
        }
        Ok(())
    }

    /// Whether the piece `of` of an arc is so short that the digits of its ends may turn it back or away to nothing,
    /// and so flat that a straight feed is the same way to the last digit.
    fn goes_straight(&self, of: PieceArc) -> bool {
        let PieceArc { start, end, radius, sweep } = of;
        let format = self.format(NumberRole::Axis);
        let chord = Point2 { x: format.rounded(end.x), y: format.rounded(end.y) }.distance(start);
        let off = radius * (1.0 - (sweep / 2.0).cos());
        sweep < PI && chord <= STRAIGHT_UNITS * format.unit() && off <= STRAIGHT_OFF_UNITS * format.unit()
    }

    /// The words that give the centre of an arc as `centre` asks.
    fn centre_words(&self, centre: ArcCentre, of: CentreFrom) -> Result<Vec<String>, PostRefusal> {
        let format = self.format(NumberRole::Axis);
        let word =
            |letter: &str, value: f64| self.number(NumberRole::Axis, value).map(|digits| format!("{letter}{digits}"));
        match centre {
            ArcCentre::Incremental => {
                Ok(vec![word("I", of.centre.x - of.start.x)?, word("J", of.centre.y - of.start.y)?])
            }
            ArcCentre::Absolute => {
                Ok(vec![word("I", format.rounded(of.centre.x))?, word("J", format.rounded(of.centre.y))?])
            }
            ArcCentre::Radius => Ok(vec![word("R", of.radius)?]),
            ArcCentre::NotWritten => Err(PostRefusal::ArcNotWritable { plane: ArcPlane::Xy }),
        }
    }

    /// An arc spelt out in straight feeds whose chords stand off it by at most `chords.sag`, never finer than
    /// [`tol::SAG_MIN`]: the arc laid by
    /// [`Curve::polyline`], Z running evenly with the share of the sweep each point stands at.
    fn arc_as_lines(&mut self, helix: Helix, chords: Chords) -> Result<(), PostRefusal> {
        let Chords { sag, feed } = chords;
        let laid = Curve::Round(helix.round()).polyline(Length::mm(sag.max(tol::SAG_MIN.mm)));
        let most = usize::try_from(MAX_ARC_PIECES).unwrap_or(usize::MAX);
        if laid.len() > most.saturating_add(1) {
            return Err(PostRefusal::ArcTooManyPieces { most: MAX_ARC_PIECES });
        }
        let last = laid.len().saturating_sub(1);
        for (place, point) in laid.iter().enumerate().skip(1) {
            let to = if place == last { helix.to() } else { helix.at(helix.round().share_of(*point)) };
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
            // compensation goes on and off along a feed that moves: put onto the next one, it would lead into the part
            return if request.prefix.is_empty() { Ok(()) } else { Err(PostRefusal::CompensationNoRoom) };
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

/// An arc of the toolpath and where the toolpath starts it, in program units.
#[derive(Clone, Copy, Debug)]
struct ArcFrom {
    from: Point3,
    arc: ArcTo,
}

/// One piece of an arc as it is judged: where the controller stands, where the piece ends, its radius and how far it
/// turns, radians.
#[derive(Clone, Copy, Debug)]
struct PieceArc {
    start: Point2,
    end: Point2,
    radius: f64,
    sweep: f64,
}

/// What the centre of an arc is given from: where the controller stands, the centre and the radius.
#[derive(Clone, Copy, Debug)]
struct CentreFrom {
    start: Point2,
    centre: Point2,
    radius: f64,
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

/// The end of piece `of.piece` of `of.pieces` of `helix`; the last is the exact end of the arc.
fn end_of(helix: Helix, of: PieceOf) -> Point3 {
    let PieceOf { piece, pieces } = of;
    if piece >= pieces { helix.to() } else { helix.at(f64::from(piece) / f64::from(pieces)) }
}

/// The fewest pieces no wider than `stride.step` an arc of `stride.span` is cut into ([`steps_of`]).
fn pieces_of(stride: Stride) -> Result<u32, PostRefusal> {
    steps_of(stride, CountRange { min: 1, max: MAX_ARC_PIECES })
        .ok_or(PostRefusal::ArcTooManyPieces { most: MAX_ARC_PIECES })
}
