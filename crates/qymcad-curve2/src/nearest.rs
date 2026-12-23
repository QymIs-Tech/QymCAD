//! The place of a curve nearest a point, and the marked places a person snaps to: quadrants and the point half way
//! along. One door for "nearest point on a curve" ([`Curve::nearest`]); every mark here is found through it.

use qymcad_math::{Box2, Bracket, Length, Point2, Tried, Vec2, golden_least, tol};

use crate::{Curve, Segment2, Span, Sweep};

/// How many even places of each span of a spline the search for the nearest place starts from.
const NEAR_LOOKS: u32 = 8;

/// How many even places of a curve, at the least, the search for the nearest place starts from.
const NEAR_LOOKS_LEAST: u32 = 64;

/// How many fine steps each stretch between two even places is looked at in.
const FINE_LOOKS: u32 = 32;

/// How many Newton steps polish a nearest place, and how many times a step that would stand farther is halved.
const POLISH_STEPS: u32 = 30;

/// The step of the parameter below which polishing stops. A step that stands no nearer is still taken: next to the
/// nearest place the distance is flat to its last bit over some 1e-7 mm along the curve, and steps that had to come
/// strictly nearer stopped at the edge of that flat, 2.2e-7 mm from where the derivative of the distance is nought.
const POLISH_LEAST: f64 = 1e-14;

/// How the steps toward a foot on a curve are taken.
#[derive(Clone, Copy)]
enum Way {
    /// Along the descent of the distance, even where the curve bends away from the point: the nearest place.
    Descent,
    /// As Newton's method gives them: the place where the distance stops changing.
    Newton,
}

/// Where the search for a foot starts and how it steps.
#[derive(Clone, Copy)]
struct Seek {
    start: f64,
    way: Way,
}

/// A stretch of a curve between two even places: its chord, and how far its two places stand from the point sought.
struct Stretch {
    run: Span,
    chord: f64,
    off_from: f64,
    off_to: f64,
}

/// How many even places a curve is looked along for where it runs along a line.
const ALONG_LOOKS: u32 = 64;

/// How many golden sections narrow the place where a curve runs along a line: 40 shrink the bracket by 0.618^40,
/// below 1e-8 of the spacing of the even places.
const GOLDEN_STEPS: usize = 40;

/// How far past the ends of a line drawn by a curve the place the curve runs along it may stand, in lengths of the
/// line: a tenth, so a line drawn a little short of the place it touches still counts.
const PAST_THE_LINE: f64 = 0.1;

/// A place on a curve: its parameter and the point there.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct At {
    /// The parameter.
    pub t: f64,
    /// The point.
    pub point: Point2,
}

impl Curve {
    /// The place of the curve nearest to `p`: exact for a line and a circle or arc; for an ellipse or a spline found
    /// among even places and polished by Newton steps on the derivative of the distance.
    #[must_use]
    pub fn nearest(&self, p: Point2) -> At {
        let t = match self {
            Curve::Line(s) => s.nearest_share(p),
            Curve::Round(arc) => {
                let inside = arc.share_of(p);
                match arc.sweep {
                    Sweep::Whole => inside,
                    Sweep::Part(_) => {
                        if inside <= 1.0 {
                            inside
                        } else if p.distance(self.at(0.0)) <= p.distance(self.at(1.0)) {
                            0.0
                        } else {
                            1.0
                        }
                    }
                }
            }
            Curve::Oval(_) | Curve::Spline(_) => self.end_at(p).unwrap_or_else(|| self.nearest_sampled(p)),
        };
        At { t, point: self.at(t) }
    }

    /// The parameter of the end of an open curve standing at `p` to the last bit: no place is nearer. The curves of a
    /// drawing follow on end to end, and half the ends asked of a neighbour are its own.
    fn end_at(&self, p: Point2) -> Option<f64> {
        let ends = self.ends()?;
        let range = self.range();
        if ends.start.distance(p) <= 0.0 { Some(range.from) } else { (ends.end.distance(p) <= 0.0).then_some(range.to) }
    }

