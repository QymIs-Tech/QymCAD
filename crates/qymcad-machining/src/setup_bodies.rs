//! The bodies a setup holds as the views and the checks of the Machining read them: the copies of its parts drawn by
//! the seat of drawings, and its clamps laid in its axes. The one job owned here: the parts and the clamps of a setup
//! read once, the same for the simulation, the check of a path and the preview of a tool, and what of them goes into
//! the key of a value derived from them.

use std::any::Any;
use std::sync::Arc;

use qymcad_cam::{
    CamSection, CopyLaid, Fixture, FixtureId, FixtureShape, FixturesAsk, FixturesLaid, PartCopyId, PartMesh, SetupId,
    SetupLaid, SimParts, fixtures_laid,
};
use qymcad_doc::{LaidRef, Section};
use qymcad_kernel_port::{Fineness, Junction, NodeKey, Stop};
use qymcad_math::work::{WorkKind, did};
use qymcad_math::{Fnv128, Length, Placement, Point3, Vec3};
use qymcad_ops::{Derive, DeriveAsk, DerivedFacts, Keeps, ShapeDrawn};
use qymcad_phrase::{Phrase, key};
use qymcad_raster::{Dash, OverDepth, Overlay, OverlayRole, Space, Stroke, VeilLook, mesh_veil};
use qymcad_rebuild::drawn_mesh;
use qymcad_scene::{LaidBody, LaidLook};

use crate::copy_index::{CopyIndex, IndexAsk, index_seen};
use crate::derived::{Seen, seen};
use crate::laid::copy_side;
use crate::named::{FixtureSort, Named, item_of};
use crate::path_view::setup_in;

/// The width of the edges of a part seen through the stock, points: thinner than a path, which is drawn at 1.5.
const PART_LINE: f64 = 1.0;

/// Where the bodies of a setup are read from: the section and its side files, `None` when they are gone.
#[derive(Clone, Copy, Debug)]
pub(crate) struct BodiesOf<'a> {
    /// The section.
    pub(crate) held: &'a CamSection,
    /// The section as the document keeps it, with the copies of the parts.
    pub(crate) sides: Option<&'a Section>,
}

/// A part of a setup as the view draws its copy.
#[derive(Clone)]
pub(crate) struct PartDrawn {
    /// Which.
    part: PartCopyId,
    /// What tells its shape from another.
    digest: u128,
    drawn: Arc<qymcad_kernel_port::Drawn>,
    /// Where it stands in the world.
    placed: Placement,
}

impl PartDrawn {
    /// The same drawing standing `by` further in the world.
    pub(crate) fn moved(&self, by: Vec3) -> PartDrawn {
        let placed = Placement { shift: self.placed.shift + by, ..self.placed };
        PartDrawn { part: self.part, digest: self.digest, drawn: Arc::clone(&self.drawn), placed }
    }
}

/// The parts of a setup as the seat of drawings has them.
pub(crate) enum PartsRead {
    /// Every one drawn.
    Drawn(Vec<PartDrawn>),
    /// One is being drawn.
    Waiting,
    /// One has no shape to be drawn.
    Unread,
}

/// HOW FINELY A PART THAT NO CUT IS LAID OVER IS READ: as the view draws it.
pub(crate) fn viewed(_part: PartCopyId) -> Fineness {
    Fineness::View
}

/// THE COPIES OF `parts` drawn, each as finely as `fineness` says of it. Every one is asked before the answer is given,
/// so those not drawn yet are drawn beside one another.
pub(crate) fn drawn_of(
    of: BodiesOf<'_>,
    facts: &dyn DerivedFacts,
    parts: &[PartCopyId],
    fineness: &dyn Fn(PartCopyId) -> Fineness,
) -> PartsRead {
    let mut drawn = Vec::new();
    let mut waits: usize = 0;
    for entry in of.held.parts().filter(|entry| parts.contains(&entry.id)) {
        let Some(side) = of.sides.and_then(|sides| copy_side(sides, entry)) else { return PartsRead::Unread };
        match facts.drawn_shape(side, fineness(entry.id)) {
            ShapeDrawn::Drawn(shape) => {
                drawn.push(PartDrawn {
                    part: entry.id,
                    digest: side.digest(),
                    drawn: shape,
                    placed: entry.part.placed,
                });
            }
            ShapeDrawn::Waiting => waits += 1,
            ShapeDrawn::Refused(_) | ShapeDrawn::Unfinished => return PartsRead::Unread,
        }
    }
    if waits > 0 { PartsRead::Waiting } else { PartsRead::Drawn(drawn) }
}

impl PartDrawn {
    /// Its mesh as the path of a cut over it reads it, shared: the triangles of a bare mesh are the surface itself,
    /// whatever its round edges are read as.
    pub(crate) fn mesh(&self) -> PartMesh {
        PartMesh { part: self.part, built: Arc::clone(&self.drawn.built), strays: self.drawn.surface_strays() }
    }

