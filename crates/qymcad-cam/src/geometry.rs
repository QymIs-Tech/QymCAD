//! THE GEOMETRY OF AN OPERATION TOLD APART FROM ITS VALUES: what it was taken on (curves, flat areas, holes, the place
//! a
//! contour begins) and what it does there (heights, rates, leads, side). The one job owned here: an operation kind with
//! its geometry taken out - the form a template keeps - and the same kind given new geometry, so a template and the
//! record of the section stay one description ([`OperationKind`]). It is the rest of the accessors of the geometry in
//! `operation.rs` (`curves`, `holes`, `holes_mut`), kept apart by the length of that file.
//!
//! The law is split the same way: [`OperationKind::values_refused`] judges the values alone, the section's check of a
//! record judges the geometry. A blank taking is never in a section - its check refuses curves of no runs and no holes
//! (`CamRefusal::NoChain`, `CamRefusal::NoHoles`) - so it is only ever met in a template.

use qymcad_math::{Frame3, Length};

use crate::{
    CopyPick, CopyTaken, CurvesFrom, CurvesTaken, FaceRecord, FaceTo, FlatTaken, FlatsOf, HolesFrom, HolesTaken,
    OperationKind, PartCopyId,
};

/// WHAT AN OPERATION WAS TAKEN ON, whatever its kind: the one shape of the geometry a kind gives up and takes back.
#[derive(Clone, Debug, PartialEq)]
pub enum OpGeometry {
    /// Curves: every taking of a contour, a pocket, a chamfer; the one taking of a facing, a slot, an engraving, a
    /// V-carving.
    Curves(Vec<CurvesTaken>),
    /// Flat areas, each with its curves.
    Areas(Vec<FlatTaken>),
    /// Holes of a drilling, a boring, a thread milling.
    Holes(HolesTaken),
    /// The part a facing goes down to the top of ([`crate::FaceTo::TopOf`]).
    TopOf(PartCopyId),
    /// The parts a cut over their surface goes over whole.
    Parts(Vec<PartCopyId>),
}

/// Why geometry does not fit a kind: of another shape, or a count the kind does not take.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GeometryMisfit {
    /// Curves for holes, holes for curves, areas for either.
    OtherShape,
    /// A kind of one taking given none or several.
    NotOne {
        /// How many were given.
        given: usize,
    },
}

impl CurvesTaken {
    /// No curves of no part: what a template keeps in place of the curves of a kind of one taking.
    #[must_use]
    pub fn blank() -> CurvesTaken {
        CurvesTaken {
            part: PartCopyId::of_raw(0),
            plane: Frame3::WORLD,
            runs: Vec::new(),
            from: CurvesFrom::Copy(CopyTaken { imports: 0, picked: CopyPick::Edges(Vec::new()) }),
        }
    }
}

impl HolesTaken {
    /// No holes of no part ([`CurvesTaken::blank`] for holes).
    #[must_use]
    pub fn blank() -> HolesTaken {
        HolesTaken { part: PartCopyId::of_raw(0), holes: Vec::new(), from: HolesFrom::Copy { imports: 0 } }
    }

    /// THE DIAMETER every hole has, when they all have one within the weld: what a template step finds holes by on
    /// another part. `None` for no hole or for two sizes.
    #[must_use]
    pub fn one_diameter(&self) -> Option<Length> {
        let first = self.holes.first()?.diameter;
        let same = self.holes.iter().all(|hole| (hole.diameter.mm - first.mm).abs() <= qymcad_math::tol::WELD.mm);
        same.then_some(first)
    }
}

impl OperationKind {
    /// ITS GEOMETRY, as it was taken.
    #[must_use]
    pub fn geometry(&self) -> OpGeometry {
        match self {
            OperationKind::Flats(flats) => OpGeometry::Areas(flats.areas.clone()),
            OperationKind::Drill(drill) => OpGeometry::Holes(drill.holes.clone()),
            OperationKind::Bore(bore) => OpGeometry::Holes(bore.holes.clone()),
            OperationKind::Thread(thread) => OpGeometry::Holes(thread.holes.clone()),
            OperationKind::Face(FaceRecord { to: FaceTo::TopOf(part), .. }) => OpGeometry::TopOf(*part),
            OperationKind::Surface(surface) => match surface.way.curves() {
                Some(curves) => OpGeometry::Curves(vec![curves.clone()]),
                None => OpGeometry::Parts(surface.parts.clone()),
            },
            OperationKind::Contour(_)
            | OperationKind::Pocket(_)
            | OperationKind::Face(_)
            | OperationKind::Slot(_)
            | OperationKind::Engrave(_)
            | OperationKind::VCarve(_)
            | OperationKind::Chamfer(_) => OpGeometry::Curves(self.curves().into_iter().cloned().collect()),
        }
    }

