//! WHAT A TOOL LEFT BEHIND, MEASURED AS A PERSON SEES IT: the bodies the scene shows standing in the context worked in
//! (their volume, faces, edges and box), the records of the assembly, the geometry of the open sketch - in the shape of
//! the contract's own [`Outcome`], so the measure and the expectation are compared field by field.
//!
//! A body is measured by its display mesh, which lies within `tol::SAG_SHARE` (0.16 %) of its surface: the volume a
//! mesh of a round body encloses falls short of the exact one by about twice that share, so volumes and areas are
//! compared within [`MEASURE_SHARE`].

use qymcad_doc::{ComponentKind, DatumRec, EntityKind, Grounding, SketchRec};
use qymcad_math::{Box3, Point3, tol};
use qymcad_mesh::Built;
use qymcad_rebuild::DatumPlace;
use qymcad_rebuild::Sheetness;
use qymcad_scene::{SceneItem, Standing};
use qymcad_tool::{
    BodiesOutcome, BodyOutcome, DatumOutcome, DatumStands, Outcome, PartsOutcome, PiecesOutcome, SectionOutcome,
    SheetOutcome, SketchOutcome,
};

use crate::check::Snapshot;
use crate::driver::Driver;

/// How far a measured volume or area may stray from the contract's, as a share of the contract's: five times the
/// shortfall of a mesh of a round body (about 0.3 %). A contract that tells apart bodies closer than this states its
/// own slack ([`Outcome::Within`]).
const MEASURE_SHARE: f64 = 0.015;

/// How far the summed length of the lines of a sketch may stand from the contract's, mm: the solver lands an end within
/// 1e-9 of where it is asked, and the contracts' lines are tens of millimetres.
const LINE_LENGTH_SLACK: f64 = 1e-6;

/// How far a corner of a measured box may stand from the contract's, mm: the largest sag a display mesh is laid with
/// (`tol::SAG_MAX`, 0.05 mm) twice, once for each side of a round body.
const BOUNDS_SLACK: f64 = 0.1;

/// What does not match between the contract's outcome and the measure.
#[derive(Clone, Debug, PartialEq)]
pub enum Mismatch {
    /// The program left no thing of the outcome's kind (no body, no sketch).
    Nothing,
    /// A different number of bodies than the outcome's kind says.
    Bodies {
        /// The contract's.
        expected: u32,
        /// Measured.
        found: u32,
    },
    /// A number of the outcome differs.
    Number {
        /// What number.
        what: Measured,
        /// The contract's.
        expected: f64,
        /// Measured.
        found: f64,
    },
    /// The box differs.
    Bounds {
        /// The contract's.
        expected: Box3,
        /// Measured.
        found: Box3,
    },
    /// The document changed where the contract says nothing changes.
    Changed,
    /// The contract names the record a node reads, which the measure does not read.
    SourceNotMeasured,
    /// A datum is held by a component of another kind than the contract's.
    DatumLevel {
        /// The contract's.
        expected: ComponentKind,
        /// Measured.
        found: ComponentKind,
    },
    /// A datum stands elsewhere than the contract's.
    DatumPlace {
        /// The contract's.
        expected: DatumStands,
        /// Measured.
        found: DatumStands,
    },
}

/// A number a measure compares.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Measured {
    /// Volume, mm^3.
    Volume,
    /// Area, mm^2.
    Area,
    /// Faces.
    Faces,
    /// Edges.
    Edges,
    /// Pieces of one body.
    Pieces,
    /// The volume of the largest body, mm^3.
    Largest,
    /// Parts.
    Parts,
    /// Parts grounded.
    Grounded,
    /// Joints.
    Joints,
    /// Assemblies.
    Assemblies,
    /// Mates.
    Mates,
    /// Mate connectors.
    Connectors,
    /// Relations.
    Relations,
    /// Points of the sketch.
    Points,
    /// Lines.
    Lines,
    /// Arcs.
    Arcs,
    /// Circles.
    Circles,
    /// Ellipses.
    Ellipses,
    /// Splines.
    Splines,
    /// Notes.
    Notes,
    /// Constraints.
    Constraints,
    /// The lengths of the lines of a sketch summed, mm.
    LineLength,
}

