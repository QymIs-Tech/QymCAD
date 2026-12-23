//! WHERE THE TOOL OF ONE OPERATION IS TOUCHED OFF FOR ITS Z ZERO: as its setup says, at the zero as set, on the faced
//! floor, or on a face picked on a part. The one job owned here: that record of an operation, the level it stands at,
//! what the operator is to do for it, and the face that cannot be touched yet.

use std::collections::BTreeSet;

use qymcad_doc::NameId;
use qymcad_math::{Plane, Point3, tol};
use qymcad_phrase::{Key, key};
use qymcad_toolpath::FlatLevels;
use serde::{Deserialize, Serialize};

use crate::{
    Before, CamOperation, CamRefusal, CamSection, CopyCut, OpCut, OperationDraft, OperationId, OperationKind,
    PartCopyId, SetupId, SetupLaid, StockForm, SurfaceRecord, SurfaceWay, TakenFrom, ZeroHeight,
};

/// WHERE THE TOOL OF AN OPERATION IS TOUCHED OFF for its Z zero. Only the height moves: X and Y are the setup's.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub enum OpZero {
    /// Where its setup has every tool touched off ([`crate::Setup::zero_height`]).
    #[default]
    AsSetup,
    /// At the zero of the setup as it is set.
    AsSet,
    /// On the floor the facings before it left; at the zero as set while there are none.
    OnFaced,
    /// On a face of a part: the floor of a pocket cut before, a step.
    OnFace(TouchFace),
}

/// THE FACE A TOOL IS TOUCHED OFF ON, as it was picked: a face by its name, so it is found again on a part brought in
/// anew, never a bare point that would stay at an old height.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TouchFace {
    /// The part brought in it lies on: the frame the plane is kept in.
    pub part: PartCopyId,
    /// The count of the part's bringing in it was picked on ([`crate::ImportedPart::imports`]).
    pub imports: u32,
    /// The face.
    pub face: NameId,
    /// Its plane, in the frame of the part, the normal out of the material.
    pub plane: Plane,
}

impl TouchFace {
    /// The copy it was picked on.
    #[must_use]
    pub fn taken(self) -> TakenFrom {
        TakenFrom { part: self.part, imports: Some(self.imports) }
    }
}

impl OpZero {
    /// Whether it is as the setup says: what an operation keeps unwritten, so a file of none reads as before.
    pub(crate) fn is_as_setup(&self) -> bool {
        matches!(self, OpZero::AsSetup)
    }

    /// The face it is touched off on, if one was picked.
    #[must_use]
    pub fn face(self) -> Option<TouchFace> {
        match self {
            OpZero::OnFace(face) => Some(face),
            OpZero::AsSetup | OpZero::AsSet | OpZero::OnFaced => None,
        }
    }

    /// It with no geometry of a part: a face picked is the setup's word again, as a template holds it.
    #[must_use]
    pub fn blanked(self) -> OpZero {
        match self {
            OpZero::OnFace(_) => OpZero::AsSetup,
            OpZero::AsSetup | OpZero::AsSet | OpZero::OnFaced => self,
        }
    }
}

/// WHERE A TOOL IS TOUCHED OFF, resolved in its setup: the levels over the zero as set.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Touched {
    /// At the zero as set.
    AsSet,
    /// On the faced floor.
    OnFaced(f64),
    /// On the face picked.
    OnFace(f64),
}

/// WHAT THE OPERATOR DOES FOR THE Z ZERO OF AN OPERATION before its tool cuts. Every program of a setup reads one work
/// offset, so a zero set for one operation stands for the next until it is set again.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum TouchOff {
    /// Nothing but the zero as set: no operation before it moved it.
    AsSet,
    /// The zero as set is set again, an operation before having moved it.
    SetBack {
        /// How high the faced floor stands over that zero, mm: touched and given this Z, as the top the zero was set
        /// at is cut away; `None` while nothing is faced.
        faced: Option<f64>,
    },
    /// The faced floor is touched and made the zero.
    OnFaced,
    /// The face picked is touched and made the zero.
    OnFace {
        /// How high it stands over the zero of the setup as set, mm: what it is found on the part by.
        level: f64,
    },
}

