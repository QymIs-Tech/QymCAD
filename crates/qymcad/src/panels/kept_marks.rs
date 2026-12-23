//! THE MARKS OF THE SCENE KEPT from the frame that laid them. The one job owned here: the datums and the sketches as
//! overlays, laid again only when what they are laid from changes.

use std::sync::Arc;

use qymcad_doc::{Id, SketchRec};
use qymcad_raster::OverlayList;
use qymcad_scene::Scene;
use qymcad_tool::OpenFreedom;
use qymcad_view::View;
use qymcad_viewport::{MarksView, scene_overlays};

/// THE MARKS OF THE SCENE LAID LAST: laid every frame, the sheet of a drawing of 3236 curves lays each of them and
/// 4593 points for a window at rest.
#[derive(Default)]
pub(super) struct KeptMarks {
    kept: Option<MarksKept>,
}

/// The marks and what they were laid from.
struct MarksKept {
    scene: Arc<Scene>,
    view: MarksView,
    sag: qymcad_math::Length,
    open: Option<Id<SketchRec>>,
    freedom: Option<OpenFreedom>,
    laid: OverlayList,
}

impl KeptMarks {
    /// The marks of `scene` in the view `shown`, the sketch `open` drawn by its `freedom`.
    pub(super) fn of(
        &mut self,
        scene: &Arc<Scene>,
        shown: &View,
        open: Option<Id<SketchRec>>,
        freedom: Option<OpenFreedom>,
    ) -> &OverlayList {
        let ask = crate::scene::marks_of(shown, open, freedom.as_ref());
        let view = ask.view;
        let sag = ask.sag;
        let last = self.kept.take().filter(|kept| {
            Arc::ptr_eq(&kept.scene, scene)
                && kept.view == view
                && kept.sag == sag
                && kept.open == open
                && kept.freedom == freedom
        });
        let laid = last.map_or_else(|| scene_overlays(scene, ask), |kept| kept.laid);
        let kept = MarksKept { scene: Arc::clone(scene), view, sag, open, freedom, laid };
        &self.kept.insert(kept).laid
    }
}
