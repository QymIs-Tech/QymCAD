//! Generated meshes the ported tables need beyond `specimens`: a bar with every edge rounded, a box drawn as a grid, a
//! washer, a cone cut short, a thread drawn as rings, a cylinder under a knob set off its axis, a cylinder cut at a
//! slant, a vaulted box, a spring, a sheet, a band wound round an axis, a flat disk and a spherical cap. Every corner lies on the surface it was
//! cut from, so every answer is known without a kernel; and the few doors every table runs a mesh through.

use core::f64::consts::{FRAC_PI_4, TAU};

use qymcad_kernel_port::KindCounts;
use qymcad_math::{Point3, Vec3};
use qymcad_meshfit::{Classification, RecogniseSettings, RecognisedSurface, Recognition, classify, recognise};

use crate::specimens::{At, Axis, Chordal, Counting, Ends, Exact, Soup, real, revolve, segments};

/// Straight up.
const UP: Vec3 = Vec3 { x: 0.0, y: 0.0, z: 1.0 };
/// Straight down.
const DOWN: Vec3 = Vec3 { x: 0.0, y: 0.0, z: -1.0 };

/// The middle of triangle `t` of `soup`.
pub(crate) fn middle(soup: &Soup, t: [u32; 3]) -> Point3 {
    let [a, b, c] = t.map(|i| soup.corner(i).to_vec());
    Point3::from_vec((a + b + c) * (1.0 / 3.0))
}

/// Triangle `t` pushed onto `soup`, wound so that its normal points within a right angle of `out`.
pub(crate) fn push_facing(soup: &mut Soup, t: [u32; 3], out: Vec3) {
    let [a, b, c] = t.map(|i| soup.corner(i));
    let turned = (b - a).cross(c - a).dot(out) < 0.0;
    soup.triangles.push(if turned { [t[0], t[2], t[1]] } else { t });
}

/// The quad `a b c d` (in turn round it) pushed as two triangles, each facing the way `out` gives for its middle. A
/// triangle with two corners in one (at a pole) is left out.
fn push_quad(soup: &mut Soup, quad: [u32; 4], out: &dyn Fn(Point3) -> Vec3) {
    let [a, b, c, d] = quad;
    for t in [[a, b, c], [a, c, d]] {
        if t[0] == t[1] || t[1] == t[2] || t[0] == t[2] {
            continue;
        }
        let way = out(middle(soup, t));
        push_facing(soup, t, way);
    }
}

/// Rings of corners joined in turn into bands of quads, each ring closing on itself.
fn bands(soup: &mut Soup, rings: &[Vec<u32>], out: &dyn Fn(Point3) -> Vec3) {
    for (low, high) in rings.iter().zip(rings.iter().skip(1)) {
        let low_next = low.iter().cycle().skip(1);
        let high_next = high.iter().cycle().skip(1);
        for (((a, b), c), d) in low.iter().zip(low_next).zip(high_next).zip(high.iter()) {
            push_quad(soup, [*a, *b, *c, *d], out);
        }
    }
}

/// A fan from `hub` to every side of the closed `ring`.
fn fan(soup: &mut Soup, hub: u32, ring: &[u32], out: Vec3) {
    for (a, b) in ring.iter().zip(ring.iter().cycle().skip(1)) {
        push_facing(soup, [hub, *a, *b], out);
    }
}

/// A place in a net: its row and its column.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Cell {
    pub(crate) row: usize,
    pub(crate) column: usize,
}

/// A square net of `cells` x `cells` squares, each cut in two along its diagonal: where each corner stands, and the way
/// the face it draws looks out.
pub(crate) struct Net<'a> {
    pub(crate) cells: usize,
    pub(crate) at: &'a dyn Fn(Cell) -> Point3,
    pub(crate) out: &'a dyn Fn(Point3) -> Vec3,
}

/// The net laid onto `soup`: corners of its own (a weld joins them to the next net's), every triangle facing out.
pub(crate) fn lay(soup: &mut Soup, net: &Net<'_>) {
    let base = soup.points.len();
    for row in 0..=net.cells {
        for column in 0..=net.cells {
            soup.points.push((net.at)(Cell { row, column }));
        }
    }
    let side = net.cells + 1;
    let id = |cell: Cell| u32::try_from(base + cell.row * side + cell.column).unwrap_or(u32::MAX);
    for row in 0..net.cells {
        for column in 0..net.cells {
            let quad = [
                id(Cell { row, column }),
                id(Cell { row: row + 1, column }),
                id(Cell { row: row + 1, column: column + 1 }),
                id(Cell { row, column: column + 1 }),
            ];
            push_quad(soup, quad, net.out);
        }
    }
}

