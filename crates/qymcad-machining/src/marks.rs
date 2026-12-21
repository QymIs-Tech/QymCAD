//! The setups in the 3D view: the stock of every setup laid as a veil over the parts in it, its work zero as three
//! arrows along the axes of the world, lettered, with the offset that holds it, and the path of every operation. The
//! one job owned here: lay them once a frame as a value the painters draw; the pick hits none of it, so a click passes
//! through the stock to the part inside.

use std::sync::Arc;

use qymcad_cam::{BarAxis, CamSection, Fixture, Setup, SetupLaid, Stock, StockForm};
use qymcad_doc::Axis3;
use qymcad_math::{Angle, Placement, Point2, Point3, Rotation3, Unit3, Vec3};
use qymcad_mesh::Mesh;
use qymcad_phrase::{Arg, Phrase, key};
use qymcad_pick::{HitLayout, LayoutElement, LayoutId};
use qymcad_raster::{
    Anchor, Cover, Dash, DrawLayout, GlyphPiece, GlyphShape, Lettered, OverDepth, Overlay, OverlayRole, Stroke,
    VeilLook, box_veil, free_words, mesh_veil,
};
use qymcad_tool::{BenchView, LaidBy, ViewOver};
use qymcad_toolpath::WorkOffset;
use qymcad_view::{ArrowAt, Camera, ScreenVec};

use crate::clash_view::{ClashRead, clashes_seen};
use crate::derived::Seen;
use crate::eyes::Hidden;
use crate::kept::OwnSection;
use crate::kit::{Flying, KitAt, KitFrom, controller_of, flying_of, machine_of};
use crate::path_view::{PathAt, aside, path_seen, setup_measured};
use crate::picked::{PathLook, PlanPicked};
use crate::setup_bodies::{BodiesOf, PartDrawn, PartsRead, drawn_of};
use crate::sim_view::{RestShown, RunAsked, rest_seen};

/// The number of the layout of the setups among the layouts drawn over the view: the tool's handles are 1, the
/// layouts of the sketch 2 to 6, the glyphs of the joints 7.
pub(crate) const SETUPS: LayoutId = LayoutId { number: 8 };

/// The length of an axis of a zero across the sight, points: shorter than the 60 points of a tool's arrow, so an arrow
/// of a tool standing on a corner of the stock reads apart from the zero.
const AXIS_LENGTH: f64 = 48.0;
/// The width of an axis of a zero, points.
const AXIS_WIDTH: f64 = 2.0;
/// The radius of the dot at the tip of an axis, points.
const TIP_RADIUS: f64 = 2.5;
/// How far past its tip the letter of an axis stands, points.
const LETTER_PAST: f64 = 9.0;
/// The width of the edges of a stock, points.
const STOCK_EDGE: f64 = 1.2;
/// How a stock is veiled: the parts in it read through, its edges over them.
pub(crate) const STOCK_LOOK: VeilLook =
    VeilLook { fill: OverlayRole::Stock, cover: Cover::Veil, outline: OverlayRole::Stock, width: STOCK_EDGE };
/// How many flats a round bar of stock is drawn with: one of 100 mm across sags 0.06 mm between two, under the width
/// of an edge on the screen.
const BAR_SIDES: u32 = 64;
/// Where the words of the work offset stand from the zero on the screen, points: below and to the left of it, clear of
/// its three arrows, which leave it up, right and towards the eye.
const OFFSET_BESIDE: ScreenVec = ScreenVec { x: -18.0, y: 18.0 };
/// The size of the letters of a zero, points: the size of the captions of dimensions by factory.
const LETTERS: f64 = 13.0;

/// The setups of the section as they are laid: the stock and the zero of each, on the camera of the frame.
#[derive(Debug)]
pub(crate) struct SetupMarks {
    marks: Vec<Overlay>,
}

impl SetupMarks {
    /// The marks of every setup the section `own` holds, laid over the space `over` shows, but those the person unticked
    /// ([`Hidden`]); `None` with no space shown or no setup measured.
    pub(crate) fn lay(view: &BenchView<'_>, over: &ViewOver<'_>, own: &OwnSection) -> Option<SetupMarks> {
        let camera = over.space?;
        let section = own.held_in(view.doc).ok()?;
        let read = MarksRead { view, own, section: &section, hidden: Hidden::of(view.eyes, own, &section), camera };
        let mut rates = MachineRates::default();
        let mut marks = stock_marks(&read, &mut rates);
        marks.extend(path_marks(&read, &mut rates));
        (!marks.is_empty()).then_some(SetupMarks { marks })
    }
}

/// What the marks of the setups are laid from: the view, the section and what is left out of sight.
struct MarksRead<'a> {
    view: &'a BenchView<'a>,
    own: &'a OwnSection,
    section: &'a CamSection,
    hidden: Hidden<'a>,
    camera: &'a Camera,
}

