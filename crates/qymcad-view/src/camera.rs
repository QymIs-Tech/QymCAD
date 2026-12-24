//! THE camera of the 3D view and all of its projection math: where a model point lands on screen, the ray under a
//! screen point, which side of a face the eye sees, the depth the depth buffer holds. The pick, the CPU raster, the
//! graphics card and the highlight fills all read these, so they cannot disagree.

use qymcad_math::{Angle, Box3, Placement, Point3, Span3, Unit3, Vec3, tol};
use qymcad_mesh::Triangle3;

use crate::{Depth, Scale, ScreenPoint, ScreenRect};

/// Perspective divides the screen offset by `1 + depth / d_eye`; a point at or behind the eye would divide by zero or
/// flip. The denominator is held at this floor: unreachable in an orbit about a model in front of the eye, it guards a
/// degenerate camera against infinities.
pub(crate) const PERSPECTIVE_FLOOR: f64 = 0.05;

/// The near plane in perspective, as a share of the eye's distance to the centre: the depth buffer keeps the same
/// relative precision at every distance with the near plane this close.
const NEAR_SHARE: f64 = 1e-3;

/// The orthographic depth range round the centre, in screen half-sizes over the scale, plus a fixed reach. Measured:
/// with the range tight round the scene's bounding sphere a part 5 m in front of the one looked at, 100 mm across,
/// fell outside it and was cut away; fifty half-screens and a metre keep everything on screen and near it.
const ORTHO_SCREENS: f64 = 50.0;
/// The fixed part of the orthographic depth range, millimetres.
const ORTHO_REACH_MM: f64 = 1000.0;
/// The scene's own reach is widened by this share so its farthest point is not on the edge of the range.
const ORTHO_SCENE_SLACK: f64 = 1.05;

/// The angles of the eye about the centre of the view. `yaw` turns about world Z from +X, `pitch` lifts above the XY
/// plane, `roll` tilts the picture about the line of sight.
#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub struct Orbit {
    /// About world Z, from +X towards +Y.
    pub yaw: Angle,
    /// Above the XY plane.
    pub pitch: Angle,
    /// About the line of sight.
    pub roll: Angle,
}

/// How the camera projects.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Projection {
    /// Parallel: the size on screen does not depend on the distance.
    Ortho,
    /// From an eye at a finite distance, with this full vertical angle of view.
    Perspective {
        /// The full vertical angle.
        fov: Angle,
    },
}

/// The camera's own three directions.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Basis {
    /// Rightwards on screen.
    pub right: Unit3,
    /// Upwards on screen.
    pub up: Unit3,
    /// Into the screen, from the eye to the centre.
    pub forward: Unit3,
}

/// What the scene occupies, for the depth range of the orthographic view.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum SceneExtent {
    /// Not measured: the range is the screen's alone.
    Unmeasured,
    /// The bounding sphere of what is shown.
    Sphere {
        /// Its centre.
        centre: Point3,
        /// Its radius, millimetres.
        radius: f64,
    },
}

/// THE camera of the 3D view.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Camera {
    /// The eye's angles about the centre.
    pub orbit: Orbit,
    /// The centre of the view: the point the orbit turns about and the zoom scales from.
    pub target: Point3,
    /// Points per millimetre in the plane of the centre.
    pub scale: Scale,
    /// The scale the view was last framed at: the zoom's limits come from it, so a model of 38 m and one of 0.1 mm
    /// both zoom on from where they were framed.
    pub framed_at: Scale,
    /// Orthographic or perspective.
    pub projection: Projection,
    /// The rectangle the view is drawn into.
    pub viewport: ScreenRect,
    /// What the scene occupies, for the depth range.
    pub scene: SceneExtent,
    /// The frame of the level worked in, in the world: the orbit's angles are read in its axes. Inside a part placed in
    /// an assembly the view turns about the part's own axes and shows the part as it would stand at its zero; the
    /// world's own at the top of the document. The centre stays a point of the world.
    pub frame: Placement,
}

