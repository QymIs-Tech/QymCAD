//! One pick in the 3D view: the scene, the camera, the pointer and the wish, and the questions every step asks of
//! them - the ray under a screen point, where a world point lands, whether a face hides it, what the tool's scope
//! takes. The one job owned here: the one ray, the one back-face rule and the one depth test of the 3D pick.

use std::collections::BTreeMap;

use qymcad_doc::ItemRef;
use qymcad_math::{AxisLine, Box2, Length, Point2, Point3, Relative, tol};
use qymcad_rebuild::Sheetness;
use qymcad_scene::{
    ConeReach, DrawnPiece, EdgeProbe, Pass, RayStart, Scene, SceneItem, SceneRay, SceneSketch, SurfaceHit,
};
use qymcad_view::{Camera, Facing, Lens, ScreenPoint};

use crate::space::SpaceScene;
use crate::{PickScope, Reach, ReachTable, Wants};

/// How many pixels of depth a face may stand in front of a point and still leave it seen, besides the sag of the
/// tessellation: an edge lies on its own faces, and the triangles laid for a curved face stand off the true surface by
/// up to the sag, so an edge on the rim of a hole met the chord of its own wall a hair before itself.
const HIDDEN_PAST_PX: f64 = 2.0;

/// The most faces "Select other" steps through under one point: a stack of 16 walls is past any part looked through.
const FACES_ALONG: usize = 16;

/// One pick in the 3D view.
pub(crate) struct Probe<'s> {
    pub(crate) scene: &'s Scene,
    pub(crate) camera: &'s Camera,
    /// The camera ready to project many points: a pick projects every laid point of every rim shown.
    lens: Lens,
    /// The pointer.
    pub(crate) at: ScreenPoint,
    pub(crate) wants: &'s Wants,
    pub(crate) reach: &'s ReachTable,
    /// How each item of the scene stands, by its item.
    items: BTreeMap<ItemRef, &'s SceneItem>,
    /// How a face is taken.
    pub(crate) faces: crate::space::FacesSeen,
}

/// Which of a sheet and a face of a body it lies on a pick takes first.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum SheetsAtTie {
    /// The sheet.
    First,
    /// The face of the body.
    After,
}

/// Which surfaces a cast takes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Surfaces {
    /// The surfaces the tool may take: seen from their front, of an item its scope takes.
    Taken,
    /// The surfaces that hide what is behind them: seen from their front and drawn solid.
    Hiding,
    /// The surfaces of the sheets the tool may take: seen from their front, of a sheet its scope takes.
    Sheets,
    /// The surfaces of the bodies the tool may take that are no sheets.
    Bodies,
}

impl<'s> Probe<'s> {
    /// The pick of `scene` at the pointer `at`.
    pub(crate) fn new(scene: &SpaceScene<'s>, at: ScreenPoint, wants: &'s Wants, reach: &'s ReachTable) -> Probe<'s> {
        let items = scene.scene.items().iter().map(|item| (item.item(), item)).collect();
        let camera = scene.camera;
        Probe { scene: scene.scene, camera, lens: camera.lens(), at, wants, reach, items, faces: scene.faces }
    }

    /// The item of the scene `item`.
    pub(crate) fn item(&self, item: ItemRef) -> Option<&'s SceneItem> {
        self.items.get(&item).copied()
    }

    /// Whether the tool takes what an item shows ([`Wants::takes_item`]).
    pub(crate) fn takes_item(&self, item: &SceneItem) -> bool {
        self.wants.takes_item(item)
    }

    /// Whether the tool's scope takes a thing drawn in `pass`: in the context only what is drawn solid, since what
    /// lies outside it is drawn as a ghost.
    pub(crate) fn takes_pass(&self, pass: Pass) -> bool {
        match self.wants.scope {
            PickScope::AnyVisible => true,
            PickScope::InContext => pass == Pass::Solid,
        }
    }

    /// The ray of sight under the screen point `s`: from the near plane of the eye in perspective, where the drawing
    /// starts too, so nothing nearer than what is drawn is picked; the whole line of sight through the plane of the
    /// centre in an orthographic view, which reaches parts in front of the centre as well as behind.
    pub(crate) fn ray(&self, s: ScreenPoint) -> SceneRay {
        let ray = self.camera.ray(s);
        let start = match self.camera.eye() {
            Some(_) => RayStart::From { t: self.camera.near() },
            None => RayStart::WholeLine,
        };
        SceneRay { line: AxisLine { origin: ray.origin, direction: ray.dir }, start }
    }