/// THE STOCK AND THE ZERO OF EVERY SETUP SHOWN, standing up in the view; the setup the tool in hand changes is shown by
/// its preview, as it will stand.
fn stock_marks(read: &MarksRead<'_>, rates: &mut MachineRates) -> Vec<Overlay> {
    let MarksRead { view, own, section, hidden, camera } = *read;
    let mut marks = Vec::new();
    let changed = view.reopened.and_then(crate::named::record_of::<qymcad_cam::SetupId>).map(|named| named.id);
    for entry in section.setups().filter(|entry| Some(entry.id) != changed && !hidden.setup_hidden(entry.id)) {
        let Ok(laid) = section.measured(entry.setup) else { continue };
        // a setup of the other side of the parts is cut with them turned: its stock and its zero would hang under
        // the table here
        if !stands_up(camera, laid) {
            continue;
        }
        // a stock being cut stands in place of its box
        if view.laid_by == LaidBy::Workbench {
            let shape = ShapeRead { held: section, from: KitFrom::of_view(view, own), facts: view.facts };
            marks.extend(stock_veil(laid, &stock_shape(entry.setup, shape, rates)));
        }
        let at = KitAt { setup: entry.id, from: KitFrom::of_view(view, own) };
        marks.extend(zero_marks(camera, laid, offset_said(section, at)));
    }
    marks
}

/// THE PATH OF EVERY OPERATION SHOWN, as the preview of its tool drew it, and the moves of it gone wrong over all; a
/// path refused is said on its row of the plan, one left out is not cut. With a setup or an operation selected its
/// paths stand bright and the others aside. The operation the tool in hand changes is shown by its preview.
fn path_marks(read: &MarksRead<'_>, rates: &mut MachineRates) -> Vec<Overlay> {
    let MarksRead { view, own, section, hidden, camera } = *read;
    let changed = view.reopened.and_then(crate::named::record_of::<qymcad_cam::OperationId>).map(|named| named.id);
    let picked = PlanPicked::of(view.selection.items(), own);
    let mut marks = Vec::new();
    let mut bright = Vec::new();
    let mut struck = Vec::new();
    let of = BodiesOf { held: section, sides: KitFrom::of_view(view, own).sides };
    let shown = |entry: &qymcad_cam::OperationEntry<'_>| !hidden.path_hidden(entry);
    for entry in section.worked().filter(|entry| Some(entry.id) != changed && shown(entry)) {
        if !setup_measured(entry.op.setup, section).is_ok_and(|laid| stands_up(camera, laid)) {
            continue;
        }
        let Seen::Ready(found) = path_seen(entry.op, section, view.facts) else { continue };
        match picked.looks(entry) {
            PathLook::Bright => bright.extend(found.runs.iter().cloned()),
            PathLook::Aside => marks.extend(found.runs.iter().cloned().map(aside)),
        }
        let at = KitAt { setup: entry.op.setup, from: KitFrom::of_view(view, own) };
        let Some(flying) = rates.flying(section, at) else { continue };
        let Ok(at) = PathAt::of(entry.op, section) else { continue };
        if let Seen::Ready(clashes) =
            clashes_seen(&at, &found, ClashRead { of, facts: view.facts, flying: &flying, hand: None })
        {
            struck.extend(clashes.runs.iter().cloned());
        }
    }
    // over those set aside, the moves gone wrong over all
    marks.extend(bright);
    marks.extend(struck);
    marks
}

/// What the check of a path reads of the machine of a setup, read once a frame: its file is parsed for it.
struct SetupRates {
    setup: qymcad_cam::SetupId,
    flying: Option<Flying>,
}

/// THE RATES OF THE MACHINES OF THE SETUPS read so far in one frame: the file of a machine is parsed for them, once
/// for each setup.
#[derive(Default)]
pub(crate) struct MachineRates {
    known: Vec<SetupRates>,
}

impl MachineRates {
    /// What the check of a path reads of the machine of the setup `at` ([`Flying`]); `None` when it does not read.
    pub(crate) fn flying(&mut self, section: &CamSection, at: KitAt<'_>) -> Option<Flying> {
        if let Some(known) = self.known.iter().find(|known| known.setup == at.setup) {
            return known.flying.clone();
        }
        let setup = at.setup;
        let flying = flying_of(machine_of(section, at).as_ref()).ok();
        self.known.push(SetupRates { setup, flying: flying.clone() });
        flying
    }
}

/// Whether a setup laid as `laid` stands up in the view of `camera`: turned as the view is seated
/// ([`crate::table::stand_of`]).
fn stands_up(camera: &Camera, laid: SetupLaid) -> bool {
    camera.frame.rotation == laid.frame.rotation
}

