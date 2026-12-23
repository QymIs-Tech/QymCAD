//! THE MACHINE AND THE CONTROLLER PROGRAMS ARE WRITTEN FOR: those of the project, or the copy a setup of an older
//! project keeps of its own; those the person chose last where the project has none yet; and the copy a choice takes
//! off the shelf. The one job owned here: what writes a setup, read for a program and for the view alike, the choice
//! read off a bar or a request ([`KitPicked`]), and the bytes of the copy asked, read by the readers of their kinds
//! where they enter.

use std::sync::Arc;

use qymcad_cam::{
    CamSection, KitAsk, KitBytes, KitCopy, KitHeld, KitHome, KitPart, ResourceText, Setup, SetupId, SetupKit, kit_name,
};
use qymcad_doc::{Refusal, Section};
use qymcad_home::{ResourceBytes, ResourceId, ResourceKind};
use qymcad_math::Fnv128;
use qymcad_phrase::{Phrase, Said, Tone, key};
use qymcad_post::{AxisRates, Controller, Machine};
use qymcad_tool::{BenchView, ChoiceKey, ModeIs, ShelfDoor, ShelfItem, ToolRead, ToolSettings};
use qymcad_toolpath::{AxisFeeds, ChangeSeconds, Feed, MachineLimits, SpindleNose};

use crate::kept::OwnSection;
use crate::section::told;
use crate::shelved::{digest_key, id_digest};
use crate::tool_parts::ChoiceOf;

/// The mode group of the machine: its choices are the machines of the shelf, each by its id, and none.
pub(crate) const MACHINE: &str = "machine";
/// The choice of no machine: programs are written for the controller chosen, no machine checked.
pub(crate) const NO_MACHINE: &str = "none";
/// The mode group of the controller: its choices are the controllers of the shelf, each by its id, and the usual one.
pub(crate) const CONTROLLER: &str = "controller";
/// The choice of the usual controller: the one the machine names; the first one ([`Setup::first_controller`]) with no
/// machine.
pub(crate) const USUAL: &str = "usual";

/// How fast a machine goes through the air while its profile does not say, mm/min: a router of hobby size.
pub(crate) const RAPID_UNKNOWN: f64 = 5000.0;

/// Why a setup has nothing to write with.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum KitSaid {
    /// No controller of the shelf has the id a kit of no machine names.
    NoController,
    /// The machine chosen is on no shelf, and the project keeps no copy of it.
    MachineGone,
    /// The controller of the machine is on no shelf.
    MachineControllerGone,
    /// The copy kept does not read: its side files lost or spoilt.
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

/// What a setup is written with, shared with whoever keeps it read: the shelf or the section.
pub(crate) struct KitRead {
    /// The machine; `None` for a setup of no machine.
    pub(crate) machine: Option<Arc<Machine>>,
    /// The controller.
    pub(crate) controller: Arc<Controller>,
}

/// Where the bytes of a kit are read from.
#[derive(Clone, Copy)]
pub(crate) struct KitFrom<'a> {
    /// The section of the document: the side files of the copies.
    pub(crate) sides: Option<&'a Section>,
    /// The person's shelf.
    pub(crate) shelves: &'a dyn ShelfDoor,
    /// The section of the machining: what was read of the copies before.
    pub(crate) own: &'a OwnSection,
}

impl<'a> KitFrom<'a> {
    /// The bytes of the section `own`, as a workbench reads them.
    pub(crate) fn of_view(view: &BenchView<'a>, own: &'a OwnSection) -> KitFrom<'a> {
        KitFrom { sides: view.doc.section(own.code()), shelves: view.shelves, own }
    }

    /// The bytes of the section `own`, as a tool in hand reads them.
    pub(crate) fn of_read(read: &ToolRead<'a>, own: &'a OwnSection) -> KitFrom<'a> {
        KitFrom { sides: read.doc.section(own.code()), shelves: read.shelves, own }
    }
}

