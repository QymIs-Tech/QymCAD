//! The form of a cutter a surface is touched by: one family for every cutter of the program - a flat, a round corner
//! about it, a flank rising from the corner, a rim - closed under the two things done to it: the leave of a pass (the
//! form grown or shrunk by a distance on every side) and the reach of a whole cell of places (the form wider or
//! narrower by a distance). The one job owned here: how high the form stands off its axis, and where on a line or a
//! plane it touches first.
//!
//! The height over the bottom never falls and never bends down going out from the axis, so of a triangle held against
//! it the height left under the bottom is a concave function: it has one top, found in closed form or by one bracket,
//! and a top outside a segment is held to the nearer end of it.

use qymcad_math::Length;

use crate::closing::{Turn, last_held};
use crate::sweep::{Bottom, CutterSwept};

/// Steps of the bracket the touch of a round corner about a flat is closed by. Over 20000 random lines on a corner of
/// 2 mm it took 5 on the average and 12 at most (16 and 21 with the end that stays merely halved); 40 are never spent.
const CLOSING_STEPS: usize = 40;
/// How near the place of a touch is found, as a share of the form: the height there is off by the square of it, 1e-11
/// mm of a cutter of 10 mm.
const CLOSED_WITHIN: f64 = 1e-6;
/// How many heights of a blocking point the room between two tries is weighed at ([`TouchForm::room`]).
const WEIGHED: u32 = 64;
/// How near that room is found, as a share of the reach of the form.
const ROOM_SHARE: f64 = 1e-12;
/// A form narrower than this is no cutter, mm: the smallest feature the program draws.
const NARROWEST: f64 = 1e-3;

/// HOW MUCH A PASS LEAVES ON THE PART. The same on both is an offset of the surface, exact on every slope; where the
/// two differ the smaller one is that offset and the rest is added sideways or in height alone, so a wall keeps `side`,
/// a floor keeps `floor`, and a slope no less than the smaller. Below zero the cutter goes into the part by as much.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Leave {
    /// Off the walls.
    pub side: Length,
    /// Off the floors.
    pub floor: Length,
}

impl Leave {
    /// Nothing left.
    pub const NONE: Leave = Leave { side: Length::mm(0.0), floor: Length::mm(0.0) };

    /// The same left everywhere: an offset of the surface.
    #[must_use]
    pub const fn even(by: Length) -> Leave {
        Leave { side: by, floor: by }
    }
}

/// The form of a cutter with what it leaves, about its axis.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct TouchForm {
    /// How far off the axis the corner is centred: the radius of the flat; below zero for a form made narrower than it.
    ring: f64,
    /// The radius of the corner; zero for a sharp one.
    corner: f64,
    /// The flank over the corner; `None` where the wall of a cylinder stands on the corner.
    flank: Option<Flank>,
    /// The height of the tip of the cutter over the bottom of the form, mm.
    lift: f64,
    /// Where the corner ends off the axis; worked out from the rest ([`TouchForm::measured`]).
    corner_end: f64,
}

/// The flank of a cone.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Flank {
    /// How much it rises for every mm out.
    rise: f64,
    /// The radius of the cutter, where the flank ends.
    radius: f64,
    /// The rounding of its upper end: what is left, laid round the edge of the cone.
    rim: f64,
    /// Its lean, worked out from its rise once: a height is read millions of times.
    lean: Lean,
}

/// A place along a line held against a form: how far the line passes from the axis, and how steep it climbs.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Climb {
    /// How far the line passes from the axis, mm.
    pub(crate) aside: f64,
    /// How much it climbs for every mm along it, not below zero.
    pub(crate) slope: f64,
}

/// A round of a form: a circle of `radius` whose centre stands `ring` off the axis.
#[derive(Clone, Copy, Debug)]
struct Round {
    ring: f64,
    radius: f64,
}

/// A run along a line, from the foot of the axis out.
#[derive(Clone, Copy, Debug)]
struct Along {
    low: f64,
    high: f64,
}

/// Which end of a bracket the last step left where it was.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Stayed {
    Neither,
    Low,
    High,
}

/// The sine and the cosine of the angle a slope makes with the level.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Lean {
    sine: f64,
    cosine: f64,
}

/// The lean of a slope of `rise`.
fn lean(rise: f64) -> Lean {
    let long = (rise * rise + 1.0).sqrt();
    Lean { sine: rise / long, cosine: 1.0 / long }
}