fn with(p: Point3, axis: Axis, value: f64) -> Point3 {
    match axis {
        Axis::X => Point3 { x: value, ..p },
        Axis::Y => Point3 { y: value, ..p },
        Axis::Z => Point3 { z: value, ..p },
    }
}

fn unit(axis: Axis) -> Vec3 {
    match axis {
        Axis::X => Vec3 { x: 1.0, y: 0.0, z: 0.0 },
        Axis::Y => Vec3 { x: 0.0, y: 1.0, z: 0.0 },
        Axis::Z => UP,
    }
}

/// The values a box's grid takes along each axis, as many along every axis, from the box's low face to its high one.
struct Grids {
    x: Vec<f64>,
    y: Vec<f64>,
    z: Vec<f64>,
}

impl Grids {
    fn along(&self, axis: Axis) -> &[f64] {
        match axis {
            Axis::X => &self.x,
            Axis::Y => &self.y,
            Axis::Z => &self.z,
        }
    }
}

/// Which of the two faces square to an axis.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Level {
    Low,
    High,
}

/// A face of the box: the axis it is square to, which of the two it is, and the axes its net runs along.
#[derive(Clone, Copy, Debug)]
struct BoxFace {
    square_to: Axis,
    level: Level,
    rows: Axis,
    columns: Axis,
}

/// The six faces of a box.
const BOX_FACES: [BoxFace; 6] = [
    BoxFace { square_to: Axis::Z, level: Level::Low, rows: Axis::X, columns: Axis::Y },
    BoxFace { square_to: Axis::Z, level: Level::High, rows: Axis::X, columns: Axis::Y },
    BoxFace { square_to: Axis::Y, level: Level::Low, rows: Axis::X, columns: Axis::Z },
    BoxFace { square_to: Axis::Y, level: Level::High, rows: Axis::X, columns: Axis::Z },
    BoxFace { square_to: Axis::X, level: Level::Low, rows: Axis::Y, columns: Axis::Z },
    BoxFace { square_to: Axis::X, level: Level::High, rows: Axis::Y, columns: Axis::Z },
];

/// The box spanned by `grids`, every face a net of the grid, every corner moved by `shape` once it stands on the box.
/// A corner two faces share is the same number on both, so the weld joins the faces.
fn boxed(grids: &Grids, shape: &dyn Fn(Point3) -> Point3) -> Soup {
    let mut soup = Soup::default();
    for face in BOX_FACES {
        let fixed = grids.along(face.square_to);
        let end = if face.level == Level::Low { fixed.first() } else { fixed.last() };
        let value = end.copied().unwrap_or(0.0);
        let sign = if face.level == Level::Low { -1.0 } else { 1.0 };
        let rows = grids.along(face.rows);
        let columns = grids.along(face.columns);
        let at = |cell: Cell| {
            let on_face = with(Point3::ORIGIN, face.square_to, value);
            let row = rows.get(cell.row).copied().unwrap_or(0.0);
            let column = columns.get(cell.column).copied().unwrap_or(0.0);
            shape(with(with(on_face, face.rows, row), face.columns, column))
        };
        let out = move |_: Point3| unit(face.square_to) * sign;
        lay(&mut soup, &Net { cells: rows.len().saturating_sub(1), at: &at, out: &out });
    }
    soup
}

/// `cells` even steps from zero to `length`, both ends exact.
fn even(length: f64, cells: usize) -> Vec<f64> {
    (0..=cells).map(|i| if i == cells { length } else { length * real(i) / real(cells) }).collect()
}

/// The side of the gridded cube.
pub(crate) const CUBE_SIDE: f64 = 100.0;

/// How a gridded cube is drawn and spoilt.
#[derive(Clone, Copy, Debug)]
pub(crate) struct GridCube {
    /// Squares along each side of a face.
    pub(crate) cells: usize,
    /// How far each of the eight corners is pushed out along the cube's diagonal, mm.
    pub(crate) push: f64,
    /// How far the middle corner of the top is pushed in, mm.
    pub(crate) dent: f64,
}

