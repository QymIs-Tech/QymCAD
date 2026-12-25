//! THE TABLE THE PARTS STAND ON: that of the machine worked with, of the size its maker gives, else as large as its
//! axes travel, else a plate around the parts. It stands in a place of its own in the axes of the machine, and the
//! stock of a setup lies on it where the setup says. The one job owned here: how large the table is, where it stands
//! under a setup, and what of the setup goes past it or past the travels of the machine, in words.

use qymcad_cam::{CamSection, PartCopyId, SetupLaid};
use qymcad_doc::LaidRef;
use qymcad_math::{Box3, Placement, Point3, Rotation3, Span3, tol};
use qymcad_notice::Notice;
use qymcad_phrase::{Arg, Phrase, Said, Tone, key};
use qymcad_post::{Machine, Table, Travels};
use qymcad_scene::{LaidPlate, PlateFramed};
use qymcad_tool::{PlateHolds, Stand};

use crate::kit::{KitAt, machine_of};

/// The tag the table is laid under: it is no part of the section, so it takes a tag of its own beside the section's.
const TABLE: &str = "machining-table";
/// How far a table of no size told reaches past the parts, in their reach from its middle: a fifth of the parts on
/// each side, the margin a part is clamped and cut around on.
const TABLE_REACH: f64 = 1.4;
/// How deep a table of no thickness told is drawn at least: 3 mm, a sheet under the parts. A plate of 20 mm stands
/// taller than a block of 10 mm on it and reads as a part.
const TABLE_DEPTH: f64 = 3.0;
/// How deep it is drawn as a share of its longer side: 2 %, so a table of a metre does not read as a sheet of paper.
const DEPTH_SHARE: f64 = 0.02;
/// Half the sides of the table of no machine with nothing on it, mm: 600 x 400, a router of hobby size.
const EMPTY: Halves = Halves { x: 300.0, y: 200.0 };

/// Half the sides of a table, mm.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Halves {
    x: f64,
    y: f64,
}

impl Halves {
    /// How far past a table of these halves `on`, a box from the middle of the table, reaches; `None` for one within.
    fn passed_by(self, on: Span3) -> Option<f64> {
        let past = [on.max.x - self.x, -on.min.x - self.x, on.max.y - self.y, -on.min.y - self.y];
        let most = past.into_iter().fold(0.0, f64::max);
        (most > tol::SAME_POINT.mm).then_some(most)
    }
}

/// What a table is drawn under.
#[derive(Clone, Copy)]
pub(crate) struct Stood<'a> {
    /// What it stands under.
    pub(crate) under: Under,
    /// The machine worked with; `None` for none.
    pub(crate) machine: Option<&'a Machine>,
}

/// What a table stands under.
#[derive(Clone, Copy)]
pub(crate) enum Under {
    /// The stock of a setup, measured.
    Setup(SetupLaid),
    /// The parts, by their box ([`parts_box`]): before a setup is made, or while its setup is not shown.
    Parts(Box3),
}

/// WHICH PARTS A TABLE WITH NO SETUP SHOWN STANDS UNDER: those `ticked` leaves in; with none of them, those `in_turn`
/// leaves whatever the ticks, so a tick taken off every part leaves the table and the view where they stood.
#[derive(Clone, Copy)]
pub(crate) struct PartsSeen<'a> {
    /// The parts the person's ticks and the setup worked in leave in the view.
    pub(crate) ticked: &'a dyn Fn(PartCopyId) -> bool,
    /// The parts the setup worked in leaves in the view, ticked or not.
    pub(crate) in_turn: &'a dyn Fn(PartCopyId) -> bool,
}

impl PartsSeen<'_> {
    /// Every part, ticked or not: a table looked at whole.
    pub(crate) const EVERY: PartsSeen<'static> = PartsSeen { ticked: &|_| true, in_turn: &|_| true };
}

impl Under {
    /// Under the setup `laid`, else under the parts of `section` that `seen` leaves - their box made only then.
    pub(crate) fn of(laid: Option<SetupLaid>, section: &CamSection, seen: PartsSeen<'_>) -> Under {
        laid.map_or_else(
            || match parts_box(section, seen.ticked) {
                Box3::Empty => Under::Parts(parts_box(section, seen.in_turn)),
                shown @ Box3::Spanned(_) => Under::Parts(shown),
            },
            Under::Setup,
        )
    }
}