impl Climb {
    /// How far along the line the circle of `radius` about the axis is met; zero where the line passes it by.
    fn met(self, radius: f64) -> f64 {
        let radius = radius.max(0.0);
        (radius * radius - self.aside * self.aside).max(0.0).sqrt()
    }

    /// How far off the axis the line is, `at` along it.
    fn off(self, at: f64) -> f64 {
        (self.aside * self.aside + at * at).sqrt()
    }

    /// How much of a step along the line goes straight out from the axis, `at` along it.
    fn outward(self, at: f64) -> f64 {
        let off = self.off(at);
        if off > 0.0 { at / off } else { 1.0 }
    }
}

impl TouchForm {
    /// The form of `cutter` leaving `leave`; `None` where nothing of the cutter is left, or a size is not a number.
    pub(crate) fn of(cutter: CutterSwept, leave: Leave) -> Option<TouchForm> {
        let bare = TouchForm::bare(cutter);
        let even = leave.side.mm.min(leave.floor.mm);
        let grown = bare.grown(even).wider(leave.side.mm - even);
        let form = TouchForm { lift: grown.lift + leave.floor.mm - even, ..grown };
        let sound = [form.ring, form.corner, form.lift, form.reach(), form.over(form.reach())];
        (sound.iter().all(|size| size.is_finite()) && form.reach() > NARROWEST).then_some(form)
    }

    /// The form of a cutter that leaves nothing.
    pub(crate) fn bare(cutter: CutterSwept) -> TouchForm {
        let radius = cutter.radius.mm;
        let cone = |ring: f64, corner: f64, rise: f64| {
            // a corner that reaches the side before its flank begins has no flank
            let lean = lean(rise);
            let flank =
                (rise > 0.0 && ring + corner * lean.sine < radius).then_some(Flank { rise, radius, rim: 0.0, lean });
            let ring = if flank.is_some() { ring } else { radius - corner };
            TouchForm { ring, corner, flank, lift: 0.0, corner_end: 0.0 }
        };
        let form = match cutter.bottom {
            Bottom::Flat => cone(radius, 0.0, 0.0),
            Bottom::Rounded { corner } => cone(radius - corner.mm, corner.mm, 0.0),
            Bottom::Pointed { tip, rise } => cone(tip.mm, 0.0, rise),
            Bottom::Tapered { flat, corner, rise } => cone(flat.mm, corner.mm, rise),
        };
        form.measured()
    }

    /// The form with where its corner ends worked out from its sizes.
    fn measured(self) -> TouchForm {
        let sine = self.flank.map_or(1.0, |flank| flank.lean.sine);
        TouchForm { corner_end: self.ring + self.corner * sine, ..self }
    }

    /// The form grown by `by` on every side - what a ball of `by` rolled round it covers - or, below zero, what stays
    /// of it that far inside. Its bottom moves by as much, which the lift gives back to the tip.
    fn grown(self, by: f64) -> TouchForm {
        let flank = |flank: Flank| Flank { radius: flank.radius + by.min(0.0), rim: by.max(0.0), ..flank };
        let moved = TouchForm { flank: self.flank.map(flank), lift: self.lift + by, ..self };
        if self.corner + by >= 0.0 {
            return TouchForm { corner: self.corner + by, ..moved }.measured();
        }
        // the corner is gone, and the flat is cut shorter by the wall or the flank drawn in over it
        let past = -(self.corner + by);
        let Some(flank) = self.flank else {
            return TouchForm { ring: self.ring - past, corner: 0.0, ..moved }.measured();
        };
        let drawn_in = past / flank.lean.cosine;
        let ring = self.ring - (drawn_in - past) / flank.rise;
        // where the flat is gone too, the flank ends in a point higher up
        let point = (-ring * flank.rise).max(0.0);
        TouchForm { ring: ring.max(0.0), corner: 0.0, lift: moved.lift - point, ..moved }.measured()
    }

    /// The form with all of it `by` further from the axis: what the form covers from any place within `by` of its own.
    /// Below zero, `by` nearer: what it covers from every one of them.
    pub(crate) fn wider(self, by: f64) -> TouchForm {
        let flank = |flank: Flank| Flank { radius: flank.radius + by, ..flank };
        TouchForm { ring: self.ring + by, flank: self.flank.map(flank), corner_end: self.corner_end + by, ..self }
    }

