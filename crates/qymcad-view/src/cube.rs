//! The view cube: 26 zones - 6 faces, 12 edges, 8 corners - of one truncated cube, each mapped to its standard view.
//! The one job owned here: which zone of the cube is under the pointer, from the same polygons the cube is drawn with.
//!
//! The cube is drawn truncated because a chamfer is the zone that has to be hit: a flat cube cannot show where to aim
//! for an edge or a corner. Its 48 vertices are every sign and permutation of `(H, T, S)` with `H > T > S`; a face is
//! the octagon of the vertices whose coordinate on its axis is `H`, an edge the quadrilateral whose two coordinates are
//! `H` and `T`, a corner the hexagon of the six vertices round it. The zones are derived, not listed, so the zone
//! clicked and the zone drawn cannot differ.

use std::sync::OnceLock;

use qymcad_math::{Best, Point2, Point3, Unit3, Vec3};
use qymcad_phrase::Key;
use qymcad_settings::ViewcubeSize;

use crate::standard::Signs;
use crate::{Basis, Depth, Projected, ScreenPoint, ScreenRect, ScreenVec, StandardView};

/// Half the size of the cube.
const H: f64 = 1.0;
/// The chamfer's vertex along the middle axis.
const T: f64 = 0.72;
/// The chamfer's small vertex.
const S: f64 = 0.46;

/// A zone looking away from the eye by less than this cosine is on the far side: neither drawn nor clicked, so a click
/// on the top never lands in the bottom behind it.
const FAR_SIDE: f64 = -0.05;
/// A point this close to an edge of a zone's polygon, in points, counts as on the edge.
const ON_EDGE: f64 = 1e-4;
/// The gap between the cube and the corner of the viewport, points.
const CORNER_GAP: f64 = 18.0;
/// The gap between the cube and the home button below it, points.
const HOME_GAP: f64 = 14.0;
/// The home button, points.
const HOME_SIZE: ScreenVec = ScreenVec { x: 26.0, y: 18.0 };

/// The kind of a zone: it decides the shape and whether the zone carries a caption.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ZoneKind {
    /// An octagon with the caption of its view.
    Face,
    /// A strip between two faces: a view at 45 deg.
    Edge,
    /// A hexagon at a corner: an isometric view.
    Corner,
}

/// The caption lying on a face, as a drawing on it: the key of its words and the axes of the face that are right and
/// up for the text. On every side face up is +Z and right is the axis running right when looking at that face; the top
/// and the bottom have no world up and take +Y, and the bottom, seen from below, runs right along -X.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Caption {
    /// The words.
    pub key: Key,
    /// Rightwards for the text.
    pub right: Unit3,
    /// Upwards for the text.
    pub up: Unit3,
}

/// One zone of the cube.
#[derive(Clone, Debug, PartialEq)]
pub struct ViewCubeZone {
    /// Its kind.
    pub kind: ZoneKind,
    /// The direction from the model to the eye: the zone's normal.
    pub dir: Unit3,
    /// Its polygon in the cube's own coordinates, half-size 1, wound about `dir`.
    pub polygon: Vec<Point3>,
    /// The view a click on it turns to.
    pub view: StandardView,
    /// The caption of a face; none on edges and corners.
    pub caption: Option<Caption>,
}

/// Where the cube stands on screen and how it is turned: what drawing it and clicking it need, and nothing besides.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CubeLayout {
    /// The centre of the cube on screen.
    pub centre: ScreenPoint,
    /// The half size of the cube on screen, points.
    pub size: f64,
    /// The camera's directions: the cube turns with the view.
    pub basis: Basis,
}

/// The table of zones, computed once: an immutable table, never written after it is made.
static ZONES: OnceLock<Vec<ViewCubeZone>> = OnceLock::new();

/// THE 26 zones, computed once from one geometry.
#[must_use]
pub fn viewcube_zones() -> &'static [ViewCubeZone] {
    ZONES.get_or_init(build_zones)
}

