//! THE RUN OF A SETUP AS THE VIEW SHOWS IT: computed off the window's thread by the one door of the CAM's data
//! ([`qymcad_cam::simulate()`]), and at any time of it the stock as it is left and the cutter over it, made meshes. The
//! one job owned here: the run asked of the seat of derived values, and its stock kept as meshes tile by tile, so a
//! frame of a run played makes again only the tiles the cutter touched, the places cut into a part apart from the rest.

use std::any::Any;
use std::collections::BTreeMap;
use std::sync::{Arc, Mutex, PoisonError};

use qymcad_cam::{
    CamRefusal, CamSection, CutterAt, FixtureId, FixturesLaid, OperationId, OperationParts, PartMesh, RestBefore,
    SetupId, SetupLaid, SimAsk, SimOperation, SimParts, Simulation, StockAt, StockForm, StockStart,
};
use qymcad_doc::{LaidRef, NameId};
use qymcad_kernel_port::{FaceKinds, FaceName, FaceRole, NameSource, NodeKey, Stop};
use qymcad_math::{Fnv128, Length, Placement, Rotation3};
use qymcad_mesh::{Built, FaceTriangles, Floors, HeightField, Mesh, MeshRefusal, Triangle3};
use qymcad_ops::{Derive, DeriveAsk, DerivedFacts, Keeps, LastOf};
use qymcad_phrase::{Phrase, Said, key};
use qymcad_raster::Overlay;
use qymcad_rebuild::drawn_mesh;
use qymcad_scene::{LaidBody, LaidLook};
use qymcad_toolpath::{BlockLeft, CellAt, CutterShape, HeightTile, TILE, TileLayer, TileMaterial, TilePlace};

use crate::derived::{Seen, seen};
use crate::kit::{Flying, KitFrom};
use crate::marks::STOCK_LOOK;
use crate::path_view::{setup_in, setup_measured};
use crate::setup_bodies::{
    BodiesOf, ClampsOf, FixturesHeld, PartDrawn, PartsRead, drawn_of, fixtures_held, parts_of, viewed,
};
use crate::surfaces::{MeshesRead, cut_fineness, meshes_of};

/// What tells the run of a setup apart from another value the Machining derives under its digest.
const RUN_TAG: &str = "machining-run";
/// The tag the tiles of a stock being cut are laid under, each by its number.
const STOCK: &str = "machining-stock";
/// The name the rest a setup leaves is kept under among the derived values.
const REST_TAG: &str = "machining-rest";
/// The tag the places of a tile cut into a part are laid under, by the number of the tile.
const GOUGE: &str = "machining-gouge";
/// The tag the clamps of a run are laid under, each by its id: a tag of its own, so a clamp of the run is no record
/// of the plan the view selects.
const FIXTURE: &str = "machining-run-fixture";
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
    /// The section as the document keeps it, with the copies of the parts, and the keys of its paths.
    pub(crate) from: KitFrom<'a>,
    /// How fast its machine goes through the air, and the nose of its spindle.
    pub(crate) flying: &'a Flying,
}

/// THE RUN OF A SETUP `asked`, computed once for what it is run from and read by every frame after.
///
/// # Errors
///
/// The setup is gone or does not measure, the tool of one of its operations is gone.
pub(crate) fn run_seen(asked: RunAsked<'_>, facts: &dyn DerivedFacts) -> Result<Seen<Arc<RunShown>>, CamRefusal> {
    let Some(planned) = run_planned(asked, facts)? else { return Ok(Seen::Waiting) };
    let key = planned.key;
    // the operations are drafted only when the run is not held already
    let make = || -> Arc<dyn Derive> { Arc::new(planned.clone().made(asked.held)) };
    // one setup is shown at once, and a run holds its stock at many times and its meshes: the one before is let go
    let ask = DeriveAsk { key, make: &make, keeps: Keeps::Last(RUN_TAG) };
    Ok(seen(facts, &ask, key!("cam-sim-unfinished")))
}

