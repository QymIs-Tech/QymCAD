//! THE RUN OF A SETUP AS THE VIEW SHOWS IT: computed off the window's thread by the one door of the CAM's data
//! ([`qymcad_cam::simulate()`]), and at any time of it the stock as it is left and the cutter over it, made meshes. The
//! one job owned here: the run asked of the seat of derived values, and its stock kept as meshes tile by tile, so a
//! frame of a run played makes again only the tiles the cutter touched, the places cut into a part apart from the rest.

use std::any::Any;
use std::sync::{Arc, Mutex, PoisonError};

use qymcad_cam::{
    CamRefusal, CamSection, CutterAt, OperationParts, SetupId, SetupLaid, SimAsk, SimOperation, SimParts, Simulation,
    StockAt,
};
use qymcad_doc::{LaidRef, NameId, Section};
use qymcad_kernel_port::{FaceKinds, FaceName, FaceRole, Junction, NameSource, NodeKey};
use qymcad_math::{Fnv128, Length, Placement, Rotation3, Span3};
use qymcad_mesh::{Built, FaceTriangles, HeightField, Mesh, MeshRefusal};
use qymcad_ops::{Derive, DeriveAsk, DerivedFacts, Keeps, ShapeDrawn};
use qymcad_phrase::{Phrase, Said, key};
use qymcad_raster::{Dash, OverDepth, Overlay, OverlayRole, Space, Stroke};
use qymcad_rebuild::drawn_mesh;
use qymcad_scene::{LaidBody, LaidLook};
use qymcad_toolpath::{AxisFeeds, BlockLeft, CellAt, CutterShape, HeightTile, TILE};

use crate::derived::{Seen, seen};
use crate::laid::copy_side;
use crate::path_view::{PathAsked, operation_in, setup_in, setup_measured};

/// What tells the run of a setup apart from another value the Machining derives under its digest.
const RUN_TAG: &str = "machining-run";
/// The tag the tiles of a stock being cut are laid under, each by its number.
const STOCK: &str = "machining-stock";
/// The tag the places of a tile cut into a part are laid under, by the number of the tile.
const GOUGE: &str = "machining-gouge";
/// The tag the cutter is laid under.
const CUTTER: &str = "machining-cutter";
/// The width of the edges of a part seen through the stock, points: thinner than a path, which is drawn at 1.5.
const PART_LINE: f64 = 1.0;
/// How far the cutter drawn stands over the top of the stock at its deepest, in its diameters.
const CUTTER_OVER: f64 = 2.0;
/// How many flats the cutter drawn has round it: one of 20 mm is 0.005 mm off round between.
const CUTTER_SIDES: u32 = 96;

/// What a run is asked of.
#[derive(Clone, Copy)]
pub(crate) struct RunAsked<'a> {
    /// The setup.
    pub(crate) setup: SetupId,
    /// The section that holds it.
    pub(crate) held: &'a CamSection,
    /// The section as the document keeps it, with the copies of the parts; `None` when it is gone.
    pub(crate) sides: Option<&'a Section>,
    /// How fast its machine goes through the air.
    pub(crate) rates: AxisFeeds,
}

/// THE RUN OF A SETUP `asked`, computed once for what it is run from and read by every frame after.
///
/// # Errors
///
/// The setup is gone or does not measure, the tool of one of its operations is gone.
pub(crate) fn run_seen(asked: RunAsked<'_>, facts: &dyn DerivedFacts) -> Result<Seen<Arc<RunShown>>, CamRefusal> {
    let RunAsked { setup, held, rates, .. } = asked;
    let laid = setup_measured(setup, held)?;
    let mut hash = Fnv128::new();
    hash.bytes(RUN_TAG.as_bytes());
    for entry in held.worked_in(setup) {
        let tool = held.tool(entry.op.tool).ok_or(CamRefusal::NoSuchTool { tool: entry.op.tool })?;
        hash.bytes(&entry.id.raw().to_le_bytes());
        operation_in(&mut hash, PathAsked { op: entry.op, tool }, held);
    }
    setup_in(&mut hash, laid);
    for rate in [rates.xy, rates.z] {
        hash.bytes(&rate.mm_per_min().to_le_bytes());
    }
    let parts = match parts_read(asked, facts) {
        PartsRead::Drawn(parts) => Some(parts),
        PartsRead::Unread => None,
        PartsRead::Waiting => return Ok(Seen::Waiting),
    };
    for part in parts.iter().flatten() {
        part.key_in(&mut hash);
    }
    let make = || -> Arc<dyn Derive> {
        let operations = held
            .worked_in(setup)
            .filter_map(|entry| {
                let parts = OperationParts::of(held, &entry.op.kind);
                Some(SimOperation { id: entry.id, asked: held.draft(entry.op)?, parts })
            })
            .collect();
        Arc::new(RunMade { setup: laid, operations, rates, parts: parts.clone() })
    };
    // one setup is shown at once, and a run holds its stock at many times and its meshes: the one before is let go
    let ask = DeriveAsk { key: hash.value(), make: &make, keeps: Keeps::Last(RUN_TAG) };
    Ok(seen(facts, &ask, key!("cam-sim-unfinished")))
}

