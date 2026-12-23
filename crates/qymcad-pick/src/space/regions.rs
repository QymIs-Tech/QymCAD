//! The regions of the sketches shown in the 3D view a pick takes: their texts, by the box their letters take, and their
//! closed contours, by a rim within the reach of a curve - of a contour around the pointer, when it is inside any - or
//! else the smallest one around the pointer. The one job
//! owned here: a text or a contour under the pointer in space, judged on the sketch's own plane where the ray of sight
//! meets it, by the same rules the sheet of a sketch judges them by.
//!
//! The letters of a text and the rim of a contour are lines of the sketch, drawn over the bodies, so a face standing
//! before them does not keep them from the pointer; the inside of a contour is not drawn in the 3D view, so a face
//! before the place the pointer meets the sketch's plane hides it.

use qymcad_curve2::Contour;
use qymcad_math::{Best, Point2, Point3, Span2, tol};
use qymcad_scene::{ContourEdge, SceneSketch};

use crate::rims::{ContourNear, Inside, rims_taken};
use crate::space::lines::{On, nearest_on_curve};
use crate::space::probe::{Candidate, Probe, Seen, nearest_seen};
use crate::{Hit, Reach, SketchHit, SketchKind, WantKind};

/// Where the ray of sight under the pointer meets the plane of a sketch, ahead of where it starts.
struct OnPlane {
    /// The point of the sketch.
    here: Point2,
    /// The point in the world.
    at: Point3,
    /// How far along the ray of sight, mm.
    t: f64,
}

/// Where the ray of sight under the pointer meets the plane of `sketch`, when it does ahead of where the ray starts.
fn on_plane(probe: &Probe<'_>, sketch: &SceneSketch) -> Option<OnPlane> {
    let met = sketch.meet(probe.ray(probe.at).line).filter(|met| probe.ahead(met.t))?;
    Some(OnPlane { here: sketch.frame.project(met.at), at: met.at, t: met.t })
}

/// The nearest text whose box the pointer is on, or within the reach of a label of, measured on the screen; taken over
/// a face that hides it, as its letters are drawn.
pub(crate) fn text(probe: &Probe<'_>) -> Option<Hit> {
    if !probe.wants.takes_sketch(SketchKind::Text) {
        return None;
    }
    let within = probe.reach.px(Reach::Label).points;
    let mut candidates: Vec<Candidate<Hit>> = Vec::new();
    for sketch in probe.scene.sketches().iter().filter(|s| probe.takes_pass(s.look.pass)) {
        let Some(on) = on_plane(probe, sketch) else { continue };
        for text in &sketch.texts {
            let nearest = nearest_in(text.bounds, on.here);
            let world = sketch.lift(nearest);
            let Some(off) = probe.off(world).filter(|off| *off <= within) else { continue };
            let what = Hit::Sketch { sketch: sketch.sketch, hit: SketchHit::Text(text.id) };
            candidates.push(Candidate { off, seen: Seen::OverBodies, what });
        }
    }
    nearest_seen(probe, candidates)
}

/// A closed contour around the pointer: how far along the ray of sight its sketch's plane is met, its
/// outline, the hit.
struct Around<'s> {
    t: f64,
    outline: &'s Contour<ContourEdge>,
    hit: Hit,
}

/// The closed contour whose rim runs nearest within the reach of a curve (taken over a face that hides it, as the rim
/// is drawn) - of the contours around the pointer only, when it is inside any - else, of the sketches around the
/// pointer where no face hides their plane, the one met first along the ray of sight and its smallest contour there: a
/// ring on a plane above a circle of the same size below, seen from above, is the ring, and of nested contours of one
/// plane the inner one is taken.
pub(crate) fn contour(probe: &Probe<'_>) -> Option<Hit> {
    if !probe.wants.takes(WantKind::Contour) {
        return None;
    }
    let within = probe.reach.px(Reach::Curve).points;
    let mut rims: Vec<Candidate<Hit>> = Vec::new();
    let mut around: Vec<Around<'_>> = Vec::new();
    for sketch in probe.scene.sketches().iter().filter(|s| probe.takes_pass(s.look.pass)) {
        let on = on_plane(probe, sketch);
        let mut near = Vec::new();
        for contour in &sketch.contours {
            let hit = Hit::Contour { sketch: sketch.sketch, contour: contour.id };
            let rim = contour
                .outline
                .edges()
                .iter()
                .filter_map(|edge| nearest_on_curve(probe, On { sketch, curve: &edge.curve }, within))
                .min_by(|one, other| one.off.total_cmp(&other.off));
            let inside = on.as_ref().filter(|on| contour.outline.contains(on.here) && probe.seen(on.at));
            if let Some(on) = inside {
                around.push(Around { t: on.t, outline: &contour.outline, hit });
            }
            let rim = rim.map(|near| near.off);
            near.push(ContourNear { item: hit, rim, inside: if inside.is_some() { Inside::In } else { Inside::Out } });
        }
        // the rims of this sketch a click may take ([`crate::rims::rims_taken`]); the rims of other sketches stand as
        // they are
        rims.extend(rims_taken(&near).into_iter().map(|taken| Candidate {
            off: taken.off,
            seen: Seen::OverBodies,
            what: taken.item,
        }));
    }
    nearest_seen(probe, rims).or_else(|| nearest_plane_smallest(&around))
}

/// Of the contours around the pointer, those of the plane met first along the ray (planes within
/// [`tol::SKETCH_WELD`] of it one plane), the smallest.
fn nearest_plane_smallest(around: &[Around<'_>]) -> Option<Hit> {
    let first = around.iter().map(|one| one.t).min_by(f64::total_cmp)?;
    let mut smallest = Best::least();
    for one in around.iter().filter(|one| one.t - first <= tol::SKETCH_WELD.mm) {
        smallest.offer(one.outline.signed_area().abs(), one.hit);
    }
    smallest.found()
}

/// The point of the box `bounds` nearest `p`: `p` itself inside it.
fn nearest_in(bounds: Span2, p: Point2) -> Point2 {
    Point2 { x: p.x.clamp(bounds.min.x, bounds.max.x), y: p.y.clamp(bounds.min.y, bounds.max.y) }
}
