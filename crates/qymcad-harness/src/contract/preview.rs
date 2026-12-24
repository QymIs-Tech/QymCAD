//! THE PREVIEW OF A TOOL, read as the window holds it: the body a kernel trial would land, measured as a shown body
//! is, or, for a change shown as the pending revision, the document as the view shows it. A preview follows the value
//! typed (two values, two previews), and what it shows is what Apply builds (volume, faces and edges of the body).

use qymcad_ops::Preview;
use qymcad_tool::{BodyOutcome, FieldKey, Outcome};

use super::flow::Run;
use qymcad_doc::DocKey;
use qymcad_math::{Box3, Point3, Vec3};
use qymcad_raster::{Overlay, OverlayList, OverlayRole, Space};
use qymcad_rebuild::DatumPlace;

use super::PointFault;
use super::points::{Done, unless};
use crate::check::StepKind;
use crate::error::DriverError;
use crate::measure::{
    BodyKind, Faced, Mismatch, areas_agree, body_measures, measure_faced, measure_like, measures_agree, solids_together,
};

/// How far apart two values must stand to show two previews: past the tolerance the judge takes as one number.
const ONE_PLACE: f64 = qymcad_math::tol::VALUE;

/// How much a second value differs from the first for the preview to follow it: half again the first, or half of
/// it, or one more where neither is taken by the field.
const SECOND_SHARE: f64 = 1.5;

/// What the preview of the tool in hand shows.
#[derive(Clone, Debug, PartialEq)]
enum Shown {
    /// The body a kernel trial would land, with the area of each face: a split laid lower holds the volume, the faces
    /// and the box of one laid higher, and its pieces differ.
    Body(Faced),
    /// The datum the tool draws before Enter: its lines in the world (a datum is no body and no pending revision).
    Datum {
        /// The polylines drawn.
        lines: Vec<Vec<Point3>>,
    },
    /// The document as the view shows it while the change is pending, with the key of the revision shown.
    Pending {
        /// The view measured.
        measured: Option<Outcome>,
        /// The revision shown.
        key: DocKey,
    },
}