/// A part of a setup as the view draws its copy.
#[derive(Clone)]
struct PartDrawn {
    /// What tells its shape from another.
    digest: u128,
    drawn: Arc<qymcad_kernel_port::Drawn>,
    /// Where it stands in the world.
    placed: Placement,
}

/// The parts of a setup as the seat of drawings has them.
enum PartsRead {
    /// Every one drawn.
    Drawn(Vec<PartDrawn>),
    /// One is being drawn.
    Waiting,
    /// One has no shape to be drawn.
    Unread,
}

/// Whether the cuts of a run are held against its parts.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum PartsSeen {
    /// They are.
    Held,
    /// A part has no shape to be drawn: a cut into it is not told.
    Unread,
}

/// The parts of the setup `asked`, drawn.
fn parts_read(asked: RunAsked<'_>, facts: &dyn DerivedFacts) -> PartsRead {
    let Some(setup) = asked.held.setup(asked.setup) else { return PartsRead::Unread };
    let mut parts = Vec::new();
    for entry in asked.held.parts().filter(|entry| setup.parts.contains(&entry.id)) {
        let Some(side) = asked.sides.and_then(|sides| copy_side(sides, entry)) else { return PartsRead::Unread };
        match facts.drawn_shape(side) {
            ShapeDrawn::Drawn(drawn) => {
                parts.push(PartDrawn { digest: side.digest(), drawn, placed: entry.part.placed });
            }
            ShapeDrawn::Waiting => return PartsRead::Waiting,
            ShapeDrawn::Refused(_) | ShapeDrawn::Unfinished => return PartsRead::Unread,
        }
    }
    PartsRead::Drawn(parts)
}

impl PartDrawn {
    /// What the run depends on of the part put into its key: its shape, how finely it is drawn and where it stands.
    fn key_in(&self, hash: &mut Fnv128) {
        hash.bytes(&self.digest.to_le_bytes());
        hash.bytes(&self.drawn.strays.mm.to_le_bytes());
        for value in self.placed.rows().values {
            hash.bytes(&value.to_le_bytes());
        }
    }

    /// Its edges as lines of the world, the seams of its round faces left out: they are no corner of it.
    fn outline(&self) -> impl Iterator<Item = Overlay> + '_ {
        let stroke = Stroke { width: PART_LINE, dash: Dash::Solid, depth: OverDepth::OnTop };
        self.drawn.lines.iter().filter(|line| line.junction != Junction::Seam).map(move |line| Overlay::Lines {
            space: Space::World,
            points: line.points.iter().map(|point| self.placed.point(*point)).collect(),
            role: OverlayRole::PartInStock,
            stroke,
        })
    }
}

/// The triangles of the parts `drawn`, carried to the axes `frame` of their setup.
fn parts_of(drawn: &[PartDrawn], frame: Placement) -> SimParts {
    let to_setup = frame.inverse();
    let mut parts = SimParts { triangles: Vec::new(), strays: Length::mm(0.0) };
    for PartDrawn { drawn, placed, .. } in drawn {
        let stands = placed.then(to_setup);
        parts.strays = Length::mm(parts.strays.mm.max(drawn.strays.mm));
        parts.triangles.extend(drawn.built.mesh().placed_triangles().map(|triangle| triangle.moved(stands)));
    }
    parts
}

/// The run of a setup, computed off the window's thread.
struct RunMade {
    setup: SetupLaid,
    operations: Vec<SimOperation>,
    rates: AxisFeeds,
    /// Its parts; `None` for parts with no shape to read.
    parts: Option<Vec<PartDrawn>>,
}

impl Derive for RunMade {
    fn derive(&self) -> Result<Arc<dyn Any + Send + Sync>, Phrase> {
        let SetupLaid { stock, frame, .. } = self.setup;
        let parts = self.parts.as_deref().map(|parts| parts_of(parts, frame));
        let seen = if parts.is_some() { PartsSeen::Held } else { PartsSeen::Unread };
        let ask = SimAsk { setup: self.setup, operations: &self.operations, rates: self.rates, parts: parts.as_ref() };
        let run = qymcad_cam::simulate(ask).map_err(|refusal| refusal.phrase())?;
        let outline = self.parts.iter().flatten().flat_map(PartDrawn::outline).collect();
        let shown = RunShown { run, parts: seen, outline, stock, frame, drawn: Mutex::default() };
        Ok(Arc::new(Arc::new(shown)))
    }
}

