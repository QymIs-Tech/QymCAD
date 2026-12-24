//! THE OPEN BORDERS OF A BODY OF A MESH THAT DID NOT CLOSE, drawn over it as the released view drew them
//! (`draw_open_borders`): a mesh brought in and made a body that came out a sheet shows where it stays open, each
//! border a line of the colour of what is removed, 3 points wide. The borders are found by the preparation of the mesh
//! ([`qymcad_meshfit::prepare_report`]), by a job once per build of the body, and laid once per scene.

use std::any::Any;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::sync::Arc;

use qymcad_doc::BodyRef;
use qymcad_kernel_port::Stop;
use qymcad_math::{Fnv128, Point3};
use qymcad_ops::{Derive, DeriveAsk, DerivedAnswer, DerivedFacts, Keeps};
use qymcad_phrase::{Phrase, Said};
use qymcad_raster::{Dash, OverDepth, Overlay, OverlayRole, Space, Stroke};
use qymcad_rebuild::{BodyDerived, BodyKey};
use qymcad_scene::{Scene, SceneItem, SceneKey};
use qymcad_session::SessionView;

/// The width of a border, logical points: the released 3.
const BORDER_WIDTH: f64 = 3.0;

/// The name the borders of a body are kept under, till the document closes.
const BORDERS: &str = "open-borders";

/// The borders found for the last scene asked.
#[derive(Default)]
pub(crate) struct OpenBorders {
    /// The scene they were laid for; `None` while a job still finds those of a body.
    key: Option<SceneKey>,
    /// The lines.
    laid: Vec<Overlay>,
}

/// The borders of one body, each a closed ring of points in the frame of the body.
type Rings = Vec<Arc<[Point3]>>;

/// The body whose borders a job finds.
struct BordersOf {
    body: BodyDerived,
}

impl Derive for BordersOf {
    fn derive(&self, stop: &dyn Stop) -> Result<Arc<dyn Any + Send + Sync>, Phrase> {
        let report =
            qymcad_meshfit::prepare_report(self.body.built.mesh(), stop).map_err(|stopped| stopped.phrase())?;
        let rings: Rings = report
            .holes
            .into_iter()
            .map(|hole| {
                let mut points = hole.points;
                points.extend(points.first().copied());
                points.into()
            })
            .collect();
        Ok(Arc::new(rings))
    }
}

impl OpenBorders {
    /// The borders of the bodies of `scene` whose nodes did not close in what `read` holds, asked again only for a
    /// scene not seen last, or while a job finds some of them.
    pub(crate) fn of(&mut self, scene: &Scene, read: SessionView<'_>) -> &[Overlay] {
        if self.key != Some(scene.key()) {
            let open = qymcad_tree::Facts::of(read.derived()).open;
            let mut waits = false;
            self.laid.clear();
            for item in scene.items() {
                let Some(body) = item.body().filter(|body| open.contains(&body.node)) else { continue };
                match rings_of(read, body) {
                    Found::Rings(rings) => self.laid.extend(rings.iter().map(|ring| border(item, ring))),
                    Found::Waits => waits = true,
                }
            }
            self.key = (!waits).then(|| scene.key());
        }
        &self.laid
    }
}

/// What is known of the borders of a body.
enum Found {
    /// They are these.
    Rings(Arc<Rings>),
    /// A job finds them.
    Waits,
}

/// The borders of `body` as `read` holds it, asked of a job once per build of it: none where they were not found.
fn rings_of(read: SessionView<'_>, body: BodyRef) -> Found {
    let facts = read.facts();
    let (Some(derived), Some(recipe)) = (read.derived().body(BodyKey::from(body)), facts.body_recipe(body)) else {
        return Found::Rings(Arc::default());
    };
    let mut of = DefaultHasher::new();
    body.hash(&mut of);
    recipe.hash(&mut of);
    let mut key = Fnv128::new();
    key.bytes(BORDERS.as_bytes());
    key.bytes(&of.finish().to_le_bytes());
    let make = || -> Arc<dyn Derive> { Arc::new(BordersOf { body: derived.clone() }) };
    match facts.derived(&DeriveAsk { key: key.value(), make: &make, keeps: Keeps::Document }) {
        DerivedAnswer::Waiting => Found::Waits,
        DerivedAnswer::Ready(value) => Found::Rings(value.downcast::<Rings>().unwrap_or_default()),
        DerivedAnswer::Refused(_) | DerivedAnswer::Unfinished => Found::Rings(Arc::default()),
    }
}

/// The line of one border of `item`.
fn border(item: &SceneItem, ring: &Arc<[Point3]>) -> Overlay {
    Overlay::Lines {
        space: Space::Item(item.item()),
        points: Arc::clone(ring),
        role: OverlayRole::Remove,
        stroke: Stroke { width: BORDER_WIDTH, dash: Dash::Solid, depth: OverDepth::OnTop },
    }
}