    /// Whether the place `t` millimetres along the ray of sight under the pointer lies where the ray starts or beyond:
    /// anywhere on the line in a parallel view, past the near plane from an eye.
    pub(crate) fn ahead(&self, t: f64) -> bool {
        match self.ray(self.at).start {
            RayStart::WholeLine => true,
            RayStart::From { t: start } => t >= start,
        }
    }

    /// The nearest surface under the screen point `s` of the kind asked.
    pub(crate) fn surface_at(&self, s: ScreenPoint, which: Surfaces) -> Option<SurfaceHit> {
        let keep = |hit: &SurfaceHit| {
            let front = self.camera.facing_triangle(hit.corners) == Facing::Front;
            front
                && match which {
                    Surfaces::Taken => self.item(hit.item).is_some_and(|item| self.takes_item(item)),
                    Surfaces::Hiding => hit.pass == Pass::Solid,
                    Surfaces::Sheets => self
                        .item(hit.item)
                        .is_some_and(|item| self.takes_item(item) && item.sheet() == Sheetness::Sheet),
                    Surfaces::Bodies => self
                        .item(hit.item)
                        .is_some_and(|item| self.takes_item(item) && item.sheet() != Sheetness::Sheet),
                }
        };
        self.scene.cast(self.ray(s), &keep).hit
    }

    /// WHETHER NOTHING IN `bounds` ON THE PLANE OF `sketch` COMES WITHIN `within` points of the pointer, judged by the
    /// box its corners make on the screen, which holds the whole of it. A box behind the eye whole is not seen; one
    /// with a corner behind it may come near.
    pub(crate) fn passes_by(&self, sketch: &SceneSketch, bounds: Box2, within: f64) -> bool {
        let Some(corners) = bounds.corners() else { return true };
        let on_screen: Vec<Point2> =
            corners.iter().filter_map(|p| self.screen_of(sketch.lift(*p)).map(|s| Point2 { x: s.x, y: s.y })).collect();
        let whole = on_screen.len() == corners.len();
        let far = Box2::of_points(on_screen.iter().copied()).distance(Point2 { x: self.at.x, y: self.at.y }) > within;
        on_screen.is_empty() || (whole && far)
    }

    /// Where the world point `p` lands on the screen; `None` for a point at or behind the eye.
    pub(crate) fn screen_of(&self, p: Point3) -> Option<ScreenPoint> {
        if let Some(eye) = self.lens.eye()
            && (p - eye).dot(self.lens.forward().get()) <= 0.0
        {
            return None;
        }
        Some(self.lens.project(p).screen)
    }

    /// How far `p` lands from the pointer, in logical points; `None` behind the eye.
    pub(crate) fn off(&self, p: Point3) -> Option<f64> {
        self.screen_of(p).map(|s| s.distance(self.at))
    }

    /// The sag the view lays curves with at the scale of its camera ([`tol::sag_on_screen`]): a curve is picked on the
    /// line drawn for it.
    pub(crate) fn sag(&self) -> Length {
        tol::sag_on_screen(self.camera.scale.px_per_mm)
    }

    /// How many millimetres a logical point spans at the depth of `p`.
    pub(crate) fn mm_per_px(&self, p: Point3) -> f64 {
        if self.screen_of(p).is_none() {
            return 0.0;
        }
        let px = self.camera.points_per_mm(p);
        if px > tol::DIRECTION { 1.0 / px } else { 0.0 }
    }

    /// EVERY FACE UNDER THE POINTER along the ray of sight, nearest first, each once, of the items the tool takes, seen
    /// from either side: what "Select other" steps through, at most [`FACES_ALONG`].
    pub(crate) fn faces_along(&self) -> Vec<SurfaceHit> {
        let mut found: Vec<SurfaceHit> = Vec::new();
        for _ in 0..FACES_ALONG {
            let keep = |hit: &SurfaceHit| {
                hit.face.is_some()
                    && self.item(hit.item).is_some_and(|item| self.takes_item(item))
                    && !found.iter().any(|seen| seen.item == hit.item && seen.face == hit.face)
            };
            let Some(hit) = self.scene.cast(self.ray(self.at), &keep).hit else { break };
            found.push(hit);
        }
        found
    }

