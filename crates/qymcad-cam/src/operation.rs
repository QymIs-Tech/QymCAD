//! The operations of a setup: what it cuts, each a record of its kind with the values it was asked with. The one job
//! owned here: the shape of a record and the check of its own values (a closed chain of exact curves, a cutter that
//! cuts, a step, rates and leads their makers take), so a file read and an operation applied hold the same law. The
//! values are kept as plain numbers and turned into the checked types of `qymcad-toolpath` where they are checked and
//! where a path is computed.

use qymcad_doc::Name;
use qymcad_math::Length;
use qymcad_toolpath::{Coolant, CutterUse, InputRefusal, RunOut, SpindleSpeed, SpindleTurn, ToolDiameter, ToolNumber};
use serde::{Deserialize, Serialize};

use crate::records::ChainAge;
use crate::values::overcut_taken;
use crate::{
    CamTool, CamToolId, ContourRecord, CopiesOrder, CurvesTaken, HeightAt, JobValues, OpCopies, OpHeights, OperationId,
    PartCopyId, PocketRecord, SetupId,
};

/// An operation of a setup.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct CamOperation {
    /// The setup it is cut in: its zero and its stock.
    pub setup: SetupId,
    /// The name the person gave it; `None`: shown by its kind and its place in the plan.
    pub name: Option<Name>,
    /// The tool it cuts with, of the table of tools of the section.
    pub tool: CamToolId,
    /// What it does.
    pub kind: OperationKind,
    /// What cools its cut; written only where it is on, so a file of no coolant reads in a build that knows none.
    #[serde(default, skip_serializing_if = "is_off")]
    pub coolant: Coolant,
    /// The way the spindle turns as it cuts (`M3`, `M4`); climb and conventional are told from it. Written only where
    /// it turns counter-clockwise, so a file of the usual turn reads in a build that knows none.
    #[serde(default, skip_serializing_if = "is_clockwise")]
    pub turn: SpindleTurn,
    /// Where it is cut again; written only for copies, so a file of none reads as before.
    #[serde(default, skip_serializing_if = "OpCopies::is_one")]
    pub copies: OpCopies,
    /// Where its tool is touched off for its Z zero; written only where it is not as its setup says.
    #[serde(default, skip_serializing_if = "crate::OpZero::is_as_setup")]
    pub zero: crate::OpZero,
    /// How its copies stand among those of the operations next to it; written only for whole parts.
    #[serde(default, skip_serializing_if = "CopiesOrder::is_each")]
    pub order: CopiesOrder,
}

/// Whether `coolant` is off.
#[expect(clippy::trivially_copy_pass_by_ref, reason = "the shape `skip_serializing_if` calls")]
fn is_off(coolant: &Coolant) -> bool {
    *coolant == Coolant::Off
}

/// Whether `turn` is the usual clockwise one.
#[expect(clippy::trivially_copy_pass_by_ref, reason = "the shape `skip_serializing_if` calls")]
pub(crate) fn is_clockwise(turn: &SpindleTurn) -> bool {
    *turn == SpindleTurn::Clockwise
}

/// AN OPERATION AS IT IS ASKED: the tool it cuts with as a whole, not yet of the table; the operation that adds it
/// finds the tool in the table or puts it in ([`crate::CamSection`]) and keeps the operation naming it by id. What a
/// path is computed from, for an operation asked and one held alike ([`crate::CamSection::draft`]).
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct OperationDraft {
    /// The setup it is cut in.
    pub setup: SetupId,
    /// The name the person gave it.
    pub name: Option<Name>,
    /// The tool it cuts with.
    pub tool: CamTool,
    /// What it does.
    pub kind: OperationKind,
    /// What cools its cut.
    pub coolant: Coolant,
    /// The way the spindle turns as it cuts.
    pub turn: SpindleTurn,
    /// Where it is cut again.
    pub copies: OpCopies,
    /// Where its tool is touched off for its Z zero.
    pub zero: crate::OpZero,
}

