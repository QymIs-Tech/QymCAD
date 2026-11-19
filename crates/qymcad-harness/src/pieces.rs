//! HOW MANY SEPARATE SOLIDS A MESH HOLDS. The one job owned here: the triangles of a display mesh joined into the
//! solids they close, across the edges they share. Where more than two triangles meet at one edge (two blocks of a
//! split touching across their cut faces, two copies of a pattern touching along an edge) each triangle is joined to
//! the one that closes its own solid: the first met turning about the edge from it into the solid behind it, among
//! those running the edge the other way. Joined through the vertices they share, two solids touching along an edge
//! counted as one piece.

use std::collections::BTreeMap;

use qymcad_math::{Point3, Vec3};
use qymcad_mesh::Mesh;
use qymcad_value::CellSide;

/// The side of the cells the vertices of a mesh are welded in when its pieces are counted, mm: a vertex the kernel
/// lays twice for the two faces it joins stands within `tol::WELD` (1e-4 mm) of its twin.
const WELD_CELL: CellSide = match CellSide::new(1e-3) {
    Some(side) => side,
    None => CellSide::UNIT,
};

/// The turn under which a triangle met about an edge is taken as lying on the first one, radians: the cut faces of two
/// pieces of a split lie on each other and turn by rounding alone; such a face is met last, after a whole turn.
const SAME_SHEET: f64 = 1e-9;

/// HOW MANY SEPARATE SOLIDS `mesh` HOLDS (a sheet counts as one piece per connected sheet).
pub(crate) fn pieces_of(mesh: &Mesh) -> u32 {
    let mut cells: BTreeMap<Cell, usize> = BTreeMap::new();
    let mut places: Vec<Point3> = Vec::new();
    let mut welded = Vec::with_capacity(mesh.vertices().len());
    for vertex in mesh.vertices() {
        let next = cells.len();
        let cell = *cells.entry(Cell::of(*vertex)).or_insert(next);
        if cell == next {
            places.push(*vertex);
        }
        welded.push(cell);
    }
    let triangles: Vec<Corners> = mesh
        .triangles()
        .iter()
        .filter_map(|triangle| {
            let at = |slot: usize| {
                triangle
                    .corners
                    .get(slot)
                    .and_then(|corner| usize::try_from(corner.get()).ok())
                    .and_then(|index| welded.get(index).copied())
            };
            let corners = Corners { a: at(0)?, b: at(1)?, c: at(2)? };
            corners.whole().then_some(corners)
        })
        .collect();
    let mut sides: BTreeMap<EdgeKey, Vec<Side>> = BTreeMap::new();
    for (index, corners) in triangles.iter().enumerate() {
        for side in corners.sides(index) {
            sides.entry(side.key()).or_default().push(side);
        }
    }
    let mut roots = qymcad_math::Groups::new(triangles.len());
    for meeting in sides.values() {
        for side in meeting {
            if let Some(partner) = partner(Meeting { side: *side, others: meeting, places: &places }) {
                roots.join(qymcad_math::Joined { one: side.triangle, other: partner });
            }
        }
    }
    let mut pieces: Vec<usize> = roots.all();
    pieces.sort_unstable();
    pieces.dedup();
    qymcad_value::count32(pieces.len())
}

/// The three welded corners of a triangle, in winding order.
#[derive(Clone, Copy, Debug)]
struct Corners {
    a: usize,
    b: usize,
    c: usize,
}

impl Corners {
    /// Whether its three corners are three vertices: a triangle folded onto a line joins nothing.
    fn whole(self) -> bool {
        self.a != self.b && self.b != self.c && self.c != self.a
    }

    /// Its three sides, each from a corner to the next along the winding.
    fn sides(self, triangle: usize) -> [Side; 3] {
        [
            Side { triangle, from: self.a, to: self.b, third: self.c },
            Side { triangle, from: self.b, to: self.c, third: self.a },
            Side { triangle, from: self.c, to: self.a, third: self.b },
        ]
    }
}

/// A side of a triangle, run along its winding, with the corner across from it.
#[derive(Clone, Copy, Debug)]
struct Side {
    triangle: usize,
    from: usize,
    to: usize,
    third: usize,
}

impl Side {
    /// The edge it lies on, whichever way it runs.
    fn key(self) -> EdgeKey {
        EdgeKey { low: self.from.min(self.to), high: self.from.max(self.to) }
    }
}

/// An edge of the mesh by its two welded vertices, the lower first.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct EdgeKey {
    low: usize,
    high: usize,
}

/// A side and every side lying on its edge.
#[derive(Clone, Copy)]
struct Meeting<'a> {
    side: Side,
    others: &'a [Side],
    places: &'a [Point3],
}

/// The triangle that closes the solid of `meeting.side` across its edge: of the sides running the edge the other way,
/// the first met turning about the edge from the side's triangle into the solid behind it (against its normal).
fn partner(meeting: Meeting<'_>) -> Option<usize> {
    let Meeting { side, others, places } = meeting;
    let at = |vertex: usize| places.get(vertex).copied();
    let from = at(side.from)?;
    let to = at(side.to)?;
    let third = at(side.third)?;
    let along = (to - from).unit()?.get();
    let across = |point: Point3| {
        let off = point - from;
        (off - along * off.dot(along)).unit().map(qymcad_math::Unit3::get)
    };
    let into = across(third)?;
    let normal = (to - from).cross(third - from).unit()?.get();
    let behind: Vec3 = normal * -1.0;
    others
        .iter()
        .filter(|other| other.from == side.to && other.to == side.from && other.triangle != side.triangle)
        .filter_map(|other| {
            let way = across(at(other.third)?)?;
            let mut turn = way.dot(behind).atan2(way.dot(into));
            if turn <= SAME_SHEET {
                turn += std::f64::consts::TAU;
            }
            Some(Turned { triangle: other.triangle, turn })
        })
        .min_by(|one, other| one.turn.total_cmp(&other.turn))
        .map(|met| met.triangle)
}

/// A triangle met turning about an edge, and how far it was turned to.
struct Turned {
    triangle: usize,
    turn: f64,
}

/// The weld cell of a vertex.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct Cell {
    x: i64,
    y: i64,
    z: i64,
}

impl Cell {
    fn of(at: Point3) -> Cell {
        let cell = |coordinate: f64| qymcad_value::grid_cell(coordinate, WELD_CELL).unwrap_or(i64::MAX);
        Cell { x: cell(at.x), y: cell(at.y), z: cell(at.z) }
    }
}
