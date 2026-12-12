//! The operations of a setup: what it cuts, each a record of its kind with the values it was asked with. The one job
//! owned here: the shape of a record and the check of its own values (a closed chain of exact curves, a cutter that
//! cuts, a step, rates and leads their makers take), so a file read and an operation applied hold the same law. The
//! values are kept as plain numbers and turned into the checked types of `qymcad-toolpath` where they are checked and
//! where a path is computed.

use qymcad_curve2::{Closure, Contour, Curve, TaggedEdge};
use qymcad_doc::{Name, NameId};
use qymcad_math::{Frame3, Length};
use qymcad_toolpath::{
    Direction, Feed, FeedTable, FlatEndMill, FlatEndMillSize, InputRefusal, Lead, LeadSize, Leads, SpindleSpeed,
    StepDown, ToolNumber,
};
use serde::{Deserialize, Serialize};

use crate::{OperationId, PartCopyId, SetupId};

/// An operation of a setup.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct CamOperation {
    /// The setup it is cut in: its zero and its stock.
    pub setup: SetupId,
    /// The name the person gave it; `None`: shown by its kind and its place in the plan.
    pub name: Option<Name>,
    /// What it does and with what.
    pub kind: OperationKind,
}

impl CamOperation {
    /// The chain it runs along: the part whose copy it cuts on is its part.
    #[must_use]
    pub fn chain(&self) -> &ChainTaken {
        match &self.kind {
            OperationKind::Contour(contour) => &contour.chain,
        }
    }

    /// The part whose copy it cuts.
    #[must_use]
    pub fn part(&self) -> PartCopyId {
        self.chain().part
    }
}

impl OperationKind {
    /// The values of the operation as the toolpath takes them, whatever its kind ([`ContourRecord::job_values`]).
    ///
    /// # Errors
    ///
    /// The refusal of the first maker that refuses.
    pub fn job_values(&self) -> Result<JobValues, InputRefusal> {
        match self {
            OperationKind::Contour(contour) => contour.job_values(),
        }
    }
}

/// What an operation does. One variant per strategy; the pocket, the face and the drill come as variants of their own.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum OperationKind {
    /// The 2D contour: the cutter run outside or inside a closed chain, level by level.
    Contour(ContourRecord),
}

/// THE 2D CONTOUR as the document keeps it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ContourRecord {
    /// The chain it runs along, as taken from the copy.
    pub chain: ChainTaken,
    /// Outside or inside the chain.
    pub side: ContourSide,
    /// The cutter: on the operation until the document keeps a table of tools.
    pub cutter: Cutter,
    /// The four heights, each from its reference.
    pub heights: OpHeights,
    /// How deep each pass cuts below the one before.
    pub step_down: Length,
    /// The feeds and the speed.
    pub rates: OpRates,
    /// How every pass is entered and left.
    pub leads: OpLeads,
    /// Climb or conventional.
    pub direction: Direction,
}

/// One edge of a chain: the copy's name of it and its curve in the plane of the chain.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ChainEdge {
    /// The name the copy knows the edge by, as the kernel named it in the bytes of the copy.
    pub name: NameId,
    /// The edge in the 2D coordinates of the plane of the chain, in the running direction of the chain.
    pub curve: Curve,
}

/// A CHAIN OF EDGES OF A COPY as it was taken: the plane they lie in, in the frame of the copy, and its edges in
/// running order. The curves are a function of the copy and the names, and a copy never changes until it is brought in
/// again: they are kept so the path is computed with no kernel, and they are stale exactly when `imports` is not the
/// part's.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ChainTaken {
    /// The part brought in whose copy it lies on.
    pub part: PartCopyId,
    /// The count of the part's bringing in the copy was taken from ([`crate::ImportedPart::imports`]).
    pub imports: u32,
    /// The plane the edges lie in, in the frame of the copy.
    pub plane: Frame3,
    /// The edges, in running order, closed.
    pub edges: Vec<ChainEdge>,
}

impl ChainTaken {
    /// The edges as one contour tagged by their names: the one reading of a chain, for its check and for its path.
    ///
    /// # Errors
    ///
    /// [`crate::CamRefusal::ChainNotClosed`] for no edge, an edge not finite, a gap, or ends that do not come back.
    pub fn contour(&self) -> Result<Contour<NameId>, crate::CamRefusal> {
        let edges = self.edges.iter().map(|edge| TaggedEdge { curve: edge.curve.clone(), tag: edge.name }).collect();
        let contour = Contour::new(edges).map_err(|_| crate::CamRefusal::ChainNotClosed)?;
        match contour.closure() {
            Closure::Closed => Ok(contour),
            Closure::Open => Err(crate::CamRefusal::ChainNotClosed),
        }
    }
}

/// Where the cutter runs relative to a closed chain: the sides of [`qymcad_toolpath::Side`] a contour of a part is
/// cut on - the outline and a hole. On, left and right are the sides of an open chain, which a contour is not.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ContourSide {
    /// Outside: the outline of a part.
    Outside,
    /// Inside: a hole, the wall of a pocket.
    Inside,
}

/// The flat end mill of an operation, as the person typed it: the number the controller knows it by and its sizes.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Cutter {
    /// The number the controller knows it by (T), from 1.
    pub number: u32,
    /// Its sizes.
    pub size: FlatEndMillSize,
}

impl Cutter {
    /// The cutter of a fresh contour: T1, 6 mm, two flutes 22 mm long - the common end mill of a router in wood and
    /// plastics.
    pub const DEFAULT: Cutter = Cutter {
        number: 1,
        size: FlatEndMillSize { diameter: Length::mm(6.0), flutes: 2, flute_length: Length::mm(22.0) },
    };