    /// How far off its axis the form reaches.
    pub(crate) fn reach(&self) -> f64 {
        self.flank.map_or(self.ring + self.corner, |flank| flank.radius + flank.rim)
    }

    /// How high the tip of the cutter stands over the bottom of the form.
    pub(crate) fn lift(&self) -> f64 {
        self.lift
    }

    /// HOW HIGH THE FORM STANDS over its bottom `off` the axis, `off` within its reach.
    pub(crate) fn over(&self, off: f64) -> f64 {
        let past = off - self.ring;
        if past <= 0.0 {
            return 0.0;
        }
        let end = self.corner_end;
        let round = |past: f64, radius: f64| {
            let past = past.min(radius);
            // the same as radius - root, with nothing lost where the two are near
            if radius > 0.0 { past * past / (radius + (radius * radius - past * past).sqrt()) } else { 0.0 }
        };
        let Some(flank) = self.flank.filter(|_| off > end) else { return round(past, self.corner) };
        let Lean { sine, cosine } = flank.lean;
        let foot = round(self.corner * sine, self.corner);
        let top = flank.radius + flank.rim * sine;
        let straight = foot + flank.rise * (off.min(top) - end);
        if off <= top {
            return straight;
        }
        straight + flank.rim * cosine - flank.rim + round(off - flank.radius, flank.rim)
    }

    /// HOW WIDE THE FORM IS `height` over its bottom: the farthest off the axis it stands no higher than that, at most
    /// its reach. [`TouchForm::over`] turned about.
    pub(crate) fn wide_at(&self, height: f64) -> f64 {
        let round = |height: f64, radius: f64| {
            let height = height.clamp(0.0, radius);
            (height * (2.0 * radius - height)).sqrt()
        };
        let Some(flank) = self.flank else { return self.ring + round(height, self.corner) };
        let Lean { sine, cosine } = flank.lean;
        let foot = self.over(self.corner_end);
        if height <= foot {
            return self.ring + round(height, self.corner);
        }
        let top = flank.radius + flank.rim * sine;
        let straight = self.corner_end + (height - foot) / flank.rise;
        if straight <= top {
            return straight;
        }
        let over = height - self.over(top);
        flank.radius + round(over + flank.rim * (1.0 - cosine), flank.rim)
    }

    /// HOW STEEP THE FORM RISES at `off` from the axis, mm for a mm out; the steeper side of a sharp corner. `None`
    /// where it stands upright.
    pub(crate) fn slope(&self, off: f64) -> Option<f64> {
        let past = off - self.ring;
        let round = |past: f64, radius: f64| (past < radius).then(|| past / (radius * radius - past * past).sqrt());
        if past < 0.0 {
            return Some(0.0);
        }
        match self.flank {
            Some(flank) if off >= self.corner_end => {
                if off <= flank.radius + flank.rim * flank.lean.sine {
                    Some(flank.rise)
                } else {
                    round(off - flank.radius, flank.rim)
                }
            }
            Some(_) | None => round(past, self.corner),
        }
    }

    /// HOW FAR OFF THE AXIS A PLANE THAT CLIMBS `slope` TOUCHES THE FORM, uphill of the axis.
    pub(crate) fn plane_touch(&self, slope: f64) -> f64 {
        if slope <= 0.0 {
            return 0.0;
        }
        let sine = lean(slope).sine;
        let off = match self.flank {
            Some(flank) if slope >= flank.rise => flank.radius + flank.rim * sine,
            Some(_) | None => self.ring + self.corner * sine,
        };
        off.max(0.0)
    }

    /// WHERE A LINE TOUCHES THE FORM: how far up it from the foot of the axis, mm. Of all the places of the line under
    /// the form the one the form stands on.
    pub(crate) fn line_touch(&self, line: Climb) -> f64 {
        let Climb { aside, slope } = line;
        if slope <= 0.0 {
            return 0.0;
        }
        let flat = line.met(self.ring);
        let end = self.corner_end;
        let bent = line.met(end);
        let rise = self.flank.map(|flank| flank.rise);
        // the corner holds the touch when it is as steep as the line before it ends
        if self.corner > 0.0 && end > aside && rise.is_none_or(|rise| rise * line.outward(bent) >= slope) {
            let round = Round { ring: self.ring, radius: self.corner };
            return round.touch(line, Along { low: flat, high: bent });
        }
        let Some(flank) = self.flank else { return flat };
        if flank.rise * line.outward(bent) >= slope {
            return bent;
        }
        let top = line.met(flank.radius + flank.rim * flank.lean.sine);
        if flank.rise * line.outward(top) >= slope {
            // a line past a cone: as steep as the line where the way out turns enough along it
            return (slope * aside / (flank.rise * flank.rise - slope * slope).sqrt()).clamp(bent, top);
        }
        if flank.rim <= 0.0 {
            return top;
        }
        let round = Round { ring: flank.radius, radius: flank.rim };
        round.touch(line, Along { low: top, high: line.met(self.reach()) })
    }