/// A cube of [`CUBE_SIDE`] from the origin, every face a grid of its own, spoilt as `cube` says.
pub(crate) fn gridded_cube(cube: GridCube) -> Soup {
    let side = CUBE_SIDE;
    let line = even(side, cube.cells);
    let grids = Grids { x: line.clone(), y: line.clone(), z: line };
    let at_end = |c: f64| c.abs() < 1e-9 || (c - side).abs() < 1e-9;
    let at_middle = |c: f64| (c - side / 2.0).abs() < 1e-9;
    let shape = |q: Point3| {
        if at_end(q.x) && at_end(q.y) && at_end(q.z) {
            let away = |c: f64| if c > side / 2.0 { 1.0 } else { -1.0 };
            let step = cube.push / 3.0_f64.sqrt();
            return Point3 { x: q.x + away(q.x) * step, y: q.y + away(q.y) * step, z: q.z + away(q.z) * step };
        }
        if at_middle(q.x) && at_middle(q.y) && (q.z - side).abs() < 1e-9 {
            Point3 { z: q.z - cube.dent, ..q }
        } else {
            q
        }
    };
    boxed(&grids, &shape)
}

/// The sizes of the rounded bar, mm: a box of 40 x 20 x 10 from the origin, every edge rounded by 2.
pub(crate) const BAR_X: f64 = 40.0;
pub(crate) const BAR_Y: f64 = 20.0;
pub(crate) const BAR_Z: f64 = 10.0;
pub(crate) const BAR_ROUND: f64 = 2.0;

/// The squares across the flat middle of every face of the bar.
const BAR_FLAT_CELLS: usize = 4;

/// One axis of the bar: its length and the chord deflection its rounding is cut at, mm.
#[derive(Clone, Copy)]
struct GridAlong {
    length: f64,
    deflection: f64,
}

/// The grid along one axis of the bar of `length`: the rounding cut into steps of equal turn, so that the chords stand
/// off it by no more than `deflection`, and the flat middle in even squares. Both faces a rounding joins step it alike,
/// the quarter turn split in two halves at the box's edge.
fn rounded_grid(along: GridAlong) -> Vec<f64> {
    let GridAlong { length, deflection } = along;
    let r = BAR_ROUND;
    let half = segments(Chordal { radius: r, deflection }).div_ceil(8).max(1);
    let mut out = vec![0.0];
    for i in 1..half {
        let turn = FRAC_PI_4 * real(half - i) / real(half);
        out.push(r - r * turn.tan());
    }
    out.push(r);
    for i in 1..BAR_FLAT_CELLS {
        out.push(r + (length - 2.0 * r) * real(i) / real(BAR_FLAT_CELLS));
    }
    out.push(length - r);
    for i in 1..half {
        let turn = FRAC_PI_4 * real(i) / real(half);
        out.push(length - r + r * turn.tan());
    }
    out.push(length);
    out
}

/// The bar of [`BAR_X`] x [`BAR_Y`] x [`BAR_Z`] with every edge rounded by [`BAR_ROUND`]: 6 planes, 12 cylinders
/// and 8 corner spheres, every one tangent to its neighbours. A corner of the box's grid goes to the nearest point of
/// the inner box (the box shrunk by the rounding) and out from it by the rounding: on a face, a cylinder or a sphere.
pub(crate) fn rounded_bar(deflection: f64) -> Soup {
    let grids = Grids {
        x: rounded_grid(GridAlong { length: BAR_X, deflection }),
        y: rounded_grid(GridAlong { length: BAR_Y, deflection }),
        z: rounded_grid(GridAlong { length: BAR_Z, deflection }),
    };
    let r = BAR_ROUND;
    let shape = |q: Point3| {
        let inner = Point3 { x: q.x.clamp(r, BAR_X - r), y: q.y.clamp(r, BAR_Y - r), z: q.z.clamp(r, BAR_Z - r) };
        (q - inner).unit().map_or(q, |away| inner + away.get() * r)
    };
    boxed(&grids, &shape)
}

/// What the bar's surface is at `p`: how many of its coordinates stand outside the inner box - one on a flat face, two
/// on a rounding, three on a corner sphere.
pub(crate) fn bar_part_at(p: Point3) -> usize {
    let r = BAR_ROUND;
    let outside = [p.x < r || p.x > BAR_X - r, p.y < r || p.y > BAR_Y - r, p.z < r || p.z > BAR_Z - r];
    outside.iter().filter(|o| **o).count()
}