    /// THE PLACE OF THE CURVE NEAREST `p`, where it stands within `within` of it; `None` where the curve is farther
    /// off. A point farther than that from the box no place of the curve leaves is answered without a search:
    /// what a pick or a snap asks of every curve of a drawing on every move of the pointer.
    #[must_use]
    pub fn nearest_within(&self, p: Point2, within: Length) -> Option<At> {
        let away = match self {
            Curve::Spline(b) => Box2::of_points(b.poles().iter().copied()).distance(p),
            Curve::Oval(oval) => p.distance(oval.centre) - oval.major.length() - oval.minor.length(),
            Curve::Line(_) | Curve::Round(_) => 0.0,
        };
        if away > within.mm + tol::SAME_POINT.mm {
            return None;
        }
        Some(self.nearest(p)).filter(|at| at.point.distance(p) <= within.mm)
    }

    /// The nearest of even places along the curve, polished. Every stretch between two even places that may hold the
    /// nearest place is looked at finely and polished from its fine dips and from its two places, and the nearest
    /// answer taken. A stretch is taken to hold it when the curve there, read as lying within the longest chord
    /// between two even places of both its places, can come nearer than the nearest even place (a loop longer than
    /// that chord between two places is not bounded so). At a bend as tight as the spacing the distance
    /// dips twice between two even places (a point 3 off a spline, polished from the even places alone, came to a dip
    /// 3.31 off and not to the one 3.007 off), at a notch the nearest even place lies beside the stretch the curve is
    /// nearest in, and where a spline of 40 nodes passes a point of its own twice the third stretch by the distance of
    /// its places held the point (a search from the two nearest stretches answers 1.36 off).
    fn nearest_sampled(&self, p: Point2) -> f64 {
        let range = self.range();
        let stretches = self.stretches_near(p);
        let step = stretches.iter().map(|stretch| stretch.chord).fold(0.0, f64::max);
        let nearest =
            stretches.iter().map(|stretch| stretch.off_from.min(stretch.off_to)).fold(f64::INFINITY, f64::min);
        // the stretch between two even places may hold the nearest place when the curve there, within `step`
        // of both its places, can come nearer than the nearest even place: a point between two places on a run where
        // the distance only rises (a curve looping round the point) shows no dip at either, and a search from the
        // dips alone answers 0.289 off, from the dip of another stretch
        // A point past an end of the curve on the line of its longest stretch meets the bound exactly, and a point
        // 2.6e-13 mm past it lost the one stretch to the rounding: the bound is held within one point.
        let near = nearest + tol::SAME_POINT.mm;
        let gaps: Vec<Span> = stretches
            .iter()
            .filter(|stretch| 0.5 * (stretch.off_from + stretch.off_to - step) <= near)
            .map(|stretch| stretch.run)
            .collect();
        let distance_at = |t: f64| self.at(t).distance(p);
        // Where a spline turns back at a near cusp (its speed 8 against 690 either side) it runs back within 0.022 mm
        // of its own leg: the distance dips twice among the fine places, the fine place on the far leg (0.024 off)
        // stood nearer than the one on the point's leg (0.056 off), and a point of the curve polished from the nearer
        // alone answers 0.0217 off. So every fine dip within the longest fine step of the nearest is a seed. Each gap
        // is looked at finely on its own stretch and seeded from its two places: over the solver's matrix of kinds a
        // look polishes 5.9 seeds.
        let finely = |gap: Span| -> Vec<f64> {
            let fine = (gap.to - gap.from) / f64::from(FINE_LOOKS);
            let seeds: Vec<f64> = (0..=FINE_LOOKS).map(|k| self.held(gap.from + fine * f64::from(k))).collect();
            let at: Vec<Point2> = seeds.iter().map(|t| self.at(*t)).collect();
            let fine_off: Vec<f64> = at.iter().map(|q| q.distance(p)).collect();
            let fine_step = at.windows(2).map(|w| w[0].distance(w[1])).fold(0.0, f64::max);
            let fine_dips = dips(&fine_off);
            let nearest_fine = fine_dips.iter().map(|k| fine_off[*k]).fold(f64::INFINITY, f64::min);
            fine_dips.into_iter().filter(|k| fine_off[*k] <= nearest_fine + fine_step).map(|k| seeds[k]).collect()
        };
        // neighbouring gaps share a place: each seed is polished once
        let mut seeds: Vec<f64> = gaps
            .iter()
            .flat_map(|gap| {
                let mut seeds = finely(*gap);
                seeds.extend([gap.from, gap.to]);
                seeds
            })
            .collect();
        seeds.sort_by(f64::total_cmp);
        seeds.dedup();
        let answers: Vec<f64> = seeds.iter().map(|seed| self.polish(p, *seed)).collect();
        let nearest_answer = answers.iter().map(|t| distance_at(*t)).fold(f64::INFINITY, f64::min);
        // the polished answers as near as the nearest, within one point, are one answer by their distance: told
        // apart by the way to the point standing square to the curve, a difference of distance under the rounding
        // of f64 (two answers of an ellipse 1e-16 apart leaned 1.9e-9 and 1e-11 along the curve)
        let polished = answers
            .iter()
            .copied()
            .filter(|t| distance_at(*t) <= nearest_answer + tol::SAME_POINT.mm)
            .min_by(|one, other| self.lean(p, *one).total_cmp(&self.lean(p, *other)))
            .unwrap_or(range.from);
        let seed = seeds
            .iter()
            .copied()
            .min_by(|one, other| distance_at(*one).total_cmp(&distance_at(*other)))
            .unwrap_or(range.from);
        // The seeds stand among the answers beside their polish: at a node where a spline turns back sharply the
        // distance has a corner, and the Newton steps from a fine place beside the node settled 7e-4 mm off on the
        // far leg while the node itself, an even place, lay on the point. A seed wins only by more than one point.
        if distance_at(seed) < distance_at(polished) - tol::SAME_POINT.mm { seed } else { polished }
    }

