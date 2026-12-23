//! A CUT THAT GOES INTO A PART SAID BEFORE IT IS MADE. The one job owned here: how far a cut asked goes into the part
//! under it, what stands in the way of its path, and the words of it.

use qymcad_cam::{
    CamSection, HeightAt, HeightFrom, HeightRefs, OpEntry, OperationDraft, OperationId, OperationKind, PathOf, SetupId,
    SetupSide,
};
use qymcad_math::{Length, tol};
use qymcad_notice::Notice;
use qymcad_phrase::{Arg, Phrase, Tone, key};
use qymcad_tool::{Editing, ToolState};
use qymcad_toolpath::MoveKind;

use crate::cuts::{CutSort, OperationAsked};
use crate::flats::FlatsSaid;
use crate::named::record_of;
use crate::swept::WaysOver;

/// A cut that goes into the part.
pub(crate) struct PastPart {
    /// How far it goes into it.
    into: Length,
    /// The depth that stops at the part under the cutter.
    to_face: Length,
    /// The sort of the cut.
    sort: CutSort,
}

/// A cut of a sort over the heights of its setup, the lowest its cutter goes.
#[derive(Clone, Copy)]
pub(crate) struct CutAt {
    pub(crate) refs: HeightRefs,
    pub(crate) under: HeightAt,
    pub(crate) sort: CutSort,
}

/// The heights of the taking of the place `place` of the pocket `op`: its own chain and its own bottom; `None` for
/// another operation, which has one of each.
pub(crate) fn own_of(op: &OperationDraft, place: usize, held: &CamSection) -> Option<CutAt> {
    let OperationKind::Pocket(pocket) = &op.kind else { return None };
    let refs = held.height_refs(op.setup, pocket.curves.get(place)?).ok()?;
    Some(CutAt { refs, under: pocket.bottom_over(place), sort: CutSort::Pocket })
}

impl PastPart {
    /// The deepest into the part of `cuts`.
    pub(crate) fn worst(cuts: impl Iterator<Item = PastPart>) -> Option<PastPart> {
        cuts.max_by(|one, other| one.into.mm.total_cmp(&other.into.mm))
    }

    /// The cut `at` against a part that stands `over` its chain; `None` for one that stops over it.
    pub(crate) fn of(over: Length, at: CutAt) -> Option<PastPart> {
        let CutAt { refs, under, sort } = at;
        let face = HeightAt { from: HeightFrom::Chain, offset: over };
        let into = refs.level(face) - refs.level(under);
        (into > tol::HELD.mm).then(|| PastPart { into: Length::mm(into), to_face: refs.depth(face), sort })
    }

    /// WHAT IS SAID OF IT: how far it goes into the part and the depth that stops at it; where the part stands at the
    /// top of the stock, with nothing over it to take away, what to cut instead of a contour or a pocket. Reported
    /// behaviour: a pocket on the whole top face of a part was cut far below it, the part went away layer by layer,
    /// and the first word of it came from the simulation, the part not seen there.
    pub(crate) fn notice(&self) -> Notice {
        let phrase = if self.to_face.mm > tol::WELD.mm || self.sort == CutSort::Face {
            Phrase::new(key!("cam-cut-into-part")).with("depth", Arg::length(self.to_face.mm))
        } else {
            Phrase::new(key!("cam-cut-into-bare-part"))
        };
        Notice { tone: Tone::Warning, phrase: phrase.with("into", Arg::length(self.into.mm)) }
    }
}