/// The centres of the bar's corner spheres.
pub(crate) fn bar_corner_centres() -> Vec<Point3> {
    let r = BAR_ROUND;
    let mut out = Vec::new();
    for x in [r, BAR_X - r] {
        for y in [r, BAR_Y - r] {
            for z in [r, BAR_Z - r] {
                out.push(Point3 { x, y, z });
            }
        }
    }
    out
}

/// A profile turned about Z at the chord deflection `deflection` of its widest reach.
fn turned(profile: &[At], deflection: f64, ends: Ends) -> Soup {
    let widest = profile.iter().map(|at| at.reach).fold(0.0, f64::max);
    revolve(profile, segments(Chordal { radius: widest, deflection }), ends)
}

/// A washer about Z: walls of radius 5 and 10, flat sides at z = 0 and 4.
pub(crate) fn washer(deflection: f64) -> Soup {
    let profile = [
        At { reach: 5.0, height: 0.0 },
        At { reach: 10.0, height: 0.0 },
        At { reach: 10.0, height: 4.0 },
        At { reach: 5.0, height: 4.0 },
    ];
    turned(&profile, deflection, Ends::Closed)
}

/// The washer with a chamfer of 0.5 at 45 deg on its outer rim at the top: a conical band 0.71 wide about a radius of
/// 9.75.
pub(crate) fn chamfered_washer(deflection: f64) -> Soup {
    let profile = [
        At { reach: 5.0, height: 0.0 },
        At { reach: 10.0, height: 0.0 },
        At { reach: 10.0, height: 3.5 },
        At { reach: 9.5, height: 4.0 },
        At { reach: 5.0, height: 4.0 },
    ];
    turned(&profile, deflection, Ends::Closed)
}

/// A cone cut short: radius 10 at z = 0, radius 4 at z = 20. Its half angle is atan(6 / 20), its tip at z = 100 / 3.
pub(crate) fn frustum(deflection: f64) -> Soup {
    let profile = [
        At { reach: 0.0, height: 0.0 },
        At { reach: 10.0, height: 0.0 },
        At { reach: 4.0, height: 20.0 },
        At { reach: 0.0, height: 20.0 },
    ];
    turned(&profile, deflection, Ends::Open)
}

/// The rings of the thread drawn as rings, its core and crest radii, its root and crest widths and its pitch, mm.
pub(crate) const THREAD_RINGS: u32 = 10;
const THREAD_CORE: f64 = 1.2;
const THREAD_CREST: f64 = 1.5;
const THREAD_ROOT_WIDTH: f64 = 0.06;
const THREAD_CREST_WIDTH: f64 = 0.06;
const THREAD_PITCH: f64 = 0.5;

/// A run of a profile: how far it rises and the reach it ends at.
#[derive(Clone, Copy, Debug)]
struct Run {
    rise: f64,
    reach: f64,
}

/// A thread drawn as rings, as catalogue screws come: ten rings of a 0.5 pitch on a core of 1.2, 1.5 at the crests,
/// each ring a cone up, a crest cylinder 0.06 wide and a cone down, the rings standing on root cylinders 0.06 wide, a
/// plane at either end: 2 planes, 21 cylinders, 20 cones.
pub(crate) fn thread_as_rings(deflection: f64) -> Soup {
    let flank = (THREAD_PITCH - THREAD_ROOT_WIDTH - THREAD_CREST_WIDTH) / 2.0;
    let ring = [
        Run { rise: THREAD_ROOT_WIDTH, reach: THREAD_CORE },
        Run { rise: flank, reach: THREAD_CREST },
        Run { rise: THREAD_CREST_WIDTH, reach: THREAD_CREST },
        Run { rise: flank, reach: THREAD_CORE },
    ];
    let mut profile = vec![At { reach: 0.0, height: 0.0 }, At { reach: THREAD_CORE, height: 0.0 }];
    let mut height = 0.0;
    for _ in 0..THREAD_RINGS {
        for run in ring {
            height += run.rise;
            profile.push(At { reach: run.reach, height });
        }
    }
    height += THREAD_ROOT_WIDTH;
    profile.push(At { reach: THREAD_CORE, height });
    profile.push(At { reach: 0.0, height });
    turned(&profile, deflection, Ends::Open)
}