impl OperationDraft {
    /// The operation the draft is, cutting with the tool of the table `tool`, its copies in the usual order: the order
    /// is asked with the copies alone ([`crate::RecordOp::ChangeCopies`]).
    #[must_use]
    pub fn operation(self, tool: CamToolId) -> CamOperation {
        CamOperation {
            setup: self.setup,
            name: self.name,
            tool,
            kind: self.kind,
            coolant: self.coolant,
            turn: self.turn,
            copies: self.copies,
            order: CopiesOrder::default(),
            zero: self.zero,
        }
    }
}

impl CamOperation {
    /// The operation as it would be asked, cutting with the whole tool `tool` its id names.
    #[must_use]
    pub fn asked_with(&self, tool: CamTool) -> OperationDraft {
        OperationDraft {
            setup: self.setup,
            name: self.name.clone(),
            tool,
            kind: self.kind.clone(),
            coolant: self.coolant,
            turn: self.turn,
            copies: self.copies.clone(),
            zero: self.zero,
        }
    }

    /// The copies it was taken from, whatever its kind: each part it cuts and the bringing in of that part, and the one
    /// its tool is touched off on.
    #[must_use]
    pub fn taken(&self) -> Vec<TakenFrom> {
        self.kind.taken().into_iter().chain(self.zero.face().map(crate::TouchFace::taken)).collect()
    }

    /// The parts of the copies it was taken from, each once, in the order taken.
    #[must_use]
    pub fn parts(&self) -> Vec<PartCopyId> {
        parts_of(self.taken())
    }
}

/// The parts of `taken`, each once, in the order taken.
fn parts_of(taken: Vec<TakenFrom>) -> Vec<PartCopyId> {
    let mut parts: Vec<PartCopyId> = Vec::new();
    for taken in taken {
        if !parts.contains(&taken.part) {
            parts.push(taken.part);
        }
    }
    parts
}

impl OperationKind {
    /// The parts whose copies the operation cuts, each once, in the order taken: of an operation held and of one
    /// drafted by a tool alike.
    #[must_use]
    pub fn parts(&self) -> Vec<PartCopyId> {
        parts_of(self.taken())
    }

    /// THE COPIES THE OPERATION WAS TAKEN FROM, whatever its kind, in the order taken: the part of each and the
    /// bringing in of that part - one for all but a contour, a pocket and flat areas, taken of one part or several.
    #[must_use]
    pub fn taken(&self) -> Vec<TakenFrom> {
        match self {
            OperationKind::Face(face) => vec![face.to.taken()],
            OperationKind::Surface(surface) => surface.taken(),
            OperationKind::Contour(_)
            | OperationKind::Pocket(_)
            | OperationKind::Flats(_)
            | OperationKind::Slot(_)
            | OperationKind::Engrave(_)
            | OperationKind::VCarve(_)
            | OperationKind::Chamfer(_) => self.curves().into_iter().map(CurvesTaken::taken).collect(),
            OperationKind::Drill(_) | OperationKind::Bore(_) | OperationKind::Thread(_) => {
                self.holes().map(crate::HolesTaken::taken).into_iter().collect()
            }
        }
    }

    /// The holes it goes down or round, as taken: of a drilling, a boring and a thread milling; `None` of the others.
    #[must_use]
    pub fn holes(&self) -> Option<&crate::HolesTaken> {
        match self {
            OperationKind::Drill(drill) => Some(&drill.holes),
            OperationKind::Bore(bore) => Some(&bore.holes),
            OperationKind::Thread(thread) => Some(&thread.holes),
            OperationKind::Contour(_)
            | OperationKind::Pocket(_)
            | OperationKind::Flats(_)
            | OperationKind::Face(_)
            | OperationKind::Slot(_)
            | OperationKind::Engrave(_)
            | OperationKind::VCarve(_)
            | OperationKind::Chamfer(_)
            | OperationKind::Surface(_) => None,
        }
    }