/// WHETHER THE PROGRAM HOLDS `expected` now; `before` is the program before the action, for [`Outcome::Unchanged`].
///
/// # Errors
/// Every mismatch found.
pub fn outcome_holds(driver: &mut Driver, expected: &Outcome, before: &Snapshot) -> Result<(), Vec<Mismatch>> {
    let mut mismatches = Vec::new();
    compare(driver, expected, before, &mut Slack { volume: None }, &mut mismatches);
    if mismatches.is_empty() { Ok(()) } else { Err(mismatches) }
}

/// The volume slack an outcome is measured within.
struct Slack {
    volume: Option<f64>,
}

fn compare(driver: &mut Driver, expected: &Outcome, before: &Snapshot, slack: &mut Slack, out: &mut Vec<Mismatch>) {
    match expected {
        Outcome::Within(within) => {
            slack.volume = Some(within.within);
            compare(driver, &within.outcome, before, slack, out);
        }
        Outcome::Unchanged => {
            let key = driver.harness().read(|read| read.state().key);
            if key != Some(before.key) {
                out.push(Mismatch::Changed);
            }
        }
        Outcome::Section(want) => match measure_like(driver, expected) {
            Some(Outcome::Section(got)) if got == *want => {}
            Some(_) | None => out.push(Mismatch::Nothing),
        },
        Outcome::Datum(want) => match measure_like(driver, expected) {
            Some(Outcome::Datum(got)) => compare_datum(Against { want, got: &got }, out),
            Some(_) | None => out.push(Mismatch::Nothing),
        },
        Outcome::Body(_)
        | Outcome::Pieces(_)
        | Outcome::Bodies(_)
        | Outcome::Sheet(_)
        | Outcome::Parts(_)
        | Outcome::Sketch(_) => {
            if matches!(expected, Outcome::Body(_) | Outcome::Pieces(_)) {
                let found = qymcad_value::count32(shown_bodies(driver, BodyKind::Solid).len());
                if found != 1 {
                    out.push(Mismatch::Bodies { expected: 1, found });
                }
            }
            match measure_like(driver, expected) {
                Some(found) => compare_measured(Against { want: expected, got: &found }, slack, out),
                None => out.push(Mismatch::Nothing),
            }
        }
    }
}

/// THE PROGRAM MEASURED IN THE SHAPE OF `like`: the same kind of outcome, every number of it read from what is shown;
/// `None` when nothing of that kind is shown.
#[must_use]
pub fn measure_like(driver: &mut Driver, like: &Outcome) -> Option<Outcome> {
    match like {
        Outcome::Body(_) => {
            let solids = shown_bodies(driver, BodyKind::Solid);
            let body = solids.first()?;
            Some(Outcome::Body(BodyOutcome {
                volume: body.volume,
                faces: Some(body.faces),
                edges: Some(body.edges),
                bounds: body.bounds,
            }))
        }
        Outcome::Pieces(_) => {
            let solids = shown_bodies(driver, BodyKind::Solid);
            let body = solids.first()?;
            Some(Outcome::Pieces(PiecesOutcome { pieces: body.pieces, volume: body.volume }))
        }
        // the bodies shown, a sheet among them, which holds no volume: the contracts of the sheets count the block and
        // the sheet beside it
        Outcome::Bodies(_) => {
            let solids = shown_bodies(driver, BodyKind::Solid);
            let sheets = shown_bodies(driver, BodyKind::Sheet);
            let count = qymcad_value::count32(solids.len() + sheets.len());
            let volume = solids.iter().map(|body| body.volume).sum();
            let largest = solids.iter().map(|body| body.volume).fold(0.0, f64::max);
            Some(Outcome::Bodies(BodiesOutcome { count, volume, largest }))
        }
        Outcome::Sheet(_) => {
            let sheets = shown_bodies(driver, BodyKind::Sheet);
            let sheet = sheets.first()?;
            Some(Outcome::Sheet(SheetOutcome { area: sheet.area, bounds: sheet.bounds }))
        }
        Outcome::Parts(_) => parts(driver).map(Outcome::Parts),
        Outcome::Sketch(_) => sketch(driver).map(Outcome::Sketch),
        Outcome::Datum(_) => last_datum(driver).map(Outcome::Datum),
        Outcome::Section(like) => section(driver, &like.code).map(Outcome::Section),
        Outcome::Unchanged => Some(Outcome::Unchanged),
        Outcome::Within(within) => measure_like(driver, &within.outcome),
    }
}