/// Why the face a tool is touched off on cannot be taken: the operation is not cut until it is picked again. Its words
/// are those of [`CamRefusal::TouchFace`], which carries it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TouchFault {
    /// It was picked on an earlier copy of its part.
    OtherCopy,
    /// It does not look at the spindle.
    NotUp,
}

impl TouchFault {
    /// Its words.
    pub(crate) fn key(self) -> Key {
        match self {
            TouchFault::OtherCopy => key!("cam-touch-face-not-of-copy"),
            TouchFault::NotUp => key!("cam-touch-face-not-up"),
        }
    }
}

/// Why the face a tool is to be touched off on may not be there to touch.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TouchDoubt {
    /// No operation before cuts down to it: the material of the stock is still over it.
    Covered,
    /// A facing before went below it: it is cut away.
    CutAway,
}

/// An operation asked about where in the plan it stands.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ZeroIn {
    /// Its setup.
    pub setup: SetupId,
    /// What is cut before it.
    pub before: Before,
    /// Where it asks its tool touched off.
    pub zero: OpZero,
}

impl CamOperation {
    /// The operation kept under `id` as it asks its zero.
    #[must_use]
    pub fn zero_in(&self, id: OperationId) -> ZeroIn {
        ZeroIn { setup: self.setup, before: Before::Op(id), zero: self.zero }
    }
}

impl OperationDraft {
    /// The draft, to be cut `before`, as it asks its zero.
    #[must_use]
    pub fn zero_in(&self, before: Before) -> ZeroIn {
        ZeroIn { setup: self.setup, before, zero: self.zero }
    }
}

impl CamSection {
    /// Where `zero` has the tool of an operation touched off in its setup left as `laid`.
    ///
    /// # Errors
    ///
    /// [`CamRefusal::NoSuchSetup`], [`CamRefusal::NoSuchPart`], [`CamRefusal::TouchFace`] for a face of an
    /// earlier copy and for one that does not look at the spindle.
    fn touched(&self, setup: SetupId, laid: SetupLaid, zero: OpZero) -> Result<Touched, CamRefusal> {
        let on_faced = || laid.faced().map_or(Touched::AsSet, Touched::OnFaced);
        Ok(match zero {
            OpZero::AsSetup => match self.setup(setup).ok_or(CamRefusal::NoSuchSetup { setup })?.zero_height {
                ZeroHeight::AsSet => Touched::AsSet,
                ZeroHeight::OnFaced => on_faced(),
            },
            OpZero::AsSet => Touched::AsSet,
            OpZero::OnFaced => on_faced(),
            OpZero::OnFace(face) => Touched::OnFace(self.face_level(face, laid)?),
        })
    }

    /// How high `face` stands over the zero of the setup `laid`.
    fn face_level(&self, face: TouchFace, laid: SetupLaid) -> Result<f64, CamRefusal> {
        let part = self.part(face.part).ok_or(CamRefusal::NoSuchPart { part: face.part })?;
        if face.taken().of_other_copy(part) {
            return Err(CamRefusal::TouchFace { fault: TouchFault::OtherCopy });
        }
        // a face looking down or aside is one no tool set down along the Z of the setup can touch
        let out = laid.frame.rotation.inverse().apply_unit(part.placed.rotation.apply_unit(face.plane.normal));
        if out.get().z < 1.0 - tol::SAME_WAY {
            return Err(CamRefusal::TouchFace { fault: TouchFault::NotUp });
        }
        Ok(laid.in_setup(part.placed.point(face.plane.origin)).z)
    }

    /// THE SETUP LEFT AS `laid` WITH ITS AXES WHERE THE TOOL OF `zero` IS TOUCHED OFF: moved along Z onto the level
    /// touched, its stock measured from there. The one reading of every choice of the zero, for the path, the
    /// program and the sheet alike.
    ///
    /// # Errors
    ///
    /// Those of a face picked: gone, of an earlier copy, not looking at the spindle.
    pub(crate) fn zeroed(&self, setup: SetupId, laid: SetupLaid, zero: OpZero) -> Result<SetupLaid, CamRefusal> {
        Ok(match self.touched(setup, laid, zero)? {
            Touched::AsSet => laid,
            Touched::OnFaced(level) | Touched::OnFace(level) => laid.zero_at_level(level),
        })
    }

