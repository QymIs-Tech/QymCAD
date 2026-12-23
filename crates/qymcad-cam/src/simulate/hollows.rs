//! THE HOLLOWS POCKETS ARE DRAWN AS. The one job owned here: the regions a pocket takes and the height of its floor, at
//! every copy of it, read off its record - what the parts are asked to come out as, whatever its cutter leaves of it.

use qymcad_curve2::arrange::Region;

use crate::path::pocket_laid;
use crate::{CamRefusal, OpCopies, OperationInput, OperationKind, PocketInput};

/// A hollow drawn: the region it takes and the height of its floor in the axes of the setup.
pub(super) struct Hollow {
    pub(super) region: Region<u32>,
    pub(super) bottom: f64,
}

/// THE HOLLOWS A POCKET IS DRAWN AS at every copy of `copies`, whatever its cutter leaves of them; none for an
/// operation of another kind.
///
/// # Errors
///
/// The refusals of [`crate::pocket_path`] for its curves and its values.
pub(super) fn hollows_drawn(input: &OperationInput<'_>, copies: &OpCopies) -> Result<Vec<Hollow>, CamRefusal> {
    let OperationInput { kind, tool, setup, parts, turn, .. } = *input;
    let OperationKind::Pocket(pocket) = kind else { return Ok(Vec::new()) };
    let input = PocketInput { pocket, tool, setup, parts, turn };
    let laid = pocket_laid(input)?.at_every(&copies.maps());
    let bottom = laid.job(input)?.heights.bottom();
    Ok(laid.regions.into_iter().map(|region| Hollow { region, bottom }).collect())
}
