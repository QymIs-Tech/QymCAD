//! THE SAMPLE A FIRST START OPENS WITH: a person meets a cube to step into and see how the work goes here - a part
//! holding a sketch of a square of 20 mm on the XY plane about the origin and its extrusion 20 mm up, the root
//! assembly worked in so the part is seen in it. Every record is made by the edit door's own requests, the ones the
//! tools of the Sketch and the Part make, so the sample is built and rebuilt as any document a person draws.

use qymcad_doc::{
    AnyId, BasePlane, Combine, ComponentRec, EntityUse, Extent, FeatureKind, History, Id, Name, NodePlace,
    PrismFeature, Refusal, SketchRec, Target, Value,
};
use qymcad_math::{Placement, Point2};
use qymcad_ops::{
    AssemblyOp, DrawShape, FeatureOp, NewComponent, NewFeature, NewSketch, OpRequest, OpsSettle, RectBy, RenameRec,
    Shape, SketchOp, SketchSeat, Spot, Ties,
};

use qymcad_threads::ThreadBudget;

use crate::session::step_at_start;

/// Half the side of the sample's square, mm: the square stands about the origin.
const HALF_SIDE: f64 = 10.0;

/// How far the square is extruded, mm: a cube.
const HEIGHT: f64 = 20.0;

/// The refusal of a step that made nothing it was asked to: a sound build never meets it.
fn none_made() -> Refusal {
    Refusal::gone_whole()
}

/// The first record of `made` a pick finds.
fn first<T>(made: &[AnyId], pick: fn(&AnyId) -> Option<T>) -> Result<T, Refusal> {
    made.iter().find_map(pick).ok_or_else(none_made)
}

/// Lays the sample into the document `history` holds under `root`: the part named `part_name`, its sketch and its
/// extrusion, each a step the caller then forgets by starting the history again.
///
/// # Errors
///
/// The refusal of a step, which a sound build never meets.
pub(crate) fn lay_sample(
    history: &mut History,
    root: Id<ComponentRec>,
    part_name: &str,
    settle: &OpsSettle,
    threads: &ThreadBudget,
) -> Result<(), Refusal> {
    let new_part =
        OpRequest::Assembly(AssemblyOp::NewPart(NewComponent { parent: root, placement: Placement::IDENTITY }));
    let made = step_at_start(history, &new_part, settle, threads)?.made;
    let part = first(&made, |id| if let AnyId::Component(c) = id { Some(*c) } else { None })?;
    let named = RenameRec { beside: Vec::new(), id: part, name: Name::Given(part_name.to_owned()) };
    let _named = step_at_start(history, &OpRequest::Assembly(AssemblyOp::Rename(named)), settle, threads)?;
    let new_sketch = NewSketch { seat: SketchSeat::World(BasePlane::Xy), part, origin: Point2::ORIGIN };
    let made = step_at_start(history, &OpRequest::Sketch(SketchOp::Create(new_sketch)), settle, threads)?.made;
    let sketch: Id<SketchRec> = first(&made, |id| if let AnyId::Sketch(s) = id { Some(*s) } else { None })?;
    let square = RectBy::Corners {
        first: Spot::At(Point2 { x: -HALF_SIDE, y: -HALF_SIDE }),
        opposite: Point2 { x: HALF_SIDE, y: HALF_SIDE },
    };
    let draw = DrawShape {
        sketch,
        shape: Shape::Rect(square),
        usage: EntityUse::Geometry,
        ties: Ties::None,
        under: Vec::new(),
    };
    let _drawn = step_at_start(history, &OpRequest::Sketch(SketchOp::Draw(draw)), settle, threads)?;
    let profiles = history.head().view().sketch(sketch).map(|s| s.contours.ids().collect()).unwrap_or_default();
    let prism = PrismFeature {
        faces: Vec::new(),
        profiles,
        extent: Extent::Length { value: Value::literal(HEIGHT) },
        combine: Combine::Add(Target::PartBody),
    };
    let feature = NewFeature { spec: FeatureKind::Prism(prism), part, place: NodePlace::AtBar };
    let _extruded = step_at_start(history, &OpRequest::Feature(FeatureOp::Create(Box::new(feature))), settle, threads)?;
    Ok(())
}