    /// WHAT THE OPERATOR DOES FOR THE Z ZERO OF THE OPERATION `at` before it is cut ([`TouchOff`]). An operation cut
    /// from the zero as set says so where one worked before it in the setup was touched off elsewhere: left unsaid,
    /// its tool would go down by the depth of the other zero into the part. `cut` names the copies cut then: before a
    /// later copy of operations cut copy by copy stand those after it in the plan too, cut at the copy before; asked
    /// of every copy, it is said where one of them needs it.
    ///
    /// # Errors
    ///
    /// Those of [`CamSection::measured_before`] and of a face picked.
    pub fn touched_off(&self, at: ZeroIn, cut: CopyCut) -> Result<TouchOff, CamRefusal> {
        let laid = self.measured_before(at.setup, at.before)?;
        Ok(match self.touched(at.setup, laid, at.zero)? {
            Touched::OnFaced(_) => TouchOff::OnFaced,
            Touched::OnFace(level) => TouchOff::OnFace { level },
            Touched::AsSet => {
                let before = self.cut_by_then(at, cut);
                if self.zero_moved_before(at.setup, before)? {
                    TouchOff::SetBack { faced: self.measured_before(at.setup, before)?.faced() }
                } else {
                    TouchOff::AsSet
                }
            }
        })
    }

    /// WHAT OF THE PLAN IS CUT BY THE TIME `at` IS CUT AT THE COPIES `cut`, the last of them asked of every copy: all
    /// above the first operation not begun yet. The operations cut copy by copy stand one after another in the plan, so
    /// what is cut by then is always its beginning.
    fn cut_by_then(&self, at: ZeroIn, cut: CopyCut) -> Before {
        let Before::Op(id) = at.before else { return at.before };
        let cuts = self.cuts_in(at.setup);
        let asked = |one: &OpCut| one.operation == id && (cut == CopyCut::Every || one.cut == cut);
        // one left out of the plan, or cut at every copy at once, stands where the plan has it
        let Some(place) = cuts.iter().rposition(asked) else { return at.before };
        let begun: BTreeSet<OperationId> = cuts.iter().take(place).map(|one| one.operation).collect();
        let next = self.worked_in(at.setup).find(|entry| !begun.contains(&entry.id));
        next.map_or(Before::End, |entry| Before::Op(entry.id))
    }

    /// Whether an operation worked in `setup` standing `before` was touched off elsewhere than at the zero as set: any
    /// of them, not the last alone - a program may be written of some of the operations of the setup, the one that set
    /// the zero back left out of it. A face counts whether it is found or not: it was to move the zero.
    fn zero_moved_before(&self, setup: SetupId, before: Before) -> Result<bool, CamRefusal> {
        let by_setup = self.setup(setup).ok_or(CamRefusal::NoSuchSetup { setup })?.zero_height;
        for entry in self.worked_in(setup).take_while(|entry| before != Before::Op(entry.id)) {
            let on_faced = match entry.op.zero {
                OpZero::OnFace(_) => return Ok(true),
                OpZero::AsSet => false,
                OpZero::OnFaced => true,
                OpZero::AsSetup => by_setup == ZeroHeight::OnFaced,
            };
            if on_faced && self.measured_before(setup, Before::Op(entry.id))?.faced().is_some() {
                return Ok(true);
            }
        }
        Ok(false)
    }

    /// WHY THE FACE THE TOOL OF `at` IS TOUCHED OFF ON MAY NOT BE THERE TO TOUCH; `None` where it may, for an
    /// operation touched off on no face, and for a stock that is no solid block - a casting or a rest of another setup
    /// may have it bare from the start. A cut before it that leaves a floor of its part at its level is taken to
    /// uncover it ([`CamSection::floors_at`]).
    #[must_use]
    pub fn touch_doubted(&self, at: ZeroIn) -> Option<TouchDoubt> {
        let face = at.zero.face()?;
        let laid = self.measured_before(at.setup, at.before).ok()?;
        let level = self.face_level(face, laid).ok()?;
        if level > laid.left_top + tol::HELD.mm {
            return laid.faced().map(|_| TouchDoubt::CutAway);
        }
        let solid = matches!(laid.form, StockForm::Block | StockForm::Bar(_));
        if !solid || level >= laid.left_top - tol::HELD.mm {
            return None;
        }
        let floor = FloorAt { setup: at.setup, part: face.part, laid, level };
        let mut before = self.worked_in(at.setup).take_while(|entry| at.before != Before::Op(entry.id));
        let uncovered = before.any(|entry| self.floors_at(&entry.op.kind, floor));
        (!uncovered).then_some(TouchDoubt::Covered)
    }