    /// The holes it goes down or round, to be taken again; `None` of the others.
    #[must_use]
    pub fn holes_mut(&mut self) -> Option<&mut crate::HolesTaken> {
        match self {
            OperationKind::Drill(drill) => Some(&mut drill.holes),
            OperationKind::Bore(bore) => Some(&mut bore.holes),
            OperationKind::Thread(thread) => Some(&mut thread.holes),
            OperationKind::Contour(_)
            | OperationKind::Pocket(_)
            | OperationKind::Flats(_)
            | OperationKind::Face(_)
            | OperationKind::Slot(_)
            | OperationKind::Engrave(_)
            | OperationKind::VCarve(_)
            | OperationKind::Chamfer(_)
            | OperationKind::Surface(_) => None,
        }
    }

    /// The curves it runs along or clears inside, as taken: every taking of a contour and of a pocket, the one of
    /// another, every face of flat areas, none of a drilling.
    #[must_use]
    pub fn curves(&self) -> Vec<&CurvesTaken> {
        match self {
            OperationKind::Contour(contour) => contour.curves.iter().collect(),
            OperationKind::Pocket(pocket) => pocket.curves.iter().collect(),
            OperationKind::Flats(flats) => flats.areas.iter().map(|area| &area.curves).collect(),
            OperationKind::Face(face) => face.to.curves().into_iter().collect(),
            OperationKind::Slot(slot) => vec![&slot.curves],
            OperationKind::Engrave(engrave) | OperationKind::VCarve(engrave) => vec![&engrave.curves],
            OperationKind::Chamfer(chamfer) => chamfer.curves.iter().collect(),
            OperationKind::Surface(surface) => surface.way.curves().into_iter().collect(),
            OperationKind::Drill(_) | OperationKind::Bore(_) | OperationKind::Thread(_) => Vec::new(),
        }
    }

    /// The curves it runs along or clears inside ([`OperationKind::curves`]), to be taken again one by one; none of
    /// flat areas, found anew as a whole.
    pub fn curves_mut(&mut self) -> &mut [CurvesTaken] {
        match self {
            OperationKind::Contour(contour) => &mut contour.curves,
            OperationKind::Pocket(pocket) => &mut pocket.curves,
            OperationKind::Face(face) => face.to.curves_mut().map_or(&mut [], core::slice::from_mut),
            OperationKind::Slot(slot) => core::slice::from_mut(&mut slot.curves),
            OperationKind::Engrave(engrave) | OperationKind::VCarve(engrave) => {
                core::slice::from_mut(&mut engrave.curves)
            }
            OperationKind::Chamfer(chamfer) => &mut chamfer.curves,
            OperationKind::Surface(surface) => surface.way.curves_mut().map_or(&mut [], core::slice::from_mut),
            OperationKind::Flats(_) | OperationKind::Drill(_) | OperationKind::Bore(_) | OperationKind::Thread(_) => {
                &mut []
            }
        }
    }

    /// The job the operation asks of its cutter ([`CutterShape::serves`](qymcad_toolpath::CutterShape::serves)): a
    /// contour, a slot and a boring walls, a pocket and flat areas floors, a facing an open top, an engraving a line,
    /// a drilling holes, a V-carving and a chamfer the flanks of a cone, a thread milling a thread.
    #[must_use]
    pub fn cutter_use(&self) -> CutterUse {
        match self {
            OperationKind::Contour(_) | OperationKind::Slot(_) | OperationKind::Bore(_) => CutterUse::Wall,
            OperationKind::Thread(_) => CutterUse::Thread,
            OperationKind::Pocket(_) | OperationKind::Flats(_) => CutterUse::Floor,
            OperationKind::Face(_) => CutterUse::Top,
            OperationKind::Engrave(_) => CutterUse::Engrave,
            OperationKind::Drill(_) => CutterUse::Hole,
            OperationKind::Surface(surface) => surface.way.cutter_use(),
            OperationKind::VCarve(_) | OperationKind::Chamfer(_) => CutterUse::Flank,
        }
    }
}

/// The copy an operation was taken from: its part and the count of its bringing in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TakenFrom {
    /// The part brought in whose copy it was taken on.
    pub part: PartCopyId,
    /// The count of the part's bringing in the copy was taken from ([`crate::ImportedPart::imports`]); `None` for what
    /// lies on no copy but on the part (the curves of a sketch), stale on none.
    pub imports: Option<u32>,
}

