//! THE PICTURES OF THE BODIES OF THE CAD beside the rows that name them: each drawn off the window's thread from the
//! body as it was last built, whether the view shows it or not, and kept as a texture under what it was drawn from;
//! and the pictures of what a workbench lays, for a document it writes. The one job owned here: a picture of laid
//! bodies drawn off the window's thread - the one a row asks ([`qymcad_ui::BodyPictures`]) and the one a workbench asks
//! ([`qymcad_tool::LaidPictures`]) - by the one door of a framed picture ([`qymcad_raster::framed_picture`]) and the
//! seat of derived values of the session.

use std::any::Any;
use std::collections::BTreeMap;
use std::hash::{Hash, Hasher};
use std::sync::{Arc, Mutex, PoisonError};

use qymcad_doc::{BodyRef, DocState, LaidRef};
use qymcad_kernel_port::Stop;
use qymcad_math::Placement;
use qymcad_ops::{ContextPath, Derive, DeriveAsk, DerivedAnswer, DerivedFacts as _, Keeps};
use qymcad_phrase::{Phrase, Said as _, ShownWords as _};
use qymcad_raster::{CpuRenderer, EdgeLook, FramedPicture, Framing, OverlayList, Picture, PictureRefused, PixelSize};
use qymcad_rebuild::{BodyKey, Derived};
use qymcad_scene::{
    CadBodies, DocCurves, Editing, LaidBody, LaidLook, LaidPlate, SceneCache, SceneInput, SegmentBudget, ShowRules,
    scene_of,
};
use qymcad_scheme::Palette;
use qymcad_threads::ThreadBudget;
use qymcad_tool::{LaidPictureAsk, LaidPictureSeen, LaidPictures};
use qymcad_ui::{BodyPictures, PictureAsk, PictureSide};
use qymcad_view::StandardView;
use qymcad_viewport::BakedLetters;

use crate::program::World;

/// The side of a picture on an item of a list, pixels: twice the points it is shown at, so it stays sharp on a screen
/// of two pixels to a point.
const ROW_SIDE: u32 = 72;
/// The side of a picture in a row of its own, pixels.
const WHOLE_SIDE: u32 = 256;

/// The pictures of the bodies of the document the program holds.
pub(super) struct Pictures<'a> {
    /// The program.
    pub(super) world: &'a World,
}

impl BodyPictures for Pictures<'_> {
    fn body(&self, ctx: &egui::Context, ask: PictureAsk) -> Option<egui::TextureId> {
        let read = self.world.session.read();
        let facts = read.facts();
        let body = read.derived().body(BodyKey::from(ask.body))?;
        let side = match ask.side {
            PictureSide::Row => ROW_SIDE,
            PictureSide::Whole => WHOLE_SIDE,
        };
        let key = key_of(&KeyOf {
            body: ask.body,
            recipe: facts.body_recipe(ask.body)?.get(),
            colour: read.doc().colours().of_part(body.owner, read.doc().components()),
            palette: &self.world.looks.palette,
            side,
        });
        let slot = PictureSlot { body: ask.body, pixels: side };
        let textures = textures_of(ctx, read.replaced());
        let mut textures = textures.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(kept) = textures.of.get(&slot).filter(|kept| kept.key == key) {
            return Some(kept.texture.id());
        }
        let make = || -> Arc<dyn Derive> {
            Arc::new(Draw {
                state: read.state().clone(),
                shapes: vec![LaidBody {
                    item: LaidRef::new("body-picture", 0),
                    built: Arc::clone(&body.built),
                    kinds: body.kinds.clone(),
                    lines: Arc::from(body.lines.as_slice()),
                    vertices: Arc::default(),
                    world: Placement::IDENTITY,
                    look: LaidLook::Part { of: body.owner },
                }],
                plate: None,
                overlays: OverlayList::new(),
                letters: BakedLetters::new(self.world.words.owned()),
                framing: Framing { frame: Placement::IDENTITY, view: StandardView::Home },
                edges: Edges::Off,
                palette: self.world.looks.palette.clone(),
                budget: self.world.pool.budget(),
                size: PixelSize { width: side, height: side },
            })
        };
        let answer = facts.derived(&DeriveAsk { key, make: &make, keeps: Keeps::Once });
        if let DerivedAnswer::Ready(value) = answer
            && let Some(texture) = textured(ctx, &value)
        {
            textures.of.insert(slot, Kept { key, texture });
        }
        // the picture before this one stands until the new one is drawn
        textures.of.get(&slot).map(|kept| kept.texture.id())
    }
}

/// The picture `value` is as a texture of the window.
fn textured(ctx: &egui::Context, value: &Arc<dyn Any + Send + Sync>) -> Option<egui::TextureHandle> {
    let picture = value.downcast_ref::<Picture>()?;
    let pixel = picture.size();
    let sides = [usize::try_from(pixel.width).ok()?, usize::try_from(pixel.height).ok()?];
    let pixels = picture.pixels().iter().map(|p| egui::Color32::from_rgba_premultiplied(p.r, p.g, p.b, p.a));
    let image = egui::ColorImage::new(sides, pixels.collect());
    Some(ctx.load_texture("body-picture", image, egui::TextureOptions::LINEAR))
}

/// The pictures kept as textures, of one document: one to a body and a size, so a body drawn anew lets the one before
/// go, and another document lets them all go.
#[derive(Default)]
struct Textures {
    /// The document ([`qymcad_session::SessionView::replaced`]).
    document: u64,
    of: BTreeMap<PictureSlot, Kept>,
}

/// What a picture is kept under.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
struct PictureSlot {
    body: BodyRef,
    pixels: u32,
}