    /// The stretches between even places the search for the place nearest `p` starts from: for a spline [`NEAR_LOOKS`]
    /// in every span between its knots that may hold it ([`crate::BSpline::spans_near`]), however short its run of the
    /// parameter, and as many more as give the whole spline [`NEAR_LOOKS_LEAST`]; for an ellipse [`NEAR_LOOKS_LEAST`]
    /// evenly. Reported behaviour: a spline through a node 1 mm from the one before, among nodes 10 to 30 mm apart, ran
    /// that span in 0.003 of its parameter, the even places stepped over it, and the node was answered 0.02 mm off on
    /// another stretch passing near it.
    fn stretches_near(&self, p: Point2) -> Vec<Stretch> {
        let spans = match self {
            Curve::Spline(b) => b.spans_near(p),
            Curve::Line(_) | Curve::Round(_) | Curve::Oval(_) => vec![self.range()],
        };
        let whole = match self {
            Curve::Spline(b) => qymcad_value::count32(b.poles().len().saturating_sub(3)),
            Curve::Line(_) | Curve::Round(_) | Curve::Oval(_) => 1,
        };
        let looks = NEAR_LOOKS.max(NEAR_LOOKS_LEAST.div_ceil(whole.max(1)));
        let mut out = Vec::new();
        for span in spans {
            let place = |k: u32| {
                if k == looks { span.to } else { span.from + (span.to - span.from) * f64::from(k) / f64::from(looks) }
            };
            let mut from = At { t: span.from, point: self.at(span.from) };
            for k in 1..=looks {
                let to = At { t: place(k), point: self.at(place(k)) };
                out.push(Stretch {
                    run: Span { from: from.t, to: to.t },
                    chord: from.point.distance(to.point),
                    off_from: from.point.distance(p),
                    off_to: to.point.distance(p),
                });
                from = to;
            }
        }
        out
    }

    /// How far the way from the curve at `t` to `p` leans along the curve: 0 where it stands square to it.
    fn lean(&self, p: Point2, t: f64) -> f64 {
        let gap = self.at(t) - p;
        let way = self.velocity(t);
        let lengths = gap.length() * way.length();
        if lengths > 0.0 { (gap.dot(way) / lengths).abs() } else { 0.0 }
    }

    /// The parameter near `start` where the curve is nearest to `p`, by Newton steps on the derivative of the squared
    /// distance, held on the curve (round past the seam of a closed one: a point 0.001 of the way before the start of
    /// a closed spline, held at the end, was answered 0.025 mm off). A step that would stand farther from `p` is
    /// halved until it does not: near a bend a full step leapt to the far side of a spline, and a point 2 off it was
    /// answered 42 off. The steps stop when a step stands farther or is below [`POLISH_LEAST`].
    pub(crate) fn polish(&self, p: Point2, start: f64) -> f64 {
        self.stepped(p, Seek { start, way: Way::Descent })
    }