    /// THE KIND WITH ITS GEOMETRY TAKEN OUT: one blank taking in place of its takings ([`CurvesTaken::blank`]) - a
    /// file of a pocket holds one taking at least, so a template of one reads back - the place a contour begins
    /// forgotten, flat areas left with none. Its values are kept as they are, so [`OperationKind::values_refused`] says
    /// the same of it.
    #[must_use]
    pub fn blanked(&self) -> OperationKind {
        let mut kind = self.clone();
        match &mut kind {
            OperationKind::Contour(contour) => {
                contour.curves = vec![CurvesTaken::blank()];
                contour.start = None;
            }
            OperationKind::Pocket(pocket) => {
                pocket.curves = vec![CurvesTaken::blank()];
                pocket.bottoms.clear();
            }
            OperationKind::Chamfer(chamfer) => chamfer.curves = vec![CurvesTaken::blank()],
            OperationKind::Flats(flats) => flats.areas.clear(),
            // down to a face or to the top of a part alike: the rule of the step of a template tells them apart
            OperationKind::Face(face) => face.to = FaceTo::Plane(CurvesTaken::blank()),
            OperationKind::Slot(slot) => slot.curves = CurvesTaken::blank(),
            OperationKind::Engrave(engrave) | OperationKind::VCarve(engrave) => engrave.curves = CurvesTaken::blank(),
            OperationKind::Surface(surface) => {
                surface.parts.clear();
                if let Some(curves) = surface.way.curves_mut() {
                    *curves = CurvesTaken::blank();
                }
            }
            OperationKind::Drill(drill) => drill.holes = HolesTaken::blank(),
            OperationKind::Bore(bore) => bore.holes = HolesTaken::blank(),
            OperationKind::Thread(thread) => thread.holes = HolesTaken::blank(),
        }
        kind
    }

    /// Whether it holds no geometry at all: what [`OperationKind::blanked`] leaves, and what a template asks.
    #[must_use]
    pub fn is_blank(&self) -> bool {
        *self == self.blanked()
    }

    /// THE KIND GIVEN `geometry` in place of its own, its values kept: a template step laid on the part picked.
    ///
    /// # Errors
    ///
    /// [`GeometryMisfit`]: holes for curves or the other way, areas for a kind of curves, a kind of one taking given
    /// none or several. Whether the curves close or cross is the section's check of the operation added.
    pub fn taking(&self, geometry: OpGeometry) -> Result<OperationKind, GeometryMisfit> {
        let mut kind = self.blanked();
        match geometry {
            OpGeometry::Curves(curves) => put_curves(&mut kind, curves)?,
            OpGeometry::Areas(areas) => {
                let OperationKind::Flats(flats) = &mut kind else { return Err(GeometryMisfit::OtherShape) };
                flats.areas = areas;
            }
            OpGeometry::Holes(holes) => match kind.holes_mut() {
                Some(held) => *held = holes,
                None => return Err(GeometryMisfit::OtherShape),
            },
            OpGeometry::Parts(parts) => {
                let OperationKind::Surface(surface) = &mut kind else { return Err(GeometryMisfit::OtherShape) };
                if surface.way.curves().is_some() {
                    return Err(GeometryMisfit::OtherShape);
                }
                surface.parts = parts;
            }
            OpGeometry::TopOf(part) => {
                let OperationKind::Face(face) = &mut kind else { return Err(GeometryMisfit::OtherShape) };
                face.to = FaceTo::TopOf(part);
            }
        }
        Ok(kind)
    }

    /// Whether the flat areas are found anew on the part as a whole (`FlatsOf::Every`), not picked.
    #[must_use]
    pub fn finds_its_own(&self) -> bool {
        matches!(self, OperationKind::Flats(flats) if flats.of == FlatsOf::Every)
    }
}

/// `curves` put into `kind`: all of them into a kind of several takings, the one into a kind of one.
fn put_curves(kind: &mut OperationKind, mut curves: Vec<CurvesTaken>) -> Result<(), GeometryMisfit> {
    let one = |curves: &mut Vec<CurvesTaken>| match curves.len() {
        1 => curves.pop().ok_or(GeometryMisfit::NotOne { given: 0 }),
        given => Err(GeometryMisfit::NotOne { given }),
    };
    match kind {
        OperationKind::Contour(contour) => contour.curves = curves,
        OperationKind::Pocket(pocket) => pocket.curves = curves,
        OperationKind::Chamfer(chamfer) => chamfer.curves = curves,
        OperationKind::Face(face) => face.to = FaceTo::Plane(one(&mut curves)?),
        OperationKind::Slot(slot) => slot.curves = one(&mut curves)?,
        OperationKind::Engrave(engrave) | OperationKind::VCarve(engrave) => engrave.curves = one(&mut curves)?,
        // a drawing is laid on the surface of the part it is drawn on
        OperationKind::Surface(surface) => {
            let given = one(&mut curves)?;
            surface.parts = vec![given.part];
            *surface.way.curves_mut().ok_or(GeometryMisfit::OtherShape)? = given;
        }
        OperationKind::Flats(_) | OperationKind::Drill(_) | OperationKind::Bore(_) | OperationKind::Thread(_) => {
            return Err(GeometryMisfit::OtherShape);
        }
    }
    Ok(())
}