/// What the work offset of the setup `at` of `section` is called: by the word its controller writes it with, as the
/// display of the machine shows it; by its number where the controller does not read or has no such offset. The file
/// of the controller is read for it at every frame, once for each setup: 0.05 to 0.08 ms for one of the built-in
/// ones.
pub(crate) fn offset_said(section: &CamSection, at: KitAt<'_>) -> Phrase {
    let offset = section.setup(at.setup).map_or(WorkOffset::FIRST, |setup| setup.offset);
    let word = controller_of(section, at).ok().and_then(|controller| controller.offset_word(offset));
    word.map_or_else(|| offset_numbered(offset), |word| free_words(&word))
}

/// The work offset `offset` called by its number, where no controller gives it a word.
pub(crate) fn offset_numbered(offset: WorkOffset) -> Phrase {
    Phrase::new(key!("cam-zero-offset")).with("number", Arg::count(u32::from(offset.index())))
}

/// WHAT THE STOCK OF A SETUP IS DRAWN AS.
pub(crate) enum StockShape {
    /// Its measure: a box or a bar.
    Measured,
    /// A body or a rest whose own shape is still being made, or that the run before does not make: its measure
    /// stands in for it meanwhile.
    Waiting,
    /// The copy of the body it is, as the view draws it.
    Body(PartDrawn),
    /// What the setup before leaves, at the end of its run.
    Rest(Arc<RestShown>),
}

/// Where the shape of a stock is read from.
#[derive(Clone, Copy)]
pub(crate) struct ShapeRead<'a> {
    /// The section.
    pub(crate) held: &'a CamSection,
    /// The side files of the copies and the shelf of the machines.
    pub(crate) from: KitFrom<'a>,
    /// The seat of drawings and of derived values.
    pub(crate) facts: &'a dyn qymcad_ops::DerivedFacts,
}

/// THE SHAPE THE STOCK OF `setup` IS DRAWN AS: the copy of its body standing round the parts as in the CAD - its copy
/// is laid aside on the table - and the block the setup before leaves at the end of its run, each where the seat of
/// derived values has it; its measure for a box, a bar, and a body or a rest still being made.
pub(crate) fn stock_shape(setup: &Setup, read: ShapeRead<'_>, rates: &mut MachineRates) -> StockShape {
    let ShapeRead { held, from, facts } = read;
    match setup.stock {
        Stock::Body(body) => {
            let Ok(by) = held.body_stands_by(setup) else { return StockShape::Waiting };
            match drawn_of(BodiesOf { held, sides: from.sides }, facts, &[body.copy]) {
                PartsRead::Drawn(drawn) => {
                    drawn.first().map_or(StockShape::Waiting, |one| StockShape::Body(one.moved(by)))
                }
                PartsRead::Waiting | PartsRead::Unread => StockShape::Waiting,
            }
        }
        Stock::Rest(rest) => {
            let Some(flying) = rates.flying(held, KitAt { setup: rest.after, from }) else {
                return StockShape::Waiting;
            };
            let asked = RunAsked { setup: rest.after, held, sides: from.sides, flying: &flying };
            match rest_seen(asked, facts) {
                Ok(Seen::Ready(shown)) => StockShape::Rest(shown),
                Ok(Seen::Waiting | Seen::Refused(_)) | Err(_) => StockShape::Waiting,
            }
        }
        Stock::AroundParts(_) | Stock::Box(_) | Stock::Bar(_) => StockShape::Measured,
    }
}

/// THE STOCK OF A SETUP as a veil the parts in it read through: of a setup made and of the one being made alike. A
/// round bar is drawn round with its two rims, a body as its copy is drawn, a rest as the block the setup before
/// leaves, any other its box.
pub(crate) fn stock_veil(laid: SetupLaid, shape: &StockShape) -> Vec<Overlay> {
    let look = STOCK_LOOK;
    match shape {
        StockShape::Body(body) => return body.veil(look),
        StockShape::Rest(rest) => return rest.veils(),
        StockShape::Measured | StockShape::Waiting => {}
    }
    match laid.form {
        StockForm::Bar(axis) => bar_veil(laid, axis, look).unwrap_or_else(|| box_veil(laid.block, laid.frame, look)),
        StockForm::Block | StockForm::Body(_) | StockForm::Rest(_) => box_veil(laid.block, laid.frame, look),
    }
}

/// A CLAMP of the setup `laid` as a veil over the parts and the stock, while it is placed: its own mesh where its shape
/// has one, nothing for a copy of a part - the copy is drawn as the body it is.
pub(crate) fn fixture_veil(fixture: Fixture, laid: SetupLaid) -> Vec<Overlay> {
    let look =
        VeilLook { fill: OverlayRole::Fixture, cover: Cover::Veil, outline: OverlayRole::Fixture, width: STOCK_EDGE };
    match fixture.shape.mesh() {
        Ok(Some(mesh)) => mesh_veil(&mesh, fixture.frame(laid, None).then(laid.frame), &[], look),
        Ok(None) | Err(_) => Vec::new(),
    }
}