/// THE REST THE SETUP `asked` LEAVES: its run made to its end, the block left as the veils of its tiles - what the
/// stock of a setup after it is drawn as. One kept for each setup: the view asks it at every frame for each setup that
/// takes a rest, beside the run of the setup shown; an edit asks another key and lets the one before of that setup go.
///
/// # Errors
///
/// The setup is gone or does not measure, the tool of one of its operations is gone.
pub(crate) fn rest_seen(asked: RunAsked<'_>, facts: &dyn DerivedFacts) -> Result<Seen<Arc<RestShown>>, CamRefusal> {
    let Some(planned) = run_planned(asked, facts)? else { return Ok(Seen::Waiting) };
    let mut hash = Fnv128::new();
    hash.bytes(REST_TAG.as_bytes());
    hash.bytes(&planned.key.to_le_bytes());
    let make = || -> Arc<dyn Derive> { Arc::new(RestMade { run: planned.clone().made(asked.held) }) };
    let keeps = Keeps::LastOf(LastOf { name: REST_TAG, of: u128::from(asked.setup.raw()) });
    let ask = DeriveAsk { key: hash.value(), make: &make, keeps };
    Ok(seen(facts, &ask, key!("cam-sim-unfinished")))
}

/// THE BLOCK A SETUP LEAVES, as the veils of its tiles in the world, laid once when its run is made: a rest of a fine
/// grid holds millions of triangles, and the view draws it at every frame.
#[derive(Debug)]
pub(crate) struct RestShown {
    veils: Vec<Overlay>,
}

impl RestShown {
    /// Its tiles as veils of the stock in the world: shared, not laid again.
    pub(crate) fn veils(&self) -> Vec<Overlay> {
        self.veils.clone()
    }
}

/// The run of a setup made to tell what it leaves.
struct RestMade {
    run: RunMade,
}

impl Derive for RestMade {
    fn derive(&self, stop: &dyn Stop) -> Result<Arc<dyn Any + Send + Sync>, Phrase> {
        let end = self.run.left_at_end(stop).map_err(|refusal| refusal.phrase())?;
        let left = end.left();
        let frame = self.run.setup.frame;
        let veils = left
            .tiles()
            .iter()
            .enumerate()
            .filter_map(|(number, tile)| tile_solid(left, number, tile.heights()).ok())
            .flat_map(|mesh| qymcad_raster::mesh_veil(&mesh, frame, &[], STOCK_LOOK))
            .collect();
        Ok(Arc::new(Arc::new(RestShown { veils })))
    }
}

/// A run ready to be made: the key of what it is made from, and all of it but its operations.
#[derive(Clone)]
struct Planned {
    key: u128,
    setup: SetupId,
    laid: SetupLaid,
    flying: Flying,
    parts: Option<Vec<PartDrawn>>,
    /// The meshes the paths cut over a surface are computed from, by operation.
    meshes: BTreeMap<OperationId, Vec<PartMesh>>,
    start: StartMade,
    fixtures: FixturesHeld,
}

impl Planned {
    /// The run, its operations drafted off `held`.
    fn made(self, held: &CamSection) -> RunMade {
        let setups = held.setups_found();
        let operations = held
            .worked_in(self.setup)
            .filter_map(|entry| {
                // an operation whose meshes could not be read has none here: its path says so
                let meshes = self.meshes.get(&entry.id).cloned().unwrap_or_default();
                let parts = OperationParts::of(held, &entry.op.kind).meshed(meshes);
                let left_top = setups.get(&entry.id)?.ok()?.found.left_top;
                Some(SimOperation { id: entry.id, asked: held.draft(entry.op)?, parts, left_top })
            })
            .collect();
        let fixtures = self.fixtures.laid(self.laid);
        RunMade {
            setup: self.laid,
            operations,
            flying: self.flying,
            parts: self.parts,
            start: self.start,
            fixtures,
            held_fixtures: self.fixtures,
        }
    }
}