/// The section of `code` the document holds, by the side files and the records it holds; `None` for a document that
/// holds none.
fn section(driver: &Driver, code: &str) -> Option<SectionOutcome> {
    let code = qymcad_value::Code::new(code).ok()?;
    let sides = driver.harness().read(|read| read.doc().section(&code).map(|section| section.sides().count()))??;
    let records = driver.harness().section_records(&code)?;
    Some(SectionOutcome { code: code.as_str().to_owned(), sides: qymcad_value::count32(sides), records })
}

/// A datum of the timeline and the part whose node holds it.
struct Placed {
    part: qymcad_doc::Id<qymcad_doc::ComponentRec>,
    datum: DatumRec,
}

/// THE LAST DATUM OF THE TIMELINE as the rebuild placed it, and the kind of the component holding it; `None` with no
/// datum made or none placed.
fn last_datum(driver: &Driver) -> Option<DatumOutcome> {
    let last = last_datum_placed(driver)?;
    let stands = match last.place {
        DatumPlace::Plane(stands) => DatumStands::Plane(stands.frame.plane()),
        DatumPlace::Axis(axis) => DatumStands::Axis(axis),
        DatumPlace::Point(point) => DatumStands::Point(point),
    };
    Some(DatumOutcome { level: last.level, stands })
}

/// A datum as the rebuild placed it, a plane with its axes, and the kind of the component holding it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct DatumStanding {
    /// The kind of the component.
    pub(crate) level: ComponentKind,
    /// Where it stands.
    pub(crate) place: DatumPlace,
}

/// The last datum of the timeline as the rebuild placed it; `None` with no datum made or none placed.
pub(crate) fn last_datum_placed(driver: &Driver) -> Option<DatumStanding> {
    driver
        .harness()
        .read(|read| {
            let doc = read.doc();
            let held = doc
                .timeline()
                .in_order()
                .filter_map(|node| DatumRec::held_by(&node.kind).map(|datum| Placed { part: node.part, datum }))
                .last()?;
            let id = held.datum.id();
            let level = doc.component(held.part)?.kind;
            Some(DatumStanding { level, place: *read.derived().datums().get(&id)? })
        })
        .flatten()
}

/// The datum `pair.got` against `pair.want`: the same level, and standing where it is wanted - a plane holding the
/// plane wanted, an axis through the points of the one wanted and parallel to it, a point at the point - within the
/// sameness of a point, the axes parallel within `tol::PARALLEL`.
fn compare_datum(pair: Against<&DatumOutcome>, out: &mut Vec<Mismatch>) {
    let Against { want, got } = pair;
    if want.level != got.level {
        out.push(Mismatch::DatumLevel { expected: want.level, found: got.level });
    }
    let same = tol::SAME_POINT.mm;
    let stands = match want.stands {
        DatumStands::Plane(a) => matches!(got.stands, DatumStands::Plane(b) if a.holds(b, tol::SAME_POINT)),
        DatumStands::Axis(a) => matches!(got.stands, DatumStands::Axis(b)
            if b.nearest(a.origin).distance(a.origin) <= same
                && a.direction.get().cross(b.direction.get()).length() <= tol::PARALLEL.sin()),
        DatumStands::Point(a) => matches!(got.stands, DatumStands::Point(b) if a.distance(b) <= same),
    };
    if !stands {
        out.push(Mismatch::DatumPlace { expected: want.stands, found: got.stands });
    }
}