/// The size the maker gives the table of `machine`.
fn told(machine: &Machine) -> Option<Halves> {
    match machine.table() {
        Table::Plate(size) => Some(Halves { x: size.width().mm / 2.0, y: size.depth().mm / 2.0 }),
        Table::Unknown => None,
    }
}

/// How far the axes of `machine` travel either way from the middle of its table.
fn travelled(machine: &Machine) -> Option<Halves> {
    match machine.travels() {
        Travels::Known(travels) => Some(Halves { x: travels.x().mm / 2.0, y: travels.y().mm / 2.0 }),
        Travels::Unknown => None,
    }
}

/// THE BOX OF THE PARTS of `section` `shown` leaves in, where they are laid in the world; empty while none is measured.
fn parts_box(section: &CamSection, shown: &dyn Fn(PartCopyId) -> bool) -> Box3 {
    let spans =
        section.parts().filter(|entry| shown(entry.id)).map(|entry| [entry.part.extent.min, entry.part.extent.max]);
    Box3::of_points(spans.flatten())
}

/// HOW THE PARTS STAND ON THE TABLE, as `stood` says: the view seated in the frame of the table, its origin the middle
/// of its top and its axes those of the machine, so the parts, the stock, the zero and the path lie as they lie on the
/// machine, the cutter over them. Under the stock of a setup where the setup puts it; before one is made, under the
/// middle of the parts as they stand in the world; with nothing brought in, at the origin. Reported behaviour: a part
/// brought in while the one setup was unticked stood off at the edge of the table, under that setup's stock.
pub(crate) fn stand_of(stood: &Stood<'_>) -> Stand {
    let frame = match stood.under {
        Under::Setup(laid) => laid.table(),
        Under::Parts(Box3::Spanned(span)) => {
            let shift = Point3 { z: span.min.z, ..span.centre() }.to_vec();
            Placement { rotation: Rotation3::IDENTITY, shift }
        }
        Under::Parts(Box3::Empty) => Placement::IDENTITY,
    };
    let size = stood.machine.and_then(|machine| told(machine).or_else(|| travelled(machine)));
    let halves = size.unwrap_or_else(|| around(stood.under, frame));
    let depth = stood.machine.and_then(thickness).unwrap_or_else(|| {
        let longer = halves.x.max(halves.y) * 2.0;
        TABLE_DEPTH.max(longer * DEPTH_SHARE)
    });
    let span = Span3 {
        min: Point3 { x: -halves.x, y: -halves.y, z: -depth },
        max: Point3 { x: halves.x, y: halves.y, z: 0.0 },
    };
    let plate = LaidPlate { item: LaidRef::new(TABLE, 0), span, world: frame, framed: PlateFramed::Alone };
    let holds = match stood.under {
        Under::Parts(Box3::Empty) => PlateHolds::Nothing,
        Under::Setup(_) | Under::Parts(Box3::Spanned(_)) => PlateHolds::Parts,
    };
    Stand { frame, plate, holds }
}

/// WHAT STANDS ON THE TABLE by a part: the frame of the table in the world, and the box of everything on it in its
/// axes.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct OnTable {
    /// The frame of the table ([`Stand::frame`]).
    pub(crate) frame: Placement,
    /// The box, in the axes of that frame; empty with nothing measured.
    pub(crate) taken: Box3,
}

/// WHAT STANDS ON THE TABLE OF `section` BY ITS PART `part`: the stock of the setup worked in and its parts, `part`
/// among them whatever setup clamps it; every part while there is no setup.
pub(crate) fn on_table(section: &CamSection, part: PartCopyId) -> OnTable {
    let setup = section.active_setup().map(|entry| entry.setup);
    let laid = setup.and_then(|setup| section.measured(setup).ok());
    // where the table stands does not hang on the machine: only its size does
    let frame = stand_of(&Stood { under: Under::of(laid, section, PartsSeen::EVERY), machine: None }).frame;
    let on = |id: PartCopyId| id == part || setup.is_none_or(|setup| setup.parts.contains(&id));
    let parts = parts_box(section, &on).placed(frame.inverse());
    OnTable { frame, taken: laid.map_or(parts, |laid| parts.union(Box3::Spanned(laid.on_table()))) }
}

/// How thick the maker makes the table of `machine`, mm.
fn thickness(machine: &Machine) -> Option<f64> {
    match machine.table() {
        Table::Plate(size) => size.thickness().map(|thick| thick.mm),
        Table::Unknown => None,
    }
}

