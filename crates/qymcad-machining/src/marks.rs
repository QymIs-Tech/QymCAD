//! The setups in the 3D view: the stock of every setup laid as a veil over the parts in it, its work zero as three
//! arrows along the axes of the world, lettered, with the offset that holds it, and the path of every operation. The
//! one job owned here: lay them once a frame as a value the painters draw; the pick hits none of it, so a click passes
//! through the stock to the part inside.

use std::any::Any;
use std::collections::BTreeMap;
use std::sync::Arc;

use qymcad_cam::{BarAxis, CamSection, Fixture, Setup, SetupId, SetupLaid, Stock, StockForm};
use qymcad_doc::Axis3;
use qymcad_kernel_port::Stop;
use qymcad_math::{Angle, Fnv128, Placement, Point2, Point3, Rotation3, Unit3, Vec3};
use qymcad_mesh::Mesh;
use qymcad_ops::{Derive, DeriveAsk, Keeps, LastOf};
use qymcad_phrase::{Arg, Phrase, key};
use qymcad_pick::{HitLayout, LayoutElement, LayoutId};
use qymcad_raster::{
    Anchor, Cover, DrawLayout, GlyphPiece, GlyphShape, KeptList, Lettered, Overlay, OverlayList, OverlayRole, VeilLook,
    box_veil, free_words, mesh_veil,
};
use qymcad_tool::{BenchView, LaidBy, ViewOver};
use qymcad_toolpath::WorkOffset;
use qymcad_view::{ArrowAt, Camera, ScreenVec};

use crate::clash_view::{ClashRead, clashes_seen};
use crate::derived::{Seen, seen};
use crate::eyes::Hidden;
use crate::kept::OwnSection;
use crate::kit::{Flying, KitAt, KitFrom, controller_of, flying_of, machine_of};
use crate::picked::{PathLook, PlanPicked};
use crate::setup_bodies::{BodiesOf, PartDrawn, PartsRead, drawn_of, viewed};
use crate::sim_view::{RestShown, RunAsked, rest_seen};
use crate::surfaces::FinestCuts;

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
    /// The stocks, the paths over them and the moves gone wrong over all.
    kept: Vec<KeptList>,
    /// The zeros.
    marks: Vec<Overlay>,
}

impl SetupMarks {
    /// The marks of every setup the section `own` holds, laid over the space `over` shows, but those the person
    /// unticked ([`Hidden`]) and, while a tool plays a setup, those of every other; `None` with no space shown or no
    /// setup measured.
    pub(crate) fn lay(view: &BenchView<'_>, over: &ViewOver<'_>, own: &OwnSection) -> Option<SetupMarks> {
        let camera = over.space?;
        let section = own.held_in(view.doc).ok()?;
        let played = view.laid_of.and_then(crate::named::record_of::<SetupId>).map(|named| named.id);
        let hidden = Hidden::of(view.eyes, own, &section).playing(played);
        let read = MarksRead { view, own, section: &section, hidden, camera };
        let mut rates = MachineRates::default();
        let StocksLaid { mut stocks, measured, zeros } = stocks_laid(&read, &mut rates);
        // a path runs along the edges of its stock: a list of the stocks before those of the paths leaves it over them,
        // drawn by the card and by the processor alike
        if !measured.is_empty() {
            stocks.push(KeptList::standing(&Arc::new(OverlayList { items: measured })));
        }
        stocks.extend(path_lists(&read, &mut rates));
        (!stocks.is_empty() || !zeros.is_empty()).then_some(SetupMarks { kept: stocks, marks: zeros })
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

/// The stocks and the zeros of the setups shown.
#[derive(Default)]
struct StocksLaid {
    /// The stocks that are bodies, each a list kept from frame to frame.
    stocks: Vec<KeptList>,
    /// The veils of the other stocks.
    measured: Vec<Overlay>,
    /// The zeros.
    zeros: Vec<Overlay>,
}

/// THE STOCK AND THE ZERO OF EVERY SETUP SHOWN, standing up in the view; the setup the tool in hand changes is shown by
/// its preview, as it will stand.
fn stocks_laid(read: &MarksRead<'_>, rates: &mut MachineRates) -> StocksLaid {
    let MarksRead { view, own, section, hidden, camera } = *read;
    let mut stocks = StocksLaid::default();
    let changed = view.reopened.and_then(crate::named::record_of::<SetupId>).map(|named| named.id);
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
            for mark in stock_veil(laid, &stock_shape(entry.setup, shape, rates)) {
                if let Overlay::Kept(list) = mark { stocks.stocks.push(list) } else { stocks.measured.push(mark) }
            }
        }
        let at = KitAt { setup: entry.id, from: KitFrom::of_view(view, own) };
        stocks.zeros.extend(zero_marks(camera, laid, offset_said(section, at)));
    }
    stocks
}