    /// THE OPERATIONS WHOSE FACE TO TOUCH OFF ON MAY NOT BE THERE ([`CamSection::touch_doubted`]), in the order of the
    /// plan.
    #[must_use]
    pub fn touches_doubted(&self) -> Vec<Doubted> {
        let doubt = |entry: crate::OperationEntry<'_>| {
            let doubt = self.touch_doubted(entry.op.zero_in(entry.id))?;
            Some(Doubted { operation: entry.id, doubt })
        };
        self.worked().filter_map(doubt).collect()
    }

    /// Whether `kind` leaves a floor of the part of `at` at its level: a cut whose bottom stands there, a hole that
    /// ends or opens there - the floor of a counterbore. A cut going deeper runs past the face and leaves what lies on
    /// it: an outline cut through the stock uncovers no pocket. A facing goes over the whole stock.
    fn floors_at(&self, kind: &OperationKind, at: FloorAt) -> bool {
        let there = |z: f64| (z - at.level).abs() <= tol::HELD.mm;
        if let Some(holes) = kind.holes() {
            let Some(part) = self.part(holes.part).filter(|_| holes.part == at.part) else { return false };
            let height = |place: Point3| at.laid.in_setup(part.placed.point(place)).z;
            return holes
                .holes
                .iter()
                .any(|hole| there(height(hole.top)) || there(height(hole.top + hole.down.get() * hole.depth.mm)));
        }
        let over_all = match kind {
            OperationKind::Face(_) => true,
            OperationKind::Contour(_)
            | OperationKind::Pocket(_)
            | OperationKind::Flats(_)
            | OperationKind::Slot(_)
            | OperationKind::Drill(_)
            | OperationKind::Bore(_)
            | OperationKind::Thread(_) => false,
            OperationKind::Surface(surface) => return self.roughed_floor(surface, at),
            OperationKind::Engrave(_) | OperationKind::VCarve(_) | OperationKind::Chamfer(_) => return false,
        };
        let on_part = kind.curves().into_iter().enumerate().filter(|(_, curves)| over_all || curves.part == at.part);
        let mut levels = on_part.filter_map(|(place, curves)| {
            Some(self.height_refs(at.setup, curves).ok()?.level(kind.bottom_over(place)?))
        });
        levels.any(there)
    }

    /// Whether `surface` leaves the floor `at` bare: a roughing of that part that cuts its level floors at layers of
    /// their own, leaves nothing on them and goes as deep. A finishing takes what a roughing left and uncovers none.
    fn roughed_floor(&self, surface: &SurfaceRecord, at: FloorAt) -> bool {
        let SurfaceWay::Rough(way) = &surface.way else { return false };
        let bare = way.flats == FlatLevels::Cut && way.leave_floors.unwrap_or(surface.leave).mm <= tol::HELD.mm;
        let refs = self.surface_refs(at.setup, &surface.parts);
        let deep = refs.is_ok_and(|refs| refs.level(surface.heights.bottom) <= at.level + tol::HELD.mm);
        bare && surface.parts.contains(&at.part) && deep
    }
}

/// A floor looked for among the cuts of a setup.
#[derive(Clone, Copy)]
struct FloorAt {
    /// The setup.
    setup: SetupId,
    /// The part whose floor it is.
    part: PartCopyId,
    /// The setup as the operation touched off there finds it.
    laid: SetupLaid,
    /// Its height over the zero of the setup as set, mm.
    level: f64,
}

/// An operation whose tool is touched off on a face that may not be there to touch.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Doubted {
    /// The operation.
    pub operation: OperationId,
    /// Why it may not.
    pub doubt: TouchDoubt,
}
