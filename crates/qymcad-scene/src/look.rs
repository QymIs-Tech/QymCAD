//! How a shown item looks: its colour, whether it is painted as selected, which pass draws it, and the colours a file
//! gave single faces or triangles of it. The one job owned here is "the look of an item from the palette, the
//! document's colours and the looks asked for", so the CPU raster and the graphics card take one answer.
//!
//! The look travels apart from the geometry. Reported behaviour: with the highlight baked into every vertex, the
//! pointer over a part or a step into a subassembly sent the whole scene (739 MB on an engine of 23 million vertices)
//! to the card again, and the window froze.

use std::collections::BTreeMap;
use std::sync::Arc;

use qymcad_doc::{AnyId, ComponentRec, Id, ItemRef, NameId, TriangleColours};
use qymcad_math::Rgb;
use qymcad_mesh::Built;
use qymcad_scheme::{Palette, Role, brighten};

use crate::{ItemLook, LookAsk, Standing};

/// How an item looks.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Look {
    /// Its colour, lifted by the scheme before shading.
    pub tint: Rgb,
    /// Painted plain or as selected.
    pub paint: Paint,
    /// Which pass draws it.
    pub pass: Pass,
}

/// Whether an item is painted as selected.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Paint {
    /// Its own colour.
    Plain,
    /// As selected, or as under the pointer.
    Hot,
}

/// Which pass draws an item.
///
/// Apart from [`Paint`] on purpose: a selected neighbour is both painted as selected and drawn see-through. Written
/// as one state of three, that case collapsed into "selected" and the ghost of a neighbour jumped into the solid pass
/// the moment it was picked.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Pass {
    /// Solid: written to depth, drawn first.
    Solid,
    /// See-through: drawn after the solid pass, blended, no depth written.
    Ghost,
}

/// How a row of the look table is filled.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Fill {
    /// Lit by the lights of the view: the surface of a body.
    Shaded,
    /// One flat colour, not lit: the cap of a section, which is a cut and not a surface.
    Flat,
}

/// One row of the look table the graphics card and the raster read: what a body, a colour of its faces or the caps
/// look like right now.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct LookRow {
    /// The colour, lifted by the scheme.
    pub tint: Rgb,
    /// Plain or selected.
    pub paint: Paint,
    /// The pass.
    pub pass: Pass,
    /// Lit or flat.
    pub fill: Fill,
}

/// The colours a file gave single faces or triangles of a body: the distinct colours, and for every triangle the slot
/// of its colour, 0 being the body's own colour and slot `k` the colour `k - 1` of the list.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash)]
pub struct FaceColours {
    colours: Vec<Rgb>,
    slots: Arc<[u8]>,
}

impl FaceColours {
    /// The distinct colours, the body's own not among them.
    #[must_use]
    pub fn colours(&self) -> &[Rgb] {
        &self.colours
    }

    /// The slot of every triangle, in the order of the mesh; empty when no face has a colour of its own, which is
    /// nearly every body.
    #[must_use]
    pub fn slots(&self) -> &[u8] {
        &self.slots
    }

    /// The slots shared: a table taken from the memory of the scene is the same table, told apart by its address
    /// without reading it.
    #[must_use]
    pub(crate) fn shared_slots(&self) -> &Arc<[u8]> {
        &self.slots
    }

    /// The slot of triangle `index`: 0 for the body's own colour.
    #[must_use]
    pub fn slot(&self, index: usize) -> u8 {
        self.slots.get(index).copied().unwrap_or(0)
    }

    /// How many rows of the look table the body takes: its own and one per colour.
    #[must_use]
    pub fn rows(&self) -> u32 {
        qymcad_value::count32(self.colours.len()).saturating_add(1)
    }
}

/// The colours a file gave a body's faces or triangles.
#[derive(Clone, Copy)]
pub(crate) struct FileColours<'a> {
    /// The colours of named faces, as the rebuild carried them onto the body.
    pub(crate) faces: &'a BTreeMap<NameId, Rgb>,
    /// The colours of the triangles of a mesh.
    pub(crate) triangles: Option<&'a TriangleColours>,
}

/// The colours of the faces of a part's body, from what a file gave (a triangle palette when it covers the mesh, the
/// colours of named faces otherwise), lifted by the scheme as the body's own colour is.
pub(crate) fn face_colours(built: &Built<NameId>, given: &FileColours<'_>, palette: &Palette) -> FaceColours {
    qymcad_math::work::did(qymcad_math::work::WorkKind::FaceColoursLaid, 1);
    let raw = file_colours(built, given);
    FaceColours { colours: raw.colours.iter().map(|c| lifted(*c, palette)).collect(), slots: raw.slots }
}