/// THE PATH OF EVERY OPERATION SHOWN, as the preview of its tool drew it, and the moves of it gone wrong over all; a
/// path refused is said on its row of the plan, one left out is not cut. With a setup or an operation selected its
/// paths stand bright and the others aside. The operation the tool in hand changes is shown by its preview.
fn path_lists(read: &MarksRead<'_>, rates: &mut MachineRates) -> Vec<KeptList> {
    let MarksRead { view, own, section, hidden, camera } = *read;
    let changed = view.reopened.and_then(crate::named::record_of::<qymcad_cam::OperationId>).map(|named| named.id);
    let picked = PlanPicked::of(view.selection.items(), own);
    let mut marks = Vec::new();
    let mut bright = Vec::new();
    let mut struck = Vec::new();
    let of = BodiesOf { held: section, sides: KitFrom::of_view(view, own).sides };
    let shown = |entry: &qymcad_cam::OperationEntry<'_>| !hidden.path_hidden(entry);
    let paths = own.paths_of(of);
    let finest = FinestCuts::of(section);
    for entry in section.worked().filter(|entry| Some(entry.id) != changed && shown(entry)) {
        let Ok(path) = paths.at(entry) else { continue };
        if !stands_up(camera, path.laid()) {
            continue;
        }
        let Seen::Ready(found) = path.seen(view.facts) else { continue };
        match picked.looks(entry) {
            look @ PathLook::Bright => bright.push(found.runs.looking(look)),
            look @ PathLook::Aside => marks.push(found.runs.looking(look)),
        }
        let at = KitAt { setup: entry.op.setup, from: KitFrom::of_view(view, own) };
        let Some(flying) = rates.flying(section, at) else { continue };
        if let Seen::Ready(clashes) = clashes_seen(
            &path,
            &found,
            ClashRead { of, finest: &finest, facts: view.facts, flying: &flying, hand: None },
        ) && !clashes.runs.items.is_empty()
        {
            struck.push(KeptList::standing(&clashes.runs));
        }
    }
    // over those set aside, the moves gone wrong over all
    marks.extend(bright);
    marks.extend(struck);
    marks
}

/// THE RATES OF THE MACHINES OF THE SETUPS told so far in one frame, once for each setup: every operation of a setup is
/// checked with one value, shared.
#[derive(Default)]
pub(crate) struct MachineRates {
    known: BTreeMap<SetupId, Option<Arc<Flying>>>,
}

impl MachineRates {
    /// What the check of a path reads of the machine of the setup `at` ([`Flying`]); `None` when it does not read.
    pub(crate) fn flying(&mut self, section: &CamSection, at: KitAt<'_>) -> Option<Arc<Flying>> {
        let told = || flying_of(machine_of(section, at).as_deref()).ok().map(Arc::new);
        self.known.entry(at.setup).or_insert_with(told).clone()
    }
}

/// Whether a setup laid as `laid` stands up in the view of `camera`: turned as the view is seated
/// ([`crate::table::stand_of`]).
fn stands_up(camera: &Camera, laid: SetupLaid) -> bool {
    camera.frame.rotation == laid.frame.rotation
}

/// What the work offset of the setup `at` of `section` is called: by the word its controller writes it with, as the
/// display of the machine shows it; by its number where the controller does not read or has no such offset.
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
    Body(KeptList),
    /// What the setup before leaves, at the end of its run.
    Rest(Arc<RestShown>),
}

/// What tells the veil of a body taken as stock apart from another value the Machining derives under its digest.
const VEIL_TAG: &str = "machining-stock-veil";

/// A copy to be laid as the veil of a stock.
struct VeilMade {
    part: PartDrawn,
}

impl VeilMade {
    /// The marks of the veil.
    fn marks(&self) -> Arc<OverlayList> {
        Arc::new(OverlayList { items: self.part.veil(STOCK_LOOK) })
    }
}

impl Derive for VeilMade {
    fn derive(&self, _stop: &dyn Stop) -> Result<Arc<dyn Any + Send + Sync>, Phrase> {
        Ok(Arc::new(self.marks()))
    }
}

