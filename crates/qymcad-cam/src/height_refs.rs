//! WHAT THE HEIGHTS OF AN OPERATION ARE MEASURED FROM and the four heights resolved against it: the top of the stock,
//! the plane of the chain, the material a facing left and the zero. The one job owned here: a height kept as a level
//! or a depth read as a level of the setup.

use qymcad_math::{Length, tol};
use qymcad_toolpath::{Heights, HeightsSpec, InputRefusal};

use crate::path::plane_laid;
use crate::{
    CamRefusal, CamSection, CurvesTaken, FeedHeight, HeightAt, HeightFrom, OpHeights, PartCopyId, SetupId, SetupLaid,
};

/// WHAT THE HEIGHTS OF AN OPERATION ARE MEASURED FROM, in the frame of its setup: the one reading of a height kept as a
/// level and as a depth, for the path, the fields of a tool and the arrow of its depth alike.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct HeightRefs {
    /// The top of the stock.
    pub(crate) stock_top: f64,
    /// The plane of the chain.
    pub(crate) chain: f64,
    /// The top of the material left: the floor of the facings before the cut ([`CamSection::measured_before`]). A
    /// cut starts at it, never in the air over it.
    pub(crate) left_top: f64,
    /// The zero as the setup sets it: the origin, or over or under it where the tool is touched off on the faced floor
    /// or on a face ([`crate::OpZero`]).
    pub(crate) zero: f64,
}

impl HeightRefs {
    /// What the heights of a cut in `setup` along a chain at the level `chain` are measured from.
    pub(crate) fn of(setup: SetupLaid, chain: f64) -> HeightRefs {
        let zero = setup.in_setup(setup.zero).z;
        HeightRefs { stock_top: setup.stock_top(), chain, left_top: setup.left_top, zero }
    }

    /// The level `height` stands at.
    #[must_use]
    pub fn level(self, height: HeightAt) -> f64 {
        let base = match height.from {
            HeightFrom::StockTop => self.stock_top,
            HeightFrom::Chain => self.chain,
            HeightFrom::Zero => self.zero,
        };
        base + height.offset.mm
    }

    /// How deep `height` stands under the top of the stock.
    #[must_use]
    pub fn depth(self, height: HeightAt) -> Length {
        Length::mm(self.stock_top - self.level(height))
    }

    /// THE HEIGHT `depth` UNDER THE TOP OF THE STOCK, KEPT AGAINST THE CHAIN: a stock grown or thinned leaves it where
    /// it is in the part. One within [`tol::SAME_POINT`] of the chain is the chain's own.
    #[must_use]
    pub fn at_depth(self, depth: Length) -> HeightAt {
        let over = self.stock_top - depth.mm - self.chain;
        let offset = if over.abs() <= tol::SAME_POINT.mm { 0.0 } else { over };
        HeightAt { from: HeightFrom::Chain, offset: Length::mm(offset) }
    }
}

impl CamSection {
    /// WHAT THE HEIGHTS OF A CUT along `curves` in the setup `setup` are measured from, as that setup stands now; those
    /// of a copy of the one their part holds now, as a path takes them.
    ///
    /// # Errors
    ///
    /// [`CamRefusal::NoSuchSetup`], [`CamRefusal::NoSuchPart`] for one gone from the section, the refusal of
    /// [`CamSection::measured`], [`CamRefusal::ChainNotOfCopy`] for curves of an earlier copy,
    /// [`CamRefusal::ChainNotLevel`] for one not square to the axis of the setup.
    pub fn height_refs(&self, setup: SetupId, curves: &CurvesTaken) -> Result<HeightRefs, CamRefusal> {
        let part = self.part(curves.part).ok_or(CamRefusal::NoSuchPart { part: curves.part })?;
        let setup = self.measured(self.setup(setup).ok_or(CamRefusal::NoSuchSetup { setup })?)?;
        plane_laid(curves, setup, part).map(|laid| laid.refs)
    }

    /// WHAT THE HEIGHTS OF A FACING DOWN TO THE TOP OF `part` ARE MEASURED FROM in the setup `setup`: the top of its
    /// stock, the chain the top of the part ([`crate::FaceTo::TopOf`]).
    ///
    /// # Errors
    ///
    /// [`CamRefusal::NoSuchSetup`], [`CamRefusal::NoSuchPart`], the refusal of [`CamSection::measured`],
    /// [`CamRefusal::PartUnmeasured`].
    pub fn top_refs(&self, setup: SetupId, part: PartCopyId) -> Result<HeightRefs, CamRefusal> {
        let held = self.part(part).ok_or(CamRefusal::NoSuchPart { part })?;
        let laid = self.measured(self.setup(setup).ok_or(CamRefusal::NoSuchSetup { setup })?)?;
        crate::face_path::top_refs_laid(held, part, laid)
    }

    /// THE LEVELS OF THE COPY `part` IN `setup`, over its zero: the highest and the lowest corner of its box as the
    /// spindle sees it.
    ///
    /// # Errors
    ///
    /// [`CamRefusal::NoSuchSetup`], [`CamRefusal::NoSuchPart`], the refusal of [`CamSection::measured`],
    /// [`CamRefusal::PartUnmeasured`].
    pub fn part_levels(&self, setup: SetupId, part: PartCopyId) -> Result<crate::PartLevels, CamRefusal> {
        let held = self.part(part).ok_or(CamRefusal::NoSuchPart { part })?;
        let laid = self.measured(self.setup(setup).ok_or(CamRefusal::NoSuchSetup { setup })?)?;
        crate::face_path::levels_of(held, part, laid)
    }
}

/// The heights resolved, each its reference plus its offset, checked in their order by the toolpath.
pub(crate) fn heights_of(heights: OpHeights, refs: HeightRefs) -> Result<Heights, InputRefusal> {
    fed_from(specified(heights, refs), feed_level(heights, refs))
}

/// The level a cut feeds down from; `None` where it feeds from its retract.
pub(crate) fn feed_level(heights: OpHeights, refs: HeightRefs) -> Option<f64> {
    match heights.feed {
        FeedHeight::Retract => None,
        FeedHeight::At(height) => Some(refs.level(height)),
    }
}

/// The heights of `spec` fed from the level `feed`, or from their retract for none.
pub(crate) fn fed_from(spec: HeightsSpec, feed: Option<f64>) -> Result<Heights, InputRefusal> {
    let heights = Heights::new(spec)?;
    feed.map_or(Ok(heights), |level| heights.feeding_from(level))
}

/// The four heights resolved; the top no higher than the material left over the bottom, so a cut after a facing starts
/// at its floor, not in the air (nothing left - the cut runs as asked); the clearance and the retract over the stock.
pub(crate) fn specified(heights: OpHeights, refs: HeightRefs) -> HeightsSpec {
    let bottom = refs.level(heights.bottom);
    let asked = refs.level(heights.top);
    HeightsSpec {
        clearance: refs.level(heights.clearance),
        retract: refs.level(heights.retract),
        top: if refs.left_top > bottom { asked.min(refs.left_top) } else { asked },
        bottom,
    }
}