/// The colours of the faces as the file gave them.
fn file_colours(built: &Built<NameId>, given: &FileColours<'_>) -> FaceColours {
    let FileColours { faces, triangles } = *given;
    let count = built.mesh().triangles().len();
    if let Some(colours) = triangles
        && colours.places().len() == count
    {
        return FaceColours {
            colours: colours.palette().to_vec(),
            slots: colours.places().iter().map(|p| p.saturating_add(1)).collect::<Vec<u8>>().into(),
        };
    }
    if faces.is_empty() {
        return FaceColours::default();
    }
    let mut colours: Vec<Rgb> = Vec::new();
    let mut slots = vec![0_u8; count];
    for face in built.faces() {
        let Some(colour) = faces.get(&face.name).copied() else { continue };
        let at = match colours.iter().position(|c| *c == colour) {
            Some(at) => at,
            None if colours.len() < qymcad_doc::MAX_PALETTE => {
                colours.push(colour);
                colours.len() - 1
            }
            // Past the palette a face takes the body's own colour.
            None => continue,
        };
        let slot = u8::try_from(at.saturating_add(1)).unwrap_or(0);
        for triangle in face.face.triangles() {
            if let Some(place) = usize::try_from(triangle.get()).ok().and_then(|t| slots.get_mut(t)) {
                *place = slot;
            }
        }
    }
    if colours.is_empty() {
        slots.clear();
    }
    FaceColours { colours, slots: slots.into() }
}

/// A colour lifted by the scheme before shading.
pub(crate) fn lifted(colour: Rgb, palette: &Palette) -> Rgb {
    brighten(colour, palette.shading().body_lift)
}

/// What the looks asked for an item cover it with: `covers` says whether a looked-at item names it (a body, its
/// node, a component it stands in).
pub(crate) struct Asked {
    /// Painted as selected.
    pub(crate) paint: Paint,
    /// Asked to be drawn as a ghost.
    pub(crate) pass: Pass,
    /// Its own colour, or the colour of a clash.
    pub(crate) tint: Tint,
}

/// Which colour a body is painted in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Tint {
    /// Its own (its part's, a file's, the palette's).
    Own,
    /// The colour of a body that goes into another ([`Role::BodyClash`]), its faces' own colours left out.
    Clash,
}

/// The looks asked of whatever `covers` accepts.
pub(crate) fn asked(looks: &[ItemLook], covers: &dyn Fn(ItemRef) -> bool) -> Asked {
    let mut out = Asked { paint: Paint::Plain, pass: Pass::Solid, tint: Tint::Own };
    for look in looks.iter().filter(|l| covers(l.item)) {
        match look.ask {
            LookAsk::Hot => out.paint = Paint::Hot,
            LookAsk::Ghost => out.pass = Pass::Ghost,
            LookAsk::Clash => out.tint = Tint::Clash,
            LookAsk::InHand | LookAsk::Beside => {}
        }
    }
    out
}

/// The colour a body is painted in: the colour of a clash when one is asked and the body is drawn solid (a ghost keeps
/// its own colour, so a neighbour seen through stays a neighbour), its own otherwise; `None` for its own.
pub(crate) fn clash_tint(standing: Standing, asked: &Asked, palette: &Palette) -> Option<Rgb> {
    match (asked.tint, look_pass(standing, asked.pass)) {
        (Tint::Clash, Pass::Solid) => Some(lifted(palette.colour(Role::BodyClash), palette)),
        (Tint::Clash, Pass::Ghost) | (Tint::Own, Pass::Solid | Pass::Ghost) => None,
    }
}

/// The look of an item from its colour, how it stands and what was asked.
pub(crate) fn look_of(tint: Rgb, standing: Standing, asked: &Asked) -> Look {
    Look { tint, paint: asked.paint, pass: look_pass(standing, asked.pass) }
}

/// The pass an item is drawn in: a neighbour or an item asked to be a ghost is drawn see-through.
fn look_pass(standing: Standing, pass: Pass) -> Pass {
    match (standing, pass) {
        (Standing::Neighbour, Pass::Solid | Pass::Ghost) | (Standing::Own, Pass::Ghost) => Pass::Ghost,
        (Standing::Own, Pass::Solid) => Pass::Solid,
    }
}

/// A body of the scene, as a look asked of an item is matched against it.
#[derive(Clone, Copy)]
pub(crate) struct BodyOf<'a> {
    /// The item it is shown as.
    pub(crate) item: ItemRef,
    /// The body of the CAD; `None` for what a workbench lays.
    pub(crate) body: Option<qymcad_doc::BodyRef>,
    /// The components it stands in, nearest first.
    pub(crate) above: &'a [Id<ComponentRec>],
}

/// Whether a looked-at item names the body `of`: the item itself, the body, its node, or a component it stands in, so
/// a component lights its whole subtree.
pub(crate) fn covers_body(asked: ItemRef, of: BodyOf<'_>) -> bool {
    asked == of.item
        || of.body.is_some_and(|body| asked == ItemRef::Body(body) || asked == ItemRef::Record(AnyId::Node(body.node)))
        || matches!(asked, ItemRef::Record(AnyId::Component(c)) if of.above.contains(&c))
}