/// Every number of `found` against `expected`, of one kind.
fn compare_measured(pair: Against<&Outcome>, slack: &Slack, out: &mut Vec<Mismatch>) {
    let mut number = |what: Measured, want: f64, got: f64| {
        if !near(what, Against { want, got }, slack) {
            out.push(Mismatch::Number { what, expected: want, found: got });
        }
    };
    match (pair.want, pair.got) {
        (Outcome::Body(want), Outcome::Body(got)) => {
            number(Measured::Volume, want.volume, got.volume);
            counted(&mut number, Measured::Faces, Against { want: want.faces, got: got.faces });
            counted(&mut number, Measured::Edges, Against { want: want.edges, got: got.edges });
            if !near_box(Against { want: want.bounds, got: got.bounds }) {
                out.push(Mismatch::Bounds { expected: want.bounds, found: got.bounds });
            }
        }
        (Outcome::Pieces(want), Outcome::Pieces(got)) => {
            number(Measured::Pieces, f64::from(want.pieces), f64::from(got.pieces));
            number(Measured::Volume, want.volume, got.volume);
        }
        (Outcome::Bodies(want), Outcome::Bodies(got)) => {
            number(Measured::Volume, want.volume, got.volume);
            number(Measured::Largest, want.largest, got.largest);
            if want.count != got.count {
                out.push(Mismatch::Bodies { expected: want.count, found: got.count });
            }
        }
        (Outcome::Sheet(want), Outcome::Sheet(got)) => {
            number(Measured::Area, want.area, got.area);
            if !near_box(Against { want: want.bounds, got: got.bounds }) {
                out.push(Mismatch::Bounds { expected: want.bounds, found: got.bounds });
            }
        }
        (Outcome::Parts(want), Outcome::Parts(got)) => {
            number(Measured::Parts, f64::from(want.parts), f64::from(got.parts));
            number(Measured::Grounded, f64::from(want.grounded), f64::from(got.grounded));
            number(Measured::Joints, f64::from(want.joints), f64::from(got.joints));
            number(Measured::Assemblies, f64::from(want.assemblies), f64::from(got.assemblies));
            counted(&mut number, Measured::Mates, Against { want: want.mates, got: got.mates });
            counted(&mut number, Measured::Connectors, Against { want: want.connectors, got: got.connectors });
            counted(&mut number, Measured::Relations, Against { want: want.relations, got: got.relations });
            if want.source.is_some() {
                out.push(Mismatch::SourceNotMeasured);
            }
        }
        (Outcome::Sketch(want), Outcome::Sketch(got)) => {
            number(Measured::Points, f64::from(want.points), f64::from(got.points));
            number(Measured::Lines, f64::from(want.lines), f64::from(got.lines));
            number(Measured::Arcs, f64::from(want.arcs), f64::from(got.arcs));
            number(Measured::Circles, f64::from(want.circles), f64::from(got.circles));
            number(Measured::Ellipses, f64::from(want.ellipses), f64::from(got.ellipses));
            number(Measured::Splines, f64::from(want.splines), f64::from(got.splines));
            number(Measured::Notes, f64::from(want.notes), f64::from(got.notes));
            counted(&mut number, Measured::Constraints, Against { want: want.constraints, got: got.constraints });
            if let Some(length) = want.line_length {
                number(Measured::LineLength, length, got.line_length.unwrap_or(0.0));
            }
        }
        (Outcome::Section(want), Outcome::Section(got)) if want == got => {}
        (
            Outcome::Body(_)
            | Outcome::Pieces(_)
            | Outcome::Bodies(_)
            | Outcome::Sheet(_)
            | Outcome::Parts(_)
            | Outcome::Sketch(_)
            | Outcome::Datum(_)
            | Outcome::Section(_)
            | Outcome::Unchanged
            | Outcome::Within(_),
            _,
        ) => out.push(Mismatch::Nothing),
    }
}

