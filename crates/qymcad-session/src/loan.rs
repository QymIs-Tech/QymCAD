//! THE VIEW A TOOL BORROWS. A tool of the Part (an extrusion picking regions, a revolve picking its axis line, a
//! recognition picking a mesh) borrows the view of the document: what is shown is put aside once, the tool shows what
//! it picks on (the sketch's sheet flat, or the view as it stands), and on its finish or its cancel the view put aside
//! comes back as it was - the camera, its scale and whether it was flat - never framed again. Reported behaviour:
//! finishing a command refitted the view, so everything set up by hand was lost and the viewport seemed to fly off.
//!
//! The view put aside is the first one: a tool that borrows again while it holds the view (a second sheet shown, a pick
//! of an axis begun) changes what is shown, and giving back still returns the view from before the tool. The sheet
//! of a sketch, whether shown by the sketch scope or lent to a tool, is laid by one rule here: the plane the rebuild
//! derived, the rectangle the view had, framed on the sketch's points.

use qymcad_doc::{Id, LaidCurves, SketchRec};
use qymcad_math::{Box3, Point2, Point3};
use qymcad_ops::DerivedFacts;
use qymcad_view::{Applied, CameraChange, KeepReason, SHEET_MARGIN, SHEET_OPEN_SCALE, Sheet, SheetTurn, View};

use crate::session::Session;

/// What a tool asks of the view of the document.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ViewLoan {
    /// The view is borrowed as it stands, to come back as it was when the tool gives it back.
    Borrow,
    /// The view is borrowed and the sheet of this sketch shown flat, framed on its points, so its contours and its
    /// lines can be picked.
    SheetOf(Id<SketchRec>),
    /// The 3D view the open sketch put aside is shown in front of its sheet, the sketch staying open: a drawing
    /// brought in waits for its plane, picked in 3D. Nothing changes where no sheet is shown in front of a 3D view.
    Space,
    /// The view put aside when the tool borrowed it comes back.
    GiveBack,
    /// The view borrowed let go as the tool is put down: as [`ViewLoan::GiveBack`] where the tool showed another kind
    /// of view, the camera the person moved kept where it showed the same.
    LetGo,
}

/// What a view given back does with the camera the person moved while the tool held the view.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kept {
    /// The view put aside comes back as it was: a tool going on with another view of its own.
    Restored,
    /// The camera the person moved stays where the tool showed the same kind of view: the tool put down.
    Moved,
}

/// What a loan of the view did.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Lent {
    /// The tool holds the view; what it showed before the tool is put aside.
    Borrowed,
    /// The view put aside came back.
    GivenBack,
    /// No tool held the view: nothing changed.
    NothingLent,
    /// The sketch has no plane derived yet, or is gone: what is shown did not change.
    NoSheet {
        /// The sketch asked.
        sketch: Id<SketchRec>,
    },
}

/// A sheet laid for a sketch, with the points it is framed on.
pub(crate) struct FlatSheet {
    /// The sheet, at the scale an empty sketch opens at.
    sheet: Sheet,
    /// The sketch's own points in the world, the four points of its frame left out.
    drawn: Vec<Point3>,
}

impl Session {
    /// THE DOOR OF THE VIEW A TOOL BORROWS. See the module documentation. Never a step, never dirty.
    pub fn lend_view(&mut self, loan: ViewLoan) -> Lent {
        let lent = self.host.view.kept.iter().any(|kept| kept.reason == KeepReason::FlatTool);
        match loan {
            ViewLoan::Borrow => {
                if !lent {
                    let shown = self.host.view.view;
                    self.host.view.enter(KeepReason::FlatTool, shown);
                }
                Lent::Borrowed
            }
            ViewLoan::SheetOf(sketch) => {
                let Some(flat) = self.flat_sheet(sketch) else { return Lent::NoSheet { sketch } };
                if lent {
                    let _back = self.host.view.leave(KeepReason::FlatTool);
                }
                self.show_sheet(KeepReason::FlatTool, flat);
                Lent::Borrowed
            }
            ViewLoan::Space => {
                let space =
                    self.host.view.kept.iter().rev().map(|kept| kept.view).find(|view| matches!(view, View::Space(_)));
                match (space, &self.host.view.view) {
                    (Some(space), View::Flat(_)) => {
                        if lent {
                            let _back = self.host.view.leave(KeepReason::FlatTool);
                        }
                        self.host.view.enter(KeepReason::FlatTool, space);
                        Lent::Borrowed
                    }
                    (Some(_) | None, View::Flat(_) | View::Space(_)) => Lent::NothingLent,
                }
            }
            ViewLoan::GiveBack => self.give_back(Kept::Restored),
            ViewLoan::LetGo => self.give_back(Kept::Moved),
        }
    }

