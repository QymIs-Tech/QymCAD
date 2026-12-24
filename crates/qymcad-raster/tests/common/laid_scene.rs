//! The scene the checks of the renderer draw - a document of its root assembly alone, with bodies laid in it - and the
//! camera they look at it by.

use std::sync::Arc;

use qymcad_doc::{ComponentKind, ComponentRec, Document, Grounding, History, IdAlloc, Name, UndoCap, Visibility};
use qymcad_math::{Placement, Point3};
use qymcad_ops::{ContextPath, Specs};
use qymcad_raster::PixelSize;
use qymcad_rebuild::Derived;
use qymcad_scene::{DocCurves, Editing, LaidBody, Scene, SceneCache, SceneInput, ShowRules, scene_of};
use qymcad_view::{Camera, Projection, Scale, SceneExtent, ScreenPoint, ScreenRect, StandardView, orbit_of};

/// The scene of a document holding its root assembly only, with `laid` standing in it.
pub(crate) fn scene_of_laid(laid: &[LaidBody]) -> Arc<Scene> {
    scene_kept(laid, &mut SceneCache::default())
}

/// The scene of [`scene_of_laid`], its blocks taken from `cache` where it holds them, as the window keeps one.
pub(crate) fn scene_kept(laid: &[LaidBody], cache: &mut SceneCache) -> Arc<Scene> {
    let root = ComponentRec {
        id: IdAlloc::past(1, None).fresh(),
        name: Name::Given("Top".to_owned()),
        kind: ComponentKind::Assembly,
        parent: None,
        order: 0,
        placement: Placement::IDENTITY,
        visibility: Visibility::Shown,
        grounding: Grounding::Grounded,
        context_hidden: qymcad_doc::HiddenInContext::default(),
    };
    let history = History::new(Document::new(root).expect("a root assembly"), UndoCap::FACTORY, &Specs);
    let derived = Derived::empty();
    let curves = DocCurves::new(&derived);
    let palette = qymcad_scheme::dark();
    let input = SceneInput {
        doc: history.head(),
        derived: &derived,
        context: &ContextPath::root(),
        editing: Editing::Nothing,
        section: None,
        tool_looks: &[],
        show: ShowRules::default(),
        hand: &[],
        palette: &palette,
        curves: &curves,
        carried: &[],
        laid,
        plate: None,
    };
    scene_of(&input, cache)
}

/// The home view looking at `target`, its viewport of `pixels`.
pub(crate) fn camera(target: Point3, pixels: PixelSize) -> Camera {
    let scale = Scale::px_per_mm(1.0);
    Camera {
        frame: Placement::IDENTITY,
        orbit: orbit_of(StandardView::Home),
        target,
        scale,
        framed_at: scale,
        projection: Projection::Ortho,
        viewport: ScreenRect {
            min: ScreenPoint { x: 0.0, y: 0.0 },
            max: ScreenPoint { x: f64::from(pixels.width), y: f64::from(pixels.height) },
        },
        scene: SceneExtent::Unmeasured,
    }
}
