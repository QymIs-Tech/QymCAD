//! THE MACHINE AND THE CONTROLLER A SETUP WRITES FOR: the copy the section keeps of them, or the controller of the
//! shelf of its id for a setup of no machine; and the copy a setup asked with a machine takes off the shelf. The one
//! job owned here: what writes a setup, read for a program and for the view alike, and the bytes of the copy asked,
//! read by the readers of their kinds where they enter.

use std::sync::Arc;

use qymcad_cam::{KitBytes, KitCopy, KitPart, ResourceText, SetupAsk, SetupId, SetupKit, kit_name};
use qymcad_doc::{Refusal, Section};
use qymcad_home::{ResourceBytes, ResourceId, ResourceKind};
use qymcad_phrase::{Phrase, Said, Tone, key};
use qymcad_post::{AxisRates, Controller, Machine};
use qymcad_tool::{ShelfDoor, ShelfItem, ToolRead};
use qymcad_toolpath::{AxisFeeds, Feed, MachineLimits};

use crate::kept::OwnSection;
use crate::section::told;

/// How fast a machine goes through the air while its profile does not say, mm/min: a router of hobby size.
pub(crate) const RAPID_UNKNOWN: f64 = 5000.0;

/// Why a setup has nothing to write with.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum KitSaid {
    /// No controller of the shelf has the id a setup of no machine names.
    NoController,
    /// The machine chosen is on no shelf, and the setup keeps no copy of it.
    MachineGone,
    /// The controller the machine names is on no shelf.
    MachineControllerGone,
    /// The copy the setup keeps does not read: its side files lost or spoilt.
    CopyUnread,
}

impl Said for KitSaid {
    fn phrase(&self) -> Phrase {
        match self {
            KitSaid::NoController => Phrase::new(key!("cam-no-controller")),
            KitSaid::MachineGone => Phrase::new(key!("cam-machine-gone")),
            KitSaid::MachineControllerGone => Phrase::new(key!("cam-machine-controller-gone")),
            KitSaid::CopyUnread => Phrase::new(key!("cam-kit-unread")),
        }
    }

    fn tone(&self) -> Tone {
        match self {
            KitSaid::NoController | KitSaid::MachineGone | KitSaid::MachineControllerGone | KitSaid::CopyUnread => {
                Tone::Refusal
            }
        }
    }
}

/// What a setup is written with.
pub(crate) struct KitRead {
    /// The machine; `None` for a setup of no machine.
    pub(crate) machine: Option<Machine>,
    /// The controller.
    pub(crate) controller: Controller,
}

/// Where the kit of a setup is read from.
#[derive(Clone, Copy)]
pub(crate) struct KitAt<'a> {
    /// The setup.
    pub(crate) setup: SetupId,
    /// The section of the document: the side files of the copies.
    pub(crate) sides: Option<&'a Section>,
    /// The person's shelf.
    pub(crate) shelves: &'a dyn ShelfDoor,
}

impl<'a> KitAt<'a> {
    /// The kit of the setup `setup` of the section `own`, as a tool in hand reads it.
    pub(crate) fn of_read(read: &ToolRead<'a>, own: &OwnSection, setup: SetupId) -> KitAt<'a> {
        KitAt { setup, sides: read.doc.section(own.code()), shelves: read.shelves }
    }
}

/// THE ITEM OF `kind` OF THE ID `id` ON THE SHELF; `None` for none: the one lookup of a resource of the shelf by
/// its id.
pub(crate) fn shelf_item<'a>(shelves: &'a dyn ShelfDoor, kind: ResourceKind, id: &ResourceId) -> Option<&'a ShelfItem> {
    shelves.items(kind).iter().find(|item| item.id == *id)
}

/// The bytes of the item of `kind` of the id `id` on the shelf; `None` for none, or one that is a folder.
fn shelf_bytes(shelves: &dyn ShelfDoor, kind: ResourceKind, id: &ResourceId) -> Option<Arc<[u8]>> {
    match &shelf_item(shelves, kind, id)?.bytes {
        ResourceBytes::File(bytes) => Some(Arc::from(bytes.as_slice())),
        ResourceBytes::Folder(_) => None,
    }
}