/// Whether a number found is near the one wanted, by what it counts: a volume or an area within the slack of the
/// contract or a share of it, a count exactly, a length of a line within the solver's tolerance.
fn near(what: Measured, pair: Against<f64>, slack: &Slack) -> bool {
    let Against { want, got } = pair;
    match what {
        Measured::Volume | Measured::Largest | Measured::Area => {
            let within = slack.volume.unwrap_or(0.0).max(want.abs() * MEASURE_SHARE);
            (want - got).abs() <= within
        }
        Measured::Faces
        | Measured::Edges
        | Measured::Pieces
        | Measured::Parts
        | Measured::Grounded
        | Measured::Joints
        | Measured::Assemblies
        | Measured::Mates
        | Measured::Connectors
        | Measured::Relations
        | Measured::Points
        | Measured::Lines
        | Measured::Arcs
        | Measured::Circles
        | Measured::Ellipses
        | Measured::Splines
        | Measured::Notes
        | Measured::Constraints => (want - got).abs() < 0.5,
        // an end lands where the solver puts it, within its tolerance
        Measured::LineLength => (want - got).abs() <= LINE_LENGTH_SLACK,
    }
}

/// A count the contract states only when it counts it.
fn counted(number: &mut impl FnMut(Measured, f64, f64), what: Measured, pair: Against<Option<u32>>) {
    if let Some(want) = pair.want {
        number(what, f64::from(want), f64::from(pair.got.unwrap_or(0)));
    }
}

/// What is wanted against what was found: two measures, two pictures, two places of one kind.
#[derive(Clone, Copy, Debug)]
pub struct Against<T> {
    /// What is wanted (or what stood before).
    pub want: T,
    /// What was found (or what stands now).
    pub got: T,
}

/// Whether two boxes stand within [`BOUNDS_SLACK`] of each other, corner by corner.
fn near_box(pair: Against<Box3>) -> bool {
    match (pair.want, pair.got) {
        (Box3::Empty, Box3::Empty) => true,
        (Box3::Spanned(want), Box3::Spanned(got)) => {
            near_point(Against { want: want.min, got: got.min }) && near_point(Against { want: want.max, got: got.max })
        }
        (Box3::Empty, Box3::Spanned(_)) | (Box3::Spanned(_), Box3::Empty) => false,
    }
}

fn near_point(pair: Against<Point3>) -> bool {
    let Against { want, got } = pair;
    (want.x - got.x).abs() <= BOUNDS_SLACK
        && (want.y - got.y).abs() <= BOUNDS_SLACK
        && (want.z - got.z).abs() <= BOUNDS_SLACK
}

/// Which bodies a measure reads.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum BodyKind {
    /// Closed solids, and bodies of a mesh standing in for one.
    Solid,
    /// Open sheets.
    Sheet,
}

/// One body as the scene shows it, measured.
struct BodyMeasure {
    /// The node that made it; `None` for an item that is no body of a node.
    maker: Option<qymcad_doc::Id<qymcad_doc::Node>>,
    volume: f64,
    area: f64,
    areas: Vec<f64>,
    faces: u32,
    edges: u32,
    pieces: u32,
    bounds: Box3,
}

/// The bodies of `kind` the scene shows standing in the context worked in, largest first.
fn shown_bodies(driver: &mut Driver, kind: BodyKind) -> Vec<BodyMeasure> {
    let Ok(view) = driver.view() else { return Vec::new() };
    let mut bodies: Vec<BodyMeasure> = view
        .scene
        .items()
        .iter()
        .filter(|item| item.standing() == Standing::Own)
        .filter(|item| match (kind, item.sheet()) {
            (BodyKind::Solid, Sheetness::Solid | Sheetness::Mesh) | (BodyKind::Sheet, Sheetness::Sheet) => true,
            (BodyKind::Solid, Sheetness::Sheet) | (BodyKind::Sheet, Sheetness::Solid | Sheetness::Mesh) => false,
        })
        .map(measure_item)
        .collect();
    bodies.sort_by(|a, b| b.volume.abs().total_cmp(&a.volume.abs()));
    bodies
}