    /// The parameter near `start` where the distance to `p` stops changing along the curve: its nearest place there,
    /// or, where `p` stands past the centre of the bend there (the offset of a bend tighter than its distance), the
    /// place `start` itself, whose normal `p` stands on. Newton steps on the derivative of the squared distance as
    /// they come, a step that would stand farther halved until it does not, and none taken where it still does.
    /// Sought by descent instead, the foot of a point of the offset 4.3 past the centre of a bend of radius 0.011 mm
    /// slid to another stretch standing 2.57 mm nearer than the distance.
    pub(crate) fn foot(&self, p: Point2, start: f64) -> f64 {
        self.stepped(p, Seek { start, way: Way::Newton })
    }

    /// The steps of [`Curve::polish`] and [`Curve::foot`].
    fn stepped(&self, p: Point2, seek: Seek) -> f64 {
        let mut t = self.held(seek.start);
        for _ in 0..POLISH_STEPS {
            let velocity = self.velocity(t);
            let gap = self.at(t) - p;
            let slope = gap.dot(velocity);
            let bend = velocity.dot(velocity) + gap.dot(self.acceleration(t));
            let usable = bend.abs() > 0.0 && bend.is_finite() && slope.is_finite();
            if !usable {
                break;
            }
            let here = gap.length();
            let mut step = match seek.way {
                Way::Descent => -slope / bend.abs(),
                Way::Newton => -slope / bend,
            };
            let mut next = self.held(t + step);
            for _ in 0..POLISH_STEPS {
                if self.at(next).distance(p) <= here {
                    break;
                }
                step *= 0.5;
                next = self.held(t + step);
            }
            if self.at(next).distance(p) > here || (next - t).abs() < POLISH_LEAST {
                break;
            }
            t = next;
        }
        t
    }

    /// The quadrants that lie on the curve: the points of a circle or an arc at 0, 90, 180 and 270 deg, the four ends
    /// of the axes of an ellipse or an arc of one; none for a line or a spline.
    #[must_use]
    pub fn quadrants(&self) -> Vec<At> {
        let candidates: Vec<Point2> = match self {
            Curve::Round(arc) => [Vec2 { x: 1.0, y: 0.0 }, Vec2 { x: 0.0, y: 1.0 }]
                .into_iter()
                .flat_map(|v| [arc.centre + v * arc.radius, arc.centre - v * arc.radius])
                .collect(),
            Curve::Oval(oval) => {
                [oval.major, oval.minor].into_iter().flat_map(|v| [oval.centre + v, oval.centre - v]).collect()
            }
            Curve::Line(_) | Curve::Spline(_) => Vec::new(),
        };
        candidates
            .into_iter()
            .filter_map(|candidate| {
                let found = self.nearest(candidate);
                (found.point.distance(candidate) <= tol::SAME_POINT.mm).then_some(found)
            })
            .collect()
    }

    /// The point half way along the curve by its length ([`Curve::at_length`]).
    #[must_use]
    pub fn half_way(&self) -> At {
        let range = self.range();
        let middle = f64::midpoint(range.from, range.to);
        self.at_length(0.5 * self.length()).unwrap_or_else(|| At { t: middle, point: self.at(middle) })
    }

    /// THE PLACE `along` FROM THE START OF THE CURVE BY ITS LENGTH: on a line or an arc by the share of the parameter,
    /// along which the length runs evenly; on an ellipse or a spline the place its laid points put that far along,
    /// taken onto the curve - within the sag of [`tol::SAG_MIN`], at the cost of one laying, as the snap and the marks
    /// ask it on every frame. A closed curve is measured from its seam. `None` when `along` stands off the curve by
    /// more than [`tol::SAME_POINT`], or the curve has no length.
    #[must_use]
    pub fn at_length(&self, along: f64) -> Option<At> {
        let total = self.length();
        let off = tol::SAME_POINT.mm;
        if !total.is_finite() || total <= off || along < -off || along > total + off {
            return None;
        }
        let share = along.clamp(0.0, total) / total;
        let range = self.range();
        // the ends are the ends of the range: asked of the nearest place, the whole length of a closed curve is the
        // seam, answered as either end of the range by the last bit of the point
        let end = share <= 0.0 || share >= 1.0;
        if end || matches!(self, Curve::Line(_) | Curve::Round(_)) {
            let t = range.from + (range.to - range.from) * share;
            return Some(At { t, point: self.at(t) });
        }
        let line = self.polyline(tol::SAG_MIN);
        let laid: f64 = line.windows(2).map(|w| w[0].distance(w[1])).sum();
        let mut left = share * laid;
        for w in line.windows(2) {
            let piece = w[0].distance(w[1]);
            if piece >= left && piece > 0.0 {
                return Some(self.nearest(w[0].lerp(w[1], left / piece)));
            }
            left -= piece;
        }
        let end = line.last().copied()?;
        Some(self.nearest(end))
    }

