//! THE PATH OF A POCKET BY THE REST: the pocket laid at every copy of the operation at once and cleared of what the
//! operations before left in it. The one job owned here: a record, its copies and the stock found made into the one
//! asking of the strategy ([`RestPocket`]) - one path moved to the copies would cut at each what is left at the first.

use qymcad_curve2::Map2;
use qymcad_toolpath::{RestPocket, RestRefusal};

use crate::path::pocket_laid;
use crate::uncut::Uncut;
use crate::{CamRefusal, PathOf, PocketInput, StockFound};

/// Where a cut by the rest is made and what it finds there.
#[derive(Clone, Copy)]
pub(crate) struct RestAt<'a> {
    /// The stock it finds.
    pub(crate) found: StockFound<'a>,
    /// The map of every copy, the original first.
    pub(crate) at: &'a [Map2],
}

/// THE PATH OF THE POCKET `input` BY THE REST at every copy of `rest`, all of them planned against one stock.
///
/// # Errors
///
/// The refusals of [`crate::pocket_path`]; [`CamRefusal::RestAfterUncut`] and [`CamRefusal::RestCoarse`] for the stock
/// found; [`CamRefusal::Rest`] for the refusal of the strategy; [`CamRefusal::Stopped`] once `stopped` says so.
pub(crate) fn rest_pocket_path(
    input: PocketInput<'_>,
    rest: RestAt<'_>,
    stopped: &dyn Fn() -> bool,
) -> Result<PathOf, CamRefusal> {
    let RestAt { found, at } = rest;
    let laid = pocket_laid(input)?.at_every(at);
    let pocket = laid.job(input)?;
    let read = found.read(input.setup, pocket.tool.radius())?;
    let cleared = RestPocket { pocket, stock: &read.left, ignored: read.cell }.toolpath(stopped);
    let cleared = cleared.map_err(|refusal| match refusal {
        RestRefusal::Stopped => CamRefusal::Stopped,
        rest @ (RestRefusal::NothingLeft
        | RestRefusal::NotReached { .. }
        | RestRefusal::Bars { .. }
        | RestRefusal::Pocket(_)) => CamRefusal::Rest { rest },
    })?;
    let uncut = Uncut::rooms(cleared.unreached);
    Ok(PathOf { uncut, ..PathOf::moves(cleared.path, input.setup) })
}