fn measure_item(item: &SceneItem) -> BodyMeasure {
    let built = item.built();
    let maker = match item.item() {
        qymcad_doc::ItemRef::Body(body) => Some(body.node),
        qymcad_doc::ItemRef::Record(_) | qymcad_doc::ItemRef::Laid(_) => None,
    };
    BodyMeasure {
        maker,
        volume: built.mesh().volume(),
        area: built.faces().iter().map(|face| face.face.area()).sum(),
        areas: face_areas(built),
        faces: qymcad_value::count32(built.faces().len()),
        edges: qymcad_value::count32(built.edges().len()),
        pieces: crate::pieces::pieces_of(built.mesh()),
        bounds: item.full_bounds().map_or(Box3::Empty, Box3::Spanned),
    }
}

/// A BODY A KERNEL TRIAL WOULD LAND, measured as a shown body is: its volume, faces and edges, its box in its own
/// frame.
#[must_use]
pub(crate) fn measure_built<T>(built: &Built<T>) -> BodyOutcome {
    let mesh = built.mesh();
    let bounds = Box3::of_points(mesh.vertices().iter().copied());
    BodyOutcome {
        volume: mesh.volume(),
        faces: Some(qymcad_value::count32(built.faces().len())),
        edges: Some(qymcad_value::count32(built.edges().len())),
        bounds,
    }
}

/// The area of each face of a body, smallest first.
fn face_areas<T>(built: &Built<T>) -> Vec<f64> {
    let mut areas: Vec<f64> = built.faces().iter().map(|face| face.face.area()).collect();
    areas.sort_by(f64::total_cmp);
    areas
}

/// A SOLID MEASURED WITH THE AREA OF EACH OF ITS FACES: two bodies of one volume, one count of faces and one box are
/// told apart where a face moved (the faces of a block split 5 or 7.5 below its top: 200 or 300 mm^2 a side).
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Faced {
    /// The volume, the faces, the edges and the box.
    pub(crate) body: BodyOutcome,
    /// The area of each face, smallest first.
    pub(crate) areas: Vec<f64>,
}

/// A BODY A KERNEL TRIAL WOULD LAND, measured with the area of each of its faces.
#[must_use]
pub(crate) fn measure_faced<T>(built: &Built<T>) -> Faced {
    Faced { body: measure_built(built), areas: face_areas(built) }
}

/// THE SOLIDS EACH NODE MADE THAT THE SCENE SHOWS, TAKEN TOGETHER as one trial of that node lands them: per node of two
/// or more, the volumes, faces and edges summed, the boxes joined, the areas of every face. A trial that parts a body
/// lands its pieces as one mesh, which the rebuild parts into a body per piece - the node's slots; a body another node
/// made (the body a pattern copies, standing on beside its copies) is no piece of it.
#[must_use]
pub(crate) fn solids_together(driver: &mut Driver) -> Vec<Faced> {
    let mut by_maker: std::collections::BTreeMap<qymcad_doc::Id<qymcad_doc::Node>, Vec<BodyMeasure>> =
        std::collections::BTreeMap::new();
    for body in shown_bodies(driver, BodyKind::Solid) {
        if let Some(maker) = body.maker {
            by_maker.entry(maker).or_default().push(body);
        }
    }
    by_maker.into_values().filter(|bodies| bodies.len() >= 2).map(|bodies| faced_together(&bodies)).collect()
}