    /// THE FACE BEHIND THE NEAR ONES under the pointer: the nearest surface of an item the tool takes seen from its back,
    /// the far wall of a body seen from inside through its near faces.
    pub(crate) fn surface_behind(&self) -> Option<SurfaceHit> {
        let keep = |hit: &SurfaceHit| {
            self.camera.facing_triangle(hit.corners) == Facing::Back
                && self.item(hit.item).is_some_and(|item| self.takes_item(item))
        };
        self.scene.cast(self.ray(self.at), &keep).hit
    }

    /// The surface the pointer meets first, a sheet lying on a face of a body and the face counted one place: a sheet
    /// copied from a face meets the ray where the face does, and which of the two a cast met first was the order of the
    /// scene. The released pick took the part at such a tie, and the sheet for a tool that takes a sheet lying on a
    /// face of the part first (`nearer_hit`). The depth slack is that of [`Probe::seen`].
    pub(crate) fn surface_first(&self, sheets: SheetsAtTie) -> Option<SurfaceHit> {
        let first = self.surface_at(self.at, Surfaces::Taken)?;
        let preferred = match sheets {
            SheetsAtTie::First => Surfaces::Sheets,
            SheetsAtTie::After => Surfaces::Bodies,
        };
        let tied = self.surface_at(self.at, preferred).filter(|hit| {
            let slack = HIDDEN_PAST_PX * self.mm_per_px(hit.at) + tol::SAG_MAX.mm;
            hit.t <= first.t + slack
        });
        Some(tied.unwrap_or(first))
    }

    /// Whether `p` is seen: no face seen from its front and drawn solid stands before it on the ray of sight to it.
    pub(crate) fn seen(&self, p: Point3) -> bool {
        let Some(s) = self.screen_of(p) else { return false };
        let ray = self.ray(s);
        let depth = (p - ray.line.origin).dot(ray.line.direction.get());
        let slack = HIDDEN_PAST_PX * self.mm_per_px(p) + tol::SAG_MAX.mm;
        self.surface_at(s, Surfaces::Hiding).is_none_or(|hit| hit.t >= depth - slack)
    }

    /// The question for the edges near the pointer within the reach `reach`: a cone round the ray, as wide at every
    /// depth as the reach spans there.
    pub(crate) fn edge_probe(&self, reach: Reach) -> EdgeProbe {
        let px = self.reach.px(reach).points;
        let scale = self.camera.scale.px_per_mm.max(tol::DIRECTION);
        let inv = self.camera.inv_d_eye();
        let cone = if inv > 0.0 {
            ConeReach { at_origin: Length::mm(0.0), spread: Relative::of(px * inv / scale) }
        } else {
            ConeReach { at_origin: Length::mm(px / scale), spread: Relative::of(0.0) }
        };
        EdgeProbe { ray: self.ray(self.at), reach: cone }
    }

    /// The point of the straight piece nearest the ray of sight under the pointer.
    pub(crate) fn nearest_on_piece(&self, piece: DrawnPiece) -> Point3 {
        let DrawnPiece { from: a, to: b } = piece;
        let ray = self.ray(self.at);
        let d = ray.line.direction.get();
        let run = b - a;
        let w = a - ray.line.origin;
        let rr = run.dot(run);
        let rd = run.dot(d);
        let below = rr - rd * rd;
        if rr <= tol::DIRECTION || below <= tol::DIRECTION * rr {
            return a;
        }
        let share = ((rd * w.dot(d) - w.dot(run)) / below).clamp(0.0, 1.0);
        a + run * share
    }
}

/// How a candidate is judged seen: the rule the drawing draws it by, so what lights is what a click takes.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Seen {
    /// Hidden where a face stands before this world point on the ray of sight: a vertex, an edge, a datum, which
    /// the drawing hides behind the bodies in front.
    Unless(Point3),
    /// Seen wherever it lies: the curves, the points, the texts and the rims of the contours of a sketch shown, which
    /// the drawing lays over the bodies.
    OverBodies,
}

/// A candidate found within reach, how far from the pointer it lands, and how it is judged seen.
pub(crate) struct Candidate<T> {
    pub(crate) off: f64,
    pub(crate) seen: Seen,
    pub(crate) what: T,
}

/// The nearest of `candidates` that is seen; the first of two as near stays.
pub(crate) fn nearest_seen<T>(probe: &Probe<'_>, mut candidates: Vec<Candidate<T>>) -> Option<T> {
    candidates.sort_by(|one, other| one.off.total_cmp(&other.off));
    candidates
        .into_iter()
        .find(|c| match c.seen {
            Seen::Unless(at) => probe.seen(at),
            Seen::OverBodies => true,
        })
        .map(|c| c.what)
}