/// The textures of the document `document`, kept by the toolkit between frames.
fn textures_of(ctx: &egui::Context, document: u64) -> Arc<Mutex<Textures>> {
    let slot = egui::Id::new("body-pictures");
    let held = ctx.data_mut(|data| Arc::clone(data.get_temp_mut_or_default::<Arc<Mutex<Textures>>>(slot)));
    {
        let mut textures = held.lock().unwrap_or_else(PoisonError::into_inner);
        if textures.document != document {
            *textures = Textures { document, of: BTreeMap::new() };
        }
    }
    held
}

/// A picture kept as a texture, and what it was drawn from.
struct Kept {
    key: u128,
    texture: egui::TextureHandle,
}

/// Everything a picture is drawn from.
struct KeyOf<'a> {
    body: BodyRef,
    recipe: u128,
    colour: qymcad_math::Rgb,
    palette: &'a Palette,
    side: u32,
}

/// The key of a picture: equal for equal pictures.
fn key_of(of: &KeyOf<'_>) -> u128 {
    let mut hasher = std::hash::DefaultHasher::new();
    of.body.hash(&mut hasher);
    of.colour.hash(&mut hasher);
    of.palette.fingerprint().hash(&mut hasher);
    of.side.hash(&mut hasher);
    of.recipe ^ u128::from(hasher.finish())
}

/// THE PICTURES OF WHAT A WORKBENCH LAYS, drawn for the program `world` ([`qymcad_tool::LaidPictures`]): the shapes
/// turned into bodies by the one turning the view lays them by ([`crate::laid::turned`]), drawn by the same job as the
/// picture of a body, framed whole with the edges of their faces.
pub(crate) struct LaidPictured<'a> {
    /// The program.
    pub(crate) world: &'a World,
}

impl LaidPictures for LaidPictured<'_> {
    fn picture(&self, ask: &LaidPictureAsk) -> LaidPictureSeen {
        let read = self.world.session.read();
        let facts = read.facts();
        let turned = crate::laid::turned(&facts, &ask.laid);
        if !turned.waiting.is_empty() {
            return LaidPictureSeen::Waiting;
        }
        let make = || -> Arc<dyn Derive> {
            Arc::new(Draw {
                state: read.state().clone(),
                shapes: turned.bodies.clone(),
                plate: ask.laid.stand.map(|stand| stand.plate),
                overlays: ask.overlays.clone(),
                letters: BakedLetters::new(self.world.words.owned()),
                framing: ask.framing,
                edges: Edges::On,
                palette: self.world.looks.palette.clone(),
                budget: self.world.pool.budget(),
                size: ask.size,
            })
        };
        // the palette is a part of what the picture is drawn from: another palette, another picture
        let key = ask.key ^ u128::from(self.world.looks.palette.fingerprint());
        match facts.derived(&DeriveAsk { key, make: &make, keeps: Keeps::Once }) {
            DerivedAnswer::Ready(value) => match value.downcast::<Picture>() {
                Ok(picture) => LaidPictureSeen::Ready(picture),
                Err(_) => LaidPictureSeen::Refused(PictureRefused::NotDrawn { size: ask.size }.phrase()),
            },
            DerivedAnswer::Refused(why) => LaidPictureSeen::Refused(why),
            DerivedAnswer::Waiting => LaidPictureSeen::Waiting,
            DerivedAnswer::Unfinished => {
                // told once: asked again it is drawn anew
                facts.forget_unfinished(key);
                LaidPictureSeen::Refused(PictureRefused::Unfinished.phrase())
            }
        }
    }
}

/// Whether the edges of the faces of a picture are drawn.
#[derive(Clone, Copy)]
enum Edges {
    /// Not: the picture of a body on its row.
    Off,
    /// Every one, as the view draws them.
    On,
}

/// The drawing of one picture, off the window's thread: the bodies, on their plate, the marks over them and the letters
/// of their captions.
struct Draw {
    state: DocState,
    shapes: Vec<LaidBody>,
    plate: Option<LaidPlate>,
    overlays: OverlayList,
    letters: BakedLetters,
    framing: Framing,
    edges: Edges,
    palette: Palette,
    budget: ThreadBudget,
    size: PixelSize,
}

impl Derive for Draw {
    fn derive(&self, _stop: &dyn Stop) -> Result<Arc<dyn Any + Send + Sync>, Phrase> {
        let nothing = Derived::empty();
        let curves = DocCurves::new(&nothing);
        let context = ContextPath::root();
        let scene = scene_of(
            &SceneInput {
                doc: &self.state,
                derived: &nothing,
                context: &context,
                editing: Editing::Nothing,
                section: None,
                tool_looks: &[],
                show: ShowRules { cad: CadBodies::Aside, ..ShowRules::default() },
                hand: &[],
                palette: &self.palette,
                curves: &curves,
                carried: &[],
                laid: &self.shapes,
                plate: self.plate,
            },
            &mut SceneCache::on(self.budget.clone()),
        );
        let edges = match self.edges {
            Edges::Off => EdgeLook::Off,
            Edges::On => EdgeLook::On { picked: &[], budget: SegmentBudget::FRAME },
        };
        let mut renderer = CpuRenderer::new(self.budget.clone());
        let asked = FramedPicture {
            scene: &scene,
            palette: &self.palette,
            overlays: &self.overlays,
            letters: &self.letters,
            framing: self.framing,
            edges,
            size: self.size,
        };
        let picture = qymcad_raster::framed_picture(&mut renderer, &asked);
        let picture: Arc<dyn Any + Send + Sync> = Arc::new(picture.map_err(|refused| refused.phrase())?);
        Ok(picture)
    }
}