/// The front zone under `s`, the nearest when two overlap; none over the far side or off the cube.
#[must_use]
pub fn viewcube_zone_at(cube: &CubeLayout, s: ScreenPoint) -> Option<&'static ViewCubeZone> {
    let forward = cube.basis.forward.get();
    let mut best = Best::least();
    for zone in viewcube_zones() {
        if zone.dir.get().dot(forward) > FAR_SIDE {
            continue;
        }
        let corners: Vec<ScreenPoint> = zone.polygon.iter().map(|p| cube.project(*p).screen).collect();
        if !inside_convex(s, &corners) {
            continue;
        }
        best.offer(zone.depth(cube), zone);
    }
    best.found()
}

impl ViewCubeZone {
    /// The mean depth of the zone's corners as the cube is turned: the order zones are drawn in, far first.
    #[must_use]
    pub fn depth(&self, cube: &CubeLayout) -> f64 {
        let count = qymcad_value::real(self.polygon.len().max(1));
        self.polygon.iter().map(|p| cube.project(*p).depth.mm).sum::<f64>() / count
    }

    /// The middle of the zone as the cube lays it on the screen: the mean of its corners, where a click on the zone
    /// lands.
    #[must_use]
    pub fn middle(&self, cube: &CubeLayout) -> ScreenPoint {
        let count = qymcad_value::real(self.polygon.len().max(1));
        let corners: Vec<ScreenPoint> = self.polygon.iter().map(|p| cube.project(*p).screen).collect();
        ScreenPoint {
            x: corners.iter().map(|c| c.x).sum::<f64>() / count,
            y: corners.iter().map(|c| c.y).sum::<f64>() / count,
        }
    }

    /// Whether the zone faces the eye and is drawn and clicked.
    #[must_use]
    pub fn faces_eye(&self, cube: &CubeLayout) -> bool {
        self.dir.get().dot(cube.basis.forward.get()) <= FAR_SIDE
    }
}

impl CubeLayout {
    /// The cube in the top-right corner of `viewport`, turned by `basis`, of the size the settings chose. The sizes
    /// were measured on a 2K screen: the middle one 30 per cent smaller than first drawn, which took a noticeable part
    /// of the viewport.
    #[must_use]
    pub fn of(viewport: ScreenRect, basis: Basis, size: ViewcubeSize) -> CubeLayout {
        let half = match size {
            ViewcubeSize::Small => 32.0,
            ViewcubeSize::Medium => 48.0,
            ViewcubeSize::Large => 67.0,
        };
        let centre = ScreenPoint { x: viewport.max.x - half - CORNER_GAP, y: viewport.min.y + half + CORNER_GAP };
        CubeLayout { centre, size: half, basis }
    }

    /// Where a point of the cube lands, and how deep it lies.
    #[must_use]
    pub fn project(&self, p: Point3) -> Projected {
        let v = p.to_vec();
        Projected {
            screen: ScreenPoint {
                x: self.centre.x + v.dot(self.basis.right.get()) * self.size,
                y: self.centre.y - v.dot(self.basis.up.get()) * self.size,
            },
            depth: Depth { mm: v.dot(self.basis.forward.get()) },
        }
    }

    /// Where the cube and its home button stand on the screen, whatever way it is turned: a corner of the cube lies
    /// at most sqrt(3) of its half size from the centre, the home button under it. What else is laid over the view
    /// (the box of a tool) keeps off it.
    #[must_use]
    pub fn bounds(&self) -> ScreenRect {
        let reach = self.size * 3.0_f64.sqrt();
        let home = self.home_button();
        let min = ScreenPoint { x: self.centre.x - reach, y: self.centre.y - reach };
        let max =
            ScreenPoint { x: (self.centre.x + reach).max(home.max.x), y: (self.centre.y + reach).max(home.max.y) };
        ScreenRect { min, max }
    }

    /// The home button, below the cube.
    #[must_use]
    pub fn home_button(&self) -> ScreenRect {
        let centre = ScreenPoint { x: self.centre.x, y: self.centre.y + self.size + HOME_GAP };
        let min = ScreenPoint { x: centre.x - HOME_SIZE.x * 0.5, y: centre.y - HOME_SIZE.y * 0.5 };
        ScreenRect::at(min, HOME_SIZE)
    }
}