impl Run<'_> {
    /// A PREVIEW SHOWS after the ordinary clicks, and it follows the value: the first typical value and a second value
    /// typed in turn show two different previews.
    pub(super) fn preview(&mut self) -> Result<Done, DriverError> {
        self.ordinary()?;
        if !self.tries_typed_only() && self.preview_shown()?.is_none() {
            self.down()?;
            return Ok(Done::of(vec![PointFault::NoPreview]));
        }
        let typed = self.typed_case();
        let mut faults = Vec::new();
        // The value is checked in the background: the document takes no step of it until Apply.
        let steps = |driver: &crate::driver::Driver| driver.undo_steps().ok();
        let before = steps(self.driver);
        if let Some(case) = typed {
            let second = self.second_value(&case.field, case.typical);
            self.type_number(&case.field, case.typical)?;
            let one = self.preview_shown()?;
            self.type_number(&case.field, second)?;
            let other = self.preview_shown()?;
            faults.extend(unless((one.is_none() || other.is_none()).then_some(PointFault::NoPreview)));
            faults.extend(unless((one.is_some() && one == other).then_some(PointFault::PreviewStill)));
        }
        faults.extend(unless((steps(self.driver) != before).then_some(PointFault::StepBeforeApply)));
        self.down()?;
        Ok(Done::of(faults))
    }

    /// WHAT THE PREVIEW SHOWS IS WHAT APPLY BUILDS: after the ordinary clicks the preview is read, Apply is pressed,
    /// and a body the part shows after it has the preview's volume, faces and edges; a change shown as the pending
    /// revision shows after Apply what it showed before.
    pub(super) fn preview_is_result(&mut self) -> Result<Done, DriverError> {
        let before = self.ordinary()?;
        if self.tries_typed_only() {
            // a drawing with no box (a point) has laid its shape by its click and tried nothing
            let Some(case) = self.typed_case() else {
                self.down()?;
                return Ok(Done::of(Vec::new()));
            };
            self.type_number(&case.field, case.typical)?;
            let shown = self.preview_shown()?;
            // the shape is laid already: the size typed is applied by Enter in its box
            let done = self.driver.enter();
            self.watched("applied", StepKind::Edit, done)?;
            self.down()?;
            return Ok(Done::of(self.preview_agrees(shown)));
        }
        let shown = self.preview_shown()?;
        self.apply(&before)?;
        self.down()?;
        Ok(Done::of(self.preview_agrees(shown)))
    }

    /// The faults of a preview read before Apply against what Apply built.
    fn preview_agrees(&mut self, shown: Option<Shown>) -> Vec<PointFault> {
        match shown {
            None => vec![PointFault::NoPreview],
            Some(Shown::Body(Faced { body: trial, areas })) => {
                let together = solids_together(self.driver);
                // a trial of a sheet (stitched, trimmed, offset) lands as a sheet
                let mut built = body_measures(self.driver, BodyKind::Solid);
                built.extend(body_measures(self.driver, BodyKind::Sheet));
                let agrees = |body: &BodyOutcome| {
                    let want = Outcome::Body(BodyOutcome { bounds: body.bounds, ..trial.clone() });
                    measures_agree(crate::Against { want: &want, got: &Outcome::Body(body.clone()) })
                };
                // a trial that parts the body lands as one mesh what the rebuild lands as a body per piece: the
                // pieces taken together, face by face
                let parted = together.iter().any(|together| {
                    agrees(&together.body).is_ok() && areas_agree(crate::Against { want: &areas, got: &together.areas })
                });
                if parted || built.iter().any(|body| agrees(body).is_ok()) {
                    Vec::new()
                } else {
                    let mismatches =
                        built.first().map_or(vec![Mismatch::Nothing], |body| agrees(body).err().unwrap_or_default());
                    vec![PointFault::PreviewNotResult { mismatches }]
                }
            }
            Some(Shown::Datum { lines }) => {
                let places: Vec<DatumPlace> = self
                    .driver
                    .view()
                    .map(|view| view.scene.datums().iter().map(|datum| datum.place).collect())
                    .unwrap_or_default();
                if places.iter().any(|place| datum_drawn_at(*place, &lines)) {
                    Vec::new()
                } else {
                    vec![PointFault::PreviewNotResult { mismatches: vec![Mismatch::Nothing] }]
                }
            }
            Some(Shown::Pending { measured, key: _ }) => {
                let after = measure_like(self.driver, &self.contract.result);
                match (measured, after) {
                    (Some(was), Some(now)) => measures_agree(crate::Against { want: &was, got: &now })
                        .err()
                        .map(|mismatches| PointFault::PreviewNotResult { mismatches })
                        .into_iter()
                        .collect(),
                    (None, None) => Vec::new(),
                    (Some(_), None) | (None, Some(_)) => {
                        vec![PointFault::PreviewNotResult { mismatches: vec![Mismatch::Nothing] }]
                    }
                }
            }
        }
    }

    /// WHETHER THE TOOL TRIES ONLY WHAT IS TYPED: a drawing laid by the click that completes its shape opens the box of
    /// its sizes untouched, the shape laid as drawn, and nothing is tried until a size is typed (the released box of a
    /// shape: a number typed is tried on the sketch, Enter with nothing typed lays nothing). A tool only reopened holds
    /// the values its node holds, which change nothing until one is typed, and so does a tool whose click opens a node
    /// that changes nothing (the step of a gizmo, a move of zeros) or that may make nothing and makes nothing of its
    /// ordinary use (a sketch picked to be moved on its plane). Its preview is read after a value is typed.
    fn tries_typed_only(&self) -> bool {
        matches!(
            self.spec.flow,
            qymcad_tool::Flow::Drawing(qymcad_tool::Drawing { lays: qymcad_tool::Lays::EachShape, .. })
        ) || matches!(self.contract.taken, qymcad_tool::TakenBy::Reopen(_))
            || (self.contract.result == Outcome::Unchanged
                && (self.contract.node.is_some()
                    || self.spec.product.each().contains(&qymcad_tool::ProductKind::Nothing)))
    }

    /// The value a preview is read for: the first typical value of a field the tool shows, or, for a drawing whose box
    /// opens on the shape just laid, the first value its box takes on the shape
    /// ([`qymcad_tool::ToolContract::reopened`]).
    pub(super) fn typed_case(&self) -> Option<qymcad_tool::FieldCase> {
        let typical = self.contract.typical.iter();
        let laid = self.contract.reopened.iter().filter(|_| self.tries_typed_only());
        typical.chain(laid).find(|case| self.shows(&case.field)).cloned()
    }

    /// Whether the tool in hand shows a field.
    pub(super) fn shows(&self, field: &FieldKey) -> bool {
        self.driver.harness().held(|tool| tool.shown_fields().iter().any(|spec| spec.key == *field)).unwrap_or(false)
    }

    /// A second value of a field the first is told apart from: half again the first, else half of it, else one
    /// more, the first the field's spec takes.
    fn second_value(&self, field: &FieldKey, first: f64) -> f64 {
        let spec = self.field_spec(field);
        [first * SECOND_SHARE, first / 2.0, first + 1.0]
            .into_iter()
            .find(|value| {
                spec.is_none_or(|spec| spec.judge(*value).is_ok_and(|taken| (taken - first).abs() > ONE_PLACE))
            })
            .unwrap_or(first + 1.0)
    }

    /// WHAT THE PREVIEW OF THE TOOL IN HAND SHOWS NOW, the program at rest; `None` when it shows nothing (refused,
    /// waiting, nothing to show).
    fn preview_shown(&mut self) -> Result<Option<Shown>, DriverError> {
        self.driver.settle()?;
        let preview = self.driver.harness().held(|tool| tool.preview.cloned()).flatten();
        let datum = self.driver.harness().held(|tool| datum_lines(&tool.derived.inputs)).unwrap_or_default();
        Ok(match preview {
            Some(Preview::Body(trial)) => Some(Shown::Body(measure_faced(&trial.trial.built))),
            Some(Preview::Shown) => {
                let key = self.driver.harness().read(|read| read.state().key).ok_or(DriverError::NotRunning)?;
                Some(Shown::Pending { measured: measure_like(self.driver, &self.contract.result), key })
            }
            Some(Preview::Nothing) | None if !datum.is_empty() => Some(Shown::Datum { lines: datum }),
            Some(Preview::Refused(_) | Preview::Pending | Preview::Nothing) | None => None,
        })
    }
}