/// THE VEIL OF THE STOCK THAT IS THE COPY `part`, laid once by a job and shared by every frame after; `None` while it
/// is being laid.
fn body_veil(part: &PartDrawn, facts: &dyn qymcad_ops::DerivedFacts) -> Option<Arc<OverlayList>> {
    let mut hash = Fnv128::new();
    hash.bytes(VEIL_TAG.as_bytes());
    part.key_in(&mut hash);
    let make = || -> Arc<dyn Derive> { Arc::new(VeilMade { part: part.clone() }) };
    let keeps = Keeps::LastOf(LastOf { name: VEIL_TAG, of: u128::from(part.part().raw()) });
    let ask = DeriveAsk { key: hash.value(), make: &make, keeps };
    match seen::<Arc<OverlayList>>(facts, &ask, key!("cam-path-unfinished")) {
        Seen::Ready(marks) => Some(marks),
        Seen::Waiting => None,
        Seen::Refused(_) => Some(VeilMade { part: part.clone() }.marks()),
    }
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
            match drawn_of(BodiesOf { held, sides: from.sides }, facts, &[body.copy], &viewed) {
                PartsRead::Drawn(drawn) => {
                    let marks = drawn.first().and_then(|one| body_veil(one, facts));
                    marks.map_or(StockShape::Waiting, |marks| {
                        StockShape::Body(KeptList::new(marks, Placement::shift(by)))
                    })
                }
                PartsRead::Waiting | PartsRead::Unread => StockShape::Waiting,
            }
        }
        Stock::Rest(rest) => {
            let Some(flying) = rates.flying(held, KitAt { setup: rest.after, from }) else {
                return StockShape::Waiting;
            };
            let asked = RunAsked { setup: rest.after, held, from, flying: &flying };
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
        StockShape::Body(body) => return vec![Overlay::Kept(body.clone())],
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
    let size = axis.size_in(block);
    let r = size.diameter.mm / 2.0;
    let length = size.length.mm;
    let middle = block.centre();
    // the bar about Z from its bottom, then laid along its axis through the middle of the box
    let turn = match axis {
        BarAxis::Z => Rotation3::IDENTITY,
        BarAxis::X => Rotation3::about(Unit3::Y, Angle::degrees(90.0)),
        BarAxis::Y => Rotation3::about(Unit3::X, Angle::degrees(-90.0)),
    };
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

/// THE ZERO OF A SETUP: an arrow along each axis of the setup from its point, a dot at the tip, its letter past it, and
/// what the offset that holds it is called, `offset`, beside the point. Every mark is anchored at the zero in the world
/// with its shift on the screen, and the shift hangs on the turn of `camera` alone: laid by the camera of the view and
/// by that of a picture of a setup sheet ([`qymcad_raster::Framing::camera`]), brought to its scene afterwards, alike.
pub(crate) fn zero_marks(camera: &Camera, laid: SetupLaid, offset: Phrase) -> Vec<Overlay> {
    let mut marks = Vec::new();
    let from_zero = |shift: ScreenVec| Anchor::World { at: laid.zero, shift };
    for axis in Axis3::ALL {
        let role = OverlayRole::of_axis(axis);
        let arrow = ArrowAt { at: laid.zero, dir: laid.frame.rotation.apply_unit(axis.unit()), points: AXIS_LENGTH };
        let Some(shown) = camera.screen_arrow(arrow) else { continue };
        let along = shown.tip.since(shown.from);
        let shaft = GlyphPiece::Line { points: vec![ScreenVec::ZERO, along], width: AXIS_WIDTH };
        let tip = GlyphPiece::Disc { centre: along, radius: TIP_RADIUS };
        let glyph = Arc::new(GlyphShape { pieces: vec![shaft, tip] });
        marks.push(Overlay::Glyph { at: from_zero(ScreenVec::ZERO), glyph, role });
        let past = 1.0 + LETTER_PAST / along.length().max(f64::MIN_POSITIVE);
        marks.push(Overlay::Text {
            at: from_zero(ScreenVec { x: along.x * past, y: along.y * past }),
            phrase: Phrase::new(axis.word()),
            role,
            turn: Angle::ZERO,
            lettered: Lettered::Caption { points: LETTERS },
        });
    }
    marks.push(Overlay::Text {
        at: from_zero(OFFSET_BESIDE),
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

    fn kept(&self) -> Vec<KeptList> {
        self.kept.clone()
    }
}