    /// Whether the curve lies along `other` over more than a point, whatever kinds the two are: a stretch of it
    /// (between its laid places and the places nearest the ends of the other) stands on the other at both its ends
    /// and its middle, within [`tol::SAME_POINT`]. Two lines along one straight that overlap, two arcs of one circle
    /// that share a stretch, a spline drawn twice.
    #[must_use]
    pub fn lies_along(&self, other: &Curve) -> bool {
        let on = |q: Point2| other.nearest(q).point.distance(q) <= tol::SAME_POINT.mm;
        let mut places = self.places(tol::SAG_MAX);
        if let Some(ends) = other.ends() {
            places.push(self.nearest(ends.start).t);
            places.push(self.nearest(ends.end).t);
        }
        places.sort_by(f64::total_cmp);
        places.dedup_by(|a, b| a.total_cmp(b).is_eq());
        places.windows(2).any(|w| on(self.at(w[0])) && on(self.at(w[1])) && on(self.at(f64::midpoint(w[0], w[1]))))
    }

    /// How far the curve stands from touching the straight through `line`, as a share of the radius of its bend,
    /// where it runs along that straight within the line (a tenth of the line past either end allowed); `None` where
    /// it runs along it nowhere there, or for a line. A circle a line passes at its radius gives nought.
    #[must_use]
    pub fn touching_share(&self, line: Segment2) -> Option<f64> {
        let run = line.to - line.from;
        let way = run.unit()?;
        if let Curve::Line(_) = self {
            return None;
        }
        let normal = way.get().left();
        let off = |t: f64| (self.at(t) - line.from).dot(normal);
        let range = self.range();
        let spans = match self {
            Curve::Spline(b) => qymcad_value::count32(b.spans()),
            Curve::Line(_) | Curve::Round(_) | Curve::Oval(_) => 1,
        };
        let looks = spans.saturating_mul(ALONG_LOOKS / 8).max(ALONG_LOOKS);
        let place = |k: u32| range.from + (range.to - range.from) * f64::from(k) / f64::from(looks);
        let mut best: Option<f64> = None;
        for k in 1..looks {
            let (before, here, after) = (off(place(k - 1)), off(place(k)), off(place(k + 1)));
            if (here - before) * (after - here) > 0.0 {
                continue;
            }
            // the place the distance turns, by golden sections between the places either side
            let sign = if here >= before { -1.0 } else { 1.0 };
            let bracket = Bracket { low: place(k - 1), high: place(k + 1) };
            let t = golden_least(bracket, GOLDEN_STEPS, |t| Tried { t, value: sign * off(t), with: () }).t;
            let share_along = (self.at(t) - line.from).dot(run) / run.dot(run);
            let Some(bend) = self.bend_radius(t) else { continue };
            if !(-PAST_THE_LINE..=1.0 + PAST_THE_LINE).contains(&share_along) || bend <= tol::SAME_POINT.mm {
                continue;
            }
            let share = off(t).abs() / bend;
            if best.is_none_or(|kept| share < kept) {
                best = Some(share);
            }
        }
        best
    }

    /// The radius of the bend of the curve at `t`, from its first two derivatives; `None` on a straight, or where
    /// the radius is past [`tol::MAX_COORD`] (no bend a drawing can hold).
    fn bend_radius(&self, t: f64) -> Option<f64> {
        let v = self.velocity(t);
        let a = self.acceleration(t);
        let speed = v.length();
        let curvature = v.cross(a).abs() / (speed * speed * speed);
        (curvature.is_finite() && curvature * tol::MAX_COORD.mm > 1.0).then(|| 1.0 / curvature)
    }
}

/// The places of `off` where the distance dips: no farther than either neighbour.
fn dips(off: &[f64]) -> Vec<usize> {
    let Some(last) = off.len().checked_sub(1) else { return Vec::new() };
    let hollow = |look: usize| {
        let before = look.checked_sub(1).map(|k| off[k]);
        let after = (look < last).then(|| off[look + 1]);
        before.is_none_or(|near| off[look] <= near) && after.is_none_or(|near| off[look] <= near)
    };
    (0..=last).filter(|look| hollow(*look)).collect()
}
