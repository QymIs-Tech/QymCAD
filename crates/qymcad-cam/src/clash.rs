//! What of the tool strikes what on the path of one operation, before any simulation: the holder and the shank against
//! the parts, and every piece of the tool against the clamps - a cut, a lead, a rapid alike. What hangs on the order of
//! the plan (the stock the operations before left) is the simulation's ([`crate::simulate`]); what stands whatever the
//! order is told here, at the operation, so its row and its path say it before anything is played. The one job owned
//! here: the moves of a path that go wrong, each with what goes wrong.

use qymcad_math::{Box2, Length, Span3, Vec3};
use qymcad_mesh::Triangle3;
use qymcad_toolpath::{
    AxisFeeds, BlockAsk, BlockLeft, BodyHeld, BodyIs, Pieces, ToolPiece, ToolReach, Wrong, wrong_in,
};

use crate::simulate::cell_of;
use crate::{CamRefusal, FixturesLaid, PathOf, SetupLaid, SimParts};

/// What goes wrong on a move, and with what.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ClashKind {
    /// The holder strikes a part.
    HolderInPart,
    /// The shank over the flutes rubs a part.
    ShankInPart,
    /// The cutter is fed into a clamp.
    CutterInFixture,
    /// The cutter flies into a clamp.
    RapidInFixture,
    /// The shank or the holder strikes a clamp.
    HolderInFixture,
    /// The nose of the spindle strikes a part.
    SpindleInPart,
    /// The nose of the spindle strikes a clamp.
    SpindleInFixture,
}

impl ClashKind {
    /// Every one, in the order they are told.
    pub const ALL: [ClashKind; 7] = [
        ClashKind::HolderInPart,
        ClashKind::ShankInPart,
        ClashKind::CutterInFixture,
        ClashKind::RapidInFixture,
        ClashKind::HolderInFixture,
        ClashKind::SpindleInPart,
        ClashKind::SpindleInFixture,
    ];
}

/// A run of moves of a path gone wrong alike: the places of its first and last stretch of the path against the clock
/// ([`PathOf::clocked`]), what, and how deep at most.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PathClash {
    /// The place of the first stretch.
    pub stretch: usize,
    /// The place of the last stretch.
    pub until: usize,
    /// What.
    pub kind: ClashKind,
    /// How deep, mm.
    pub depth: f64,
}

/// What a path is held against: the parts and the clamps of its setup, each read from above on one grid.
#[derive(Clone, Debug)]
pub struct ClashGrounds {
    parts: Option<BodyHeld>,
    fixtures: Option<BodyHeld>,
}

/// What the grounds of a check are made of.
#[derive(Clone, Copy, Debug)]
pub struct GroundsAsk<'a> {
    /// The setup.
    pub laid: SetupLaid,
    /// Its parts; `None` for parts with no shape to read.
    pub parts: Option<&'a SimParts>,
    /// Its clamps.
    pub fixtures: &'a FixturesLaid,
    /// How far from its axis the widest tool reaches: the ground reaches past the stock as far.
    pub widest: Length,
}

/// What a check of a path is asked of.
#[derive(Clone, Copy, Debug)]
pub struct ClashAsk<'a> {
    /// The path.
    pub path: &'a PathOf,
    /// The tool, whole.
    pub reach: &'a ToolReach,
    /// What it is held against.
    pub grounds: &'a ClashGrounds,
    /// How fast the machine flies: the stretches are those of the simulation, so a place told here is one it plays.
    pub rates: AxisFeeds,
}

impl ClashGrounds {
    /// THE GROUNDS OF A SETUP: its parts and its clamps raised into cells over the box of the stock and the clamps,
    /// grown by the widest tool - a holder over the edge of the stock meets a clamp beside it.
    ///
    /// # Errors
    ///
    /// [`CamRefusal::Block`] for a box that lays no grid.
    pub fn of(ask: GroundsAsk<'_>) -> Result<ClashGrounds, CamRefusal> {
        let GroundsAsk { laid, parts, fixtures, widest } = ask;
        let span = fixtures.span.map_or(laid.block, |clamps| laid.block.union(clamps));
        let grow = Vec3 { x: widest.mm, y: widest.mm, z: 0.0 };
        let span = Span3 { min: span.min - grow, max: span.max + grow };
        let ground =
            BlockLeft::whole(BlockAsk { span, cell: cell_of(span) }).map_err(|block| CamRefusal::Block { block })?;
        // the parts drawn in from their walls by how far their triangles stray, as the simulation holds them: a
        // holder grazing a wall to its rounding says nothing
        let parts = parts.and_then(|parts| held(&ground, &parts.triangles, parts.strays));
        Ok(ClashGrounds { parts, fixtures: held(&ground, &fixtures.triangles, Length::mm(0.0)) })
    }

