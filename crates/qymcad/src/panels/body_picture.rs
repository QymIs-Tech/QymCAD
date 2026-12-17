//! THE PICTURES OF THE BODIES OF THE CAD beside the rows that name them: each drawn off the window's thread from the
//! body as it was last built, whether the view shows it or not, and kept as a texture under what it was drawn from. The
//! one job owned here: the picture a row asks ([`qymcad_ui::BodyPictures`]), by the one door of a thumbnail
//! ([`qymcad_raster::thumbnail`]) and the seat of derived values of the session.

use std::any::Any;
use std::collections::BTreeMap;
use std::hash::{Hash, Hasher};
use std::sync::{Arc, Mutex, PoisonError};

use qymcad_doc::{BodyRef, DocState, LaidRef};
use qymcad_math::Placement;
use qymcad_ops::{ContextPath, Derive, DeriveAsk, DerivedAnswer, DerivedFacts as _, Keeps};
use qymcad_phrase::{Phrase, Said as _};
use qymcad_raster::{CpuRenderer, Picture, PixelSize};
use qymcad_rebuild::{BodyKey, Derived};
use qymcad_scene::{CadBodies, DocCurves, Editing, LaidBody, LaidLook, SceneCache, SceneInput, ShowRules, scene_of};
use qymcad_scheme::Palette;
use qymcad_threads::ThreadBudget;
use qymcad_ui::{BodyPictures, PictureAsk, PictureSide};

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
                shape: LaidBody {
                    item: LaidRef::new("body-picture", 0),
                    built: Arc::clone(&body.built),
                    kinds: body.kinds.clone(),
                    lines: Arc::from(body.lines.as_slice()),
                    world: Placement::IDENTITY,
                    look: LaidLook::Part { of: body.owner },
                },
                palette: self.world.looks.palette.clone(),
                budget: self.world.pool.budget(),
                side,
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

/// The drawing of one picture, off the window's thread: the body alone, in its own frame and the colour of its part.
struct Draw {
    state: DocState,
    shape: LaidBody,
    palette: Palette,
    budget: ThreadBudget,
    side: u32,
}

impl Derive for Draw {
    fn derive(&self) -> Result<Arc<dyn Any + Send + Sync>, Phrase> {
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
                laid: std::slice::from_ref(&self.shape),
                plate: None,
            },
            &mut SceneCache::default(),
        );
        let size = PixelSize { width: self.side, height: self.side };
        let mut renderer = CpuRenderer::new(self.budget.clone());
        let picture = qymcad_raster::thumbnail(&mut renderer, &scene, &self.palette, size);
        let picture: Arc<dyn Any + Send + Sync> = Arc::new(picture.map_err(|refused| refused.phrase())?);
        Ok(picture)
    }
}