    /// The cutter as the toolpath takes it.
    ///
    /// # Errors
    ///
    /// The refusal of [`FlatEndMill::new`].
    pub fn mill(self) -> Result<FlatEndMill, InputRefusal> {
        FlatEndMill::new(self.size)
    }
}

/// The four heights of an operation, each a reference and an offset from it.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct OpHeights {
    /// Where the cutter travels between chains.
    pub clearance: HeightAt,
    /// Where it rises to between passes and plunges from.
    pub retract: HeightAt,
    /// The top of the material it cuts.
    pub top: HeightAt,
    /// The deepest it goes.
    pub bottom: HeightAt,
}

impl OpHeights {
    /// The heights of a fresh contour: clearance 10 mm and retract 5 mm over the stock, from the top of the stock down
    /// to the chain picked.
    pub const DEFAULT: OpHeights = OpHeights {
        clearance: HeightAt { from: HeightFrom::StockTop, offset: Length::mm(10.0) },
        retract: HeightAt { from: HeightFrom::StockTop, offset: Length::mm(5.0) },
        top: HeightAt { from: HeightFrom::StockTop, offset: Length::mm(0.0) },
        bottom: HeightAt { from: HeightFrom::Chain, offset: Length::mm(0.0) },
    };
}

/// A height: a reference and how far above it (below where negative).
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct HeightAt {
    /// What it is measured from.
    pub from: HeightFrom,
    /// How far above it.
    pub offset: Length,
}

/// What a height is measured from.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum HeightFrom {
    /// The top of the stock of the setup.
    StockTop,
    /// The plane of the chain picked.
    Chain,
    /// The zero of the setup.
    Zero,
}

/// The rates of an operation.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct OpRates {
    /// The feed along the cut and the leads, mm/min.
    pub cut: f64,
    /// The feed down into the material, mm/min.
    pub plunge: f64,
    /// The speed of the spindle, turns per minute, clockwise.
    pub spindle: f64,
}

impl OpRates {
    /// The rates of a fresh contour: 1000 mm/min along, 300 down, 18 000 rpm - a router's spindle and a feed a 6 mm
    /// cutter takes in wood.
    pub const DEFAULT: OpRates = OpRates { cut: 1000.0, plunge: 300.0, spindle: 18_000.0 };
}

/// How every pass is entered and left: one choice for both ends.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub enum OpLeads {
    /// Down onto the path and up off it.
    Direct,
    /// A quarter circle of this radius on the side of the air, in and out.
    Arc {
        /// The radius.
        radius: Length,
    },
}

impl ContourRecord {
    /// A fresh contour along `chain`, outside it, with the defaults of a router: the cutter, the heights and the rates
    /// of their `DEFAULT`, a pass half the diameter deep, arc leads of half the diameter, climb.
    #[must_use]
    pub fn of(chain: ChainTaken) -> ContourRecord {
        let half = Length::mm(Cutter::DEFAULT.size.diameter.mm / 2.0);
        ContourRecord {
            chain,
            side: ContourSide::Outside,
            cutter: Cutter::DEFAULT,
            heights: OpHeights::DEFAULT,
            step_down: half,
            rates: OpRates::DEFAULT,
            leads: OpLeads::Arc { radius: half },
            direction: Direction::Climb,
        }
    }

    /// Why the values of the record are not taken by the toolpath, or `None` ([`ContourRecord::job_values`]). The
    /// order of the heights needs the stock of the setup and is judged where the path is computed.
    #[must_use]
    pub fn values_refused(&self) -> Option<InputRefusal> {
        self.job_values().err()
    }

    /// THE VALUES OF THE RECORD AS THE TOOLPATH TAKES THEM, each made by its own maker: the one making of them, for
    /// the check of an operation, a file read and the path computed alike.
    ///
    /// # Errors
    ///
    /// The refusal of the first maker that refuses: the cutter, its number, the step, the feeds, the spindle, the
    /// leads.
    pub fn job_values(&self) -> Result<JobValues, InputRefusal> {
        let lead = match self.leads {
            OpLeads::Direct => Lead::Direct,
            OpLeads::Arc { radius } => Lead::Arc(LeadSize::new(radius)?),
        };
        Ok(JobValues {
            tool: self.cutter.mill()?,
            number: ToolNumber::new(self.cutter.number)?,
            step_down: StepDown::new(self.step_down)?,
            feeds: FeedTable { cut: Feed::new(self.rates.cut)?, plunge: Feed::new(self.rates.plunge)? },
            spindle: SpindleSpeed::new(self.rates.spindle)?,
            leads: Leads { lead_in: lead, lead_out: lead },
        })
    }
}

/// The values of a contour as the toolpath takes them ([`ContourRecord::job_values`]).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct JobValues {
    /// The cutter.
    pub tool: FlatEndMill,
    /// The number the controller knows it by.
    pub number: ToolNumber,
    /// How deep each pass cuts.
    pub step_down: StepDown,
    /// The feeds.
    pub feeds: FeedTable,
    /// The speed of the spindle.
    pub spindle: SpindleSpeed,
    /// The leads into and out of every pass.
    pub leads: Leads,
}

/// One operation of the section with its id.
#[derive(Clone, Copy, Debug)]
pub struct OperationEntry<'a> {
    /// The id.
    pub id: OperationId,
    /// The operation.
    pub op: &'a CamOperation,
}