/// THE RUN OF THE SETUP `asked` AS IT IS TO BE MADE: what it is run from, its key, and the stock it starts from - the
/// copy of a body drawn, or the run of the setup whose rest it takes, planned the same way. `None` while a copy is
/// being drawn.
///
/// # Errors
///
/// The setup is gone or does not measure, the tool of one of its operations is gone.
fn run_planned(asked: RunAsked<'_>, facts: &dyn DerivedFacts) -> Result<Option<Planned>, CamRefusal> {
    let RunAsked { setup, held, flying, .. } = asked;
    let laid = setup_measured(setup, held)?;
    let mut hash = Fnv128::new();
    hash.bytes(RUN_TAG.as_bytes());
    let paths = asked.from.own.paths_of(BodiesOf { held, sides: asked.from.sides });
    for entry in held.worked_in(setup) {
        hash.bytes(&entry.id.raw().to_le_bytes());
        hash.bytes(&paths.key_of(entry.id)?.to_le_bytes());
    }
    let of = BodiesOf { held, sides: asked.from.sides };
    let Some(meshes) = meshes_worked(setup, of, facts) else { return Ok(None) };
    setup_in(&mut hash, laid);
    flying.key_in(&mut hash);
    let on = held.setup(setup).map(|kept| kept.parts.clone()).unwrap_or_default();
    let Some(fixtures) = fixtures_held(of, facts, ClampsOf::Kept(setup)) else { return Ok(None) };
    fixtures.key_in(&mut hash);
    let parts = match drawn_of(of, facts, &on, &|part| cut_fineness(held, setup, part)) {
        PartsRead::Drawn(parts) => Some(parts),
        PartsRead::Unread => None,
        PartsRead::Waiting => return Ok(None),
    };
    for part in parts.iter().flatten() {
        part.key_in(&mut hash);
    }
    let Some(start) = start_of(asked, laid.form, facts, &mut hash)? else { return Ok(None) };
    Ok(Some(Planned { key: hash.value(), setup, laid, flying: flying.clone(), parts, meshes, start, fixtures }))
}

/// THE MESHES THE PATHS OF THE OPERATIONS OF `setup` ARE COMPUTED OVER, by operation, one of a part with no shape left
/// out; `None` while one is being drawn. Each path is computed again from the meshes it is shown from, and its key
/// holds what makes them.
fn meshes_worked(
    setup: SetupId,
    of: BodiesOf<'_>,
    facts: &dyn DerivedFacts,
) -> Option<BTreeMap<OperationId, Vec<PartMesh>>> {
    let mut meshes = BTreeMap::new();
    let mut waits: usize = 0;
    // every one is asked before the wait is told, so they are drawn beside one another
    for entry in of.held.worked_in(setup) {
        match meshes_of(&entry.op.kind, of, facts) {
            MeshesRead::Read(read) => {
                meshes.insert(entry.id, read);
            }
            MeshesRead::Waiting => waits += 1,
            MeshesRead::Unread => {}
        }
    }
    (waits == 0).then_some(meshes)
}

/// THE STOCK THE RUN OF `asked` STARTS FROM, its stock of the form `form`, put in `hash`: the copy of a body drawn, or
/// the run of the setup whose rest it takes; `None` while a copy is being drawn.
///
/// # Errors
///
/// The setup before is gone or does not measure, the tool of one of its operations is gone.
fn start_of(
    asked: RunAsked<'_>,
    form: StockForm,
    facts: &dyn DerivedFacts,
    hash: &mut Fnv128,
) -> Result<Option<StartMade>, CamRefusal> {
    let RunAsked { setup, held, .. } = asked;
    let of = BodiesOf { held, sides: asked.from.sides };
    let start = match form {
        StockForm::Block | StockForm::Bar(_) => StartMade::OfSetup,
        // a body not drawn starts the run from its box: more stock than there is, never less
        StockForm::Body(copy) => match drawn_of(of, facts, &[copy], &viewed) {
            PartsRead::Drawn(body) => {
                for part in &body {
                    part.key_in(hash);
                }
                // the body stands round the parts as in the CAD, not where its copy lies on the table
                let by = held.setup(setup).map_or(Ok(qymcad_math::Vec3::ZERO), |kept| held.body_stands_by(kept))?;
                StartMade::Body(body.iter().map(|part| part.moved(by)).collect())
            }
            PartsRead::Unread => StartMade::OfSetup,
            PartsRead::Waiting => return Ok(None),
        },
        StockForm::Rest(after) => {
            let Some(before) = run_planned(RunAsked { setup: after, ..asked }, facts)? else { return Ok(None) };
            hash.bytes(&before.key.to_le_bytes());
            StartMade::Rest(Box::new(before.made(held)))
        }
    };
    Ok(Some(start))
}

/// Whether the cuts of a run are held against its parts.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum PartsSeen {
    /// They are.
    Held,
    /// A part has no shape to be drawn: a cut into it is not told.
    Unread,
}