/// The halves of a table of no size told, standing at `frame`, around what it is `under`: the stock of a setup, which
/// holds the parts it clamps; else the box of the parts. The parts of other setups are clamped in their turn and do not
/// widen the table of this one.
fn around(under: Under, frame: Placement) -> Halves {
    let on = match under {
        Under::Setup(laid) => laid.on_table(),
        Under::Parts(parts) => match parts.placed(frame.inverse()) {
            Box3::Spanned(span) => span,
            Box3::Empty => return EMPTY,
        },
    };
    let reach = |low: f64, high: f64| high.abs().max(low.abs()) * TABLE_REACH;
    Halves { x: reach(on.min.x, on.max.x), y: reach(on.min.y, on.max.y) }
}

/// How the parts of the setup `at` of `section` stand ([`stand_of`]), on the table of the machine it is written for;
/// `None` for a setup gone.
pub(crate) fn stand_in(section: &CamSection, at: KitAt<'_>) -> Option<Stand> {
    let laid = section.measured(section.setup(at.setup)?).ok();
    let under = Under::of(laid, section, PartsSeen::EVERY);
    Some(stand_of(&Stood { under, machine: machine_of(section, at).as_deref() }))
}

/// What there is to say of a table and of a setup on it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum TableSaid {
    /// Its size is not given by the maker: it is drawn as large as the axes travel.
    ByTravels,
    /// Neither its size nor the travels are known: it is drawn around the parts.
    SizeUnknown,
    /// The stock reaches past the table.
    PastTable {
        /// By how much at the most, mm.
        by: f64,
    },
    /// The stock reaches past where the axes travel, the middle of the travels over the middle of the table.
    PastTravels {
        /// By how much at the most, mm.
        by: f64,
    },
    /// The stock is taller than the axis Z travels.
    Taller {
        /// How tall it is, mm.
        tall: f64,
        /// How far the axis travels, mm.
        travel: f64,
    },
}

impl Said for TableSaid {
    fn phrase(&self) -> Phrase {
        match *self {
            TableSaid::ByTravels => Phrase::new(key!("cam-table-by-travels")),
            TableSaid::SizeUnknown => Phrase::new(key!("cam-table-unknown")),
            TableSaid::PastTable { by } => Phrase::new(key!("cam-table-past")).with("by", Arg::length(by)),
            TableSaid::PastTravels { by } => Phrase::new(key!("cam-table-past-travels")).with("by", Arg::length(by)),
            TableSaid::Taller { tall, travel } => Phrase::new(key!("cam-table-taller"))
                .with("tall", Arg::length(tall))
                .with("travel", Arg::length(travel)),
        }
    }

    fn tone(&self) -> Tone {
        match self {
            TableSaid::ByTravels | TableSaid::SizeUnknown => Tone::Info,
            TableSaid::PastTable { .. } | TableSaid::PastTravels { .. } | TableSaid::Taller { .. } => Tone::Warning,
        }
    }
}

/// WHAT THE TABLE OF `machine` IS DRAWN BY where its maker does not give its size; `None` where one does.
pub(crate) fn drawn_by(machine: &Machine) -> Option<TableSaid> {
    let guessed = || travelled(machine).map_or(TableSaid::SizeUnknown, |_| TableSaid::ByTravels);
    told(machine).is_none().then(guessed)
}

/// WHAT OF THE STOCK `laid` GOES PAST `machine`: past its table, past the travels along X and Y, taller than Z goes.
pub(crate) fn past(laid: SetupLaid, machine: &Machine) -> Vec<Notice> {
    let on = laid.on_table();
    let off_table = told(machine).and_then(|halves| halves.passed_by(on)).map(|by| TableSaid::PastTable { by });
    let off_travels =
        travelled(machine).and_then(|halves| halves.passed_by(on)).map(|by| TableSaid::PastTravels { by });
    let tall = on.max.z - on.min.z;
    let taller = match machine.travels() {
        Travels::Known(travels) if tall > travels.z().mm + tol::SAME_POINT.mm => {
            Some(TableSaid::Taller { tall, travel: travels.z().mm })
        }
        Travels::Known(_) | Travels::Unknown => None,
    };
    [off_table, off_travels, taller].into_iter().flatten().map(|said| Notice::of(&said)).collect()
}