/// The radius of the band wound round Z.
pub(crate) const BAND_RADIUS: f64 = 5.0;

/// A band 0.06 wide wound three turns round the cylinder of [`BAND_RADIUS`] about Z, rising 1.5 a turn, a corner every
/// 5 deg along it: the crest of an M10 thread with its groove left out, an open mesh. Its loops wind round the axis, so
/// it is cut by the plane through the axis into halves, every one on the same cylinder; a side across the band rises
/// 0.081 over 5 deg, its ends 0.04 off a circle at their mean height, inside the room an edge of tangent surfaces gets
/// on a body of this size (0.077).
pub(crate) fn wound_band() -> Soup {
    let steps = 3 * 72;
    let mut soup = Soup::default();
    let mut low = Vec::new();
    let mut high = Vec::new();
    for k in 0..=steps {
        let turn = TAU * real(k) / 72.0;
        let at =
            |lift: f64| Point3 { x: BAND_RADIUS * turn.cos(), y: BAND_RADIUS * turn.sin(), z: 1.5 * turn / TAU + lift };
        low.push(soup.point(at(0.0)));
        high.push(soup.point(at(0.06)));
    }
    for k in 0..steps {
        push_quad(&mut soup, [low[k], low[k + 1], high[k + 1], high[k]], &|p: Point3| Vec3 { x: p.x, y: p.y, z: 0.0 });
    }
    soup
}

/// The cylinder under the knob: radius 10 about Z from z = 0.
pub(crate) const KNOB_WALL: f64 = 10.0;
/// The knob: a sphere of 10.5 about (0.1, 0, 30), its centre off the cylinder's axis.
pub(crate) const KNOB_CENTRE: Point3 = Point3 { x: 0.1, y: 0.0, z: 30.0 };
pub(crate) const KNOB_RADIUS: f64 = 10.5;

/// A cylinder of 10 with a sphere of 10.5 fused onto its top, the sphere's centre 0.1 off the axis: the wall meets the
/// sphere along `z = 30 - sqrt(10.24 + 2 cos f)`, a curve that swings by 0.63 round the axis. The wall is one band of
/// long strips up to that curve, the way a kernel meshes a wall under a boolean; the sphere runs from that curve to
/// its top along arcs towards the top.
pub(crate) fn knob_on_a_post(deflection: f64) -> Soup {
    let around = segments(Chordal { radius: KNOB_RADIUS, deflection });
    let rows = around / 3;
    let mut soup = Soup::default();
    let bottom = soup.point(Point3::ORIGIN);
    let top = soup.point(Point3 { z: KNOB_CENTRE.z + KNOB_RADIUS, ..KNOB_CENTRE });
    let mut base = Vec::new();
    let mut seams = Vec::new();
    let mut knob: Vec<Vec<u32>> = vec![Vec::new(); rows];
    for step in 0..around {
        let f = TAU * real(step) / real(around);
        let foot = Point3 { x: KNOB_WALL * f.cos(), y: KNOB_WALL * f.sin(), z: 0.0 };
        let seam = Point3 { z: KNOB_CENTRE.z - (10.24 + 2.0 * f.cos()).sqrt(), ..foot };
        base.push(soup.point(foot));
        seams.push(soup.point(seam));
        let from = (seam - KNOB_CENTRE) * (1.0 / KNOB_RADIUS);
        for (row, ring) in knob.iter_mut().enumerate().skip(1) {
            let share = real(row) / real(rows);
            let direction = (from * (1.0 - share) + UP * share).unit().map_or(UP, qymcad_math::Unit3::get);
            ring.push(soup.point(KNOB_CENTRE + direction * KNOB_RADIUS));
        }
    }
    knob[0].clone_from(&seams);
    knob.push(vec![top; around]);
    fan(&mut soup, bottom, &base, DOWN);
    bands(&mut soup, &[base, seams], &|m: Point3| Vec3 { x: m.x, y: m.y, z: 0.0 });
    bands(&mut soup, &knob, &|m: Point3| m - KNOB_CENTRE);
    soup
}

/// The slant of the cut post's top, about X.
pub(crate) const SLANT_DEG: f64 = 30.0;