/// A PART OF A COPY OF A KIT AS THE SECTION KEEPS IT READ.
#[derive(Debug)]
pub(crate) enum KitParsed {
    /// A machine.
    Machine(Arc<Machine>),
    /// A controller.
    Controller(Arc<Controller>),
}

/// A PART OF A KIT AS IT IS READ: a machine or a controller, kept read by the shelf and by the section and shared,
/// never copied, by whoever asks.
pub(crate) trait KitPartRead: Sized + Send + Sync + 'static {
    /// Which part it is.
    const PART: KitPart;

    /// It read from `bytes`; `None` for bytes that do not read.
    fn parsed(bytes: &[u8]) -> Option<Self>;

    /// It as the section keeps it.
    fn kept(read: Arc<Self>) -> KitParsed;

    /// It among what the section keeps; `None` for the other part.
    fn of_kept(kept: &KitParsed) -> Option<&Arc<Self>>;
}

impl KitPartRead for Machine {
    const PART: KitPart = KitPart::Machine;

    fn parsed(bytes: &[u8]) -> Option<Machine> {
        Machine::parse(bytes).ok()
    }

    fn kept(read: Arc<Machine>) -> KitParsed {
        KitParsed::Machine(read)
    }

    fn of_kept(kept: &KitParsed) -> Option<&Arc<Machine>> {
        match kept {
            KitParsed::Machine(machine) => Some(machine),
            KitParsed::Controller(_) => None,
        }
    }
}

impl KitPartRead for Controller {
    const PART: KitPart = KitPart::Controller;

    fn parsed(bytes: &[u8]) -> Option<Controller> {
        Controller::parse(bytes).ok()
    }

    fn kept(read: Arc<Controller>) -> KitParsed {
        KitParsed::Controller(read)
    }

    fn of_kept(kept: &KitParsed) -> Option<&Arc<Controller>> {
        match kept {
            KitParsed::Controller(controller) => Some(controller),
            KitParsed::Machine(_) => None,
        }
    }
}

/// THE PART OF A KIT OF THE ID `id` AS THE SHELF READ IT when its folder was looked at: no frame reads it again.
fn shelf_read<T: KitPartRead>(shelves: &dyn ShelfDoor, id: &ResourceId) -> Option<Arc<T>> {
    shelf_item(shelves, shelved_as(T::PART), id)?.read.shared::<T>()
}

/// A setup and where the bytes of its kit are read from.
#[derive(Clone, Copy)]
pub(crate) struct KitAt<'a> {
    /// The setup.
    pub(crate) setup: SetupId,
    /// The bytes.
    pub(crate) from: KitFrom<'a>,
}

impl<'a> KitAt<'a> {
    /// The kit of the setup `setup` of the section `own`, as a tool in hand reads it.
    pub(crate) fn of_read(read: &ToolRead<'a>, own: &'a OwnSection, setup: SetupId) -> KitAt<'a> {
        KitAt { setup, from: KitFrom::of_read(read, own) }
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

/// THE MACHINE OF THE SETUP `at` OF `section` for what is drawn and timed; `None` for none, its controller not read,
/// and for a copy that does not read, which only the writing of a program refuses.
pub(crate) fn machine_of(section: &CamSection, at: KitAt<'_>) -> Option<Arc<Machine>> {
    machine_read(&section.kit_in(at.setup), at.from).ok()?
}

/// WHAT THE MACHINE OF A SETUP HOLDS ITS RATES BY; nothing known for no machine.
pub(crate) fn limits_of(machine: Option<&Machine>) -> MachineLimits {
    machine.map_or(MachineLimits::UNKNOWN, Machine::limits)
}

/// The machine of the kit `held`; `None` for a kit of no machine.
///
/// # Errors
///
/// The copy lost or spoilt.
fn machine_read(held: &KitHeld, from: KitFrom<'_>) -> Result<Option<Arc<Machine>>, Refusal> {
    match &held.kit {
        SetupKit::Unbound { .. } => Ok(None),
        SetupKit::Copied(copy) => {
            SideOf { home: held.home, copy }.read(from).map(Some).ok_or_else(|| told(&KitSaid::CopyUnread))
        }
    }
}

/// WHAT THE CHECK AND THE RUN OF A PATH READ OF THE MACHINE OF A SETUP: how fast it flies through the air, and the
/// nose of its spindle over the holder where its maker tells it.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Flying {
    /// Its rapids ([`rapid_rates`]).
    pub(crate) rapids: RapidRates,
    /// The nose of its spindle.
    pub(crate) nose: Option<SpindleNose>,
    /// How long it changes a tool, where that is told.
    pub(crate) change: Option<ChangeSeconds>,
}

