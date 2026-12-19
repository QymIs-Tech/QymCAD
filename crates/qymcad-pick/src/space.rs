//! The hit in the 3D view: [`pick_space`] and [`in_box`] over the scene and the camera, with a bounding volume hierarchy
//! of the triangles and edges of each body built with its scene block, so a click is one ray query. The order is the
//! layouts (handles, glyphs) first, then a corner, an edge, a face, each checked against the depth of the nearest face
//! at the pointer by the camera's perspective-correct ray and its one back-face rule; what is pickable is what the
//! scene shows.
//!
//! The steps, each only for what the tool takes:
//! 1. the drawn layouts, a handle before every other element;
//! 2. the places of a point, the nearest within the reach of a point that is seen: a vertex of a body as the
//!    scene lays it (a corner, or any vertex for a tool that asks for any), a datum point, a point of a sketch shown
//!    (its origin yielding to a drawn point), the middle of a line or a quadrant of a sketch shown;
//! 3. the lines, the nearest within the reach of a curve that is seen: an edge of a body (a straight one also
//!    as an axis), a datum axis along the piece it is drawn as, a curve of a sketch shown, a construction curve
//!    yielding to geometry;
//! 4. the texts of the sketches shown, by the box of their letters, and their closed contours, by a rim within reach -
//!    inside any contour of a sketch, only the rims of those the pointer stands inside ([`crate::rims::rims_taken`]) -
//!    or the smallest one around the pointer, on the sketch's plane where the ray of sight meets it;
//! 5. the face under the pointer, the nearest surface seen from its front, as the face, its body, or the axis of a
//!    round face (a cylinder or a cone, by the kind of surface the scene carries for each face);
//! 6. the rim of a window of a body the pointer stands inside where no face is under it, for a tool that takes one;
//! 7. a datum plane or a base plane of the component worked in under the pointer where no body is, by the square the
//!    scene draws it as.
//!
//! A face hides a point when the ray of sight to the point meets a face seen from its front and drawn solid before it.
//! What a sketch shown draws in the 3D view - its curves, its points, the letters of its texts, the rims of its
//! contours - is drawn over the bodies, so no face hides it from the pick either: what lights is what a click takes.
//! The inside of a contour is not drawn, and a face before it hides it.
//! Reported behaviour: the pick culled back faces by the one forward direction of the camera while the drawing culled
//! them by the ray from the eye, so in perspective a face near the edge of the frame was drawn and fell through to the
//! one behind it; the depth of a face was read with screen weights, which disagree with the world point in
//! perspective. Every depth here is the distance along the camera's own ray, which starts at the near plane in
//! perspective ([`Camera::near`]), and the back-face rule is the one the drawing culls by,
//! [`Camera::facing_triangle`].

mod boxes;
mod lines;
mod openings;
mod places;
mod probe;
mod regions;
mod surfaces;

use qymcad_doc::{Id, SketchRec};
use qymcad_scene::Scene;
use qymcad_view::{Camera, ScreenPoint};

pub use self::boxes::in_box;

use qymcad_scene::Standing;

use crate::layout::{LayoutAsk, Roles, layout_hit};
use crate::{Hit, HitLayout, PickScope, PointerAt, ReachTable, WantKind, Wants};

/// The 3D view as it stands in one frame: what is shown, how the camera sees it and the layouts drawn over it.
#[derive(Clone, Copy)]
pub struct SpaceScene<'a> {
    /// What is shown: the one scene the drawing draws.
    pub scene: &'a Scene,
    /// The camera the view is seen by.
    pub camera: &'a Camera,
    /// The layouts drawn over the view: the handles of the tool in hand, the badges of joints, the rings of a gizmo,
    /// the badges and the dimensions of the sketch open.
    pub layouts: &'a [&'a dyn HitLayout],
    /// The sketch open for editing, whose layouts' elements (a badge, a dimension) give hits naming it; with none open,
    /// such an element gives no hit.
    pub sketch: Option<Id<SketchRec>>,
    /// How a face is taken: the nearest seen from its front, or through the near faces.
    pub faces: FacesSeen,
}

/// HOW A TOOL WAITING FOR A FACE TAKES ONE: the nearest face seen from its front, or - with the bodies drawn see-through
/// - the face behind the near ones, the back wall seen from inside, as the setting of the Part asks.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum FacesSeen {
    /// The nearest face seen from its front.
    #[default]
    Front,
    /// The nearest face seen from its back, through the faces before it; the front one where none is.
    Through,
}