    /// The part it is the copy of.
    pub(crate) fn part(&self) -> PartCopyId {
        self.part
    }

    /// What a value derived from the part depends on, put into its key: its shape, how finely it is drawn and where it
    /// stands.
    pub(crate) fn key_in(&self, hash: &mut Fnv128) {
        hash.bytes(&self.digest.to_le_bytes());
        hash.bytes(&self.drawn.strays.mm.to_le_bytes());
        for value in self.placed.rows().values {
            hash.bytes(&value.to_le_bytes());
        }
    }

    /// ITS MESH AND ITS EDGES AS A VEIL `look` of the world, the seams of its round faces left out: what the stock that
    /// is the copy of a body is drawn as.
    pub(crate) fn veil(&self, look: VeilLook) -> Vec<Overlay> {
        did(WorkKind::TriangleSought, self.drawn.built.mesh().triangles().len());
        let lines = self.drawn.lines.iter().filter(|line| line.junction != Junction::Seam);
        let outline: Vec<Vec<Point3>> = lines.map(|line| line.points.clone()).collect();
        mesh_veil(self.drawn.built.mesh(), self.placed, &outline, look)
    }

    /// Its edges as lines of the world, the seams of its round faces left out: they are no corner of it.
    pub(crate) fn outline(&self) -> impl Iterator<Item = Overlay> + '_ {
        let stroke = Stroke { width: PART_LINE, dash: Dash::Solid, depth: OverDepth::OnTop };
        self.drawn.lines.iter().filter(|line| line.junction != Junction::Seam).map(move |line| Overlay::Lines {
            space: Space::World,
            points: line.points.iter().map(|point| self.placed.point(*point)).collect(),
            role: OverlayRole::PartInStock,
            stroke,
        })
    }
}

/// THE TRIANGLES OF THE PARTS `drawn`, carried to the axes `frame` of their setup, with how far the contours taken of
/// them may stand off them: of the farthest part, as one height is held for every part of a setup - a bare mesh by the
/// widest of its circles, so a cut into another edge of it by as little is not told.
pub(crate) fn parts_of(drawn: &[PartDrawn], frame: Placement) -> SimParts {
    let to_setup = frame.inverse();
    let mut parts = SimParts { triangles: Vec::new(), strays: Length::mm(0.0) };
    for PartDrawn { drawn, placed, .. } in drawn {
        let stands = placed.then(to_setup);
        parts.strays = Length::mm(parts.strays.mm.max(drawn.strays.mm));
        parts.triangles.extend(drawn.built.mesh().placed_triangles().map(|triangle| triangle.moved(stands)));
    }
    parts
}

/// THE CLAMPS OF A SETUP as the checks read them: the records, and the copies of the bodies among them drawn.
#[derive(Clone)]
pub(crate) struct FixturesHeld {
    /// The ids of the clamps, in the order of `fixtures`.
    ids: Vec<FixtureId>,
    fixtures: Vec<Fixture>,
    copies: Vec<PartDrawn>,
}

/// Whose clamps are read: those a setup keeps, or those it will keep once the clamp in hand is put.
#[derive(Clone, Copy, Debug)]
pub(crate) enum ClampsOf {
    /// Those the setup keeps.
    Kept(SetupId),
    /// Those of the setup of the clamp in hand, with it.
    InHand(HandClamp),
}

/// The clamp in hand, before Enter: the clamp, and the clamp of the section it changes where it was reopened on one.
#[derive(Clone, Copy, Debug)]
pub(crate) struct HandClamp {
    /// The clamp.
    pub(crate) fixture: Fixture,
    /// The clamp it changes; `None` for a new one.
    pub(crate) replaces: Option<FixtureId>,
}