impl Flying {
    /// It put in `hash`: its rapids and the steps of the nose, what a check or a run read of it is keyed by.
    pub(crate) fn key_in(&self, hash: &mut Fnv128) {
        for rate in [self.rapids.rates.xy, self.rapids.rates.z] {
            hash.bytes(&rate.mm_per_min().to_le_bytes());
        }
        for step in self.nose.iter().flat_map(SpindleNose::steps) {
            for size in [step.height, step.bottom, step.top] {
                hash.bytes(&size.mm.to_le_bytes());
            }
        }
        if let Some(change) = self.change {
            hash.bytes(&change.get().to_le_bytes());
        }
    }
}

/// What the check of a path reads of `machine` ([`Flying`]): no machine flies at [`RAPID_UNKNOWN`] with no nose.
///
/// # Errors
///
/// The rate assumed is no feed: a fault of this crate's own data.
pub(crate) fn flying_of(machine: Option<&Machine>) -> Result<Flying, Refusal> {
    let nose = machine.and_then(Machine::spindle_nose).cloned();
    Ok(Flying { rapids: rapid_rates(machine)?, nose, change: machine.and_then(Machine::change_time) })
}

/// HOW FAST THE WORK OF A SETUP GOES THROUGH THE AIR: what its time is counted by.
#[derive(Clone, Copy, Debug, PartialEq)]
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

/// THE MACHINE AND THE CONTROLLER THE SETUP `at` OF `section` IS WRITTEN FOR: the copy kept, read from the side files
/// of the section; the controller of the shelf of the id a kit of no machine names.
///
/// # Errors
///
/// The controller gone from the shelf, the copy lost or spoilt.
pub(crate) fn kit_of(section: &CamSection, at: KitAt<'_>) -> Result<KitRead, Refusal> {
    let machine = machine_read(&section.kit_in(at.setup), at.from)?;
    Ok(KitRead { machine, controller: controller_of(section, at)? })
}

/// THE CONTROLLER THE SETUP `at` OF `section` IS WRITTEN FOR alone, its machine not read.
///
/// # Errors
///
/// The controller gone from the shelf, the copy lost or spoilt.
pub(crate) fn controller_of(section: &CamSection, at: KitAt<'_>) -> Result<Arc<Controller>, Refusal> {
    controller_held(&section.kit_in(at.setup), at.from)
}

/// THE CONTROLLER OF THE KIT `held`: off the shelf for a kit of no machine, out of the copy it keeps for one.
///
/// # Errors
///
/// The controller gone from the shelf, the copy lost or spoilt.
fn controller_held(held: &KitHeld, from: KitFrom<'_>) -> Result<Arc<Controller>, Refusal> {
    match &held.kit {
        SetupKit::Unbound { controller } => {
            shelf_read(from.shelves, controller).ok_or_else(|| told(&KitSaid::NoController))
        }
        SetupKit::Copied(copy) => SideOf { home: held.home, copy }.read(from).ok_or_else(|| told(&KitSaid::CopyUnread)),
    }
}

/// A copy and what keeps it: its side files are named by both.
#[derive(Clone, Copy)]
struct SideOf<'a> {
    home: KitHome,
    copy: &'a KitCopy,
}