/// How far a line drawn for a datum may stand off the datum Apply made, mm: both are laid by one rule from one value,
/// so they stand apart by rounding alone.
const DATUM_SLACK: f64 = 1e-6;

/// The lines a tool draws in the colour of a datum preview ([`OverlayRole::PreviewHelper`]), in the world.
fn datum_lines(inputs: &OverlayList) -> Vec<Vec<Point3>> {
    inputs
        .items
        .iter()
        .filter_map(|overlay| match overlay {
            Overlay::Lines { space: Space::World, points, role: OverlayRole::PreviewHelper, stroke: _ } => {
                Some(points.to_vec())
            }
            Overlay::Lines { .. }
            | Overlay::Curves { .. }
            | Overlay::ScreenLines { .. }
            | Overlay::Faces { .. }
            | Overlay::Triangles { .. }
            | Overlay::Region { .. }
            | Overlay::Glyph { .. }
            | Overlay::Text { .. }
            | Overlay::Layout { .. }
            | Overlay::Kept(_) => None,
        })
        .collect()
}

/// Whether the lines drawn before Enter stand where the datum `place` stands: every point on its plane, every point
/// on its axis, or the middle of the drawing at its point. The square of a plane is drawn about the place it was laid
/// from (the middle of a face picked, as the released preview drew it), which the plane made need not hold as its
/// origin: the plane is judged, not where along it the square stands.
fn datum_drawn_at(place: DatumPlace, lines: &[Vec<Point3>]) -> bool {
    let points = || lines.iter().flatten().copied();
    let Some(middle) = Box3::of_points(points()).centre() else { return false };
    let near = |offset: Vec3| offset.length() <= DATUM_SLACK;
    match place {
        DatumPlace::Plane(qymcad_ops::PlacedPlane { frame, .. }) => {
            points().all(|at| (at - frame.origin).dot(frame.normal().get()).abs() <= DATUM_SLACK)
        }
        DatumPlace::Axis(axis) => points().all(|at| {
            let off = at - axis.origin;
            near(off - axis.direction.get() * off.dot(axis.direction.get()))
        }),
        DatumPlace::Point(at) => near(middle - at),
    }
}