/// A cylinder of 10 about Z from z = 0, cut at the top by the plane through (0, 0, 15) turned 30 deg about X: the top
/// is an ellipse of half axes 10 / cos 30 = 11.547 and 10.
pub(crate) fn slanted_post(deflection: f64) -> Soup {
    let r = 10.0;
    let around = segments(Chordal { radius: r, deflection });
    let slope = SLANT_DEG.to_radians().tan();
    let mut soup = Soup::default();
    let bottom = soup.point(Point3::ORIGIN);
    let top = soup.point(Point3 { x: 0.0, y: 0.0, z: 15.0 });
    let mut low = Vec::new();
    let mut high = Vec::new();
    for step in 0..around {
        let f = TAU * real(step) / real(around);
        let foot = Point3 { x: r * f.cos(), y: r * f.sin(), z: 0.0 };
        low.push(soup.point(foot));
        high.push(soup.point(Point3 { z: 15.0 + slope * foot.y, ..foot }));
    }
    fan(&mut soup, bottom, &low, DOWN);
    fan(&mut soup, top, &high, Vec3 { x: 0.0, y: -slope, z: 1.0 });
    bands(&mut soup, &[low, high], &|m: Point3| Vec3 { x: m.x, y: m.y, z: 0.0 });
    soup
}

/// A face of the vaulted box: where each corner of its net stands, and the way it looks out.
struct VaultFace<'a> {
    at: &'a dyn Fn(Cell) -> Point3,
    out: Vec3,
}

/// The vaulted box: 40 x 40 standing on z = 0, its top the vault `z = 5 + 20 sqrt(1 - (x / 24)^2)` run along y - a
/// smooth wall on which no plane, cylinder, cone, sphere or torus lies, its bend drifting from crown to eaves as the
/// walls of a handle do. Every face is a `cells` x `cells` net; the top's triangles come first, `2 cells^2` of them.
pub(crate) fn vaulted_box(cells: usize) -> Soup {
    let h = 20.0;
    let vault = |x: f64| 5.0 + 20.0 * (1.0 - (x / 24.0).powi(2)).sqrt();
    let s = |i: usize| if i == cells { h } else { -h + 2.0 * h * real(i) / real(cells) };
    let up = |j: usize| real(j) / real(cells);
    let faces = [
        VaultFace { at: &|c: Cell| Point3 { x: s(c.row), y: s(c.column), z: vault(s(c.row)) }, out: UP },
        VaultFace { at: &|c: Cell| Point3 { x: s(c.row), y: s(c.column), z: 0.0 }, out: DOWN },
        VaultFace {
            at: &|c: Cell| Point3 { x: s(c.row), y: -h, z: vault(s(c.row)) * up(c.column) },
            out: Vec3 { x: 0.0, y: -1.0, z: 0.0 },
        },
        VaultFace {
            at: &|c: Cell| Point3 { x: s(c.row), y: h, z: vault(s(c.row)) * up(c.column) },
            out: Vec3 { x: 0.0, y: 1.0, z: 0.0 },
        },
        VaultFace {
            at: &|c: Cell| Point3 { x: -h, y: s(c.row), z: vault(-h) * up(c.column) },
            out: Vec3 { x: -1.0, y: 0.0, z: 0.0 },
        },
        VaultFace {
            at: &|c: Cell| Point3 { x: h, y: s(c.row), z: vault(h) * up(c.column) },
            out: Vec3 { x: 1.0, y: 0.0, z: 0.0 },
        },
    ];
    let mut soup = Soup::default();
    for face in faces {
        let way = face.out;
        lay(&mut soup, &Net { cells, at: face.at, out: &move |_: Point3| way });
    }
    soup
}

/// The spring: a wire of radius 1 wound three turns of radius 10 rising 4 a turn.
pub(crate) const SPRING_RADIUS: f64 = 10.0;
pub(crate) const SPRING_PITCH: f64 = 4.0;
pub(crate) const SPRING_WIRE: f64 = 1.0;
pub(crate) const SPRING_TURNS: f64 = 3.0;

/// Steps of the spring along its wire (5 deg) and round it (15 deg).
const SPRING_ALONG: usize = 216;
const SPRING_ROUND: usize = 24;

/// A place on the spring's wire: how far along the helix, and how far round the wire.
#[derive(Clone, Copy, Debug)]
struct WirePlace {
    along: f64,
    round: f64,
}

/// The middle of the spring's wire at the turn `t`.
fn spring_middle(t: f64) -> Point3 {
    let rise = SPRING_PITCH / TAU;
    Point3 { x: SPRING_RADIUS * t.cos(), y: SPRING_RADIUS * t.sin(), z: rise * t }
}