impl SideOf<'_> {
    /// The bytes of `part` of the copy, in the side files of the section; `None` when the section lost it.
    fn bytes(self, from: KitFrom<'_>, part: KitPart) -> Option<Arc<[u8]>> {
        let name = kit_name(self.home, self.copy.rev, part)?;
        from.sides?.side(&name).map(|file| Arc::clone(file.bytes()))
    }

    /// The part `T` of the copy read, once for its bytes; `None` when the section lost it or it does not read.
    fn read<T: KitPartRead>(self, from: KitFrom<'_>) -> Option<Arc<T>> {
        from.own.kit_read(&self.bytes(from, T::PART)?)
    }
}

/// THE BYTES OF THE COPY `held` KEEPS of its machine and its controller; `None` for a kit of no machine, and for a copy
/// the section lost.
pub(crate) fn kept_bytes(held: &KitHeld, from: KitFrom<'_>) -> Option<KitBytes> {
    let SetupKit::Copied(copy) = &held.kit else { return None };
    let side = SideOf { home: held.home, copy };
    Some(KitBytes {
        machine: ResourceText { id: copy.machine.clone(), bytes: side.bytes(from, KitPart::Machine)? },
        controller: ResourceText { id: copy.controller.clone(), bytes: side.bytes(from, KitPart::Controller)? },
    })
}

/// A MACHINE AND A CONTROLLER AS THEY ARE CHOSEN on a bar, in a request, and in what a tool remembers: by the ids of
/// the shelf.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct KitPicked {
    /// The machine; `None` for none.
    pub(crate) machine: Option<ResourceId>,
    /// The controller; `None` for the usual one ([`USUAL`]).
    pub(crate) controller: Option<ResourceId>,
}

impl KitPicked {
    /// WHAT `choices` CHOOSE, each key told back into the id of the shelf or of the copy `held` keeps whose key it is
    /// ([`kit_key`]); `None` where they say nothing of the machine, or choose one that is gone: never another in its
    /// place.
    pub(crate) fn of(choices: &[ModeIs], from: KitFrom<'_>, held: Option<&KitHeld>) -> Option<KitPicked> {
        let chosen = |group| crate::named::chosen_in(choices, group).map(|is| is.choice.as_str());
        // `Some(None)` for none chosen, `None` for one gone
        let named = |part, code: &str, unless: &str| {
            if code == unless { Some(None) } else { id_of_key(code, KitWhere { part, from, held }).map(Some) }
        };
        let controller = match chosen(CONTROLLER) {
            Some(code) => named(KitPart::Controller, code, USUAL)?,
            None => None,
        };
        Some(KitPicked { machine: named(KitPart::Machine, chosen(MACHINE)?, NO_MACHINE)?, controller })
    }

    /// The choices that choose it, each resource by its key ([`kit_key`]).
    pub(crate) fn choices(&self) -> Vec<ModeIs> {
        let code = |id: &Option<ResourceId>, none: &str| {
            id.as_ref().and_then(kit_key).map_or_else(|| none.to_owned(), |key| key.as_str().to_owned())
        };
        [ChoiceOf { group: MACHINE, code: code(&self.machine, NO_MACHINE) }]
            .into_iter()
            .chain([ChoiceOf { group: CONTROLLER, code: code(&self.controller, USUAL) }])
            .filter_map(|one| one.mode().ok())
            .collect()
    }

    /// The kit `held` as it is chosen: its controller the usual one where its machine names it.
    pub(crate) fn of_held(held: &KitHeld, from: KitFrom<'_>) -> KitPicked {
        let usual = usual_controller(machine_read(held, from).ok().flatten().as_deref());
        let controller = held.kit.controller();
        KitPicked {
            machine: held.kit.machine().cloned(),
            controller: (*controller != usual).then(|| controller.clone()),
        }
    }

    /// THE CONTROLLER IT NAMES: its own, else the usual one of `machine` ([`usual_controller`]).
    pub(crate) fn controller_id(&self, machine: Option<&Machine>) -> ResourceId {
        self.controller.clone().unwrap_or_else(|| usual_controller(machine))
    }

