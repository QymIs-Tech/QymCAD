//! THE SHEET OF THE OPEN SKETCH LAID FOR ITS PICK in the flat view, kept from the frame that laid it while the scene,
//! the sketch and the edges offered stand. The one job owned here: the sheet the pick and the snap of the view read.

use std::sync::Arc;

use qymcad_doc::{Id, SketchRec};
use qymcad_scene::Scene;
use qymcad_view::View;
use qymcad_viewport::sheet_sketch;

/// THE SHEET OF THE OPEN SKETCH KEPT FOR ITS PICK from the frame that laid it: laid again only for another scene (one is
/// made for every revision of the document and of the view), another sketch, or another offer of the edges of the
/// bodies. Laid every frame, the pick of a grid of 2 400 lines copies every curve and checks every contour again on
/// each frame of the pointer at rest.
#[derive(Default)]
pub(super) struct KeptSheet {
    kept: Option<SheetKept>,
}

/// One sheet laid and what it was laid from.
struct SheetKept {
    scene: Arc<Scene>,
    sketch: Id<SketchRec>,
    edges: qymcad_viewport::BodyEdges,
    laid: Arc<qymcad_pick::SheetSketch>,
}

/// The sheet of the open sketch laid for its pick in one frame: what it shows and how it is laid on the screen.
pub(super) struct LaidSheet {
    pub(super) sketch: Arc<qymcad_pick::SheetSketch>,
    pub(super) sheet: qymcad_view::Sheet,
}

/// THE SHEET OF THE OPEN SKETCH laid for its pick in the flat view: picked and snapped by its own picker, as the
/// released sheet was; taken from `kept` while the scene, the sketch and the edges offered stand. None in the 3D view.
pub(super) fn laid_sheet(
    world: &crate::program::World,
    shown: &View,
    scene: &Arc<Scene>,
    edges: qymcad_viewport::BodyEdges,
    kept: &mut KeptSheet,
) -> Option<LaidSheet> {
    let View::Flat(sheet) = shown else { return None };
    let id = world.sketch()?;
    if let Some(last) =
        kept.kept.as_ref().filter(|k| Arc::ptr_eq(&k.scene, scene) && k.sketch == id && k.edges == edges)
    {
        return Some(LaidSheet { sketch: Arc::clone(&last.laid), sheet: *sheet });
    }
    let read = world.session.read();
    let laid = Arc::new(sheet_sketch(scene.sketch(id)?, read.doc().sketch(id)?, scene.items(), edges));
    kept.kept = Some(SheetKept { scene: Arc::clone(scene), sketch: id, edges, laid: Arc::clone(&laid) });
    Some(LaidSheet { sketch: laid, sheet: *sheet })
}
