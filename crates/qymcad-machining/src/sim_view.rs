//! THE RUN OF A SETUP AS THE VIEW SHOWS IT: computed off the window's thread by the one door of the CAM's data
//! ([`qymcad_cam::simulate()`]), and at any time of it the stock as it is left and the cutter over it, made meshes. The
//! one job owned here: the run asked of the seat of derived values, and its stock kept as meshes tile by tile, so a
//! frame of a run played makes again only the tiles the cutter touched.

use std::any::Any;
use std::sync::{Arc, Mutex, PoisonError};

use qymcad_cam::{
    CamRefusal, CamSection, OperationParts, SetupId, SetupLaid, SimAsk, SimOperation, Simulation, StockAt,
};
use qymcad_doc::{LaidRef, NameId};
use qymcad_kernel_port::{FaceName, FaceRole, NameSource, NodeKey};
use qymcad_math::{Fnv128, Length, Placement, Rotation3, Span3};
use qymcad_mesh::{Built, FaceTriangles, HeightField, Mesh, MeshRefusal};
use qymcad_ops::{Derive, DeriveAsk, DerivedFacts, Keeps};
use qymcad_phrase::{Phrase, Said, key};
use qymcad_rebuild::drawn_mesh;
use qymcad_scene::{LaidBody, LaidLook};
use qymcad_toolpath::{AxisFeeds, BlockLeft, CellAt, CutterShape, HeightTile, TILE};

use crate::derived::{Seen, seen};
use crate::path_view::{PathAsked, operation_in, setup_in, setup_measured};

/// What tells the run of a setup apart from another value the Machining derives under its digest.
const RUN_TAG: &str = "machining-run";
/// The tag the tiles of a stock being cut are laid under, each by its number.
const STOCK: &str = "machining-stock";
/// The tag the cutter is laid under.
const CUTTER: &str = "machining-cutter";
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
    /// How fast its machine goes through the air.
    pub(crate) rates: AxisFeeds,
}

/// THE RUN OF A SETUP `asked`, computed once for what it is run from and read by every frame after.
///
/// # Errors
///
/// The setup is gone or does not measure, the tool of one of its operations is gone.
pub(crate) fn run_seen(asked: RunAsked<'_>, facts: &dyn DerivedFacts) -> Result<Seen<Arc<RunShown>>, CamRefusal> {
    let RunAsked { setup, held, rates } = asked;
    let laid = setup_measured(setup, held)?;
    let mut hash = Fnv128::new();
    hash.bytes(RUN_TAG.as_bytes());
    for entry in held.operations_of(setup) {
        let tool = held.tool(entry.op.tool).ok_or(CamRefusal::NoSuchTool { tool: entry.op.tool })?;
        hash.bytes(&entry.id.raw().to_le_bytes());
        operation_in(&mut hash, PathAsked { op: entry.op, tool }, held);
    }
    setup_in(&mut hash, laid);
    for rate in [rates.xy, rates.z] {
        hash.bytes(&rate.mm_per_min().to_le_bytes());
    }
    let make = || -> Arc<dyn Derive> {
        let operations = held
            .operations_of(setup)
            .filter_map(|entry| {
                let parts = OperationParts::of(held, &entry.op.kind);
                Some(SimOperation { id: entry.id, asked: held.draft(entry.op)?, parts })
            })
            .collect();
        Arc::new(RunMade { setup: laid, operations, rates })
    };
    // one setup is shown at once, and a run holds its stock at many times and its meshes: the one before is let go
    let ask = DeriveAsk { key: hash.value(), make: &make, keeps: Keeps::Last(RUN_TAG) };
    Ok(seen(facts, &ask, key!("cam-sim-unfinished")))
}

/// The run of a setup, computed off the window's thread.
struct RunMade {
    setup: SetupLaid,
    operations: Vec<SimOperation>,
    rates: AxisFeeds,
}

impl Derive for RunMade {
    fn derive(&self) -> Result<Arc<dyn Any + Send + Sync>, Phrase> {
        let ask = SimAsk { setup: self.setup, operations: &self.operations, rates: self.rates };
        let run = qymcad_cam::simulate(ask).map_err(|refusal| refusal.phrase())?;
        let SetupLaid { stock, frame, .. } = self.setup;
        let shown = RunShown { run, stock, frame, drawn: Mutex::default() };
        Ok(Arc::new(Arc::new(shown)))
    }
}