    /// The clamps, read from above; `None` for a setup of none.
    #[must_use]
    pub fn fixtures(&self) -> Option<&BodyHeld> {
        self.fixtures.as_ref()
    }
}

/// The body of `triangles` raised on `ground`, drawn in from its walls by `strays`; `None` for no triangle.
fn held(ground: &BlockLeft, triangles: &[Triangle3], strays: Length) -> Option<BodyHeld> {
    let corners = || triangles.iter().flat_map(|triangle| triangle.corners);
    let top = corners().map(|at| at.z).reduce(f64::max)?;
    let plan = Box2::of_points(corners().map(qymcad_math::Point3::flat));
    let standing = ground.standing(triangles, None);
    let left = if strays.mm > 0.0 { standing.drawn_in(strays) } else { standing };
    Some(BodyHeld::of(left, plan, top))
}

/// What a stretch strikes: a clamp first, a part rubbed after - a clamp struck says more.
pub(crate) fn struck(reach: &ToolReach, grounds: &ClashGrounds, stretch: &qymcad_toolpath::Stretch) -> Option<Struck> {
    let on_clamps = || {
        let reached = reach.met(stretch.course, grounds.fixtures.as_ref()?.ground(), Pieces::All)?;
        let kind = match wrong_in(stretch.spent, reached, BodyIs::Kept)? {
            Wrong::RapidIn => ClashKind::RapidInFixture,
            Wrong::CutterIn => ClashKind::CutterInFixture,
            Wrong::ShankIn | Wrong::HolderIn => ClashKind::HolderInFixture,
            Wrong::SpindleIn => ClashKind::SpindleInFixture,
        };
        Some(Struck { kind, depth: reached.depth })
    };
    let on_parts = || {
        let reached = reach.met(stretch.course, grounds.parts.as_ref()?.ground(), Pieces::PastFlutes)?;
        let kind = match reached.piece {
            ToolPiece::Holder => ClashKind::HolderInPart,
            ToolPiece::Spindle => ClashKind::SpindleInPart,
            ToolPiece::Shank | ToolPiece::Flutes => ClashKind::ShankInPart,
        };
        Some(Struck { kind, depth: reached.depth })
    };
    on_clamps().or_else(on_parts)
}

/// What one stretch strikes and how deep.
#[derive(Clone, Copy)]
pub(crate) struct Struck {
    /// What.
    pub(crate) kind: ClashKind,
    /// How deep, mm.
    depth: f64,
}

/// THE MOVES OF THE PATH `ask` THAT GO WRONG: the holder or the shank into a part, any piece into a clamp, in the order
/// of the path, one run for moves in a row that go wrong alike. Rapids and cuts are told apart by what a stretch spends
/// its time on. The cells tried are counted by [`BlockLeft::met`]; a move outside the box of a body, or over its top,
/// tries none.
#[must_use]
pub fn path_clashes(ask: ClashAsk<'_>) -> Vec<PathClash> {
    let ClashAsk { path, reach, grounds, rates } = ask;
    let mut found: Vec<PathClash> = Vec::new();
    let mut before: Option<ClashKind> = None;
    for (place, stretch) in path.clocked(rates).stretches().iter().enumerate() {
        let now = struck(reach, grounds, stretch);
        match now {
            Some(one) if before == Some(one.kind) => {
                if let Some(run) = found.last_mut() {
                    run.depth = run.depth.max(one.depth);
                    run.until = place;
                }
            }
            Some(one) => found.push(PathClash { stretch: place, until: place, kind: one.kind, depth: one.depth }),
            None => {}
        }
        before = now.map(|one| one.kind);
    }
    found
}
