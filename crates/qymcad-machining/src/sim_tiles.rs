//! THE STOCK LEFT DRAWN TILE BY TILE, each place of it in the look of what it is: material and a cut into a part, or
//! how it stands against the parts asked for. The one job owned here: the cells of a tile sorted by what they show and
//! made meshes, kept while neither the tile nor what sorts it changed - so a frame of a run played makes again only the
//! tiles the cutter touched and those beside them.

use std::sync::Arc;

use qymcad_cam::{Compared, PartsCompared, Simulation};
use qymcad_doc::{LaidRef, NameId};
use qymcad_kernel_port::{FaceKinds, FaceName, FaceRole, NameSource, NodeKey};
use qymcad_math::{Placement, Point2};
use qymcad_mesh::{Built, FaceTriangles, Floors, HeightField, HeightsAbout, Mesh, MeshRefusal};
use qymcad_scene::{LaidBody, LaidLook};
use qymcad_threads::{ThreadBudget, map_counted};
use qymcad_toolpath::{BlockLeft, CellAt, HeightTile, TILE, TileLayer, TileMaterial, TilePlace};

/// What the surface of the stock is coloured by.
#[derive(Clone, Debug, Default)]
pub(crate) enum Coloured {
    /// Its material, a place cut into a part apart.
    #[default]
    Material,
    /// What stands on the parts, what is off them within the tolerance and what is cut into them.
    Compared(Arc<PartsCompared>),
}

impl Coloured {
    /// Whether a tile sorted by `other` is sorted alike by this.
    fn sorts_as(&self, other: &Coloured) -> bool {
        match (self, other) {
            (Coloured::Material, Coloured::Material) => true,
            (Coloured::Compared(one), Coloured::Compared(two)) => Arc::ptr_eq(one, two),
            (Coloured::Material, Coloured::Compared(_)) | (Coloured::Compared(_), Coloured::Material) => false,
        }
    }
}

/// The cells of a tile that are drawn together.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum TilePart {
    /// The material, with nothing said of it.
    Sound,
    /// Material standing on the parts.
    Left,
    /// Off the parts within the tolerance.
    Within,
    /// Cut into a part.
    Gouged,
}

impl TilePart {
    /// Every one.
    const ALL: [TilePart; 4] = [TilePart::Sound, TilePart::Left, TilePart::Within, TilePart::Gouged];

    /// The tag its bodies are laid under, by the number of the tile.
    fn tag(self) -> &'static str {
        match self {
            TilePart::Sound => "machining-stock",
            TilePart::Left => "machining-stock-left",
            TilePart::Within => "machining-stock-within",
            TilePart::Gouged => "machining-gouge",
        }
    }

    /// How it looks.
    fn look(self) -> LaidLook {
        match self {
            TilePart::Sound => LaidLook::Stock,
            TilePart::Left => LaidLook::StockLeft,
            TilePart::Within => LaidLook::StockWithin,
            TilePart::Gouged => LaidLook::Gouge,
        }
    }
}

/// A mesh of a tile; none for one with nothing to show.
type TileMesh = Result<Option<Arc<Built<NameId>>>, MeshRefusal>;

/// The cells of one part of a tile, drawn.
#[derive(Debug)]
struct PartShown {
    part: TilePart,
    mesh: TileMesh,
}

/// A tile of the stock drawn: what it was drawn from and the meshes of the parts it has.
#[derive(Debug)]
struct TileDrawn {
    /// Its heights and those of the tiles beside it: its walls are lit by the cells about them.
    from: Vec<Arc<HeightTile>>,
    shown: Vec<PartShown>,
}

/// THE STOCK DRAWN LAST: its tiles, and what they were sorted by.
#[derive(Debug, Default)]
pub(crate) struct StockDrawn {
    tiles: Vec<TileDrawn>,
    by: Coloured,
}