/// The run of a setup, computed off the window's thread.
#[derive(Clone)]
struct RunMade {
    setup: SetupLaid,
    operations: Vec<SimOperation>,
    flying: Flying,
    /// Its parts; `None` for parts with no shape to read.
    parts: Option<Vec<PartDrawn>>,
    /// What its stock starts from beside its box.
    start: StartMade,
    /// Its clamps, laid in its axes.
    fixtures: FixturesLaid,
    /// Its clamps as the view draws them.
    held_fixtures: FixturesHeld,
}

/// What the stock of a run starts from beside its box.
#[derive(Clone)]
enum StartMade {
    /// The box or the bar of the setup.
    OfSetup,
    /// The copy of a body, drawn.
    Body(Vec<PartDrawn>),
    /// The run of the setup whose rest it takes, made first.
    Rest(Box<RunMade>),
}

impl RunMade {
    /// THE STOCK THE RUN LEAVES AT ITS END: what the setup after it starts from, and is drawn as.
    ///
    /// # Errors
    ///
    /// The stock lays no grid; the run was stopped.
    fn left_at_end(&self, stop: &dyn Stop) -> Result<StockAt, CamRefusal> {
        let run = self.simulated(None, stop)?;
        Ok(run.stock_at(run.total(), None))
    }

    /// THE RUN, from its stock as it starts: the box or the bar, the body laid from its triangles, or what the run of
    /// the setup before leaves at its end.
    ///
    /// # Errors
    ///
    /// The stock lays no grid; the run was stopped.
    fn simulated(&self, parts: Option<&SimParts>, stop: &dyn Stop) -> Result<Simulation, CamRefusal> {
        let frame = self.setup.frame;
        let body: Vec<Triangle3>;
        let left: StockAt;
        let start = match &self.start {
            StartMade::OfSetup => StockStart::OfSetup,
            StartMade::Body(drawn) => {
                body = parts_of(drawn, frame).triangles;
                StockStart::Body(&body)
            }
            StartMade::Rest(before) => {
                left = before.left_at_end(stop)?;
                StockStart::Rest(RestBefore { left: left.left(), frame: before.setup.frame })
            }
        };
        let ask = SimAsk {
            setup: self.setup,
            operations: &self.operations,
            rates: self.flying.rapids.rates,
            parts,
            start,
            fixtures: &self.fixtures,
            nose: self.flying.nose.as_ref(),
            stopped: &|| stop.asked(),
        };
        qymcad_cam::simulate(ask)
    }
}