/// WHAT STANDS IN THE WAY OF `asked` cut along `path`: beside flat areas a part hanging over their level, where no loop
/// at that level tells of it ([`PartUnder::hangs_over`]), or another part of the setup the cutter runs into past an
/// open edge ([`PartUnder::stands_under`]); round a contour that clears the stock to its edge another part standing in
/// that stock. `None` where nothing does, and for another operation.
pub(crate) fn in_the_way(asked: &OperationAsked, path: &PathOf, from: SetupSide) -> Option<Notice> {
    if matches!(&asked.kind, OperationKind::Contour(contour) if contour.clears_stock()) {
        let bottom = asked.kind.cut()?.under().bottom.offset;
        let (kinds, past) = (&[MoveKind::Cut, MoveKind::Ramp, MoveKind::Plunge], Length::mm(0.0));
        let ways = WaysOver { path, kinds, from, cutter: asked.tool.record.shape.swept(), past, bottom };
        let met = asked.neighbours.iter().any(|part| part.stands_under(&ways));
        return met.then(|| Notice { tone: Tone::Warning, phrase: Phrase::new(key!("cam-aside-neighbour")) });
    }
    let OperationKind::Flats(record) = &asked.kind else { return None };
    let kinds = &[MoveKind::Cut, MoveKind::Ramp, MoveKind::Plunge, MoveKind::LeadIn, MoveKind::LeadOut];
    let past = Length::mm((-record.stock_to_leave.mm).max(0.0));
    let bottom = Length::mm(0.0);
    let ways = WaysOver { path, kinds, from, cutter: asked.tool.record.shape.swept(), past, bottom };
    if asked.beside.iter().any(|part| part.hangs_over(&ways)) {
        return Some(Notice::of(&FlatsSaid::Hangs));
    }
    asked.neighbours.iter().any(|part| part.stands_under(&ways)).then(|| Notice::of(&FlatsSaid::Neighbour))
}

/// HOW HIGH A PART STANDS OVER ITS CURVES where the cutter of the contour `asked` goes onto its walls and off them
/// along `path`: leads and a helix reach farther from the walls than its passes do. `None` where they go into nothing.
pub(crate) fn into_part_on_ways(asked: &OperationAsked, path: &PathOf, from: SetupSide) -> Option<Length> {
    let OperationKind::Contour(record) = &asked.kind else { return None };
    let kinds: &[MoveKind] = match record.entry {
        OpEntry::Helix { .. } => &[MoveKind::LeadIn, MoveKind::LeadOut, MoveKind::Ramp],
        OpEntry::Ramp { .. } | OpEntry::Plunge => &[MoveKind::LeadIn, MoveKind::LeadOut],
    };
    let past = Length::mm((-record.stock_to_leave.mm).max(0.0));
    let bottom = asked.kind.cut()?.under().bottom.offset;
    let ways = WaysOver { path, kinds, from, cutter: asked.tool.record.shape.swept(), past, bottom };
    let standing = asked.beside.iter().filter_map(|part| part.highest_on_ways(&ways));
    standing.max_by(|one, other| one.mm.total_cmp(&other.mm))
}

/// WHAT IS SAID OF A POCKET REOPENED in `state` whose takings go to depths of their own, once `now` takes all of them
/// down to one: the field shows the depth of the first alone, and Enter moves the bottoms of the others. `None` for
/// one that keeps them, and for any other operation.
pub(crate) fn levelled(state: &ToolState, now: &OperationDraft, held: &CamSection) -> Option<Notice> {
    let Editing::AddOn(item) = state.editing else { return None };
    let kept = held.operation(record_of::<OperationId>(item)?.id)?;
    let own_depths = |setup: SetupId, kind: &OperationKind| {
        let OperationKind::Pocket(pocket) = kind else { return false };
        let deep = |(place, curves)| Some(held.height_refs(setup, curves).ok()?.depth(pocket.bottom_over(place)).mm);
        let depths: Vec<f64> = pocket.curves.iter().enumerate().filter_map(deep).collect();
        depths.iter().any(|one| depths.first().is_some_and(|first| (one - first).abs() > tol::HELD.mm))
    };
    let levels = own_depths(kept.setup, &kept.kind) && !own_depths(now.setup, &now.kind);
    levels.then(|| Notice { tone: Tone::Info, phrase: Phrase::new(key!("cam-pocket-levelled")) })
}