/// What the tiles of the stock are sorted from.
#[derive(Clone, Copy)]
pub(crate) struct TilesOf<'a> {
    /// The run: what of it is cut into a part.
    pub(crate) run: &'a Simulation,
    /// Its stock at the time shown.
    pub(crate) left: &'a BlockLeft,
    /// What its surface is coloured by.
    pub(crate) coloured: &'a Coloured,
}

impl StockDrawn {
    /// The tiles of `of` drawn: those whose heights, and those of the tiles beside them, are the very ones
    /// drawn last, sorted by the same, are kept, the others made on `threads`.
    pub(crate) fn retile(&mut self, of: TilesOf<'_>, threads: Option<&ThreadBudget>) {
        if !self.by.sorts_as(of.coloured) {
            self.tiles.clear();
            self.by = of.coloured.clone();
        }
        let tiles = of.left.tiles();
        self.tiles.truncate(tiles.len());
        let stands = |number: &usize| self.tiles.get(*number).is_some_and(|held| held.stands_in(of.left, *number));
        let stale: Vec<usize> = (0..tiles.len()).filter(|number| !stands(number)).collect();
        let made =
            map_counted(threads, &stale, 1, |number| tiles.get(*number).map(|heights| of.drawn(*number, heights)));
        for (number, drawn) in stale.into_iter().zip(made.into_iter().flatten()) {
            match self.tiles.get_mut(number) {
                Some(held) => *held = drawn,
                // the numbers rise: one past the last held is the next
                None => self.tiles.push(drawn),
            }
        }
    }

    /// Its bodies standing at `world`, none for a part of a tile with nothing to show, or why no mesh holds it.
    pub(crate) fn bodies(&self, world: Placement) -> impl Iterator<Item = Result<Option<LaidBody>, &MeshRefusal>> {
        self.tiles.iter().enumerate().flat_map(move |(number, tile)| {
            let number = u64::from(qymcad_value::count32(number));
            tile.shown.iter().map(move |shown| {
                // no lines of its edges: the steps of a surface cut in cells are no edges
                let body = |built: &Arc<Built<NameId>>| LaidBody {
                    item: LaidRef::new(shown.part.tag(), number),
                    built: Arc::clone(built),
                    kinds: FaceKinds::default(),
                    lines: Arc::default(),
                    vertices: Arc::default(),
                    world,
                    look: shown.part.look(),
                };
                shown.mesh.as_ref().map(|mesh| mesh.as_ref().map(body))
            })
        })
    }
}

impl TileDrawn {
    /// Whether the tile `number` of `left` and those beside it are the very ones it was drawn from.
    fn stands_in(&self, left: &BlockLeft, number: usize) -> bool {
        tiles_about(left, number).map(Arc::as_ptr).eq(self.from.iter().map(Arc::as_ptr))
    }
}

/// The heights of the tile `number` of `left` and of those beside it, corners too.
fn tiles_about(left: &BlockLeft, number: usize) -> impl Iterator<Item = &Arc<HeightTile>> {
    let across = left.grid().tiles_across().max(1);
    let (column, row) = (number % across, number / across);
    let near = |at: usize| at.saturating_sub(1)..=at.saturating_add(1);
    near(row)
        .flat_map(move |row| {
            near(column).filter(move |column| *column < across).map(move |column| row * across + column)
        })
        .filter_map(|number| left.tiles().get(number))
}