    /// THE VIEW A TOOL BORROWED GIVEN BACK: the view put aside comes back - on a loan let go (`camera` moved) only
    /// where the tool showed another kind of view (a sheet laid flat for its pick, the 3D view in front of the sheet of
    /// a sketch open, the sheet of another plane); where it showed the same kind the camera stays where the person left
    /// it - the turns, the pans and the zooms made while the tool was in hand are kept - and the view put aside is let
    /// go; a view put aside over the loan by something else (a sketch entered) stays, and the loan is let go under it.
    /// Reported behaviour: after a feature was applied the camera jumped back to where it stood when the tool was
    /// taken.
    fn give_back(&mut self, camera: Kept) -> Lent {
        let view = &mut self.host.view;
        let Some(index) = view.kept.iter().rposition(|kept| kept.reason == KeepReason::FlatTool) else {
            return Lent::NothingLent;
        };
        // a view put aside after the loan by something else - a sketch entered while the tool was in hand - is what
        // stands now: the loan is let go under it, the view shown and the sketch's own put aside kept. Reported
        // behaviour: a sketch entered with a tool of the part in hand opened in the 3D view.
        if index + 1 < view.kept.len() {
            // the record over the loan put aside what the tool showed: it takes the view the loan kept, so leaving it
            // comes back to the view before the tool
            let lent = view.kept.remove(index);
            if let Some(over) = view.kept.get_mut(index) {
                over.view = lent.view;
            }
            return Lent::GivenBack;
        }
        let same_kind = view.kept.get(index).is_some_and(|kept| match (&kept.view, &view.view) {
            (View::Space(_), View::Space(_)) => true,
            (View::Flat(put), View::Flat(shown)) => put.frame == shown.frame,
            (View::Space(_), View::Flat(_)) | (View::Flat(_), View::Space(_)) => false,
        });
        if same_kind && camera == Kept::Moved {
            view.kept.truncate(index);
            return Lent::GivenBack;
        }
        match view.leave(KeepReason::FlatTool) {
            Applied::Changed => Lent::GivenBack,
            Applied::Unchanged | Applied::NotInThisView => Lent::NothingLent,
        }
    }

    /// The sheet of `sketch` in the rectangle of the view shown, `None` while the rebuild has not placed the sketch.
    /// The four points of the sketch's frame (the origin and the guides of the axes, 1 mm out) are nobody's geometry
    /// and frame nothing: counted, an empty sketch opened framed on that square of 1 mm.
    pub(crate) fn flat_sheet(&self, sketch: Id<SketchRec>) -> Option<FlatSheet> {
        let frame = DerivedFacts::sketch_plane(&self.read().facts(), sketch)?;
        // the turn of the view a sheet of this plane shows now is kept: a sheet lent to a tool, the sheet laid again
        let viewport = match &self.host.view.view {
            View::Space(camera) => camera.viewport,
            View::Flat(sheet) => sheet.viewport,
        };
        let turn = match &self.host.view.view {
            View::Flat(sheet) if sheet.frame == frame => sheet.turn,
            View::Flat(_) | View::Space(_) => SheetTurn::Square,
        };
        let sheet = Sheet {
            centre: Point2::ORIGIN,
            scale: SHEET_OPEN_SCALE,
            framed_at: SHEET_OPEN_SCALE,
            viewport,
            frame,
            turn,
        };
        let state = self.host.history.shown().clone();
        // every point of the sketch, every curve laid along its line as the rebuild laid it (a projection where its
        // body stands now) and where every text starts: a circle is framed by its rim, not by its centre alone; the
        // letters of a text are laid by the scene alone, so a text frames by its start
        let laid = LaidCurves::from(self.host.derived.sketch(sketch).map(|derived| &derived.projected));
        let drawn = state
            .view()
            .sketch(sketch)
            .map(|record| {
                let points = record.points.iter().filter(|point| !record.frame.holds(point.id)).map(|point| point.at);
                let aids = record.entities.iter().filter(|entity| entity.usage == qymcad_doc::EntityUse::Construction);
                let geometry = record.geometry_curves(laid);
                let curves = geometry
                    .iter()
                    .map(|drawn| drawn.curve.clone())
                    .chain(aids.filter_map(|entity| record.curve_as_laid(entity, laid)))
                    .flat_map(|curve| curve.polyline(qymcad_math::tol::SAG_MAX));
                let texts = record.texts.iter().map(|text| text.at);
                points.chain(curves).chain(texts).map(|at| frame.lift(at)).collect()
            })
            .unwrap_or_default();
        Some(FlatSheet { sheet, drawn })
    }

    /// Shows `flat` in place of the view (a sketch entered, a sheet lent to a tool), the view put aside for `reason`,
    /// framed on what the sketch draws when it has
    /// more than one point of it, at [`SHEET_OPEN_SCALE`] at the most so a small figure is not blown up to fill the
    /// screen; a sketch with nothing to frame opens at [`SHEET_OPEN_SCALE`] about its origin.
    pub(crate) fn show_sheet(&mut self, reason: KeepReason, flat: FlatSheet) {
        let FlatSheet { sheet, drawn } = flat;
        let viewport = sheet.viewport;
        self.host.view.enter(reason, View::Flat(sheet));
        if drawn.len() > 1 {
            let bounds = Box3::of_points(drawn);
            let fit = CameraChange::Fit { bounds, margin: SHEET_MARGIN, most: Some(SHEET_OPEN_SCALE) };
            let _framed = self.host.view.apply(fit);
        } else if let Some(room) = self.host.view.clear {
            // a sheet with nothing to frame stands with its origin in the middle of the part of the view no panel
            // covers, not under the panels over the view
            let (to, from) = (room.centre(), viewport.centre());
            let by = qymcad_view::ScreenVec { x: to.x - from.x, y: to.y - from.y };
            let _centred = self.host.view.apply(CameraChange::PanSheet { by });
        }
    }
}