impl TakenFrom {
    /// Whether it was taken from another copy than the one `part` holds now: the one rule of what is stale.
    #[must_use]
    pub fn of_other_copy(self, part: &crate::ImportedPart) -> bool {
        self.imports.is_some_and(|imports| imports != part.imports)
    }
}

/// What a cut of an end mill along a chain keeps, whatever its kind: what its tool reads of it.
#[derive(Clone, Copy, Debug)]
pub struct CutView<'a> {
    /// The curves it runs along or clears inside: the first taking of several, all of them at one level; the highest of
    /// flat areas, each at its own.
    pub curves: &'a CurvesTaken,
    /// The four heights.
    pub heights: OpHeights,
    /// How far under its bottom it goes.
    pub overcut: Length,
}

impl<'a> CutView<'a> {
    /// A cut that goes no lower than its bottom.
    fn to_bottom(curves: &'a CurvesTaken, heights: OpHeights) -> CutView<'a> {
        CutView { curves, heights, overcut: Length::mm(0.0) }
    }

    /// Its heights with the bottom as low as the cutter goes.
    #[must_use]
    pub fn under(&self) -> OpHeights {
        self.heights.deeper(self.overcut)
    }
}

/// The tool an operation is cut with, as a program names it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ToolValues {
    /// The number the controller knows it by.
    pub number: ToolNumber,
    /// Its cutting diameter.
    pub diameter: ToolDiameter,
    /// The speed of the spindle.
    pub spindle: SpindleSpeed,
}

