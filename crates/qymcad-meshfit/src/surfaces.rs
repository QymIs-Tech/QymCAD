//! THE SURFACES OF A MESH AS PIECES OF THE MESH AS GIVEN. The one job owned here: the regions of a split
//! ([`Partition`]) told as lists of triangles in the numbers of the mesh the caller holds, each with its kind and its
//! axis - what a bare mesh is given faces by without a body built of it.
//!
//! The split works on the prepared mesh, whose triangles are numbered anew: `Prepared::origin` leads each back to the
//! one it came from. A flat triangle mended into its neighbour is no triangle of the prepared mesh, so it lies in the
//! piece of that neighbour (`Prepared::mended`): in no piece, its long side would read as an end of the mesh. A
//! triangle dropped otherwise - its corners one point, a repeat of another, a flat one hanging loose - is in no piece.

use qymcad_math::AxisLine;
use qymcad_mesh::TriangleIndex;

use crate::grower::Grower;
use crate::partition::Partition;
use crate::prep::Across;
use crate::records::SurfaceKind;
use crate::surface::Surface;

/// A piece of a mesh lying on one surface.
#[derive(Clone, Debug, PartialEq)]
pub struct MeshSurface {
    /// Its triangles in the numbers of the mesh as given, ascending.
    pub triangles: Vec<TriangleIndex>,
    /// The kind of the surface; `None` for triangles no surface was found for, joined where they meet smoothly.
    pub kind: Option<SurfaceKind>,
    /// The axis of a cylinder, a cone or a torus. That of a cylinder stands at the end of the piece along it.
    pub axis: Option<AxisLine>,
}

/// A region on its way to a [`MeshSurface`]: its triangles in the numbers of the prepared mesh, and its area.
struct Piece {
    tris: Vec<usize>,
    kind: Option<SurfaceKind>,
    axis: Option<AxisLine>,
    area: f64,
}

impl Piece {
    fn of(g: &Grower<'_>, tris: Vec<usize>, surface: Option<&Surface>) -> Piece {
        let kind = surface.map(Surface::kind);
        let axis = surface.and_then(Surface::axis).map(|axis| match kind {
            // a wall is read from the end of it: how deep a hole goes is measured from the origin of its axis
            Some(SurfaceKind::Cylinder) => {
                axis.span_of(g.corners_of(&tris)).map_or(axis, |span| AxisLine { origin: span.from, ..axis })
            }
            Some(_) | None => axis,
        });
        let area = tris.iter().map(|&t| g.area(t)).sum();
        Piece { tris, kind, axis, area }
    }
}

/// The surfaces of `partition` over the `count` triangles of the mesh as given, the largest first.
pub(crate) fn of(g: &Grower<'_>, partition: &Partition, count: usize) -> Vec<MeshSurface> {
    let mut pieces = pieces_of(g, partition);
    let first = |piece: &Piece| piece.tris.first().copied();
    pieces.sort_by(|one, other| other.area.total_cmp(&one.area).then_with(|| first(one).cmp(&first(other))));
    let mut owner: Vec<Option<usize>> = vec![None; count];
    for (place, piece) in pieces.iter().enumerate() {
        for &t in &piece.tris {
            // a triangle cut in two by the mending may lie in two pieces: the larger takes it
            let slot = &mut owner[g.p.origin[t]];
            *slot = slot.or(Some(place));
        }
    }
    for one in &g.p.mended {
        owner[one.flat] = owner[one.flat].or(owner[one.into]);
    }
    let mut triangles: Vec<Vec<TriangleIndex>> = vec![Vec::new(); pieces.len()];
    for (index, place) in owner.into_iter().enumerate() {
        if let Some(place) = place {
            triangles[place].push(TriangleIndex::new(qymcad_value::count32(index)));
        }
    }
    let told = pieces.into_iter().zip(triangles).filter(|(_, triangles)| !triangles.is_empty());
    told.map(|(Piece { kind, axis, .. }, triangles)| MeshSurface { triangles, kind, axis }).collect()
}

/// A piece to every region lying on a surface; the triangles of the others joined across the sides that are not sharp.
fn pieces_of(g: &Grower<'_>, partition: &Partition) -> Vec<Piece> {
    let mut pieces = Vec::new();
    let mut bare: Vec<usize> = Vec::new();
    for region in partition.ids() {
        let tris = partition.tris(region);
        match partition.surface(region) {
            Some(surface) => pieces.push(Piece::of(g, tris.to_vec(), Some(surface))),
            None => bare.extend(tris),
        }
    }
    let smooth = |t: usize, u: usize| !g.sharp(Across { here: t, there: u });
    pieces.extend(g.components(&bare, &smooth).into_iter().map(|tris| Piece::of(g, tris, None)));
    pieces
}