/// THE MACHINE OF A SETUP for what is drawn and timed: the one whose copy it keeps; `None` for a setup of no machine,
/// whose controller is not read for it, and for a copy that does not read, which only the writing of a program refuses.
pub(crate) fn machine_of(kit: &SetupKit, at: KitAt<'_>) -> Option<Machine> {
    machine_read(kit, at).ok()?
}

/// WHAT THE MACHINE OF A SETUP HOLDS ITS RATES BY; nothing known for no machine.
pub(crate) fn limits_of(machine: Option<&Machine>) -> MachineLimits {
    machine.map_or(MachineLimits::UNKNOWN, Machine::limits)
}

/// THE MACHINE OF A SETUP ASKED and not made yet: the one it is asked with, off the shelf; else the one whose copy the
/// setup `changed` keeps already ([`machine_of`]), `None` for a setup being made.
pub(crate) fn machine_asked_of(ask: &SetupAsk, changed: Option<KitAt<'_>>) -> Option<Machine> {
    match &ask.copy {
        Some(copy) => Machine::parse(&copy.machine.bytes).ok(),
        None => machine_of(&ask.setup.kit, changed?),
    }
}

/// The machine whose copy the setup keeps; `None` for a setup of no machine.
///
/// # Errors
///
/// The copy lost or spoilt.
fn machine_read(kit: &SetupKit, at: KitAt<'_>) -> Result<Option<Machine>, Refusal> {
    match kit {
        SetupKit::Unbound { .. } => Ok(None),
        SetupKit::Copied(copy) => {
            let bytes = copied_side(copy, at, KitPart::Machine).ok_or_else(|| told(&KitSaid::CopyUnread))?;
            Machine::parse(&bytes).map(Some).map_err(|_| told(&KitSaid::CopyUnread))
        }
    }
}

/// HOW FAST THE WORK OF A SETUP GOES THROUGH THE AIR: what its time is counted by.
#[derive(Clone, Copy, Debug)]
pub(crate) struct RapidRates {
    /// The rates counted by.
    pub(crate) rates: AxisFeeds,
    /// Those its machine says; unknown for rates assumed.
    pub(crate) told: AxisRates,
}

/// THE RAPIDS OF `machine` the time of a setup is counted by: those it says, else [`RAPID_UNKNOWN`].
///
/// # Errors
///
/// The rate assumed is no feed: a fault of this crate's own data.
pub(crate) fn rapid_rates(machine: Option<&Machine>) -> Result<RapidRates, Refusal> {
    let said = machine.map_or(AxisRates::Unknown, Machine::rapid);
    let rates = match said {
        AxisRates::Known(rates) => rates,
        AxisRates::Unknown => {
            let rate = Feed::new(RAPID_UNKNOWN).map_err(|refusal| told(&refusal))?;
            AxisFeeds { xy: rate, z: rate }
        }
    };
    Ok(RapidRates { rates, told: said })
}

/// THE MACHINE AND THE CONTROLLER THE SETUP WRITES FOR: the copy it keeps, read from the side files of the section;
/// the controller of the shelf of the id a setup of no machine names.
///
/// # Errors
///
/// The controller gone from the shelf, the copy lost or spoilt.
pub(crate) fn kit_of(kit: &SetupKit, at: KitAt<'_>) -> Result<KitRead, Refusal> {
    Ok(KitRead { machine: machine_read(kit, at)?, controller: controller_of(kit, at)? })
}

/// THE CONTROLLER THE SETUP WRITES FOR alone, its machine not read: the copy it keeps; that of the shelf of the id a
/// setup of no machine names.
///
/// # Errors
///
/// The controller gone from the shelf, the copy lost or spoilt.
pub(crate) fn controller_of(kit: &SetupKit, at: KitAt<'_>) -> Result<Controller, Refusal> {
    match kit {
        SetupKit::Unbound { controller } => {
            let bytes = shelf_bytes(at.shelves, ResourceKind::Controller, controller)
                .ok_or_else(|| told(&KitSaid::NoController))?;
            Controller::parse(&bytes).map_err(|_| told(&KitSaid::NoController))
        }
        SetupKit::Copied(copy) => {
            let bytes = copied_side(copy, at, KitPart::Controller).ok_or_else(|| told(&KitSaid::CopyUnread))?;
            Controller::parse(&bytes).map_err(|_| told(&KitSaid::CopyUnread))
        }
    }
}