impl OperationKind {
    /// The cut of an end mill by curves the operation is - a contour, a pocket, flat areas, a facing, a
    /// slot - or `None` for a drilling, an engraving, a V-carving and a chamfer, whose depth their cone tells.
    #[must_use]
    pub fn cut(&self) -> Option<CutView<'_>> {
        match self {
            OperationKind::Contour(contour) => contour.curves.first().map(|curves| CutView {
                curves,
                heights: contour.heights,
                overcut: contour.overcut,
            }),
            OperationKind::Pocket(pocket) => {
                pocket.curves.first().map(|curves| CutView::to_bottom(curves, pocket.heights))
            }
            OperationKind::Flats(flats) => {
                flats.areas.first().map(|area| CutView::to_bottom(&area.curves, flats.heights))
            }
            OperationKind::Face(face) => face.to.curves().map(|curves| CutView::to_bottom(curves, face.heights)),
            OperationKind::Slot(slot) => {
                Some(CutView { curves: &slot.curves, heights: slot.heights, overcut: slot.overcut })
            }
            OperationKind::Drill(_)
            | OperationKind::Bore(_)
            | OperationKind::Thread(_)
            | OperationKind::Engrave(_)
            | OperationKind::VCarve(_)
            | OperationKind::Chamfer(_)
            | OperationKind::Surface(_) => None,
        }
    }

    /// The lowest the cutter goes over the taking of the place `place` in [`OperationKind::curves`], over its own
    /// curves; `None` where [`OperationKind::cut`] is.
    #[must_use]
    pub fn bottom_over(&self, place: usize) -> Option<HeightAt> {
        if let OperationKind::Pocket(pocket) = self {
            return Some(pocket.bottom_over(place));
        }
        self.cut().map(|cut| cut.under().bottom)
    }

    /// THE TOOL OF THE OPERATION AS A PROGRAM NAMES IT, cutting with `tool`, whatever its kind: its number, diameter
    /// and spindle, each made by its maker.
    ///
    /// # Errors
    ///
    /// The refusal of the first maker that refuses.
    pub fn tool(&self, tool: &CamTool) -> Result<ToolValues, InputRefusal> {
        match self {
            OperationKind::Contour(contour) => contour.job_values(tool).map(end_mill_values),
            OperationKind::Pocket(pocket) => pocket.job_values(tool).map(end_mill_values),
            OperationKind::Flats(flats) => flats.job_values(tool).map(end_mill_values),
            OperationKind::Face(face) => face.job_values(tool).map(end_mill_values),
            OperationKind::Slot(slot) => slot.job_values(tool).map(end_mill_values),
            OperationKind::Engrave(engrave) => engrave.job_values(tool).map(end_mill_values),
            OperationKind::VCarve(carve) => carve.carve_values(tool).map(end_mill_values),
            OperationKind::Chamfer(chamfer) => chamfer.job_values(tool).map(end_mill_values),
            OperationKind::Surface(surface) => surface.job_values(tool).map(end_mill_values),
            OperationKind::Drill(drill) => drill.values(tool).and_then(|values| {
                Ok(ToolValues {
                    number: values.number,
                    diameter: ToolDiameter::new(values.cutter.diameter())?,
                    spindle: values.spindle,
                })
            }),
            OperationKind::Bore(bore) => bore.job_values(tool).map(end_mill_values),
            OperationKind::Thread(thread) => thread.values(tool).and_then(|values| {
                Ok(ToolValues {
                    number: values.number,
                    diameter: ToolDiameter::new(values.tool.size().diameter)?,
                    spindle: values.spindle,
                })
            }),
        }
    }

    /// Why the shape of the operation is not taken, cutting with `tool`, or `None`: a loop of a contour or a pocket
    /// that does not close, two that cross, runs of an engraving that do not read, holes of a drilling of no one drill.
    /// One kept by the section is not weighed for loops that cross: its path refuses them, and the rest of the section
    /// is read on.
    #[must_use]
    pub(crate) fn shape_refused(&self, tool: &CamTool, age: ChainAge) -> Option<crate::CamRefusal> {
        let refused = |curves: &CurvesTaken| match age {
            ChainAge::Current => curves.regions().err(),
            ChainAge::Kept => curves.loops().err(),
        };
        match self {
            OperationKind::Contour(ContourRecord { curves, .. })
            | OperationKind::Pocket(PocketRecord { curves, .. })
            | OperationKind::Chamfer(crate::ChamferRecord { curves, .. })
                if curves.is_empty() =>
            {
                Some(crate::CamRefusal::NoChain)
            }
            OperationKind::Contour(ContourRecord { curves, .. })
            | OperationKind::Chamfer(crate::ChamferRecord { curves, .. }) => {
                curves.iter().find_map(|curves| curves.round_refused(age))
            }
            OperationKind::Pocket(pocket) => pocket.curves.iter().find_map(refused),
            OperationKind::Flats(flats) => {
                flats.areas.iter().find_map(|area| refused(&area.curves)).or_else(|| flats.shape_refused())
            }
            OperationKind::Face(face) => face.to.curves().and_then(refused),
            OperationKind::Slot(slot) => slot.curves.contours().err(),
            OperationKind::Drill(drill) => drill.holes_refused(tool),
            OperationKind::Bore(crate::BoreRecord { holes, .. })
            | OperationKind::Thread(crate::ThreadRecord { holes, .. }) => {
                holes.holes.is_empty().then_some(crate::CamRefusal::Value { value: InputRefusal::NoHoles })
            }
            OperationKind::Engrave(engrave) => engrave.curves.contours().err(),
            OperationKind::Surface(surface) => surface.shape_refused(),
            OperationKind::VCarve(carve) => refused(&carve.curves),
        }
    }

    /// Why the values of the operation are not taken by the toolpath, cutting with `tool`, or `None`: those of a cut
    /// ([`JobValues`]) with the leads of a contour, the way down, and the stepover of a pocket and of a facing
    /// against its cutter, those of a drilling. What needs the stock of the setup - the order of the heights - is
    /// judged where the path is computed.
    #[must_use]
    pub fn values_refused(&self, tool: &CamTool) -> Option<InputRefusal> {
        match self {
            OperationKind::Contour(contour) => {
                contour.job_values(tool).and_then(|values| contour.walls_refused(values.tool)).err()
            }
            OperationKind::Pocket(pocket) => {
                let walls = |values: JobValues| values.tool.keeps_off(pocket.stock_to_leave);
                let refused = pocket.job_values(tool).and_then(walls).err();
                let refused = refused.or_else(|| pocket.stepover(tool).err()).or_else(|| pocket.finishing(tool).err());
                refused.or_else(|| pocket.entry.entry().err()).or_else(|| pocket.leads.leads().err())
            }
            OperationKind::Flats(flats) => flats.refused(tool),
            OperationKind::Face(face) => {
                let refused = face.job_values(tool).err().or_else(|| face.stepover(tool).err());
                refused.or_else(|| RunOut::new(face.run_out).err())
            }
            OperationKind::Slot(slot) => {
                let refused = slot.job_values(tool).and_then(|_| overcut_taken(slot.overcut)).err();
                let refused = refused.or_else(|| slot.wide(tool).err());
                refused.or_else(|| slot.entry.entry().err())
            }
            OperationKind::Drill(drill) => drill.values(tool).err(),
            OperationKind::Bore(bore) => bore.job_values(tool).err(),
            OperationKind::Thread(thread) => thread.values(tool).err(),
            OperationKind::Engrave(engrave) => engrave.job_values(tool).err(),
            OperationKind::VCarve(carve) => carve.carve_values(tool).err(),
            OperationKind::Surface(surface) => surface.values_refused(tool),
            OperationKind::Chamfer(chamfer) => chamfer.job_values(tool).err(),
        }
    }

    /// The refusal of an operation taken from an earlier copy of its part than the one held now.
    #[must_use]
    pub fn stale(&self) -> crate::CamRefusal {
        match self {
            OperationKind::Contour(_)
            | OperationKind::Pocket(_)
            | OperationKind::Flats(_)
            | OperationKind::Face(_)
            | OperationKind::Slot(_)
            | OperationKind::Engrave(_)
            | OperationKind::VCarve(_)
            | OperationKind::Chamfer(_)
            | OperationKind::Surface(_) => crate::CamRefusal::ChainNotOfCopy,
            OperationKind::Drill(_) | OperationKind::Bore(_) | OperationKind::Thread(_) => {
                crate::CamRefusal::HolesNotOfCopy
            }
        }
    }
}