/// A RUN AND WHAT IS DRAWN OF IT: the meshes of the time shown last are kept, as a run is shown at one time at once.
#[derive(Debug)]
pub(crate) struct RunShown {
    run: Simulation,
    parts: PartsSeen,
    /// The edges of the parts, in the world.
    outline: Vec<Overlay>,
    /// The box of the whole stock, in the world.
    stock: Span3,
    /// Where the axes of the setup stand in the world.
    frame: Placement,
    drawn: Mutex<Kept>,
}

/// What was drawn last.
#[derive(Debug, Default)]
struct Kept {
    stock: Option<StockAt>,
    tiles: Vec<TileDrawn>,
    cutter: Option<CutterDrawn>,
}

/// A tile of the stock drawn: its heights and its meshes, none for what has no cell.
#[derive(Debug)]
struct TileDrawn {
    heights: Arc<HeightTile>,
    /// Where it is cut as it should be.
    sound: TileMesh,
    /// Where it is cut into a part.
    gouged: TileMesh,
}

/// A mesh of a tile; none for one with nothing to show.
type TileMesh = Result<Option<Arc<Built<NameId>>>, MeshRefusal>;

/// A cutter drawn, its lowest point at the origin.
#[derive(Debug)]
struct CutterDrawn {
    shape: CutterShape,
    drawn: Result<qymcad_kernel_port::Drawn, MeshRefusal>,
}

/// What stands in the view at a time of a run.
pub(crate) struct RunLaid {
    /// The tiles of the stock and the cutter.
    pub(crate) bodies: Vec<LaidBody>,
    /// Why one of them does not stand there, when no mesh holds it.
    pub(crate) refused: Option<MeshRefusal>,
}

impl RunLaid {
    /// One body more, none where there is nothing to show, or why no mesh holds it.
    fn put(&mut self, body: Result<Option<LaidBody>, &MeshRefusal>) {
        match body {
            Ok(body) => self.bodies.extend(body),
            Err(why) => self.refused = Some(*why),
        }
    }
}

impl RunShown {
    /// The run.
    pub(crate) fn run(&self) -> &Simulation {
        &self.run
    }

    /// Whether its cuts are held against its parts.
    pub(crate) fn parts(&self) -> PartsSeen {
        self.parts
    }

    /// THE EDGES OF THE PARTS OVER THE STOCK, in the world: the part stands inside the stock, and seen through it tells
    /// where the cutter may go. Reported behaviour: a cut into the part was told of while only the block and the cutter
    /// were seen, and nothing showed what it was cut into.
    pub(crate) fn outline(&self) -> &[Overlay] {
        &self.outline
    }

    /// The box of the whole stock, in the world: what its table stands under.
    pub(crate) fn stock(&self) -> Span3 {
        self.stock
    }

    /// THE STOCK AS IT IS LEFT AND THE CUTTER OVER IT `time` seconds from the start, laid in the world.
    pub(crate) fn laid(&self, time: f64) -> RunLaid {
        let mut drawn = self.drawn.lock().unwrap_or_else(PoisonError::into_inner);
        let Kept { stock, tiles, cutter } = &mut *drawn;
        let now = self.run.stock_at(time, stock.as_ref());
        self.retile(now.left(), tiles);
        let mut laid = RunLaid { bodies: Vec::new(), refused: None };
        for (number, tile) in tiles.iter().enumerate() {
            let number = u64::from(qymcad_value::count32(number));
            // no lines of its edges: the steps of a surface cut in cells are no edges
            let body = |tag: &str, built: &Arc<Built<NameId>>, look: LaidLook| LaidBody {
                item: LaidRef::new(tag, number),
                built: Arc::clone(built),
                kinds: FaceKinds::default(),
                lines: Arc::default(),
                world: self.frame,
                look,
            };
            laid.put(tile.sound.as_ref().map(|mesh| mesh.as_ref().map(|built| body(STOCK, built, LaidLook::Stock))));
            laid.put(tile.gouged.as_ref().map(|mesh| mesh.as_ref().map(|built| body(GOUGE, built, LaidLook::Gouge))));
        }
        if let Some(at) = self.run.cutter_at(time) {
            laid.put(self.cutter_laid(at, cutter).map(Some));
        }
        *stock = Some(now);
        laid
    }

