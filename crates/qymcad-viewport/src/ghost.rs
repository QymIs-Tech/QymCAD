//! THE GHOST OF A ROUNDING REFUSED: the ribbon of the radius asked along each edge the kernel named, drawn over the
//! view in the colour of a refusal while the refusal stands - the person sees where the rounding would run past a face.
//! The one job owned here: the triangles of a ghost ([`qymcad_ops::Ghost`]) as an overlay.

use std::sync::Arc;

use qymcad_math::{ArcSteps, Point3};
use qymcad_mesh::Triangle3;
use qymcad_ops::RibbonSection;
use qymcad_raster::{Cover, OverDepth, Overlay, OverlayRole, Space};

/// How many pieces the arc of a section is laid in: 8 lay a quarter circle within 1 - cos(5.6 deg) = 0.5 % of its
/// radius of its arc, finer than the ribbon is seen at.
const ARC_PIECES: u32 = 8;

/// The points of the arc of `section` from its touch on the first face to its touch on the second, round its centre;
/// none where the two touches stand on one line through the centre (no one arc between them).
fn arc_of(section: &RibbonSection) -> Option<Vec<Point3>> {
    let from = section.first - section.centre;
    let to = section.second - section.centre;
    let axis = from.cross(to).unit()?;
    Some(ArcSteps { centre: section.centre, from, axis, sweep: from.angle_to(to), pieces: ARC_PIECES }.points())
}

/// Two arcs of one count of points, the near and the far.
#[derive(Clone, Copy)]
struct ArcPair<'a> {
    near: &'a [Point3],
    far: &'a [Point3],
}

/// The triangles of the strip between two arcs of one count of points, each laid both ways round: the ribbon is a sheet
/// with no inside, and a fill lays only a triangle facing the eye - laid one way, the ghost of R70 of the top front edge
/// of a block faces away from the home view on its whole length, all 368 triangles dropped, no pixel drawn.
fn strip(arcs: ArcPair<'_>) -> Vec<Triangle3> {
    let ArcPair { near, far } = arcs;
    let mut triangles = Vec::new();
    for k in 1..near.len().min(far.len()) {
        if let Some(&[a, b]) = near.get(k - 1..=k)
            && let Some(&[c, d]) = far.get(k - 1..=k)
        {
            triangles.push(Triangle3 { corners: [a, b, d] });
            triangles.push(Triangle3 { corners: [a, d, c] });
        }
    }
    qymcad_raster::both_ways(&triangles)
}

/// THE OVERLAY OF `ghost`: each ribbon a strip of triangles from section to section, laid in the frame of the part and
/// placed where it stands, over everything in the colour of a refusal; none for a ghost of no section.
#[must_use]
pub(crate) fn ghost_overlay(ghost: &qymcad_ops::Ghost) -> Option<Overlay> {
    let triangles: Vec<Triangle3> = ghost
        .ribbons
        .iter()
        .flat_map(|ribbon| {
            let arcs: Vec<Vec<Point3>> = ribbon.sections.iter().filter_map(arc_of).collect();
            arcs.windows(2)
                .flat_map(|two| if let [near, far] = two { strip(ArcPair { near, far }) } else { Vec::new() })
                .collect::<Vec<_>>()
        })
        .collect();
    (!triangles.is_empty()).then(|| Overlay::Triangles {
        space: Space::Sheet(qymcad_math::Frame3::WORLD.moved(ghost.world)),
        triangles: Arc::from(triangles),
        role: OverlayRole::Refusal,
        cover: Cover::Trial,
        depth: OverDepth::OnTop,
    })
}
