//! The meetings of two curves of closed form: two segments, a segment and a circle, two circles.

use qymcad_math::{Length, tol};

use super::{Apart, Both, Candidates, Found, Meeting};
use crate::{Arc2, Segment2};

/// Where two segments cross. Parallel segments give nothing here; their overlap is met by their ends
/// ([`ends_on`]). A crossing up to the touch distance past the end of either still counts, at that end.
pub(super) fn line_line(pair: &Both<'_, Segment2>) -> Option<Found> {
    let first = pair.first;
    let second = pair.second;
    let along_first = first.to - first.from;
    let along_second = second.to - second.from;
    let way_first = along_first.unit()?;
    let way_second = along_second.unit()?;
    if way_first.get().cross(way_second.get()).abs() <= tol::PARALLEL.sin() {
        return None;
    }
    let between = second.from - first.from;
    let den = along_first.cross(along_second);
    let share_first = between.cross(along_second) / den;
    let share_second = between.cross(along_first) / den;
    let slack_first = pair.touch / along_first.length();
    let slack_second = pair.touch / along_second.length();
    let inside = |share: f64, slack: f64| (-slack..=1.0 + slack).contains(&share);
    if !inside(share_first, slack_first) || !inside(share_second, slack_second) {
        return None;
    }
    let share_first = share_first.clamp(0.0, 1.0);
    let share_second = share_second.clamp(0.0, 1.0);
    let on_first = first.from + along_first * share_first;
    let on_second = second.from + along_second * share_second;
    let gap = on_first.distance(on_second);
    let meeting = Meeting { on_first: share_first, on_second: share_second, at: on_first.lerp(on_second, 0.5) };
    (gap <= pair.touch).then_some(Found::new(meeting, Apart { gap, touch: pair.touch, merge: pair.merge }))
}

/// The points where the whole line of a segment meets the whole circle of an arc. A line within `touch` of the
/// circle touches it once, at the middle of the foot of the centre on the line and the circle's point there: a
/// discriminant near zero says nothing at any scale. Reported behaviour: a line 1.6e-10 mm off a circle gave a
/// discriminant of -2.9e-6 against a threshold of 1e-12, no cut was made, and three lines tangent to a circle closed
/// no region.
pub(super) fn line_round(line: &Segment2, round: &Arc2, touch: f64) -> Candidates {
    let Some(way) = (line.to - line.from).unit() else { return Candidates::Cross(Vec::new()) };
    let way = way.get();
    let foot = line.from + way * (round.centre - line.from).dot(way);
    let off = foot - round.centre;
    let height = off.length();
    let crossings = if height > round.radius {
        Vec::new()
    } else {
        let half_chord = (round.radius * round.radius - height * height).sqrt();
        vec![foot - way * half_chord, foot + way * half_chord]
    };
    if (height - round.radius).abs() <= touch {
        let on_circle = off.unit().map_or(foot, |out| round.centre + out.get() * round.radius);
        return Candidates::Touch { at: foot.lerp(on_circle, 0.5), crossings };
    }
    Candidates::Cross(crossings)
}

/// The points where the whole circles of two arcs meet: one where they touch (from outside or inside, within the
/// touch distance of the smaller circle), two where they cross, none for circles apart or about one centre (arcs of
/// one circle meet by their ends, [`ends_on`]).
///
/// The touch is judged by the smaller circle: a gap the larger one's touch distance takes in is a crossing deep into a
/// small circle. Reported behaviour: a 29.4 mm circle crossed by a circle of 46.4 m, whose touch distance is 46.4 mm,
/// stood 17 mm inside it; the two crossings 54 mm apart were taken for one touch, and the small circle bounded no
/// region.
pub(super) fn round_round(pair: &Both<'_, Arc2>) -> Candidates {
    let first = pair.first;
    let second = pair.second;
    let touch = pair.touch.min(tol::touch_for_radius(Length::mm(first.radius.min(second.radius))).mm);
    let between = second.centre - first.centre;
    let Some(way) = between.unit() else { return Candidates::Cross(Vec::new()) };
    let way = way.get();
    let apart = between.length();
    let outer = first.radius + second.radius;
    let inner = (first.radius - second.radius).abs();
    let crossings = if apart > outer || apart < inner {
        Vec::new()
    } else {
        let along = (apart * apart + first.radius * first.radius - second.radius * second.radius) / (2.0 * apart);
        let across = (first.radius * first.radius - along * along).max(0.0).sqrt();
        let base = first.centre + way * along;
        let left = way.left();
        vec![base + left * across, base - left * across]
    };
    if (apart - outer).abs() <= touch {
        let on_first = first.centre + way * first.radius;
        let on_second = second.centre - way * second.radius;
        return Candidates::Touch { at: on_first.lerp(on_second, 0.5), crossings };
    }
    if (apart - inner).abs() <= touch {
        // the smaller circle touches the larger from inside on the side away from the larger one's centre
        let side = if first.radius >= second.radius { way } else { -way };
        let on_first = first.centre + side * first.radius;
        let on_second = second.centre + side * second.radius;
        return Candidates::Touch { at: on_first.lerp(on_second, 0.5), crossings };
    }
    Candidates::Cross(crossings)
}
