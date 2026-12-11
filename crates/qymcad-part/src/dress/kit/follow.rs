//! The fillet a contract of a dressing tool lays downstream of the node, and what it makes of the body the node
//! leaves. The one job owned here: the dependency case shared by every dressing contract.

use std::f64::consts::PI;

use qymcad_doc::FeatureCode;
use qymcad_math::Point3;
use qymcad_tool::{Aim, FieldKey, Outcome, Within};

use super::{BLOCK, PartFault};

/// The bottom right edge of the block, where the fillet downstream of a dressing is laid: no dressing of the contracts
/// touches it, and the view of the fixtures shows it - they look from +X, -Y, +Z, so the top, the front and the right
/// side are seen. The bottom back edge stands behind the top face there: its click takes the top face
/// (`edge_or_corner_under` drops an edge a face hides), and the fillet rounds the four edges of the top.
const RIGHT_BOTTOM: Point3 = Point3 { x: 40.0, y: 15.0, z: 0.0 };

/// The fillet a contract lays downstream of a dressing: the fillet tool on the bottom right edge of the block
/// ([`RIGHT_BOTTOM`]), its radius typed as [`FOLLOW_RADIUS`].
///
/// # Errors
///
/// A code of the Part's own data that is no code.
pub(in super::super) fn fillet_after() -> Result<crate::common::Downstream, PartFault> {
    let how = qymcad_tool::Downstream {
        tool: crate::common::tool_id(&crate::common::bench()?, super::super::FILLET)?,
        picks: vec![Aim::Edge(RIGHT_BOTTOM)],
        values: vec![qymcad_tool::TypedNumber {
            field: FieldKey::new(super::super::edges::RADIUS)?,
            value: FOLLOW_RADIUS,
        }],
    };
    Ok(crate::common::Downstream { follows: FeatureCode::Fillet, how })
}

/// The radius of the fillet laid downstream of a dressing in its contract: a fillet's fresh take.
const FOLLOW_RADIUS: f64 = 2.0;

/// What the fillet downstream of a dressing makes of the body the dressing leaves: the fillet of [`FOLLOW_RADIUS`] on
/// the bottom right edge of the block ([`RIGHT_BOTTOM`]), which no dressing of the contracts touches - they work the
/// top, the front and the middle - is laid after the node, the node is then reopened and changed to the first of its
/// reopened cases (or left as it is when it has none), and the fillet follows it. A straight edge of the block's depth
/// rounded to r takes the quarter of the square of r less the quarter disc along it, depth x r^2 x (1 - pi/4) =
/// 25.75 mm^3 for r = 2 on 30, and gives one face and three edges more (the edge becomes a face, two lines and two
/// arcs). Several bodies: the rounding is taken off the largest, the block that holds the edge. A sheet keeps its area;
/// anything else is as it was.
pub(in super::super) fn followed(changed: &Outcome) -> Outcome {
    let taken = BLOCK.depth * FOLLOW_RADIUS * FOLLOW_RADIUS * (1.0 - PI / 4.0);
    match changed {
        Outcome::Body(body) => Outcome::Body(qymcad_tool::BodyOutcome {
            volume: body.volume - taken,
            faces: body.faces.map(|faces| faces + 1),
            edges: body.edges.map(|edges| edges + 3),
            bounds: body.bounds,
        }),
        Outcome::Bodies(bodies) => Outcome::Bodies(qymcad_tool::BodiesOutcome {
            count: bodies.count,
            volume: bodies.volume - taken,
            largest: bodies.largest - taken,
        }),
        Outcome::Pieces(pieces) => {
            Outcome::Pieces(qymcad_tool::PiecesOutcome { pieces: pieces.pieces, volume: pieces.volume - taken })
        }
        Outcome::Within(within) => {
            Outcome::Within(Box::new(Within { outcome: followed(&within.outcome), within: within.within }))
        }
        Outcome::Sheet(_)
        | Outcome::Parts(_)
        | Outcome::Sketch(_)
        | Outcome::Datum(_)
        | Outcome::Section(_)
        | Outcome::Unchanged => changed.clone(),
    }
}