/// Where a model point lands.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Projected {
    /// On screen.
    pub screen: ScreenPoint,
    /// How deep.
    pub depth: Depth,
}

/// A ray of sight into the model.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Ray {
    /// Where it starts: the eye in perspective, the plane of the centre in orthographic.
    pub origin: Point3,
    /// Its direction, into the model.
    pub dir: Unit3,
}

/// Which side of a triangle the eye sees, by [`Camera::facing_triangle`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Facing {
    /// The face turns towards the eye: drawn, picked, highlighted.
    Front,
    /// The face turns away (half of a cylinder's one face): not drawn, not picked, not highlighted.
    Back,
}

impl Ray {
    /// The point `t` millimetres along the ray.
    #[must_use]
    pub fn at(self, t: f64) -> Point3 {
        self.origin + self.dir.get() * t
    }
}

impl Orbit {
    /// The direction from the centre to the eye.
    #[must_use]
    pub fn towards_eye(self) -> Vec3 {
        Vec3 { x: self.pitch.cos() * self.yaw.cos(), y: self.pitch.cos() * self.yaw.sin(), z: self.pitch.sin() }
    }

    /// The camera's three directions for these angles. Looking straight down or up (forward along Z) world Y is the
    /// up of reference instead of world Z, whose cross product with forward vanishes there: the top view keeps X to the
    /// right and Y up instead of collapsing.
    #[must_use]
    pub fn basis(self) -> Basis {
        let forward = (-self.towards_eye()).unit().unwrap_or(Unit3::Z.reversed());
        let reference = if forward.get().z.abs() > tol::FRAME_NEAR_Z { Unit3::Y } else { Unit3::Z };
        let right = forward.get().cross(reference.get()).unit().unwrap_or_else(|| forward.any_perpendicular());
        let up = right.get().cross(forward.get()).unit().unwrap_or_else(|| right.any_perpendicular());
        let cos = self.roll.cos();
        let sin = self.roll.sin();
        let turned_right = (right.get() * cos + up.get() * sin).unit().unwrap_or(right);
        let turned_up = (up.get() * cos - right.get() * sin).unit().unwrap_or(up);
        Basis { right: turned_right, up: turned_up, forward }
    }
}

impl Camera {
    /// The camera's three directions in the world: the orbit's, turned by the frame of the level.
    #[must_use]
    pub fn basis(&self) -> Basis {
        let own = self.orbit.basis();
        let turn = self.frame.rotation;
        Basis { right: turn.apply_unit(own.right), up: turn.apply_unit(own.up), forward: turn.apply_unit(own.forward) }
    }

    /// The camera seated in the frame of another level: its angles and its centre kept as they read in the frame it
    /// stood in, now read in `frame`. Stepped into a part placed in an assembly, the part stands on screen where it
    /// would stand at its zero, turned by its own axes; stepped back, the level's own camera comes back with its frame.
    pub fn seat_in(&mut self, frame: Placement) {
        if self.frame == frame {
            return;
        }
        self.target = frame.point(self.frame.inverse().point(self.target));
        self.frame = frame;
    }

    /// THE CAMERA READ IN THE FRAME OF ITS LEVEL: the same picture, a point of the level's own coordinates landing
    /// where the point of the world it stands for lands. The floor of the view (the plane Z = 0, its grid and its
    /// axes) is drawn through it, so inside a part moved and turned in its assembly the floor is the part's own, the
    /// frame it was built in, and at the top of the document the world's. Reported behaviour: a part dragged and turned
    /// by its gizmo and stepped into again stood as built, but the grid and the axes under it were the world's, tilted
    /// and shifted.
    #[must_use]
    pub fn in_level(&self) -> Camera {
        Camera { frame: Placement::IDENTITY, ..self.on_placed(self.frame) }
    }