/// The way the spring's wire runs at the turn `t`.
fn spring_tangent(t: f64) -> Vec3 {
    let rise = SPRING_PITCH / TAU;
    Vec3 { x: -SPRING_RADIUS * t.sin(), y: SPRING_RADIUS * t.cos(), z: rise }
}

/// The spring of round wire, its circle swept square to the helix as a CAD program sweeps it, its ends flat fans.
pub(crate) fn spring() -> Soup {
    let at = |place: WirePlace| {
        let tangent = spring_tangent(place.along).unit().map_or(UP, qymcad_math::Unit3::get);
        let normal = Vec3 { x: -place.along.cos(), y: -place.along.sin(), z: 0.0 };
        let binormal = tangent.cross(normal);
        spring_middle(place.along) + (normal * place.round.cos() + binormal * place.round.sin()) * SPRING_WIRE
    };
    let turn_at = |i: usize| TAU * SPRING_TURNS * real(i) / real(SPRING_ALONG);
    let mut soup = Soup::default();
    let mut rings: Vec<Vec<u32>> = Vec::new();
    for i in 0..=SPRING_ALONG {
        let ring = (0..SPRING_ROUND)
            .map(|j| soup.point(at(WirePlace { along: turn_at(i), round: TAU * real(j) / real(SPRING_ROUND) })))
            .collect();
        rings.push(ring);
    }
    // a triangle of the wire faces away from the middle of the wire nearest it: the middle at its own turn, found
    // from where it stands about the axis
    let wire_out = |m: Point3| {
        let rise = SPRING_PITCH / TAU;
        let about = m.y.atan2(m.x);
        let turns = ((m.z / rise - about) / TAU).round();
        m - spring_middle(about + TAU * turns)
    };
    bands(&mut soup, &rings, &wire_out);
    let first_hub = soup.point(spring_middle(turn_at(0)));
    let last_hub = soup.point(spring_middle(turn_at(SPRING_ALONG)));
    if let Some(first) = rings.first() {
        fan(&mut soup, first_hub, first, -spring_tangent(turn_at(0)));
    }
    if let Some(last) = rings.last() {
        fan(&mut soup, last_hub, last, spring_tangent(turn_at(SPRING_ALONG)));
    }
    soup
}

/// The open sheet `z = height(x, y)` over the square of half side `half`, a `cells` x `cells` net facing up.
pub(crate) fn sheet(half: f64, cells: usize, height: &dyn Fn(Point3) -> f64) -> Soup {
    let s = |i: usize| if i == cells { half } else { -half + 2.0 * half * real(i) / real(cells) };
    let at = |c: Cell| {
        let flat = Point3 { x: s(c.row), y: s(c.column), z: 0.0 };
        Point3 { z: height(flat), ..flat }
    };
    let mut soup = Soup::default();
    lay(&mut soup, &Net { cells, at: &at, out: &|_: Point3| UP });
    soup
}

/// The rim corners of the flat disk.
const DISK_RIM: u32 = 256;

/// A flat disk of radius 100 at a height of 1.1234 about (-38.6, 4.4), 256 corners on its rim, fanned from the first:
/// every circle lies on endless spheres, so a flat face with a round rim fits one tightly.
pub(crate) fn flat_disk() -> Soup {
    let mut soup = Soup::default();
    for i in 0..DISK_RIM {
        let a = TAU * f64::from(i) / f64::from(DISK_RIM);
        soup.point(Point3 { x: -38.6 + 100.0 * a.cos(), y: 4.4 + 100.0 * a.sin(), z: 1.1234 });
    }
    soup.triangles = (1..DISK_RIM - 1).map(|i| [0, i, i + 1]).collect();
    soup
}

/// The centre and the radius of the spherical cap.
pub(crate) const CAP_CENTRE: Point3 = Point3 { x: 3.0, y: -4.0, z: 5.0 };
pub(crate) const CAP_RADIUS: f64 = 50.0;

/// The rings of the cap and the corners of each.
const CAP_RINGS: usize = 12;
const CAP_AROUND: usize = 48;