    /// The kit the person chose last, as `settings` remember it; `None` for none, and for one whose machine is on the
    /// shelf no more, or whose controller is not.
    fn remembered(from: KitFrom<'_>, settings: &ToolSettings) -> Option<KitPicked> {
        let kept = settings.kept.get(&crate::machine_tool::id().ok()?)?;
        let picked = KitPicked::of(&kept.modes, from, None)?;
        let there = |part, id: &Option<ResourceId>| {
            id.as_ref().is_none_or(|id| shelf_item(from.shelves, shelved_as(part), id).is_some())
        };
        (there(KitPart::Machine, &picked.machine) && there(KitPart::Controller, &picked.controller)).then_some(picked)
    }
}

/// The beginning of the key of a resource whose id is no code: the digest of the id follows.
const DIGESTED: &str = "kit-";

/// THE KEY OF THE CHOICE OF THE RESOURCE `id` on a bar: the id itself where it is a code, else a digest of it, so a
/// machine or a controller of the person's named as no code ("My router", `my_router`) is still listed and chosen. An
/// id that begins as a digest does is digested too, so no id is taken for the digest of another.
pub(crate) fn kit_key(id: &ResourceId) -> Option<ChoiceKey> {
    let plain = !id.as_str().starts_with(DIGESTED);
    let own = plain.then(|| ChoiceKey::new(id.as_str()).ok()).flatten();
    own.or_else(|| digest_key(DIGESTED, id_digest(id)))
}

/// Where the id a key of a part of a kit chooses is looked for.
#[derive(Clone, Copy)]
struct KitWhere<'a> {
    /// The part.
    part: KitPart,
    /// The shelf.
    from: KitFrom<'a>,
    /// The kit the project keeps a copy of.
    held: Option<&'a KitHeld>,
}

/// THE ID `key` CHOOSES: the resource of the shelf or of the copy kept whose key it is, else the key read as an id;
/// `None` for a digest that names nothing known, which is gone.
fn id_of_key(key: &str, at: KitWhere<'_>) -> Option<ResourceId> {
    let shelved = at.from.shelves.items(shelved_as(at.part)).iter().map(|item| &item.id);
    let kept = at.held.and_then(|held| match at.part {
        KitPart::Machine => held.kit.machine(),
        KitPart::Controller => Some(held.kit.controller()),
    });
    let mut known = shelved.chain(kept);
    let found = known.find(|id| kit_key(id).is_some_and(|keyed| keyed.as_str() == key));
    let read = || if key.starts_with(DIGESTED) { None } else { ResourceId::new(key) };
    found.cloned().or_else(read)
}

/// THE USUAL CONTROLLER OF `machine`: the one its maker names; the first for no machine.
pub(crate) fn usual_controller(machine: Option<&Machine>) -> ResourceId {
    machine.map_or_else(Setup::first_controller, |machine| machine.controller().clone())
}

/// The kit of `section` as it stands: the one the active setup is written for, the project's with no setup made. What a
/// choice falls back on where the shelf lost it.
pub(crate) fn held_by(section: &CamSection) -> KitHeld {
    section.active_setup().map_or_else(|| section.project_kit(), |entry| section.kit_in(entry.id))
}

/// THE KIT WORK IS DONE WITH NOW.
pub(crate) enum KitNow {
    /// The one the active setup is written for, or the one chosen for the project with no setup made.
    Held(KitHeld),
    /// None in the project and no setup written yet: the one the person chose last, which the project takes with its
    /// first setup.
    Remembered(KitPicked),
}

/// THE MACHINE AND THE CONTROLLER WORK IS DONE WITH NOW in `section`; `None` where none was ever chosen, and where
/// setups were made with none chosen: they are written for no machine, so none is shown over them, whatever the person
/// chose in another project.
pub(crate) fn kit_now(section: &CamSection, from: KitFrom<'_>, settings: &ToolSettings) -> Option<KitNow> {
    let held = held_by(section);
    if held.home != KitHome::Project || section.kit().is_some() {
        return Some(KitNow::Held(held));
    }
    remembered_for(section, from, settings).map(KitNow::Remembered)
}

