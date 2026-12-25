//! THE MOVES OF ONE OPERATION THAT GO WRONG as its row in the plan and its path in the view tell them: the holder or
//! the shank into a part of its setup, any piece of the tool into a clamp ([`qymcad_cam::path_clashes`]). The one job
//! owned here: that check asked of the seat of derived values, keyed by the path, the tool, the setup, its parts and
//! its clamps, so it runs once off the window's thread and every frame reads it; and what it says.

use std::any::Any;
use std::sync::Arc;

use qymcad_cam::{ClashAsk, ClashGrounds, ClashKind, GroundsAsk, PathClash, SetupLaid, path_clashes, with_nose};
use qymcad_kernel_port::Stop;
use qymcad_math::Fnv128;
use qymcad_ops::{Derive, DeriveAsk, DerivedFacts, Keeps};
use qymcad_phrase::{Arg, Phrase, Said, key};
use qymcad_raster::{Dash, OverDepth, Overlay, OverlayList, OverlayRole, Stroke};
use qymcad_toolpath::{AxisFeeds, ToolReach};

use crate::derived::{Seen, seen};
use crate::kit::Flying;
use crate::path_view::{PathAt, PathFound, RunLook, ways_laid};
use crate::setup_bodies::{
    BodiesOf, ClampsOf, FixturesHeld, HandClamp, PartDrawn, PartsRead, drawn_of, fixtures_held, parts_of,
};
use crate::surfaces::FinestCuts;

#[cfg(test)]
mod tests;

/// The width of a move gone wrong drawn, points: twice the path, so it reads over the cut it lies on.
const CLASH_LINE: f64 = 3.0;
/// What tells the check of a path apart from another value the Machining derives under its digest.
const CLASH_TAG: &str = "machining-clash";

/// The moves of a path that go wrong, found and drawn.
#[derive(Debug)]
pub(crate) struct Clashes {
    /// The runs of moves gone wrong alike, in the order of the path.
    pub(crate) found: Vec<PathClash>,
    /// Those moves laid in the world, over the path: a list the view keeps from frame to frame. A cutter shorter than
    /// the depth it goes to strikes along the whole path, a million moves of it on a relief.
    pub(crate) runs: Arc<OverlayList>,
}

/// What the check of a path reads beside the path: the bodies of its setup, the derived values and the rates of its
/// machine.
#[derive(Clone, Copy)]
pub(crate) struct ClashRead<'a> {
    /// The section and its side files.
    pub(crate) of: BodiesOf<'a>,
    /// How finely the parts are read, of the whole plan at once: read anew for each path, the frames of the window
    /// walked the plan once for every operation of it.
    pub(crate) finest: &'a FinestCuts,
    /// The seat of derived values.
    pub(crate) facts: &'a dyn DerivedFacts,
    /// How fast the machine flies - the moves are told by the stretches the simulation plays - and the nose of its
    /// spindle.
    pub(crate) flying: &'a Flying,
    /// The clamp in hand, checked as the section will keep it; `None` for the clamps it keeps.
    pub(crate) hand: Option<HandClamp>,
}

/// THE MOVES OF THE PATH `found` OF THE OPERATION `at` THAT GO WRONG, checked once for what they are checked against;
/// waiting while a part or the body of a clamp is being drawn, refused where one of them has no shape to check against.
pub(crate) fn clashes_seen(at: &PathAt<'_>, found: &Arc<PathFound>, read: ClashRead<'_>) -> Seen<Arc<Clashes>> {
    let setup = at.asked().op.setup;
    let clamps = read.hand.map_or(ClampsOf::Kept(setup), ClampsOf::InHand);
    let Some(fixtures) = fixtures_held(read.of, read.facts, clamps) else { return Seen::Waiting };
    let on = read.of.held.setup(setup).map(|kept| kept.parts.clone()).unwrap_or_default();
    let parts = match drawn_of(read.of, read.facts, &on, &|part| read.finest.fineness(setup, part)) {
        PartsRead::Drawn(parts) => parts,
        PartsRead::Unread => return Seen::Refused(Phrase::new(key!("cam-clash-no-shape"))),
        PartsRead::Waiting => return Seen::Waiting,
    };
    let mut hash = Fnv128::new();
    hash.bytes(CLASH_TAG.as_bytes());
    hash.bytes(&at.key().to_le_bytes());
    fixtures.key_in(&mut hash);
    for part in &parts {
        part.key_in(&mut hash);
    }
    read.flying.key_in(&mut hash);
    let reach = with_nose(at.asked().tool.record.reach(), read.flying.nose.as_ref());
    let laid = at.laid();
    let make = || -> Arc<dyn Derive> {
        let found = Arc::clone(found);
        Arc::new(ClashMade {
            found,
            reach: reach.clone(),
            laid,
            parts: parts.clone(),
            fixtures: fixtures.clone(),
            rates: read.flying.rapids.rates,
        })
    };
    seen(
        read.facts,
        &DeriveAsk { key: hash.value(), make: &make, keeps: Keeps::Document },
        key!("cam-clash-unfinished"),
    )
}