/// The cap of the sphere of [`CAP_RADIUS`] about [`CAP_CENTRE`], 60 deg from its pole, facing out.
pub(crate) fn spherical_cap() -> Soup {
    let mut soup = Soup::default();
    let pole = soup.point(CAP_CENTRE + UP * CAP_RADIUS);
    let mut rings: Vec<Vec<u32>> = vec![vec![pole; CAP_AROUND]];
    for ring in 1..=CAP_RINGS {
        let polar = 60_f64.to_radians() * real(ring) / real(CAP_RINGS);
        let corners = (0..CAP_AROUND)
            .map(|step| {
                let turn = TAU * real(step) / real(CAP_AROUND);
                let way = Vec3 { x: polar.sin() * turn.cos(), y: polar.sin() * turn.sin(), z: polar.cos() };
                soup.point(CAP_CENTRE + way * CAP_RADIUS)
            })
            .collect();
        rings.push(corners);
    }
    bands(&mut soup, &rings, &|m: Point3| m - CAP_CENTRE);
    soup
}

/// Every corner off the Z axis moved along its radius by up to `amount`, by a sequence seeded with where it stands:
/// the noise of a scan or of a coarse export, the same on every run, one move for every copy of a corner.
pub(crate) fn radially_noisy(mut soup: Soup, amount: f64) -> Soup {
    for p in &mut soup.points {
        let reach = p.x.hypot(p.y);
        if reach < 1e-9 {
            continue;
        }
        let mut seed =
            p.x.to_bits() ^ p.y.to_bits().rotate_left(21) ^ p.z.to_bits().rotate_left(42) ^ 0x9e37_79b9_7f4a_7c15;
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        let high = u32::try_from(seed >> 40).unwrap_or(0);
        let shift = amount * (f64::from(high) / f64::from(1_u32 << 24) * 2.0 - 1.0);
        p.x += p.x / reach * shift;
        p.y += p.y / reach * shift;
    }
    soup
}

/// The mesh of `soup` recognised at `settings`, every face built as its region says.
pub(crate) fn recognised(soup: &Soup, settings: &RecogniseSettings) -> Result<Recognition, String> {
    let mesh = soup.mesh().map_err(|refusal| format!("no mesh: {refusal:?}"))?;
    recognise(&mesh, settings, &Exact, None, &Counting::never()).map_err(|refusal| format!("refused: {refusal:?}"))
}

/// The mesh of `soup` classified at `settings`.
pub(crate) fn classified(soup: &Soup, settings: &RecogniseSettings) -> Result<Classification, String> {
    let mesh = soup.mesh().map_err(|refusal| format!("no mesh: {refusal:?}"))?;
    classify(&mesh, settings, &Counting::never()).map_err(|stopped| format!("{stopped:?}"))
}

/// Every region counted, whatever its kind.
pub(crate) fn regions(counts: &KindCounts) -> u32 {
    let KindCounts { plane, cylinder, cone, sphere, torus, free, helix, coil, mesh } = *counts;
    plane + cylinder + cone + sphere + torus + free + helix + coil + mesh
}

/// How far `p` lies off `surface`, for the surfaces whose distance is a formula: a plane, a cylinder, a sphere, a cone
/// and a torus.
pub(crate) fn off(surface: &RecognisedSurface, p: Point3) -> Option<f64> {
    match surface {
        RecognisedSurface::Plane(plane) => Some(plane.depth(p).abs()),
        RecognisedSurface::Cylinder(cylinder) => Some((cylinder.axis().distance(p) - cylinder.radius().mm).abs()),
        RecognisedSurface::Sphere(sphere) => Some((sphere.centre.distance(p) - sphere.radius.mm).abs()),
        RecognisedSurface::Cone(cone) => {
            let v = p - cone.apex;
            let along = v.dot(cone.axis.get());
            let across = (v.dot(v) - along * along).max(0.0).sqrt();
            Some((across * cone.half_angle.cos() - along * cone.half_angle.sin()).abs())
        }
        RecognisedSurface::Torus(torus) => {
            let v = p - torus.centre;
            let along = v.dot(torus.axis.get());
            let across = (v.dot(v) - along * along).max(0.0).sqrt();
            Some(((across - torus.major.mm).hypot(along) - torus.minor.mm).abs())
        }
        RecognisedSurface::Helix(_)
        | RecognisedSurface::RoundHelix(_)
        | RecognisedSurface::Coil(_)
        | RecognisedSurface::Spline(_)
        | RecognisedSurface::Free(_) => None,
    }
}