/// THE HANDLE ONLY CLICKED UNDER `at` in the 3D view (the end a share counts from, the first leg of a bevel), the
/// nearest of them within reach: what a click takes before what lies under it, whatever handle that drags stands as
/// near (an arrow of the radius at the same vertex). `None` where none stands within reach.
#[must_use]
pub fn pick_clicked_handle(scene: &SpaceScene<'_>, at: ScreenPoint, reach: &ReachTable) -> Option<Hit> {
    let wants = Wants { kinds: vec![WantKind::Handle], scope: PickScope::AnyVisible };
    let ask = LayoutAsk { at, wants: &wants, reach, sketch: scene.sketch, roles: Roles::ClickedOnly };
    layout_hit(scene.layouts, &ask)
}

/// THE HIT the pointer takes in the 3D view, for the tool's wish; `None` where nothing it takes is within reach.
#[must_use]
pub fn pick_space(scene: &SpaceScene<'_>, at: PointerAt, wants: &Wants, reach: &ReachTable) -> Option<Hit> {
    let ask = LayoutAsk { at: at.screen, wants, reach, sketch: scene.sketch, roles: Roles::Every };
    if let Some(hit) = layout_hit(scene.layouts, &ask) {
        return Some(hit);
    }
    let probe = probe::Probe::new(scene, at.screen, wants, reach);
    places::place(&probe)
        .or_else(|| lines::line(&probe))
        .or_else(|| regions::text(&probe))
        .or_else(|| regions::contour(&probe))
        .or_else(|| surfaces::surface(&probe))
        .or_else(|| openings::opening(&probe))
        .or_else(|| surfaces::plane(&probe))
}

/// THE POINT OF THE FIRST SURFACE DRAWN SOLID under the screen point `at`, seen from its front, of whatever item -
/// the table under the stock as well, which no wish takes as a thing; `None` over empty space.
#[must_use]
pub fn surface_under(scene: &SpaceScene<'_>, at: ScreenPoint) -> Option<qymcad_math::Point3> {
    let wants = Wants { kinds: Vec::new(), scope: PickScope::AnyVisible };
    let reach = ReachTable { precision: qymcad_settings::PickPrecision::Normal };
    let probe = probe::Probe::new(scene, at, &wants, &reach);
    probe.surface_at(at, probe::Surfaces::Hiding).map(|hit| hit.at)
}

/// EVERY FACE UNDER THE POINTER at `at`, nearest first, each once, of what `wants` looks at: the faces "Select other"
/// steps through, the one stepped to lit and taken by the click as the hit under the pointer would be. None when
/// `wants` takes no face: what the pointer may not take, "Select other" does not offer either (the faces of a body
/// behind an open sketch).
#[must_use]
pub fn faces_under(scene: &SpaceScene<'_>, at: PointerAt, wants: &Wants, reach: &ReachTable) -> Vec<Hit> {
    if !wants.takes(WantKind::Face) {
        return Vec::new();
    }
    let probe = probe::Probe::new(scene, at.screen, wants, reach);
    probe
        .faces_along()
        .into_iter()
        .filter_map(|hit| {
            let face = qymcad_select::SubRef::on(hit.of?, qymcad_doc::TopoKind::Face, hit.face?);
            Some(Hit::Face { item: hit.item, face, at: hit.at })
        })
        .collect()
}

/// WHAT A CLICK REFUSED STOOD ON: the thing of a component beside the one worked in that the pointer at `at` would take
/// by the kinds of `wants` if the wish looked at anything shown. `None` for a wish that looks at anything shown already,
/// and where no such thing lies under the pointer. A click that took nothing reads it to name what it missed: an edge
/// of a part beside clicked with the fillet in hand is refused as an edge of another part, as the released command
/// refused it ("The edge belongs to another part", `apply_edge_cmd`), not as a click on nothing.
#[must_use]
pub fn beyond_context(scene: &SpaceScene<'_>, at: PointerAt, wants: &Wants, reach: &ReachTable) -> Option<Hit> {
    if wants.scope != PickScope::InContext {
        return None;
    }
    let anywhere = Wants { kinds: wants.kinds.clone(), scope: PickScope::AnyVisible };
    let bare = SpaceScene { layouts: &[], ..*scene };
    let hit = pick_space(&bare, at, &anywhere, reach)?;
    let item = match hit {
        Hit::Face { item, .. } | Hit::Edge { item, .. } | Hit::Corner { item, .. } | Hit::Body { item } => item,
        Hit::Plane { .. }
        | Hit::Axis { .. }
        | Hit::DatumPoint { .. }
        | Hit::Sketch { .. }
        | Hit::Contour { .. }
        | Hit::Glyph { .. }
        | Hit::Handle { .. }
        | Hit::Row { .. }
        | Hit::Place { .. } => return None,
    };
    let beside =
        scene.scene.items().iter().any(|shown| shown.item() == item && shown.standing() == Standing::Neighbour);
    beside.then_some(hit)
}