/// The check of a path, made off the window's thread.
struct ClashMade {
    found: Arc<PathFound>,
    reach: ToolReach,
    laid: SetupLaid,
    /// Its parts.
    parts: Vec<PartDrawn>,
    fixtures: FixturesHeld,
    rates: AxisFeeds,
}

impl Derive for ClashMade {
    fn derive(&self, _stop: &dyn Stop) -> Result<Arc<dyn Any + Send + Sync>, Phrase> {
        let parts = parts_of(&self.parts, self.laid.frame);
        let fixtures = self.fixtures.laid(self.laid);
        if fixtures.unread > 0 {
            return Err(Phrase::new(key!("cam-clash-no-shape")));
        }
        let ask = GroundsAsk { laid: self.laid, parts: Some(&parts), fixtures: &fixtures, widest: self.reach.widest() };
        let grounds = ClashGrounds::of(ask).map_err(|refusal| refusal.phrase())?;
        let path = &self.found.path;
        let found = path_clashes(ClashAsk { path, reach: &self.reach, grounds: &grounds, rates: self.rates });
        let runs = Arc::new(OverlayList { items: clashes_laid(path, &found, self.rates) });
        Ok(Arc::new(Arc::new(Clashes { found, runs })))
    }
}

/// THE MOVES OF `path` NAMED BY `found` laid in the world over it, every run of them whole: each stretch of the path
/// against the clock at `rates` laid as the path itself is drawn ([`ways_laid`]).
fn clashes_laid(path: &qymcad_cam::PathOf, found: &[PathClash], rates: AxisFeeds) -> Vec<Overlay> {
    let clocked = path.clocked(rates);
    let stretches = clocked.stretches();
    let stroke = Stroke { width: CLASH_LINE, dash: Dash::Solid, depth: OverDepth::OnTop };
    let look = RunLook { role: OverlayRole::PathClash, stroke };
    found
        .iter()
        .filter_map(|clash| stretches.get(clash.stretch..=clash.until))
        .map(|run| ways_laid(path.frame, run.iter().map(|stretch| stretch.course), look))
        .collect()
}

/// WHAT THE CHECK `seen` OF A PATH SAYS in words: the moves gone wrong, or that the path was not checked and why - a
/// check that gave no answer is told as one, never taken for a clean path.
pub(crate) fn check_said(seen: Seen<Arc<Clashes>>) -> Seen<Option<Phrase>> {
    match seen {
        Seen::Ready(clashes) => Seen::Ready(clashes_said(&clashes)),
        Seen::Waiting => Seen::Waiting,
        Seen::Refused(why) => Seen::Ready(Some(unchecked_said(why))),
    }
}

/// That a path was not checked for clashes, and `why`.
pub(crate) fn unchecked_said(why: Phrase) -> Phrase {
    Phrase::new(key!("cam-clash-unchecked")).with("why", Arg::Phrase(Box::new(why)))
}

/// WHAT THE MOVES OF AN OPERATION GONE WRONG SAY on its row: the first of them, the worst told first, with how many
/// runs of moves go wrong; `None` for none.
fn clashes_said(clashes: &Clashes) -> Option<Phrase> {
    let first = clashes.found.first()?;
    let key = match first.kind {
        ClashKind::HolderInPart => key!("cam-clash-holder-in-part"),
        ClashKind::ShankInPart => key!("cam-clash-shank-in-part"),
        ClashKind::CutterInFixture => key!("cam-clash-cutter-in-fixture"),
        ClashKind::RapidInFixture => key!("cam-clash-rapid-in-fixture"),
        ClashKind::HolderInFixture => key!("cam-clash-holder-in-fixture"),
        ClashKind::SpindleInPart => key!("cam-clash-spindle-in-part"),
        ClashKind::SpindleInFixture => key!("cam-clash-spindle-in-fixture"),
    };
    Some(Phrase::new(key).with("n", Arg::count(clashes.found.len())))
}