/// Bodies taken together as one.
fn faced_together(bodies: &[BodyMeasure]) -> Faced {
    let mut areas: Vec<f64> = bodies.iter().flat_map(|body| body.areas.iter().copied()).collect();
    areas.sort_by(f64::total_cmp);
    let body = BodyOutcome {
        volume: bodies.iter().map(|body| body.volume).sum(),
        faces: Some(bodies.iter().map(|body| body.faces).sum()),
        edges: Some(bodies.iter().map(|body| body.edges).sum()),
        bounds: bodies.iter().fold(Box3::Empty, |joined, body| joined.union(body.bounds)),
    };
    Faced { body, areas }
}

/// WHETHER THE AREAS OF THE FACES OF TWO SOLIDS AGREE face by face, smallest first, each within [`MEASURE_SHARE`].
#[must_use]
pub(crate) fn areas_agree(pair: Against<&[f64]>) -> bool {
    let Against { want, got } = pair;
    want.len() == got.len()
        && want.iter().zip(got).all(|(one, other)| (one - other).abs() <= one.abs().max(other.abs()) * MEASURE_SHARE)
}

/// EVERY BODY OF `kind` THE SCENE SHOWS standing in the context worked in, measured as a body is (a sheet's volume is
/// the one its open mesh closes against the origin of its frame; its faces, edges and box), largest first.
#[must_use]
pub(crate) fn body_measures(driver: &mut Driver, kind: BodyKind) -> Vec<BodyOutcome> {
    shown_bodies(driver, kind)
        .into_iter()
        .map(|body| BodyOutcome {
            volume: body.volume,
            faces: Some(body.faces),
            edges: Some(body.edges),
            bounds: body.bounds,
        })
        .collect()
}

/// THE DERIVED DATA THE VIEW SHOWS, measured: every solid and every sheet standing in the context worked in, each
/// largest first.
#[derive(Clone, Debug, PartialEq)]
pub struct DerivedSeen {
    /// The solids.
    pub solids: Vec<BodyOutcome>,
    /// The sheets.
    pub sheets: Vec<SheetOutcome>,
}

/// THE DERIVED DATA SHOWN NOW, measured.
#[must_use]
pub fn derived_now(driver: &mut Driver) -> DerivedSeen {
    let sheets = shown_bodies(driver, BodyKind::Sheet)
        .into_iter()
        .map(|body| SheetOutcome { area: body.area, bounds: body.bounds })
        .collect();
    DerivedSeen { solids: body_measures(driver, BodyKind::Solid), sheets }
}

/// WHAT DIFFERS BETWEEN TWO MEASURES OF THE DERIVED DATA: the count of solids and of sheets, and body by body, largest
/// first, the volume, the faces, the edges and the box of a solid, the area and the box of a sheet; empty when they
/// agree.
#[must_use]
pub fn derived_differ(pair: Against<&DerivedSeen>) -> Vec<Mismatch> {
    let Against { want, got } = pair;
    let mut out = Vec::new();
    if want.solids.len() != got.solids.len() {
        out.push(Mismatch::Bodies {
            expected: qymcad_value::count32(want.solids.len()),
            found: qymcad_value::count32(got.solids.len()),
        });
    }
    if want.sheets.len() != got.sheets.len() {
        out.push(Mismatch::Bodies {
            expected: qymcad_value::count32(want.sheets.len()),
            found: qymcad_value::count32(got.sheets.len()),
        });
    }
    let exact = Slack { volume: None };
    for (one, other) in want.solids.iter().zip(&got.solids) {
        let pair = Against { want: &Outcome::Body(one.clone()), got: &Outcome::Body(other.clone()) };
        compare_measured(pair, &exact, &mut out);
    }
    for (one, other) in want.sheets.iter().zip(&got.sheets) {
        let pair = Against { want: &Outcome::Sheet(one.clone()), got: &Outcome::Sheet(other.clone()) };
        compare_measured(pair, &exact, &mut out);
    }
    out
}