/// A RUN AND WHAT IS DRAWN OF IT: the meshes of the time shown last are kept, as a run is shown at one time at once.
#[derive(Debug)]
pub(crate) struct RunShown {
    run: Simulation,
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

/// A tile of the stock drawn: its heights and its mesh, none for one cut through whole.
#[derive(Debug)]
struct TileDrawn {
    heights: Arc<HeightTile>,
    built: Result<Option<Arc<Built<NameId>>>, MeshRefusal>,
}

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

impl RunShown {
    /// The run.
    pub(crate) fn run(&self) -> &Simulation {
        &self.run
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
        retile(now.left(), tiles);
        let mut bodies = Vec::new();
        let mut refused = None;
        for (number, tile) in tiles.iter().enumerate() {
            match &tile.built {
                // no lines of its edges: the steps of a surface cut in cells are no edges
                Ok(Some(built)) => bodies.push(LaidBody {
                    item: LaidRef::new(STOCK, u64::from(qymcad_value::count32(number))),
                    built: Arc::clone(built),
                    lines: Arc::default(),
                    world: self.frame,
                    look: LaidLook::Stock,
                }),
                Ok(None) => {}
                Err(why) => refused = Some(*why),
            }
        }
        if let Some(at) = self.run.cutter_at(time) {
            let stands = Placement { rotation: Rotation3::IDENTITY, shift: at.place.to_vec() }.then(self.frame);
            if cutter.as_ref().is_none_or(|held| held.shape != at.cutter) {
                let drawn = cutter_drawn(at.cutter, self.tall(at.cutter));
                *cutter = Some(CutterDrawn { shape: at.cutter, drawn });
            }
            match cutter.as_ref().map(|held| &held.drawn) {
                Some(Ok(drawn)) => bodies.push(LaidBody {
                    item: LaidRef::new(CUTTER, 0),
                    built: Arc::clone(&drawn.built),
                    lines: Arc::clone(&drawn.lines),
                    world: stands,
                    look: LaidLook::Cutter,
                }),
                Some(Err(why)) => refused = Some(*why),
                None => {}
            }
        }
        *stock = Some(now);
        RunLaid { bodies, refused }
    }

    /// How tall the cutter `shape` is drawn: over the top of the stock even at its bottom.
    fn tall(&self, shape: CutterShape) -> Length {
        let whole = self.run.stock_at(0.0, None);
        let top = whole.left().height(CellAt { column: 0, row: 0 }).unwrap_or_default();
        Length::mm(f64::from(top - whole.left().bottom()) + CUTTER_OVER * shape.diameter().mm)
    }
}

/// The tiles of `left` drawn into `tiles`: those whose heights are the very ones drawn last are kept.
fn retile(left: &BlockLeft, tiles: &mut Vec<TileDrawn>) {
    tiles.truncate(left.tiles().len());
    for (number, heights) in left.tiles().iter().enumerate() {
        match tiles.get_mut(number) {
            Some(held) if Arc::ptr_eq(&held.heights, heights) => {}
            Some(held) => *held = tile_drawn(left, number, heights),
            None => tiles.push(tile_drawn(left, number, heights)),
        }
    }
}

/// The tile `number` of `left`, its heights `heights`, drawn.
fn tile_drawn(left: &BlockLeft, number: usize, heights: &Arc<HeightTile>) -> TileDrawn {
    let grid = left.grid();
    let across = grid.tiles_across();
    let first = CellAt { column: number % across * TILE, row: number / across * TILE };
    let field = HeightField {
        heights: heights.heights(),
        stride: TILE,
        columns: (grid.columns() - first.column).min(TILE),
        rows: (grid.rows() - first.row).min(TILE),
        cell: grid.cell(),
        corner: grid.corner_of(first),
        far: grid.far(),
        bottom: left.bottom(),
    };
    let built = Mesh::of_heights(&field).and_then(one_face);
    TileDrawn { heights: Arc::clone(heights), built }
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