    /// THE CAMERA THAT SHOWS A THING UNMOVED AS THIS ONE SHOWS IT PLACED BY `by`: the picture is one, its depth among
    /// it. A drawing carried by a drag or a turn is laid by it without a point of it moved.
    #[must_use]
    pub fn on_placed(&self, by: Placement) -> Camera {
        let back = by.inverse();
        let scene = match self.scene {
            SceneExtent::Sphere { centre, radius } => SceneExtent::Sphere { centre: back.point(centre), radius },
            SceneExtent::Unmeasured => SceneExtent::Unmeasured,
        };
        Camera { frame: self.frame.then(back), target: back.point(self.target), scene, ..*self }
    }

    /// `1 / d_eye`, the inverse distance from the eye to the centre; zero in orthographic. `d_eye` is the distance at
    /// which the half height of the viewport spans the half angle of view: `d_eye = (half_h / scale) / tan(fov / 2)`.
    #[must_use]
    pub fn inv_d_eye(&self) -> f64 {
        match self.projection {
            Projection::Ortho => 0.0,
            Projection::Perspective { fov } => {
                // a scale run down to nothing is held at the floor the moves and the sheet take, so the eye stands at
                // a finite distance and the card the GPU reads carries no infinity
                let half_tan = (fov.to_radians() * 0.5).tan();
                half_tan * self.scale.px_per_mm.max(tol::DIRECTION) / (self.viewport.height() * 0.5).max(1.0)
            }
        }
    }

    /// Where the eye stands, in perspective; `None` in orthographic, where it stands at infinity.
    #[must_use]
    pub fn eye(&self) -> Option<Point3> {
        let inv = self.inv_d_eye();
        (inv > 0.0).then(|| self.target - self.basis().forward.get() * (1.0 / inv))
    }

    /// THE projection: where a model point lands on screen and how deep it lies ([`Lens::project`]).
    #[must_use]
    pub fn project(&self, p: Point3) -> Projected {
        self.lens().project(p)
    }

    /// THE CAMERA READY TO PROJECT MANY POINTS: its directions and its numbers worked out once. A loop over the
    /// points of a mesh or of the overlays projects through it: worked out for each point, the directions of the
    /// orbit cost two sines and two cosines a point, near half of a frame of a drag on the sample frame.
    #[must_use]
    pub fn lens(&self) -> Lens {
        let basis = self.basis();
        let inv_d_eye = self.inv_d_eye();
        let eye = (inv_d_eye > 0.0).then(|| self.target - basis.forward.get() * (1.0 / inv_d_eye));
        Lens {
            basis,
            target: self.target,
            inv_d_eye,
            centre: self.viewport.centre(),
            px_per_mm: self.scale.px_per_mm,
            eye,
            depth_half: self.depth_half_along(basis.forward),
        }
    }

    /// The ray of sight under a screen point: from the eye through it in perspective, along the line of sight from the
    /// plane of the centre in orthographic. Every point of it projects back onto `s`.
    #[must_use]
    pub fn ray(&self, s: ScreenPoint) -> Ray {
        let basis = self.basis();
        let side = self.side_at(s, &basis);
        let inv = self.inv_d_eye();
        if inv > 0.0 {
            let origin = self.target - basis.forward.get() * (1.0 / inv);
            let dir = (basis.forward.get() + side * inv).unit().unwrap_or(basis.forward);
            Ray { origin, dir }
        } else {
            Ray { origin: self.target + side, dir: basis.forward }
        }
    }

    /// The point at `depth` along the ray of sight under `s`: in perspective the ray spreads from the eye, so its
    /// offset from the axis grows with the depth.
    #[must_use]
    pub fn on_ray_at_depth(&self, s: ScreenPoint, depth: Depth) -> Point3 {
        let basis = self.basis();
        let side = self.side_at(s, &basis);
        let inv = self.inv_d_eye();
        let spread = if inv > 0.0 { 1.0 + depth.mm * inv } else { 1.0 };
        self.target + basis.forward.get() * depth.mm + side * spread
    }