impl TilesOf<'_> {
    /// What the cell `at` shows.
    fn part_at(&self, at: CellAt) -> TilePart {
        match self.coloured {
            Coloured::Material => {
                if self.run.gouged(self.left, at) {
                    TilePart::Gouged
                } else {
                    TilePart::Sound
                }
            }
            Coloured::Compared(parts) => match parts.at(self.left, at) {
                Some(Compared::Left) => TilePart::Left,
                Some(Compared::Within) => TilePart::Within,
                Some(Compared::Gouged) => TilePart::Gouged,
                None => TilePart::Sound,
            },
        }
    }

    /// The tile `number`, its heights `heights`, drawn: the cells of each part by themselves.
    fn drawn(&self, number: usize, heights: &Arc<HeightTile>) -> TileDrawn {
        let left = self.left;
        let place_of = |place: usize| self.part_at(left.grid().tile_cell(TilePlace { number, place }));
        let parts: Vec<TilePart> = (0..heights.heights().len()).map(place_of).collect();
        // a cell at the bottom holds nothing: those of the other parts are open in this one, and one cut through the
        // part to the bottom is shown by a skin a cell thick, or the worst gouge of all would have no colour
        let skin = left.bottom() + qymcad_math::single(left.grid().cell().size());
        let only = |wanted: TilePart| -> Vec<f32> {
            let least = if wanted == TilePart::Gouged { skin } else { left.bottom() };
            let cells = heights.heights().iter().zip(&parts);
            cells.map(|(height, part)| if *part == wanted { height.max(least) } else { left.bottom() }).collect()
        };
        let shown = TilePart::ALL
            .into_iter()
            .filter(|part| parts.contains(part))
            .map(|part| PartShown { part, mesh: tile_solid(left, number, &only(part)).and_then(one_face) });
        TileDrawn { from: tiles_about(left, number).map(Arc::clone).collect(), shown: shown.collect() }
    }
}

/// THE MATERIAL OF THE TILE `number` of `left`, `heights` its heights, as one mesh: its heights over the bottom, or
/// its layers ([`BlockLeft::tile_material`]) each a slab closed by itself, so a hollow open on a wall of the block or
/// cut into from above shows as air. The steps of a round side of the block or of a cut are lit as the round, not as a
/// stair ([`Mesh::walls_lit`]); a layer is drawn as it is.
pub(crate) fn tile_solid(left: &BlockLeft, number: usize, heights: &[f32]) -> Result<Mesh, MeshRefusal> {
    let field = height_field(left, left.grid().tile_cell(TilePlace { number, place: 0 }), heights);
    match left.tile_material(number, heights) {
        TileMaterial::Whole => {
            let over = |at: Point2| left.height_over(at);
            Mesh::of_heights(&field)?.walls_lit(&HeightsAbout { cell: field.cell, over: &over })
        }
        TileMaterial::Layered(layers) => {
            let slab = |layer: &TileLayer| {
                Mesh::of_heights(&HeightField { heights: layer.tops(), floors: Floors::Cells(layer.floors()), ..field })
            };
            Mesh::joined(&layers.iter().map(slab).collect::<Result<Vec<Mesh>, MeshRefusal>>()?)
        }
    }
}

/// THE FIELD OF THE TILE of `left` that begins at the cell `first`, `heights` its heights: the one place a tile of a
/// block left is laid out for a mesh.
fn height_field<'a>(left: &BlockLeft, first: CellAt, heights: &'a [f32]) -> HeightField<'a> {
    let grid = left.grid();
    HeightField {
        heights,
        stride: TILE,
        columns: (grid.columns() - first.column).min(TILE),
        rows: (grid.rows() - first.row).min(TILE),
        cell: grid.cell(),
        corner: grid.corner_of(first),
        far: grid.far(),
        bottom: left.bottom(),
        floors: Floors::Flat,
    }
}

/// `mesh` of a tile as a body of one face: it has no edges to be found, and nothing of it is picked by its faces;
/// `None` for a tile cut through whole, which has nothing to show.
fn one_face(mesh: Mesh) -> Result<Option<Arc<Built<NameId>>>, MeshRefusal> {
    let name = FaceName::whole(NodeKey::from_bits(0), FaceRole::Placed, NameSource::Index { index: 0 });
    let triangles: Vec<_> = mesh.triangle_indices().collect();
    if triangles.is_empty() {
        return Ok(None);
    }
    let faces = vec![FaceTriangles { name: NameId::of_face(&name), triangles }];
    Built::new(mesh, faces, Vec::new()).map(|built| Some(Arc::new(built)))
}