/// The tool of the values of a cut of an end mill.
fn end_mill_values(values: JobValues) -> ToolValues {
    ToolValues { number: values.number, diameter: values.tool.diameter(), spindle: values.spindle }
}

/// What an operation does. One variant per strategy.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum OperationKind {
    /// The 2D contour: the cutter run outside or inside a closed chain, level by level.
    Contour(ContourRecord),
    /// The 2D pocket: the material inside a closed outline cleared ring by ring round its islands, level by level.
    Pocket(PocketRecord),
    /// The flat areas of parts, each cleared at its own level, keeping off what stands over it.
    Flats(crate::FlatsRecord),
    /// The facing: the whole top of the stock taken off down to the level of a face, in straight rows.
    Face(crate::FaceRecord),
    /// Holes drilled, in cycles, by the shortest way between them.
    Drill(crate::DrillRecord),
    /// A slot as wide as the cutter along curves that close or not, level by level.
    Slot(crate::SlotRecord),
    /// The curves of a sketch cut along by the centre of the cutter: lines, outlines, text.
    Engrave(crate::EngraveRecord),
    /// The regions the curves of a sketch close carved by the flanks of a cone, each place as deep as its stroke is
    /// wide: letters, outlines.
    VCarve(crate::EngraveRecord),
    /// A chamfer along the edges at the top of the walls of a part, cut by the flanks of a cone.
    Chamfer(crate::ChamferRecord),
    /// Round holes bored with an end mill down a helix: wider than any drill at hand, or to a size.
    Bore(crate::BoreRecord),
    /// Inner threads milled in holes with a thread mill round a helix of their pitch.
    Thread(crate::ThreadRecord),
    /// A cut over the surface of parts: roughing by layers, waterline, parallel rows, a drawing projected, a pencil.
    Surface(crate::SurfaceRecord),
}

/// One operation of the section with its id.
#[derive(Clone, Copy, Debug)]
pub struct OperationEntry<'a> {
    /// The id.
    pub id: OperationId,
    /// The operation.
    pub op: &'a CamOperation,
}
