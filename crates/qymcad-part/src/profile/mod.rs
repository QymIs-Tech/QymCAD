//! The profile tools of the Part: what starts a body or stands beside it. A new sketch on a plane or a face, the shapes
//! made from a sketch (extrude, revolve, sweep, loft), the six primitives placed at a picked point, and the datums
//! (plane, axis, point). The one job owned here: these tools, their specs, hooks and contracts.

mod datum;
mod extrude;
mod frame;
mod loft;
mod path;
mod primitive;
mod regions;
mod revolve;
mod seat;
mod shift;
mod sketch;
mod sweep;

use std::sync::Arc;

use qymcad_tool::{Tool, ToolContract};

use crate::common::{PartFault, ToolGroup};
use frame::{Framed, Hooks};

/// A new sketch on a world plane, a datum plane or a face.
pub(crate) const SKETCH: &str = "sketch";
/// A sketch moved onto another plane.
pub(crate) const SKETCH_SEAT: &str = "sketch-seat";
/// A sketch moved within its plane.
pub(crate) const SKETCH_SHIFT: &str = "sketch-shift";
/// A datum plane.
pub(crate) const DATUM_PLANE: &str = "datum-plane";
/// A datum point.
pub(crate) const DATUM_POINT: &str = "datum-point";
/// A datum axis.
pub(crate) const DATUM_AXIS: &str = "datum-axis";
/// The extrusion; the cut is the same tool taken with the combine mode on [`CUT`].
pub(crate) const EXTRUDE: &str = "extrude";
/// The revolution.
pub(crate) const REVOLVE: &str = "revolve";
/// The sweep.
pub(crate) const SWEEP: &str = "sweep";
/// The loft.
pub(crate) const LOFT: &str = "loft";
/// The box primitive.
pub(crate) const BOX: &str = "box";
/// The cylinder primitive.
pub(crate) const CYLINDER: &str = "cylinder";
/// The sphere primitive.
pub(crate) const SPHERE: &str = "sphere";
/// The cone primitive.
pub(crate) const CONE: &str = "cone";
/// The torus primitive.
pub(crate) const TORUS: &str = "torus";
/// The prism primitive.
pub(crate) const PRISM: &str = "prism";

/// The mode group of how a shape made from a sketch meets the body (add, cut, intersect).
pub(crate) const COMBINE: &str = "combine";
/// The choice of [`COMBINE`] that cuts: the preset of the Cut command.
pub(crate) const CUT: &str = "cut";
/// The name of the length of a new extrusion in the Part's settings: the number a fresh take starts with, 10 as the
/// program comes (its row is the Part's section of the settings).
pub(crate) const LENGTH_SETTING: &str = "extrude-length";

/// One tool of the group and its contract.
pub(super) struct Made {
    /// The tool.
    tool: Arc<dyn Tool>,
    /// Its contract.
    contract: ToolContract,
}

impl Made {
    /// A tool of the group framed about its hooks, and the contract `contract` reads from it.
    fn framed<H: Hooks + 'static>(
        tool: Framed<H>,
        contract: impl FnOnce(&Framed<H>) -> Result<ToolContract, PartFault>,
    ) -> Result<Made, PartFault> {
        let contract = contract(&tool)?;
        Ok(Made { tool: Arc::new(tool), contract })
    }
}

/// The profile tools and their contracts, in the order of the bar: the new sketch and its move to another plane, the
/// datums, what is made from a sketch, the primitives. A tool whose data holds a fault is left out and its fault handed on.
#[must_use]
pub(crate) fn group() -> ToolGroup {
    let mut made: Vec<Result<Made, PartFault>> = vec![sketch::made(), seat::made(), shift::made()];
    made.extend(datum::Datum::ALL.into_iter().map(datum::made));
    made.extend([extrude::made(), revolve::made(), sweep::made(), loft::made()]);
    made.extend(primitive::Shape::ALL.into_iter().map(primitive::made));
    let mut group = ToolGroup::default();
    for one in made {
        match one {
            Ok(one) => {
                group.tools.push(one.tool);
                group.contracts.push(one.contract);
            }
            Err(fault) => group.faults.push(fault),
        }
    }
    group
}