/// The bytes of `part` of the copy a setup keeps, in the side files of the section; `None` when the section lost it.
fn copied_side(copy: &KitCopy, at: KitAt<'_>, part: KitPart) -> Option<Arc<[u8]>> {
    let name = kit_name(at.setup, copy.rev, part)?;
    at.sides?.side(&name).map(|file| Arc::clone(file.bytes()))
}

/// THE BYTES OF THE COPY A SETUP KEEPS of its machine and its controller, for a copy of the setup to keep its own;
/// `None` for a setup of no machine, and for a copy the section lost.
pub(crate) fn kept_bytes(kit: &SetupKit, at: KitAt<'_>) -> Option<KitBytes> {
    let SetupKit::Copied(copy) = kit else { return None };
    Some(KitBytes {
        machine: ResourceText { id: copy.machine.clone(), bytes: copied_side(copy, at, KitPart::Machine)? },
        controller: ResourceText { id: copy.controller.clone(), bytes: copied_side(copy, at, KitPart::Controller)? },
    })
}

/// THE SETUP `setup` ASKED WITH THE MACHINE `machine`: its machine and the controller the machine names copied off the
/// shelf as they stand now, each read by its kind's reader where it enters - a setup reopened and applied takes a
/// changed file of its machine into the project; the copy the setup keeps already when the shelf cannot give the
/// machine whole (its file gone or spoilt, its controller gone); with no machine, the setup as asked.
///
/// # Errors
///
/// The machine kept by no copy of the setup and not given whole by the shelf.
pub(crate) fn asked_with(
    setup: qymcad_cam::Setup,
    machine: Option<&ResourceId>,
    shelves: &dyn ShelfDoor,
) -> Result<SetupAsk, Refusal> {
    let Some(machine) = machine else { return Ok(SetupAsk::plain(setup)) };
    match copied(machine, shelves) {
        Ok(copy) => Ok(SetupAsk { setup, copy: Some(copy) }),
        // the copy the setup keeps writes on when the shelf cannot give the machine whole
        Err(_) if setup.kit.machine() == Some(machine) => Ok(SetupAsk::plain(setup)),
        Err(refusal) => Err(refusal),
    }
}

/// The copy of the machine `machine` and of the controller it names off the shelf, each read where it enters.
fn copied(machine: &ResourceId, shelves: &dyn ShelfDoor) -> Result<KitBytes, Refusal> {
    let machine_bytes =
        shelf_bytes(shelves, ResourceKind::Machine, machine).ok_or_else(|| told(&KitSaid::MachineGone))?;
    let read = Machine::parse(&machine_bytes).map_err(|problem| told(&problem))?;
    let driven = driven_by(&read, shelves)?;
    Ok(KitBytes {
        machine: ResourceText { id: read.id().clone(), bytes: machine_bytes },
        controller: ResourceText { id: driven.controller.id().clone(), bytes: driven.bytes },
    })
}

/// A controller of the shelf and the bytes it was read from.
struct Driven {
    controller: Controller,
    bytes: Arc<[u8]>,
}

/// The controller of the shelf the machine `machine` names.
fn driven_by(machine: &Machine, shelves: &dyn ShelfDoor) -> Result<Driven, Refusal> {
    let bytes = shelf_bytes(shelves, ResourceKind::Controller, machine.controller())
        .ok_or_else(|| told(&KitSaid::MachineControllerGone))?;
    let controller = Controller::parse(&bytes).map_err(|problem| told(&problem))?;
    Ok(Driven { controller, bytes })
}

/// THE MACHINE `machine` WITH THE CONTROLLER IT NAMES, off the shelf: what a machine being edited writes with.
///
/// # Errors
///
/// The controller is on no shelf, or does not read.
pub(crate) fn kit_with(machine: Machine, shelves: &dyn ShelfDoor) -> Result<KitRead, Refusal> {
    let controller = driven_by(&machine, shelves)?.controller;
    Ok(KitRead { machine: Some(machine), controller })
}