    /// THE ROOM BETWEEN TWO TRIES: how far apart the places a form is tried at may stand so that what is missed between
    /// them goes into the part by `within` at most, sideways or in height, whichever is less. Told as the half of that
    /// distance: every place of a triangle of tried places of a cell of this half diagonal, or of a level run of twice
    /// it, is as good as tried.
    ///
    /// A point of the part keeps the axis of the form out of a circle round it. A place inside the circle with tried
    /// places round it outside of the circle stands at a distance from the point whose square is less than that of the
    /// circle by the square of the half diagonal at most. The heights of the point are weighed one by one, from the
    /// lowest circle to the widest one.
    pub(crate) fn room(&self, within: f64) -> f64 {
        let reach = self.reach();
        let goes_in = |circle: f64, half: f64| {
            let near = (circle * circle - half * half).max(0.0).sqrt();
            let aside = circle - near;
            // over the widest circle the wall of the form stands: nothing but the way aside gets it out
            if circle >= reach { aside } else { aside.min(self.over(circle) - self.over(near)) }
        };
        let holds = |half: f64| {
            (1..=WEIGHED)
                .map(|step| f64::from(step) / f64::from(WEIGHED))
                .flat_map(|share| [share * reach, share * share * half * 4.0])
                .all(|circle| goes_in(circle.min(reach), half) <= within)
        };
        last_held(Turn { holds: 0.0, not: reach }, reach * ROOM_SHARE, holds)
    }
}

impl CutterSwept {
    /// How far off its axis its bottom stands `height` over its lowest, at most its radius; nothing for a cutter of no
    /// size.
    pub(crate) fn wide_at(self, height: f64) -> f64 {
        TouchForm::of(self, Leave::NONE).map_or(0.0, |form| form.wide_at(height))
    }
}

impl Round {
    /// Where within `run` along `line` the round is as steep as the line: past the low end it is flatter, before the
    /// high one steeper; an end of the run where it is not. By the false position after Anderson and Bjorck.
    fn touch(self, line: Climb, run: Along) -> f64 {
        let Climb { aside, slope } = line;
        let Round { ring, radius } = self;
        if ring == 0.0 {
            // a ball: the touch of a line on a circle
            let across = (radius * radius - aside * aside).max(0.0).sqrt();
            return (across * lean(slope).sine).clamp(run.low, run.high);
        }
        // above zero where the round is steeper than the line; both sides multiplied by the root, never infinite
        let steeper = |at: f64| {
            let past = line.off(at) - ring;
            past * line.outward(at) - slope * (radius * radius - past * past).max(0.0).sqrt()
        };
        let Along { mut low, mut high } = run;
        let mut under = steeper(low);
        let mut above = steeper(high);
        if under >= 0.0 {
            return low;
        }
        if above <= 0.0 {
            return high;
        }
        let near = CLOSED_WITHIN * (ring.abs() + radius);
        let mut stayed = Stayed::Neither;
        for _ in 0..CLOSING_STEPS {
            let at = (low * above - high * under) / (above - under);
            let value = steeper(at);
            // an end that stays twice is taken for lower than it reads, by how much the other one fell
            let weigh = |was: f64| if value / was < 1.0 { 1.0 - value / was } else { 0.5 };
            let moved = if value < 0.0 {
                above *= if stayed == Stayed::High { weigh(under) } else { 1.0 };
                stayed = Stayed::High;
                under = value;
                at - std::mem::replace(&mut low, at)
            } else {
                under *= if stayed == Stayed::Low { weigh(above) } else { 1.0 };
                stayed = Stayed::Low;
                above = value;
                std::mem::replace(&mut high, at) - at
            };
            if moved <= near || high - low <= near {
                return at;
            }
        }
        f64::midpoint(low, high)
    }
}