    /// The cutter where it stands `at`, drawn again into `held` when it is another one.
    fn cutter_laid<'a>(&self, at: CutterAt, held: &'a mut Option<CutterDrawn>) -> Result<LaidBody, &'a MeshRefusal> {
        let fresh = || CutterDrawn { shape: at.cutter, drawn: cutter_drawn(at.cutter, self.tall(at.cutter)) };
        if held.as_ref().is_some_and(|held| held.shape != at.cutter) {
            *held = None;
        }
        let drawn = held.get_or_insert_with(fresh).drawn.as_ref()?;
        Ok(LaidBody {
            item: LaidRef::new(CUTTER, 0),
            built: Arc::clone(&drawn.built),
            kinds: drawn.faces.clone(),
            lines: Arc::clone(&drawn.lines),
            world: Placement { rotation: Rotation3::IDENTITY, shift: at.place.to_vec() }.then(self.frame),
            look: LaidLook::Cutter,
        })
    }

    /// How tall the cutter `shape` is drawn: over the top of the stock even at its bottom.
    fn tall(&self, shape: CutterShape) -> Length {
        let whole = self.run.stock_at(0.0, None);
        let top = whole.left().height(CellAt { column: 0, row: 0 }).unwrap_or_default();
        Length::mm(f64::from(top - whole.left().bottom()) + CUTTER_OVER * shape.diameter().mm)
    }
}

/// The cells of a tile that are drawn together.
#[derive(Clone, Copy, PartialEq, Eq)]
enum TilePart {
    /// Those cut as they should be.
    Sound,
    /// Those cut into a part.
    Gouged,
}

impl RunShown {
    /// The tiles of `left` drawn into `tiles`: those whose heights are the very ones drawn last are kept.
    fn retile(&self, left: &BlockLeft, tiles: &mut Vec<TileDrawn>) {
        tiles.truncate(left.tiles().len());
        for (number, heights) in left.tiles().iter().enumerate() {
            match tiles.get_mut(number) {
                Some(held) if Arc::ptr_eq(&held.heights, heights) => {}
                Some(held) => *held = self.tile_drawn(left, number, heights),
                None => tiles.push(self.tile_drawn(left, number, heights)),
            }
        }
    }

    /// The tile `number` of `left`, its heights `heights`, drawn: the cells cut into a part by themselves.
    fn tile_drawn(&self, left: &BlockLeft, number: usize, heights: &Arc<HeightTile>) -> TileDrawn {
        let across = left.grid().tiles_across();
        let first = CellAt { column: number % across * TILE, row: number / across * TILE };
        let part_of = |place: usize| {
            let at = CellAt { column: first.column + place % TILE, row: first.row + place / TILE };
            if self.run.gouged(left, at) { TilePart::Gouged } else { TilePart::Sound }
        };
        let parts: Vec<TilePart> = (0..heights.heights().len()).map(part_of).collect();
        if !parts.contains(&TilePart::Gouged) {
            let sound = tile_mesh(left, first, heights.heights());
            return TileDrawn { heights: Arc::clone(heights), sound, gouged: Ok(None) };
        }
        // a cell at the bottom holds nothing: those of the other part are open in this one, and one cut through the
        // part to the bottom is shown by a skin a cell thick, or the worst gouge of all would have no colour
        let skin = left.bottom() + qymcad_math::single(left.grid().cell().size());
        let only = |wanted: TilePart, least: f32| -> Vec<f32> {
            let cells = heights.heights().iter().zip(&parts);
            cells.map(|(height, part)| if *part == wanted { height.max(least) } else { left.bottom() }).collect()
        };
        TileDrawn {
            heights: Arc::clone(heights),
            sound: tile_mesh(left, first, &only(TilePart::Sound, left.bottom())),
            gouged: tile_mesh(left, first, &only(TilePart::Gouged, skin)),
        }
    }
}

/// The tile of `left` that begins at the cell `first`, `heights` its heights, as a mesh.
fn tile_mesh(left: &BlockLeft, first: CellAt, heights: &[f32]) -> TileMesh {
    let grid = left.grid();
    let field = HeightField {
        heights,
        stride: TILE,
        columns: (grid.columns() - first.column).min(TILE),
        rows: (grid.rows() - first.row).min(TILE),
        cell: grid.cell(),
        corner: grid.corner_of(first),
        far: grid.far(),
        bottom: left.bottom(),
    };
    Mesh::of_heights(&field).and_then(one_face)
}

/// The cutter `shape`, `tall` mm high, its lowest point at the origin.
fn cutter_drawn(shape: CutterShape, tall: Length) -> Result<qymcad_kernel_port::Drawn, MeshRefusal> {
    drawn_mesh(Mesh::turned(&shape.swept().outline(tall), CUTTER_SIDES)?, NodeKey::from_bits(0))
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
