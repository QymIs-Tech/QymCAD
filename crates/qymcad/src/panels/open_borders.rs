//! THE OPEN BORDERS OF A BODY OF A MESH THAT DID NOT CLOSE, drawn over it as the released view drew them
//! (`draw_open_borders`): a mesh brought in and made a body that came out a sheet shows where it stays open, each
//! border a line of the colour of what is removed, 3 points wide. The borders are found by the preparation of the mesh
//! ([`qymcad_meshfit::prepare_report`]) once per scene, not every frame.

use qymcad_raster::{Dash, OverDepth, Overlay, OverlayRole, Space, Stroke};
use qymcad_scene::{Scene, SceneKey};

/// The width of a border, logical points: the released 3.
const BORDER_WIDTH: f64 = 3.0;

/// The borders found for the last scene asked.
#[derive(Default)]
pub(crate) struct OpenBorders {
    /// The scene they were found for.
    key: Option<SceneKey>,
    /// The lines.
    laid: Vec<Overlay>,
}

impl OpenBorders {
    /// The borders of the bodies of `scene` whose nodes did not close in `derived`, found again only for a scene not
    /// seen last.
    pub(crate) fn of(&mut self, scene: &Scene, derived: &qymcad_rebuild::Derived) -> &[Overlay] {
        if self.key != Some(scene.key()) {
            let open = qymcad_tree::Facts::of(derived).open;
            self.key = Some(scene.key());
            self.laid = scene
                .items()
                .iter()
                .filter(|item| item.body().is_some_and(|body| open.contains(&body.node)))
                .flat_map(|item| {
                    let report = qymcad_meshfit::prepare_report(item.built().mesh());
                    report.holes.into_iter().map(move |hole| {
                        let mut points = hole.points;
                        points.extend(points.first().copied());
                        Overlay::Lines {
                            space: Space::Item(item.item()),
                            points: points.into(),
                            role: OverlayRole::Remove,
                            stroke: Stroke { width: BORDER_WIDTH, dash: Dash::Solid, depth: OverDepth::OnTop },
                        }
                    })
                })
                .collect();
        }
        &self.laid
    }
}