/// WHETHER TWO MEASURES AGREE as an outcome and its measure do: `got` against `want`, number by number, volumes within
/// [`MEASURE_SHARE`].
///
/// # Errors
/// Every mismatch found.
pub(crate) fn measures_agree(pair: Against<&Outcome>) -> Result<(), Vec<Mismatch>> {
    let Against { want, got } = pair;
    let mut out = Vec::new();
    match (want, got) {
        (Outcome::Unchanged, Outcome::Unchanged) => {}
        (Outcome::Within(within), got) => {
            compare_measured(Against { want: &within.outcome, got }, &Slack { volume: Some(within.within) }, &mut out);
        }
        (want, got) => compare_measured(Against { want, got }, &Slack { volume: None }, &mut out),
    }
    if out.is_empty() { Ok(()) } else { Err(out) }
}

/// The records of the assembly counted.
fn parts(driver: &Driver) -> Option<PartsOutcome> {
    driver.harness().read(|read| {
        let doc = read.doc();
        let root = doc.root();
        let components = doc.components().store();
        let count = |kind: ComponentKind| {
            components.iter().filter(|component| component.kind == kind && component.id != root).count()
        };
        let grounded = components
            .iter()
            .filter(|component| component.kind == ComponentKind::Part && component.grounding == Grounding::Grounded)
            .count();
        PartsOutcome {
            parts: qymcad_value::count32(
                components.iter().filter(|component| component.kind == ComponentKind::Part).count(),
            ),
            grounded: qymcad_value::count32(grounded),
            joints: qymcad_value::count32(doc.joints().len()),
            assemblies: qymcad_value::count32(count(ComponentKind::Assembly)),
            mates: Some(qymcad_value::count32(doc.mates().len())),
            connectors: Some(qymcad_value::count32(doc.connectors().len())),
            relations: Some(qymcad_value::count32(doc.relations().len())),
            source: None,
        }
    })
}

/// The geometry of the sketch open, or of the last sketch made when none is open, counted: its points but the four
/// of its frame, its curves by kind, its notes and its constraints.
fn sketch(driver: &mut Driver) -> Option<SketchOutcome> {
    let open = driver.view().ok().and_then(|view| view.sketch);
    driver
        .harness()
        .read(|read| {
            let doc = read.doc();
            let id = open.or_else(|| doc.sketches().ids().max())?;
            doc.sketch(id).map(counted_sketch)
        })
        .flatten()
}

fn counted_sketch(sketch: &SketchRec) -> SketchOutcome {
    let of = |kind: fn(&EntityKind) -> bool| {
        qymcad_value::count32(sketch.entities.iter().filter(|entity| kind(&entity.kind)).count())
    };
    SketchOutcome {
        points: qymcad_value::count32(sketch.points.iter().filter(|point| !sketch.frame.holds(point.id)).count()),
        lines: of(|kind| matches!(kind, EntityKind::Line(_))),
        arcs: of(|kind| matches!(kind, EntityKind::Arc(_))),
        circles: of(|kind| matches!(kind, EntityKind::Circle { .. })),
        ellipses: of(|kind| matches!(kind, EntityKind::Ellipse { .. })),
        splines: of(|kind| matches!(kind, EntityKind::Spline { .. })),
        notes: qymcad_value::count32(sketch.notes.len()),
        constraints: Some(qymcad_value::count32(sketch.constraints.len())),
        line_length: Some(line_length(sketch)),
    }
}

/// The lengths of the lines of `sketch` summed, mm.
fn line_length(sketch: &SketchRec) -> f64 {
    let at = |id| sketch.point_at(id);
    sketch
        .entities
        .iter()
        .filter_map(|entity| match &entity.kind {
            EntityKind::Line(line) => Some(at(line.start)?.distance(at(line.end)?)),
            EntityKind::Arc(_) | EntityKind::Circle { .. } | EntityKind::Ellipse { .. } | EntityKind::Spline { .. } => {
                None
            }
        })
        .sum()
}