/// Whether `p` lies inside a convex polygon wound either way.
fn inside_convex(p: ScreenPoint, polygon: &[ScreenPoint]) -> bool {
    if polygon.len() < 3 {
        return false;
    }
    let mut left = false;
    let mut right = false;
    for (index, a) in polygon.iter().enumerate() {
        let b = polygon[(index + 1) % polygon.len()];
        let cross = (b.x - a.x) * (p.y - a.y) - (b.y - a.y) * (p.x - a.x);
        if cross > ON_EDGE {
            left = true;
        } else if cross < -ON_EDGE {
            right = true;
        }
        if left && right {
            return false;
        }
    }
    true
}

/// Write `value` as the coordinate on `axis`.
fn put(coords: &mut Vec3, axis: Axis, value: f64) {
    match axis {
        Axis::X => coords.x = value,
        Axis::Y => coords.y = value,
        Axis::Z => coords.z = value,
    }
}

/// A point given in the order `axes` names them (`at.x` on the first, `at.y` on the second, `at.z` on the third), put
/// back on X, Y and Z.
fn on_axes(axes: Axes, at: Point3) -> Point3 {
    let mut coords = Vec3::ZERO;
    put(&mut coords, axes.first, at.x);
    put(&mut coords, axes.second, at.y);
    put(&mut coords, axes.third, at.z);
    Point3::from_vec(coords)
}

/// An axis of the cube.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Axis {
    X,
    Y,
    Z,
}

/// Three different axes in an order.
#[derive(Clone, Copy, Debug)]
struct Axes {
    first: Axis,
    second: Axis,
    third: Axis,
}

const ALL_AXES: [Axis; 3] = [Axis::X, Axis::Y, Axis::Z];

/// The octagon of a face in the face's own two axes: the chamfered corners `(+-T, +-S)` and `(+-S, +-T)`.
const FACE_RING: [Point2; 8] = [
    Point2 { x: T, y: S },
    Point2 { x: S, y: T },
    Point2 { x: -S, y: T },
    Point2 { x: -T, y: S },
    Point2 { x: -T, y: -S },
    Point2 { x: -S, y: -T },
    Point2 { x: S, y: -T },
    Point2 { x: T, y: -S },
];

/// The step of a zone along `axis`.
fn signs_on(axis: Axis, sign: i8) -> Signs {
    match axis {
        Axis::X => Signs { x: sign, y: 0, z: 0 },
        Axis::Y => Signs { x: 0, y: sign, z: 0 },
        Axis::Z => Signs { x: 0, y: 0, z: sign },
    }
}

/// The two axes after `axis` in the cycle X -> Y -> Z.
fn after(axis: Axis) -> Axes {
    match axis {
        Axis::X => Axes { first: Axis::X, second: Axis::Y, third: Axis::Z },
        Axis::Y => Axes { first: Axis::Y, second: Axis::Z, third: Axis::X },
        Axis::Z => Axes { first: Axis::Z, second: Axis::X, third: Axis::Y },
    }
}

/// The caption frame of a face, as a table: a formula from the order of the axes stands the text upright on +-Y and
/// turns it upside down on -X.
fn caption_of(view: StandardView) -> Option<Caption> {
    let along = |x: f64, y: f64, z: f64| Vec3 { x, y, z }.unit().unwrap_or(Unit3::X);
    let caption = |right: Unit3, up: Unit3| Some(Caption { key: view.key(), right, up });
    match view {
        StandardView::Front => caption(Unit3::X, Unit3::Z),
        StandardView::Back => caption(along(-1.0, 0.0, 0.0), Unit3::Z),
        StandardView::Right => caption(Unit3::Y, Unit3::Z),
        StandardView::Left => caption(along(0.0, -1.0, 0.0), Unit3::Z),
        StandardView::Top => caption(Unit3::X, Unit3::Y),
        StandardView::Bottom => caption(along(-1.0, 0.0, 0.0), Unit3::Y),
        StandardView::Edge(_) | StandardView::Corner(_) | StandardView::Home => None,
    }
}