    /// THE BACK-FACE RULE, the one the pick, the CPU raster and the graphics card all follow: a triangle of the world
    /// is seen from its front when its winding, counter-clockwise seen from outside the body, turns towards the eye.
    /// The sign of `(b - a) x (c - a) . (a - eye)` decides it in perspective and `(b - a) x (c - a) . forward` in
    /// orthographic; every point of the triangle's plane gives the same sign, so the corner read, the point hit or the
    /// middle never disagree. A triangle seen edge on, or one with no area, is [`Facing::Back`]: it covers no pixel and
    /// is no surface to hit.
    ///
    /// The graphics card mirrors it by culling back faces with the front face counter-clockwise on the screen (y up in
    /// clip space): the sign of a projected triangle's area on the screen is the sign above, since the projection from
    /// the eye keeps the side of the eye a plane turns to. Its vertices are the same world points, narrowed to `f32`.
    ///
    /// Reported behaviour: the pick judged a face by the normal at the point hit and the raster by its first corner,
    /// and in perspective the ray of one shared forward direction lies off by up to half the angle of view at the
    /// edges of a wide view, so a face near the edge was drawn and fell through to the one behind it. One rule, read
    /// by all three, keeps what is drawn and what is picked the same.
    #[must_use]
    pub fn facing_triangle(&self, triangle: Triangle3) -> Facing {
        self.lens().facing_triangle(triangle)
    }

    /// The number the depth buffer holds for `depth`, REVERSED (nearer is larger, the buffer cleared to 0 and compared
    /// greater). In perspective `z_near / z_eye`, 1 at the near plane and 0 at infinity, so a float keeps the same
    /// relative precision at every distance and no far plane cuts a part off; in orthographic linear over the depth
    /// range round the centre. The graphics card computes the same from [`Camera::uniforms`].
    #[must_use]
    pub fn depth_ndc(&self, depth: Depth) -> f32 {
        self.lens().depth_ndc(depth)
    }

    /// Half the orthographic depth range round the centre, millimetres: fifty half-screens and a metre, and at least
    /// the scene round the centre.
    pub(crate) fn depth_half(&self) -> f64 {
        self.depth_half_along(self.basis().forward)
    }

    /// [`Camera::depth_half`] with the direction into the screen already worked out.
    fn depth_half_along(&self, forward: Unit3) -> f64 {
        let half = self.viewport.width().max(self.viewport.height()) * 0.5;
        let screens = (half / self.scale.px_per_mm.max(tol::DIRECTION)) * ORTHO_SCREENS + ORTHO_REACH_MM;
        match self.scene {
            SceneExtent::Unmeasured => screens,
            SceneExtent::Sphere { centre, radius } => {
                let along = (centre - self.target).dot(forward.get());
                screens.max((along.abs() + radius) * ORTHO_SCENE_SLACK)
            }
        }
    }

    /// The near plane in perspective, millimetres from the eye along the ray of sight; zero in orthographic. A ray of
    /// the pick starts here, the raster cuts triangles here and the graphics card clips here, so nothing nearer than
    /// what the depth buffer holds is drawn or picked.
    #[must_use]
    pub fn near(&self) -> f64 {
        let inv = self.inv_d_eye();
        if inv > 0.0 { NEAR_SHARE / inv } else { 0.0 }
    }

    /// The model displacement in the plane of the centre that lands `s` away from the centre of the viewport.
    fn side_at(&self, s: ScreenPoint, basis: &Basis) -> Vec3 {
        let centre = self.viewport.centre();
        let scale = self.scale.px_per_mm.max(tol::DIRECTION);
        let across = (s.x - centre.x) / scale;
        let upward = -(s.y - centre.y) / scale;
        basis.right.get() * across + basis.up.get() * upward
    }
}

/// The scene's bounding sphere from its box: the extent [`Camera::scene`] is set from.
#[must_use]
pub fn scene_extent(bounds: Box3) -> SceneExtent {
    match bounds.centre() {
        Some(centre) => SceneExtent::Sphere { centre, radius: bounds.diagonal() * 0.5 },
        None => SceneExtent::Unmeasured,
    }
}