/// The round bar of `laid` along `axis` as a veil: turned about its axis in [`BAR_SIDES`] flats, its two rims over
/// it; `None` where no mesh holds it.
fn bar_veil(laid: SetupLaid, axis: BarAxis, look: VeilLook) -> Option<Vec<Overlay>> {
    let block = laid.block;
    let size = block.max - block.min;
    let middle = block.centre();
    // the bar about Z from its bottom, then laid along its axis through the middle of the box
    let along = match axis {
        BarAxis::Z => BarAlong { r: size.x / 2.0, length: size.z, turn: Rotation3::IDENTITY },
        BarAxis::X => {
            BarAlong { r: size.z / 2.0, length: size.x, turn: Rotation3::about(Unit3::Y, Angle::degrees(90.0)) }
        }
        BarAxis::Y => {
            BarAlong { r: size.z / 2.0, length: size.y, turn: Rotation3::about(Unit3::X, Angle::degrees(-90.0)) }
        }
    };
    let BarAlong { r, length, turn } = along;
    let outline =
        [Point2 { x: 0.0, y: 0.0 }, Point2 { x: r, y: 0.0 }, Point2 { x: r, y: length }, Point2 { x: 0.0, y: length }];
    let mesh = Mesh::turned(&outline, BAR_SIDES).ok()?;
    let foot = turn.apply(Vec3 { x: 0.0, y: 0.0, z: -length / 2.0 });
    let stands = Placement { rotation: turn, shift: middle.to_vec() + foot }.then(laid.frame);
    let rim = |z: f64| -> Vec<Point3> {
        (0..=BAR_SIDES)
            .map(|step| {
                let at = Angle::degrees(360.0 * f64::from(step) / f64::from(BAR_SIDES)).to_radians();
                Point3 { x: r * at.cos(), y: r * at.sin(), z }
            })
            .collect()
    };
    Some(mesh_veil(&mesh, stands, &[rim(0.0), rim(length)], look))
}

/// How a bar of a setup lies: its radius, its length and the turn from Z to its axis.
struct BarAlong {
    r: f64,
    length: f64,
    turn: Rotation3,
}

/// The zero of a setup: an arrow along each axis of the setup from its point, a dot at the tip, its letter past it,
/// and what the offset that holds it is called, `offset`, beside the point.
fn zero_marks(camera: &Camera, laid: SetupLaid, offset: Phrase) -> Vec<Overlay> {
    let mut marks = Vec::new();
    let stroke = Stroke { width: AXIS_WIDTH, dash: Dash::Solid, depth: OverDepth::OnTop };
    let dot = Arc::new(GlyphShape { pieces: vec![GlyphPiece::Disc { centre: ScreenVec::ZERO, radius: TIP_RADIUS }] });
    for axis in Axis3::ALL {
        let role = OverlayRole::of_axis(axis);
        let arrow = ArrowAt { at: laid.zero, dir: laid.frame.rotation.apply_unit(axis.unit()), points: AXIS_LENGTH };
        let Some(shown) = camera.screen_arrow(arrow) else { continue };
        marks.push(Overlay::ScreenLines { points: vec![shown.from, shown.tip], role, stroke });
        marks.push(Overlay::Glyph { at: Anchor::Screen(shown.tip), glyph: Arc::clone(&dot), role });
        let along = shown.tip.since(shown.from);
        let reach = along.length().max(f64::MIN_POSITIVE);
        let past = shown.tip.moved(ScreenVec { x: along.x / reach * LETTER_PAST, y: along.y / reach * LETTER_PAST });
        marks.push(Overlay::Text {
            at: Anchor::Screen(past),
            phrase: Phrase::new(axis.word()),
            role,
            turn: Angle::ZERO,
            lettered: Lettered::Caption { points: LETTERS },
        });
    }
    let foot = camera.project(laid.zero).screen;
    marks.push(Overlay::Text {
        at: Anchor::Screen(foot.moved(OFFSET_BESIDE)),
        phrase: offset,
        role: OverlayRole::Stock,
        turn: Angle::ZERO,
        lettered: Lettered::Caption { points: LETTERS },
    });
    marks
}

impl HitLayout for SetupMarks {
    fn id(&self) -> LayoutId {
        SETUPS
    }

    /// Nothing of a setup is hit: a click passes through the stock to the part inside.
    fn elements(&self) -> &[LayoutElement] {
        &[]
    }
}

impl DrawLayout for SetupMarks {
    fn marks(&self) -> Vec<Overlay> {
        self.marks.clone()
    }
}