/// The kit the person chose last, while `section` has none chosen and no setup made: the one the project takes with
/// its first setup; `None` past that.
fn remembered_for(section: &CamSection, from: KitFrom<'_>, settings: &ToolSettings) -> Option<KitPicked> {
    let unchosen = section.kit().is_none() && section.setups().next().is_none();
    if unchosen { KitPicked::remembered(from, settings) } else { None }
}

/// THE KIT A SETUP BEING MADE IN `section` WILL BE WRITTEN FOR: the project's - a new setup keeps no kit of its own,
/// whatever the active one keeps; with no kit chosen for the project and no setup made yet, the one the person chose
/// last, which the project takes with that first setup.
pub(crate) fn kit_of_new(section: &CamSection, from: KitFrom<'_>, settings: &ToolSettings) -> KitNow {
    remembered_for(section, from, settings).map_or_else(|| KitNow::Held(section.project_kit()), KitNow::Remembered)
}

impl KitNow {
    /// Its machine, for what is drawn; `None` for none and for one that does not read.
    pub(crate) fn machine(&self, from: KitFrom<'_>) -> Option<Arc<Machine>> {
        match self {
            KitNow::Held(held) => machine_read(held, from).ok()?,
            KitNow::Remembered(picked) => machine_picked(picked, None, from),
        }
    }

    /// Its controller, for the words of the program; `None` for one that does not read. A kit picked of no controller
    /// of its own takes the usual one of its machine, else the first.
    pub(crate) fn controller(&self, from: KitFrom<'_>) -> Option<Arc<Controller>> {
        match self {
            KitNow::Held(held) => controller_held(held, from).ok(),
            KitNow::Remembered(picked) => controller_picked(picked, None, from),
        }
    }
}

/// The machine `picked` names, off the shelf, or the copy `held` keeps of one gone from it; `None` for none and for one
/// that does not read.
pub(crate) fn machine_picked(picked: &KitPicked, held: Option<&KitHeld>, from: KitFrom<'_>) -> Option<Arc<Machine>> {
    part_read(picked.machine.as_ref()?, held, from)
}

/// The controller `picked` names - its own, else the usual one of its machine - off the shelf, or the copy `held` keeps
/// of one gone from it; `None` for one that does not read.
pub(crate) fn controller_picked(
    picked: &KitPicked,
    held: Option<&KitHeld>,
    from: KitFrom<'_>,
) -> Option<Arc<Controller>> {
    let id = picked.controller_id(machine_picked(picked, held, from).as_deref());
    part_read(&id, held, from)
}

/// THE PART `T` OF A KIT OF THE ID `id` READ: as the shelf read it, else out of the copy `held` keeps when it is the
/// same one, read once for its bytes; `None` for one on neither or that does not read.
fn part_read<T: KitPartRead>(id: &ResourceId, held: Option<&KitHeld>, from: KitFrom<'_>) -> Option<Arc<T>> {
    let copy = || from.own.kit_read(&kept_of(T::PART, id, kept_bytes(held?, from).as_ref())?);
    shelf_read(from.shelves, id).or_else(copy)
}

/// The kind of the shelf `part` of a kit is listed under.
fn shelved_as(part: KitPart) -> ResourceKind {
    match part {
        KitPart::Machine => ResourceKind::Machine,
        KitPart::Controller => ResourceKind::Controller,
    }
}

/// THE BYTES OF `part` OF A KIT OF THE ID `id`: off the shelf as it stands now, else out of the copy `kept` when it is
/// the same one.
fn part_bytes(part: KitPart, id: &ResourceId, kept: Option<&KitBytes>, from: KitFrom<'_>) -> Option<Arc<[u8]>> {
    shelf_bytes(from.shelves, shelved_as(part), id).or_else(|| kept_of(part, id, kept))
}

/// The bytes of `part` of the copy `kept` when it is of the id `id`; `None` for another, and for no copy.
fn kept_of(part: KitPart, id: &ResourceId, kept: Option<&KitBytes>) -> Option<Arc<[u8]>> {
    let kept = kept?;
    let text = match part {
        KitPart::Machine => &kept.machine,
        KitPart::Controller => &kept.controller,
    };
    (text.id == *id).then(|| Arc::clone(&text.bytes))
}

