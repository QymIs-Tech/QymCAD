//! The parts the finishing of a surface is run over, as triangles, and the reading of a path against them that asks
//! nothing of the dropped cutter: the part laid as points, the cutter as the solid it is.

use qymcad_math::{Length, Point2, Point3, Vec3};
use qymcad_mesh::Triangle3;
use qymcad_toolpath::{Bottom, CutterSwept, EndMill, FlatEndMillSize, Toolpath};

use crate::kit::{EVERY, tips};

/// A part, by name.
pub(crate) struct Part {
    pub(crate) name: &'static str,
    pub(crate) triangles: Vec<Triangle3>,
}

/// A place of an outline turned about Z: how far off the axis and how high.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Ring {
    pub(crate) r: f64,
    pub(crate) z: f64,
}

/// The surface of `outline` turned about Z through the origin in `sides` sides.
pub(crate) fn turned(outline: &[Ring], sides: u32) -> Vec<Triangle3> {
    let at = |ring: Ring, side: u32| {
        let turn = core::f64::consts::TAU * f64::from(side % sides) / f64::from(sides);
        Point3 { x: ring.r * turn.cos(), y: ring.r * turn.sin(), z: ring.z }
    };
    let mut out = Vec::new();
    for pair in outline.windows(2) {
        for side in 0..sides {
            quad(&mut out, [at(pair[0], side), at(pair[0], side + 1), at(pair[1], side + 1), at(pair[1], side)]);
        }
    }
    out
}

/// The two triangles of a four-sided face; a corner met twice makes one.
pub(crate) fn quad(out: &mut Vec<Triangle3>, corners: [Point3; 4]) {
    let [a, b, c, d] = corners;
    for corners in [[a, b, c], [a, c, d]] {
        let one = Triangle3 { corners };
        if one.area() > 1e-9 {
            out.push(one);
        }
    }
}

/// A frame between two rectangles about the origin at two heights, each told by its half sizes: a drafted wall, a
/// level frame.
pub(crate) fn frame(out: &mut Vec<Triangle3>, [one, other]: [Point3; 2]) {
    let corners = |half: Point3| {
        [[-1.0, -1.0], [1.0, -1.0], [1.0, 1.0], [-1.0, 1.0]].map(|[x, y]| Point3 {
            x: x * half.x,
            y: y * half.y,
            z: half.z,
        })
    };
    let (a, b) = (corners(one), corners(other));
    for side in 0..4 {
        let next = (side + 1) % 4;
        quad(out, [a[side], a[next], b[next], b[side]]);
    }
}

/// THE SHAPES A WATERLINE IS RUN OVER: outer walls, walls of cavities, both at once, and a wall under an overhang.
pub(crate) fn parts() -> Vec<Part> {
    let ring = |r, z| Ring { r, z };
    let dome = (0..=12).map(|k| core::f64::consts::FRAC_PI_2 * f64::from(k) / 12.0);
    let dome: Vec<Ring> =
        std::iter::once(ring(20.0, -10.0)).chain(dome.map(|t| ring(10.0 * t.cos(), -10.0 + 10.0 * t.sin()))).collect();
    let bowl = (0..=12).map(|k| core::f64::consts::FRAC_PI_2 * f64::from(k) / 12.0);
    let bowl: Vec<Ring> =
        std::iter::once(ring(20.0, 0.0)).chain(bowl.map(|t| ring(12.0 * t.cos(), -12.0 * t.sin()))).collect();
    let mut pocket = Vec::new();
    frame(&mut pocket, [Point3 { x: 20.0, y: 16.0, z: 0.0 }, Point3 { x: 14.0, y: 10.0, z: 0.0 }]);
    frame(&mut pocket, [Point3 { x: 14.0, y: 10.0, z: 0.0 }, Point3 { x: 12.0, y: 8.0, z: -8.0 }]);
    frame(&mut pocket, [Point3 { x: 12.0, y: 8.0, z: -8.0 }, Point3 { x: 0.0, y: 0.0, z: -8.0 }]);
    vec![
        Part {
            name: "post",
            triangles: turned(&[ring(18.0, -10.0), ring(8.0, -10.0), ring(8.0, 0.0), ring(0.0, 0.0)], 36),
        },
        Part { name: "drafted pocket", triangles: pocket },
        Part {
            name: "ring",
            triangles: turned(
                &[
                    ring(20.0, -8.0),
                    ring(13.0, -8.0),
                    ring(12.0, 0.0),
                    ring(9.0, 0.0),
                    ring(8.0, -8.0),
                    ring(0.0, -8.0),
                ],
                36,
            ),
        },
        Part { name: "dome", triangles: turned(&dome, 36) },
        Part { name: "bowl", triangles: turned(&bowl, 36) },
        Part {
            name: "bore",
            triangles: turned(&[ring(18.0, 0.0), ring(7.0, 0.0), ring(7.0, -9.0), ring(0.0, -9.0)], 36),
        },
        Part {
            name: "undercut",
            triangles: turned(
                &[
                    ring(20.0, -10.0),
                    ring(6.0, -10.0),
                    ring(6.0, -5.0),
                    ring(11.0, -4.0),
                    ring(10.0, 0.0),
                    ring(0.0, 0.0),
                ],
                36,
            ),
        },
        Part {
            name: "terrace",
            triangles: turned(
                &[
                    ring(20.0, -9.3),
                    ring(12.0, -9.3),
                    ring(11.0, -4.7),
                    ring(7.0, -4.7),
                    ring(6.5, 0.0),
                    ring(0.0, 0.0),
                ],
                36,
            ),
        },
    ]
}