/// A zone of the cube for the step `signs`.
fn zone(kind: ZoneKind, signs: Signs, polygon: Vec<Point3>) -> Option<ViewCubeZone> {
    let view = StandardView::of_signs(signs)?;
    Some(ViewCubeZone { kind, dir: signs.unit(), polygon, view, caption: caption_of(view) })
}

/// Order the vertices round the normal, so a polygon is never drawn as a star nor picked wrong.
fn wound(mut polygon: Vec<Point3>, normal: Unit3) -> Vec<Point3> {
    let count = qymcad_value::real(polygon.len().max(1));
    let sum = polygon.iter().fold(Vec3::ZERO, |sum, p| sum + p.to_vec());
    let centre = Point3::from_vec(sum * (1.0 / count));
    let u = normal.any_perpendicular();
    let v = normal.get().cross(u.get());
    polygon.sort_by(|a, b| {
        let angle = |p: &Point3| {
            let d = *p - centre;
            d.dot(v).atan2(d.dot(u.get()))
        };
        angle(a).total_cmp(&angle(b))
    });
    polygon
}

/// The signs a zone steps by along one axis.
const SIGNS: [i8; 2] = [1, -1];

fn build_zones() -> Vec<ViewCubeZone> {
    let mut out = Vec::with_capacity(26);
    face_zones(&mut out);
    edge_zones(&mut out);
    corner_zones(&mut out);
    out
}

/// The six octagons, in the plane where the coordinate on their axis is `H`.
fn face_zones(out: &mut Vec<ViewCubeZone>) {
    for axis in ALL_AXES {
        for sign in SIGNS {
            let level = f64::from(sign) * H;
            let axes = after(axis);
            let polygon = FACE_RING.into_iter().map(|p| on_axes(axes, Point3 { x: level, y: p.x, z: p.y })).collect();
            let step = signs_on(axis, sign);
            out.extend(zone(ZoneKind::Face, step, wound(polygon, step.unit())));
        }
    }
}

/// The twelve strips between two faces.
fn edge_zones(out: &mut Vec<ViewCubeZone>) {
    for (index, first) in ALL_AXES.into_iter().enumerate() {
        for second in ALL_AXES.into_iter().skip(index + 1) {
            let third = ALL_AXES.into_iter().find(|axis| *axis != first && *axis != second).unwrap_or(Axis::Z);
            let axes = Axes { first, second, third };
            for first_sign in SIGNS {
                for second_sign in SIGNS {
                    let along_first = f64::from(first_sign);
                    let along_second = f64::from(second_sign);
                    let polygon = vec![
                        on_axes(axes, Point3 { x: along_first * H, y: along_second * T, z: S }),
                        on_axes(axes, Point3 { x: along_first * T, y: along_second * H, z: S }),
                        on_axes(axes, Point3 { x: along_first * T, y: along_second * H, z: -S }),
                        on_axes(axes, Point3 { x: along_first * H, y: along_second * T, z: -S }),
                    ];
                    let step = signs_on(first, first_sign).and(signs_on(second, second_sign));
                    out.extend(zone(ZoneKind::Edge, step, wound(polygon, step.unit())));
                }
            }
        }
    }
}

/// The eight hexagons. Six vertices and not three: three faces and three edges meet at a corner, and a triangle
/// through three of the vertices left three holes between it and the edge strips.
fn corner_zones(out: &mut Vec<ViewCubeZone>) {
    for sign_x in SIGNS {
        for sign_y in SIGNS {
            for sign_z in SIGNS {
                let east = f64::from(sign_x);
                let north = f64::from(sign_y);
                let high = f64::from(sign_z);
                let polygon = vec![
                    Point3 { x: east * H, y: north * T, z: high * S },
                    Point3 { x: east * H, y: north * S, z: high * T },
                    Point3 { x: east * T, y: north * H, z: high * S },
                    Point3 { x: east * S, y: north * H, z: high * T },
                    Point3 { x: east * T, y: north * S, z: high * H },
                    Point3 { x: east * S, y: north * T, z: high * H },
                ];
                let step = Signs { x: sign_x, y: sign_y, z: sign_z };
                out.extend(zone(ZoneKind::Corner, step, wound(polygon, step.unit())));
            }
        }
    }
}