/// The machine a kit asked brings; `None` for a controller alone.
pub(crate) fn machine_asked_of(ask: &KitAsk) -> Option<Arc<Machine>> {
    match ask {
        KitAsk::Machine(bytes) => Machine::parse(&bytes.machine.bytes).ok().map(Arc::new),
        KitAsk::Controller(_) => None,
    }
}

/// THE KIT `held` ASKED AGAIN, for the project to take: the copy kept, or the controller it names; `None` for a copy
/// the section lost.
pub(crate) fn asked_again(held: &KitHeld, from: KitFrom<'_>) -> Option<KitAsk> {
    match &held.kit {
        SetupKit::Unbound { controller } => Some(KitAsk::Controller(controller.clone())),
        SetupKit::Copied(_) => kept_bytes(held, from).map(KitAsk::Machine),
    }
}

/// THE KIT `picked` ASKED FOR THE PROJECT: the machine and its controller copied off the shelf as they stand now, each
/// read by its kind's reader where it enters, so a changed file of the machine is taken into the project; the copy
/// `held` keeps for one whose file is gone from the shelf.
///
/// # Errors
///
/// The machine or the controller is on no shelf and in no copy, or does not read.
pub(crate) fn kit_asked(picked: &KitPicked, held: &KitHeld, from: KitFrom<'_>) -> Result<KitAsk, Refusal> {
    let Some(machine) = &picked.machine else {
        return Ok(KitAsk::Controller(picked.controller_id(None)));
    };
    let kept = kept_bytes(held, from);
    let machine_bytes =
        part_bytes(KitPart::Machine, machine, kept.as_ref(), from).ok_or_else(|| told(&KitSaid::MachineGone))?;
    let read = Machine::parse(&machine_bytes).map_err(|problem| told(&problem))?;
    let controller = picked.controller_id(Some(&read));
    let driven = Driven::of(part_bytes(KitPart::Controller, &controller, kept.as_ref(), from))?;
    Ok(KitAsk::Machine(KitBytes {
        machine: ResourceText { id: read.id().clone(), bytes: machine_bytes },
        controller: ResourceText { id: driven.controller.id().clone(), bytes: driven.bytes },
    }))
}

/// A controller and the bytes it was read from.
struct Driven {
    controller: Controller,
    bytes: Arc<[u8]>,
}

impl Driven {
    /// The controller read from `bytes`; refused where there are none.
    fn of(bytes: Option<Arc<[u8]>>) -> Result<Driven, Refusal> {
        let bytes = bytes.ok_or_else(|| told(&KitSaid::MachineControllerGone))?;
        let controller = Controller::parse(&bytes).map_err(|problem| told(&problem))?;
        Ok(Driven { controller, bytes })
    }
}

/// THE MACHINE `machine` WITH THE CONTROLLER IT NAMES, off the shelf: what a machine being edited writes with.
///
/// # Errors
///
/// The controller is on no shelf, or does not read.
pub(crate) fn kit_with(machine: Arc<Machine>, shelves: &dyn ShelfDoor) -> Result<KitRead, Refusal> {
    let controller = shelf_read(shelves, machine.controller()).ok_or_else(|| told(&KitSaid::MachineControllerGone))?;
    Ok(KitRead { machine: Some(machine), controller })
}

/// WHAT THE FILES OF `kinds` ON THE SHELF ARE, put into the key `hash`: their ids and the bytes of the person's own - a
/// program written with a kit of the shelf changes with them.
pub(crate) fn shelf_in(hash: &mut Fnv128, shelves: &dyn ShelfDoor, kinds: &[crate::kit_text::KitKind]) {
    for kind in kinds {
        for item in shelves.items(kind.resource()) {
            hash.bytes(item.id.as_str().as_bytes());
            if let ResourceBytes::File(bytes) = &item.bytes {
                hash.bytes(bytes);
            }
        }
    }
}