/// THE CLAMPS `clamps` names; `None` while the copy of a body among them is being drawn. A copy with no shape to read
/// is left out of the copies, and its clamp is counted unread when laid. The clamp in hand stands where the section
/// will keep it: in the place of the one it changes, else after the others - so what is checked before Enter is what
/// is checked after it, under the same key.
pub(crate) fn fixtures_held(of: BodiesOf<'_>, facts: &dyn DerivedFacts, clamps: ClampsOf) -> Option<FixturesHeld> {
    let setup = match clamps {
        ClampsOf::Kept(setup) => setup,
        ClampsOf::InHand(hand) => hand.fixture.setup,
    };
    let mut ids: Vec<FixtureId> = Vec::new();
    let mut fixtures: Vec<Fixture> = Vec::new();
    for entry in of.held.fixtures_of(setup) {
        ids.push(entry.id);
        let changed = match clamps {
            ClampsOf::InHand(hand) if hand.replaces == Some(entry.id) => hand.fixture,
            ClampsOf::InHand(_) | ClampsOf::Kept(_) => *entry.fixture,
        };
        fixtures.push(changed);
    }
    // a new clamp has no id yet: it stands last, past the ids, and the view draws only those of the section
    if let ClampsOf::InHand(hand) = clamps
        && hand.replaces.is_none()
    {
        fixtures.push(hand.fixture);
    }
    let wanted: Vec<PartCopyId> = fixtures
        .iter()
        .filter_map(|fixture| match fixture.shape {
            FixtureShape::Copy(part) => Some(part),
            FixtureShape::Strap(_) | FixtureShape::ViseJaw(_) | FixtureShape::Block(_) | FixtureShape::Bolt(_) => None,
        })
        .collect();
    let mut copies = Vec::new();
    for part in wanted {
        match drawn_of(of, facts, &[part], &viewed) {
            PartsRead::Drawn(drawn) => copies.extend(drawn.iter().map(|copy| as_drawn(of, setup, copy))),
            PartsRead::Waiting => return None,
            PartsRead::Unread => {}
        }
    }
    Some(FixturesHeld { ids, fixtures, copies })
}

impl FixturesHeld {
    /// What a value derived from the clamps depends on, put into its key.
    pub(crate) fn key_in(&self, hash: &mut Fnv128) {
        for fixture in &self.fixtures {
            hash.bytes(&qymcad_doc::record_digest(fixture).to_le_bytes());
        }
        for copy in &self.copies {
            copy.key_in(hash);
        }
    }

    /// THE CLAMPS LAID in the axes of the setup `laid` ([`fixtures_laid`]): a copy stands with the middle of its box
    /// over its place and its bottom on what it stands on, as a simple shape does, or where its body is drawn.
    pub(crate) fn laid(&self, laid: SetupLaid) -> FixturesLaid {
        let copy = |part: PartCopyId| -> Option<CopyLaid> {
            let copy = self.copies.iter().find(|copy| copy.part == part)?;
            let home = copy_home(&CopyIndex::walked(&copy.drawn), copy.placed, laid)?;
            let triangles =
                copy.drawn.built.mesh().placed_triangles().map(|triangle| triangle.moved(home.home)).collect();
            Some(CopyLaid { triangles, drawn: home.drawn })
        };
        fixtures_laid(FixturesAsk { laid, fixtures: &self.fixtures, copy: &copy })
    }
}

impl FixturesHeld {
    /// THE CLAMPS AS BODIES OF THE VIEW where they stand in the world over the setup `laid`: a simple shape as its
    /// mesh,
    /// a copy as its drawing, carried from where the copy lies to the place of its clamp. Each is named by `item` of
    /// its id; a shape no mesh holds is left out.
    pub(crate) fn bodies(&self, laid: SetupLaid, item: &dyn Fn(FixtureId) -> LaidRef) -> Vec<LaidBody> {
        let body = |id: FixtureId, fixture: &Fixture| {
            let drawn = self.drawn(fixture.shape, laid)?;
            Some(LaidBody {
                item: item(id),
                built: Arc::clone(&drawn.drawn.built),
                kinds: drawn.drawn.faces.clone(),
                lines: Arc::clone(&drawn.drawn.lines),
                vertices: Arc::default(),
                world: drawn.home.then(fixture.frame(laid, drawn.at)).then(laid.frame),
                look: LaidLook::Fixture,
            })
        };
        let mut ids = self.ids.iter();
        self.fixtures.iter().filter_map(|fixture| body(*ids.next()?, fixture)).collect()
    }

    /// The clamp of `shape` drawn, with where its drawing stands in the frame of the clamp.
    fn drawn(&self, shape: FixtureShape, laid: SetupLaid) -> Option<FixtureDrawn> {
        match shape {
            FixtureShape::Copy(part) => {
                let copy = self.copies.iter().find(|copy| copy.part == part)?;
                let home = copy_home(&CopyIndex::walked(&copy.drawn), copy.placed, laid)?;
                Some(FixtureDrawn { drawn: Arc::clone(&copy.drawn), home: home.home, at: Some(home.drawn) })
            }
            FixtureShape::Strap(_) | FixtureShape::ViseJaw(_) | FixtureShape::Block(_) | FixtureShape::Bolt(_) => {
                let drawn = drawn_mesh(shape.mesh().ok()??, NodeKey::from_bits(0)).ok()?;
                Some(FixtureDrawn { drawn: Arc::new(drawn), home: Placement::IDENTITY, at: None })
            }
        }
    }
}

/// What tells the clamps laid at rest apart from another value the Machining derives under its digest.
const AT_REST_TAG: &str = "machining-fixtures-at-rest";