/// The camera worked out for projecting many points ([`Camera::lens`]): what [`Camera::project`] and
/// [`Camera::facing_triangle`] read, read once.
#[derive(Clone, Copy, Debug)]
pub struct Lens {
    basis: Basis,
    target: Point3,
    inv_d_eye: f64,
    centre: ScreenPoint,
    px_per_mm: f64,
    eye: Option<Point3>,
    depth_half: f64,
}

impl Lens {
    /// Where the eye stands: [`Camera::eye`], worked out once.
    #[must_use]
    pub fn eye(&self) -> Option<Point3> {
        self.eye
    }

    /// Into the screen, from the eye to the centre.
    #[must_use]
    pub fn forward(&self) -> Unit3 {
        self.basis.forward
    }

    /// The number the depth buffer holds for `depth`: [`Camera::depth_ndc`].
    #[must_use]
    pub fn depth_ndc(&self, depth: Depth) -> f32 {
        let inv = self.inv_d_eye;
        let ndc = if inv > 0.0 {
            let near = NEAR_SHARE / inv;
            near / (depth.mm + 1.0 / inv).max(near)
        } else {
            0.5 - depth.mm / (2.0 * self.depth_half)
        };
        qymcad_math::single(ndc)
    }

    /// Where a model point lands on screen and how deep it lies: the projection of [`Camera::project`].
    #[must_use]
    pub fn project(&self, p: Point3) -> Projected {
        let rel = p - self.target;
        let side = rel.dot(self.basis.right.get());
        let height = rel.dot(self.basis.up.get());
        let depth = rel.dot(self.basis.forward.get());
        let k = self.px_per_mm_at(p);
        let screen = ScreenPoint { x: self.centre.x + side * k, y: self.centre.y - height * k };
        Projected { screen, depth: Depth { mm: depth } }
    }

    /// THE RECTANGLE OF THE SCREEN `span` LIES IN: that of its eight corners, which holds the picture of every point of
    /// it, a projection from an eye in front of a box keeping it convex. `None` for a box reaching behind the eye or
    /// nearer to it than the projection divides by ([`PERSPECTIVE_FLOOR`]): what it covers is not told by its corners.
    #[must_use]
    pub fn box_on_screen(&self, span: Span3) -> Option<ScreenRect> {
        let corners = span.corners().map(|corner| self.project(corner));
        if corners.iter().any(|corner| 1.0 + corner.depth.mm * self.inv_d_eye <= PERSPECTIVE_FLOOR) {
            return None;
        }
        let along = |of: fn(ScreenPoint) -> f64, pick: fn(f64, f64) -> f64| {
            corners.iter().map(|corner| of(corner.screen)).reduce(pick)
        };
        Some(ScreenRect {
            min: ScreenPoint { x: along(|p| p.x, f64::min)?, y: along(|p| p.y, f64::min)? },
            max: ScreenPoint { x: along(|p| p.x, f64::max)?, y: along(|p| p.y, f64::max)? },
        })
    }

    /// How many points of the screen a millimetre square to the line of sight takes at the depth of `p`.
    #[must_use]
    pub fn px_per_mm_at(&self, p: Point3) -> f64 {
        let depth = (p - self.target).dot(self.basis.forward.get());
        self.px_per_mm / (1.0 + depth * self.inv_d_eye).max(PERSPECTIVE_FLOOR)
    }

    /// The back-face rule of [`Camera::facing_triangle`].
    #[must_use]
    pub fn facing_triangle(&self, triangle: Triangle3) -> Facing {
        let [first, _, _] = triangle.corners;
        let sight = match self.eye {
            Some(eye) => first - eye,
            None => self.basis.forward.get(),
        };
        let area = triangle.area_vector();
        // Seen edge on, the product is nought but for rounding: a wall square to a parallel view at yaw -45 deg and
        // pitch 35.26 deg came to -2e-17 of the lengths' product and was taken for a front face. A face turned
        // towards the eye by less than tol::PARALLEL (1e-9 rad) of its plane is edge on.
        let edge_on = tol::PARALLEL.to_radians() * area.length() * sight.length();
        if area.dot(sight) < -edge_on { Facing::Front } else { Facing::Back }
    }
}