/// The bottom of an end mill, mm: flat with no corner, a ball with one of its radius.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Nose {
    pub(crate) radius: f64,
    pub(crate) corner: f64,
}

/// An end mill of the bottom `nose`.
pub(crate) fn mill(nose: Nose) -> EndMill {
    let Nose { radius, corner } = nose;
    let size = FlatEndMillSize { diameter: Length::mm(2.0 * radius), flutes: 2, flute_length: Length::mm(40.0) };
    let mill = EndMill::new(size).expect("an end mill");
    if corner > 0.0 { mill.with_corner(Length::mm(corner)).expect("a corner") } else { mill }
}

/// What `tool` sweeps.
pub(crate) fn form(tool: EndMill) -> CutterSwept {
    let bottom = if tool.corner().mm > 0.0 { Bottom::Rounded { corner: tool.corner() } } else { Bottom::Flat };
    CutterSwept { radius: tool.radius(), bottom }
}

/// A place of the part with the way it faces, up.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Skin {
    pub(crate) at: Point3,
    pub(crate) faces: Vec3,
}

/// Places by the square they stand in.
pub(crate) struct Bins<T> {
    side: f64,
    held: std::collections::BTreeMap<[i64; 2], Vec<T>>,
}

impl<T: Copy> Bins<T> {
    pub(crate) fn of(side: f64, all: impl IntoIterator<Item = T>, at: impl Fn(&T) -> Point2) -> Bins<T> {
        let mut bins = Bins { side, held: std::collections::BTreeMap::new() };
        for one in all {
            let key = bins.key(at(&one));
            bins.held.entry(key).or_default().push(one);
        }
        bins
    }

    fn key(&self, at: Point2) -> [i64; 2] {
        let cell = qymcad_value::CellSide::new(self.side).expect("a side");
        [at.x, at.y].map(|v| qymcad_value::grid_cell(v, cell).expect("a place of a part"))
    }

    /// Those of the squares `at` and the eight about it.
    pub(crate) fn about(&self, at: Point2) -> impl Iterator<Item = &T> {
        let [x, y] = self.key(at);
        (-1..=1)
            .flat_map(move |dx| (-1..=1).map(move |dy| [x + dx, y + dy]))
            .filter_map(|key| self.held.get(&key))
            .flatten()
    }
}

/// The part as places no farther apart than `apart`.
pub(crate) fn skin(triangles: &[Triangle3], apart: f64) -> Vec<Skin> {
    let mut out = Vec::new();
    for one in triangles {
        let [a, b, c] = one.corners;
        let Some(faces) = one.area_vector().unit() else { continue };
        let faces = if faces.get().z < 0.0 { faces.get() * -1.0 } else { faces.get() };
        let long = a.distance(b).max(b.distance(c)).max(c.distance(a));
        let mut count = 1_u32;
        while long / f64::from(count) > apart {
            count += 1;
        }
        let share = |step: u32| f64::from(step) / f64::from(count);
        for along in 0..=count {
            for aside in 0..=(count - along) {
                out.push(Skin { at: a + (b - a) * share(along) + (c - a) * share(aside), faces });
            }
        }
    }
    out
}

/// How deep `at` stands in the cutter with its tip at `tip`: below zero out of it, by how far.
pub(crate) fn inside(tip: Point3, tool: EndMill, at: Point3) -> f64 {
    let (radius, corner) = (tool.radius().mm, tool.corner().mm);
    let flat = radius - corner;
    let off = tip.flat().distance(at.flat());
    let over = at.z - tip.z;
    if over >= corner && corner > 0.0 || corner == 0.0 && over >= 0.0 {
        return (radius - off).min(if off <= flat { over } else { f64::INFINITY });
    }
    if off <= flat {
        return over;
    }
    if corner == 0.0 {
        return -(off - flat).hypot(over);
    }
    corner - (off - flat).hypot(corner - over)
}

/// How far something of a part stands from what it is held against, and where.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Off {
    pub(crate) by: f64,
    pub(crate) at: Point3,
}

/// The deepest the cutter goes into the part along every move of the path, rapids too, and where.
pub(crate) fn deepest(path: &Toolpath, tool: EndMill, triangles: &[Triangle3]) -> Option<Off> {
    let bins = Bins::of(tool.radius().mm, skin(triangles, 0.25), |one| one.at.flat());
    let deep = |tip: Point3| {
        let by = bins.about(tip.flat()).map(|one| inside(tip, tool, one.at)).fold(f64::NEG_INFINITY, f64::max);
        Off { by, at: tip }
    };
    tips(path, &EVERY, 0.2).into_iter().map(deep).max_by(|a, b| a.by.total_cmp(&b.by))
}