/// THE CLAMPS OF THE SETUP `setup` AS BODIES OF THE VIEW AT REST, each named by its record: made once for what they
/// are made of, so a frame that lays them again lays the very same meshes. None while a copy among them, or the
/// meshes, are being made.
pub(crate) fn fixtures_at_rest(of: BodiesOf<'_>, facts: &dyn DerivedFacts, setup: SetupId) -> Vec<LaidBody> {
    let Some(laid) = of.held.setup(setup).and_then(|kept| of.held.measured(kept).ok()) else { return Vec::new() };
    let Some(held) = fixtures_held(of, facts, ClampsOf::Kept(setup)) else { return Vec::new() };
    if held.fixtures.is_empty() {
        return Vec::new();
    }
    let mut hash = Fnv128::new();
    hash.bytes(AT_REST_TAG.as_bytes());
    held.key_in(&mut hash);
    setup_in(&mut hash, laid);
    let key = hash.value();
    let make = || -> Arc<dyn Derive> { Arc::new(AtRest { held: held.clone(), laid }) };
    let ask = DeriveAsk { key, make: &make, keeps: Keeps::Last(AT_REST_TAG) };
    match seen::<Arc<Vec<LaidBody>>>(facts, &ask, key!("cam-sim-unfinished")) {
        Seen::Ready(bodies) => bodies.as_ref().clone(),
        Seen::Waiting | Seen::Refused(_) => Vec::new(),
    }
}

/// The clamps of a setup to be made bodies of the view at rest.
struct AtRest {
    held: FixturesHeld,
    laid: SetupLaid,
}

impl Derive for AtRest {
    fn derive(&self, _stop: &dyn Stop) -> Result<Arc<dyn Any + Send + Sync>, Phrase> {
        let item = |id: FixtureId| item_of(Named { id, sort: FixtureSort::Fixture });
        Ok(Arc::new(Arc::new(self.held.bodies(self.laid, &item))))
    }
}

/// The copy `copy` moved back to where its body stands by the parts of `setup` in the CAD: where a clamp standing as
/// drawn stands; as it lies where the setup has no part.
fn as_drawn(of: BodiesOf<'_>, setup: SetupId, copy: &PartDrawn) -> PartDrawn {
    let by = of.held.setup(setup).and_then(|kept| of.held.copy_stands_by(kept, copy.part).ok());
    copy.moved(by.unwrap_or(Vec3::ZERO))
}

/// A clamp of a setup and how its stock is laid.
#[derive(Clone, Copy)]
pub(crate) struct CopyAt {
    /// The clamp.
    pub(crate) fixture: Fixture,
    /// The stock of its setup.
    pub(crate) laid: SetupLaid,
}

/// WHERE THE COPY OF THE CLAMP OF `at` STANDS AS DRAWN, in the axes of its setup: the middle of the bottom of its box
/// as its body stands by the parts in the CAD ([`Fixture::frame`]); `None` for a simple shape, or a copy being drawn
/// or of no shape.
pub(crate) fn copy_drawn_at(of: BodiesOf<'_>, facts: &dyn DerivedFacts, at: &CopyAt) -> Option<Point3> {
    let FixtureShape::Copy(part) = at.fixture.shape else { return None };
    let PartsRead::Drawn(drawn) = drawn_of(of, facts, &[part], &viewed) else { return None };
    let copy = as_drawn(of, at.fixture.setup, drawn.first()?);
    let index = index_seen(IndexAsk { part, digest: copy.digest, drawn: &copy.drawn }, facts)?;
    copy_home(&index, copy.placed, at.laid).map(|home| home.drawn)
}

/// A clamp drawn: its drawing, where the drawing stands in the frame of its clamp, and where a copy stands as drawn.
struct FixtureDrawn {
    drawn: Arc<qymcad_kernel_port::Drawn>,
    home: Placement,
    at: Option<Point3>,
}

/// Where a copy stands as a clamp in its own frame, and where its frame stands as its body is drawn.
struct CopyHome {
    home: Placement,
    drawn: Point3,
}

/// WHERE A COPY of the triangles `copy`, lying at `placed`, STANDS AS A CLAMP in its own frame: carried from there into
/// the axes of the setup `laid`, the middle of its box over the origin and its bottom at zero - with the middle of the
/// bottom of its box where it is carried, as drawn; `None` for a copy of no triangle.
fn copy_home(copy: &CopyIndex, placed: Placement, laid: SetupLaid) -> Option<CopyHome> {
    let to_setup = placed.then(laid.frame.inverse());
    let span = copy.box_in(to_setup)?;
    let middle = span.centre();
    let home = to_setup.then(Placement::shift(Vec3 { x: -middle.x, y: -middle.y, z: -span.min.z }));
    Some(CopyHome { home, drawn: Point3 { z: span.min.z, ..middle } })
}
