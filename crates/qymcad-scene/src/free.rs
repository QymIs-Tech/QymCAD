//! The free contours shown in the 3D view: each on the XY plane of the world, by its exact curves, in the look of a
//! sketch line. The one job owned here is "a free contour as the view shows it", so the drawing reads the same curves
//! the document keeps and a contour whose curves no longer join is not drawn.

use qymcad_curve2::Curve;
use qymcad_doc::{AnyId, FreeContourRec, Id, ItemRef};
use qymcad_scheme::Role;

use crate::look::{asked, look_of};
use crate::shown::Rules;
use crate::{Look, Shown};

/// One free contour shown.
#[derive(Clone, Debug, PartialEq)]
pub struct SceneFreeContour {
    /// The contour.
    pub id: Id<FreeContourRec>,
    /// Its curves in running order, on the XY plane of the world.
    pub curves: Vec<Curve>,
    /// How it looks.
    pub look: Look,
}

/// The free contours shown: every one the rule shows whose curves make a contour.
pub(crate) fn free_contours_of(rules: &Rules<'_>) -> Vec<SceneFreeContour> {
    let input = rules.input;
    rules
        .view
        .free_contours()
        .iter()
        .filter(|free| free.contour().is_ok())
        .filter_map(|free| {
            let item = ItemRef::Record(AnyId::FreeContour(free.id));
            let Shown::Yes(standing) = rules.item(item) else { return None };
            let wanted = asked(input.tool_looks, &|asked| asked == item);
            let look = look_of(input.palette.colour(Role::SketchEdge3d), standing, &wanted);
            Some(SceneFreeContour { id: free.id, curves: free.edges.clone(), look })
        })
        .collect()
}