impl Derive for RunMade {
    fn derive(&self, stop: &dyn Stop) -> Result<Arc<dyn Any + Send + Sync>, Phrase> {
        let SetupLaid { frame, .. } = self.setup;
        let parts = self.parts.as_deref().map(|parts| parts_of(parts, frame));
        let seen = if parts.is_some() { PartsSeen::Held } else { PartsSeen::Unread };
        let run = self.simulated(parts.as_ref(), stop).map_err(|refusal| refusal.phrase())?;
        let outline = self.parts.iter().flatten().flat_map(PartDrawn::outline).collect();
        let height = self.setup.block.max.z - self.setup.block.min.z;
        let item = |id: FixtureId| LaidRef::new(FIXTURE, id.raw());
        let fixtures = self.held_fixtures.bodies(self.setup, &item);
        let shown = RunShown { run, parts: seen, outline, frame, height, fixtures, drawn: Mutex::default() };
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
    /// Where the axes of the setup stand in the world.
    frame: Placement,
    /// How tall the box of the stock is, mm.
    height: f64,
    /// Its clamps, standing in the world.
    fixtures: Vec<LaidBody>,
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

/// The tool of an operation drawn whole - its cutter, shank and holder as the run checks them - its tip at the origin.
#[derive(Debug)]
struct CutterDrawn {
    operation: OperationId,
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

    /// THE STOCK AS IT IS LEFT AND THE CUTTER OVER IT `time` seconds from the start, laid in the world.
    pub(crate) fn laid(&self, time: f64) -> RunLaid {
        let mut drawn = self.drawn.lock().unwrap_or_else(PoisonError::into_inner);
        let Kept { stock, tiles, cutter } = &mut *drawn;
        let now = self.run.stock_at(time, stock.as_ref());
        self.retile(now.left(), tiles);
        let mut laid = RunLaid { bodies: self.fixtures.clone(), refused: None };
        for (number, tile) in tiles.iter().enumerate() {
            let number = u64::from(qymcad_value::count32(number));
            // no lines of its edges: the steps of a surface cut in cells are no edges
            let body = |tag: &str, built: &Arc<Built<NameId>>, look: LaidLook| LaidBody {
                item: LaidRef::new(tag, number),
                built: Arc::clone(built),
                kinds: FaceKinds::default(),
                lines: Arc::default(),
                vertices: Arc::default(),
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

    /// The tool where it stands `at`, drawn again into `held` when it is the tool of another operation: whole, as the
    /// run checks it, where the run holds its operation; its cutter alone where it does not.
    fn cutter_laid<'a>(&self, at: CutterAt, held: &'a mut Option<CutterDrawn>) -> Result<LaidBody, &'a MeshRefusal> {
        let fresh = || {
            let tall = self.tall(at.cutter);
            let outline = match self.run.runs().iter().find(|run| run.operation == at.operation) {
                // the holder and the nose of the spindle drawn whole, not cut off over the stock
                Some(run) => {
                    run.reach.outline(run.reach.told_top().map_or(tall, |top| Length::mm(top.mm.max(tall.mm))))
                }
                None => at.cutter.swept().outline(tall),
            };
            CutterDrawn { operation: at.operation, drawn: cutter_drawn(&outline) }
        };
        if held.as_ref().is_some_and(|held| held.operation != at.operation) {
            *held = None;
        }
        let drawn = held.get_or_insert_with(fresh).drawn.as_ref()?;
        Ok(LaidBody {
            item: LaidRef::new(CUTTER, 0),
            built: Arc::clone(&drawn.built),
            kinds: drawn.faces.clone(),
            lines: Arc::clone(&drawn.lines),
            vertices: Arc::default(),
            world: Placement { rotation: Rotation3::IDENTITY, shift: at.place.to_vec() }.then(self.frame),
            look: LaidLook::Cutter,
        })
    }

    /// How tall the cutter `shape` is drawn: over the top of the stock even at its bottom.
    fn tall(&self, shape: CutterShape) -> Length {
        // the height of the box, not of a cell: a bar or a body may stand at the bottom over the first one
        Length::mm(self.height + CUTTER_OVER * shape.diameter().mm)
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
        let part_of = |place: usize| {
            let at = left.grid().tile_cell(TilePlace { number, place });
            if self.run.gouged(left, at) { TilePart::Gouged } else { TilePart::Sound }
        };
        let parts: Vec<TilePart> = (0..heights.heights().len()).map(part_of).collect();
        if !parts.contains(&TilePart::Gouged) {
            let sound = tile_mesh(left, number, heights.heights());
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
            sound: tile_mesh(left, number, &only(TilePart::Sound, left.bottom())),
            gouged: tile_mesh(left, number, &only(TilePart::Gouged, skin)),
        }
    }
}

/// The tile `number` of `left`, `heights` its heights, as a mesh.
fn tile_mesh(left: &BlockLeft, number: usize, heights: &[f32]) -> TileMesh {
    tile_solid(left, number, heights).and_then(one_face)
}

/// THE MATERIAL OF THE TILE `number` of `left`, `heights` its heights, as one mesh: its heights over the bottom, or
/// its layers ([`BlockLeft::tile_material`]) each a slab closed by itself, so a hollow open on a wall of the block or
/// cut into from above shows as air.
fn tile_solid(left: &BlockLeft, number: usize, heights: &[f32]) -> Result<Mesh, MeshRefusal> {
    let field = height_field(left, left.grid().tile_cell(TilePlace { number, place: 0 }), heights);
    match left.tile_material(number, heights) {
        TileMaterial::Whole => Mesh::of_heights(&field),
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

/// The tool turned from `outline`, its tip at the origin.
fn cutter_drawn(outline: &[qymcad_math::Point2]) -> Result<qymcad_kernel_port::Drawn, MeshRefusal> {
    drawn_mesh(Mesh::turned(outline, CUTTER_SIDES)?, NodeKey::from_bits(0))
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
