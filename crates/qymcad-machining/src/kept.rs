//! THE SECTION OF THE MACHINING AND WHAT WAS READ OF IT: its code and the data last read from its bytes, shared by the
//! workbench, its tools and its operations. The one job owned here: the bytes of the document as it stands and as it
//! stood a step before are read once, whoever asks for the data and however often. Every panel, button and mark asks in
//! every frame, and the reading of 200 contours (1.25 MB) takes 2 s: the reader looks through the rest of the text at
//! every number. The machine and the controller a setup keeps a copy of are read once for their bytes the same way:
//! every row of the plan and every bar asks for them.

use std::collections::VecDeque;
use std::sync::{Arc, Mutex, PoisonError};

use qymcad_cam::{Applied, CamRefusal, CamSection, CutLoose, Doubted, KitPart, ProgramPlan, read_section};
use qymcad_doc::{DocView, Refusal, Section, SectionChange};
use qymcad_tool::SectionCode;
use qymcad_tool::kit::KitFault;
use qymcad_value::Code;

use crate::kit::{KitParsed, KitPartRead};
use crate::path_view::{PathKeys, Paths};
use crate::section::told;
use crate::setup_bodies::BodiesOf;

/// How many readings are remembered: the document as it stands and as it stood a step before, so undo and redo, and a
/// step the program turns down after its bytes were written, read nothing.
const REMEMBERED: usize = 2;

/// How many readings of copies of kits are remembered: the machine and the controller of the project as the document
/// stands and as it stood a step before take four; an older project keeps a copy for each setup, and every row of its
/// plan asks for its own, so the readings of eight such setups stay. A machine reads in about 0.05 ms and holds about
/// 2 kB.
const KITS_REMEMBERED: usize = 32;

/// What was read of the bytes of a part of a copy of a kit.
#[derive(Debug)]
struct KitOnce {
    part: KitPart,
    /// The bytes read: held, so the same bytes are known by their address.
    bytes: Arc<[u8]>,
    /// The part read; `None` for bytes that do not read.
    read: Option<KitParsed>,
}

/// What was read of the bytes of a section.
#[derive(Debug)]
struct ReadOnce {
    /// The bytes read: held, so a section of the same bytes is known by their address.
    bytes: Arc<[u8]>,
    /// Their data, or why they do not read.
    data: Result<Arc<CamSection>, CamRefusal>,
    /// The operations of them cut in a piece let go before them ([`CamSection::cut_loose`]); `None` till asked.
    loose: Option<Arc<[CutLoose]>>,
    /// The operations of them touched off on a face that may not be there ([`CamSection::touches_doubted`]); `None`
    /// till asked.
    doubted: Option<Arc<[Doubted]>>,
    /// What the paths of their operations are held under ([`PathKeys::of`]); `None` till asked.
    keys: Option<Arc<PathKeys>>,
    /// The programs of them ([`CamSection::program_plans`]); `None` till asked.
    programs: Option<Arc<[ProgramPlan]>>,
}

impl ReadOnce {
    /// The reading `data` of `bytes`, nothing worked out of it yet.
    fn new(bytes: Arc<[u8]>, data: Result<Arc<CamSection>, CamRefusal>) -> ReadOnce {
        ReadOnce { bytes, data, loose: None, doubted: None, keys: None, programs: None }
    }
}

/// THE SECTION THE MACHINING KEEPS IN A DOCUMENT: its code, and the data last read. A clone shares what was read.
#[derive(Clone, Debug)]
pub(crate) struct OwnSection {
    code: SectionCode,
    /// The readings, the last asked first.
    read: Arc<Mutex<VecDeque<ReadOnce>>>,
    /// The readings of the copies of kits, the last asked first.
    kits: Arc<Mutex<VecDeque<KitOnce>>>,
}

impl OwnSection {
    /// The section of the Machining, nothing read yet.
    ///
    /// # Errors
    ///
    /// Its code is no code: a fault of this crate's own data.
    pub(crate) fn new() -> Result<OwnSection, KitFault> {
        Ok(OwnSection { code: SectionCode::new(crate::CODE)?, read: Arc::default(), kits: Arc::default() })
    }

    /// The code as the document keys its sections.
    pub(crate) fn code(&self) -> &Code {
        self.code.code()
    }

    /// The code as the workbench declares it.
    pub(crate) fn key(&self) -> &SectionCode {
        &self.code
    }

    /// THE DATA OF THE CAM the document holds: the empty data of a document that holds none yet.
    ///
    /// # Errors
    ///
    /// Why the bytes of the section do not read.
    pub(crate) fn held_in(&self, doc: DocView<'_>) -> Result<Arc<CamSection>, Refusal> {
        doc.section(self.code()).map_or_else(|| Ok(Arc::default()), |section| self.held(section))
    }

    /// THE DATA OF THE CAM `section` holds: what was read of its bytes before, or the bytes read now.
    ///
    /// # Errors
    ///
    /// Why the bytes do not read.
    pub(crate) fn held(&self, section: &Section) -> Result<Arc<CamSection>, Refusal> {
        self.once(section, |once| once.data.clone()).map_err(|refusal| told(&refusal))
    }

    /// THE OPERATIONS OF THE DOCUMENT CUT IN A PIECE LET GO BEFORE THEM, worked out once for the bytes of its section:
    /// the plan says it on its rows in every frame. None for a section that does not read.
    pub(crate) fn cut_loose_in(&self, doc: DocView<'_>) -> Arc<[CutLoose]> {
        let worked_out = |once: &mut ReadOnce| {
            let data = once.data.as_ref();
            let work = || data.map_or_else(|_| Arc::default(), |section| Arc::from(section.cut_loose()));
            Arc::clone(once.loose.get_or_insert_with(work))
        };
        doc.section(self.code()).map_or_else(Arc::default, |section| self.once(section, worked_out))
    }

    /// THE OPERATIONS OF THE DOCUMENT TOUCHED OFF ON A FACE THAT MAY NOT BE THERE, worked out once for the bytes of its
    /// section, as [`OwnSection::cut_loose_in`].
    pub(crate) fn doubted_in(&self, doc: DocView<'_>) -> Arc<[Doubted]> {
        let worked_out = |once: &mut ReadOnce| {
            let data = once.data.as_ref();
            let work = || data.map_or_else(|_| Arc::default(), |section| Arc::from(section.touches_doubted()));
            Arc::clone(once.doubted.get_or_insert_with(work))
        };
        doc.section(self.code()).map_or_else(Arc::default, |section| self.once(section, worked_out))
    }

    /// THE PATHS OF THE OPERATIONS OF THE SECTION OF `of`, one read by [`OwnSection::held_in`]: their keys worked out
    /// once for a revision, whoever asks and however often - the plan, the marks, the programs, the run of a setup.
    pub(crate) fn paths_of<'a>(&self, of: BodiesOf<'a>) -> Paths<'a> {
        let section = of.held;
        let kept = self.known(section, |once| Arc::clone(once.keys.get_or_insert_with(|| work_keys(section))));
        Paths::new(of, kept.unwrap_or_else(|| work_keys(section)))
    }

    /// THE PROGRAMS OF `section`, a section read by [`OwnSection::held_in`] ([`CamSection::program_plans`]), worked out
    /// once for a revision: the window of programs asks for them in several places of every frame.
    pub(crate) fn programs_of(&self, section: &CamSection) -> Arc<[ProgramPlan]> {
        let kept = self.known(section, |once| Arc::clone(once.programs.get_or_insert_with(|| work_plans(section))));
        kept.unwrap_or_else(|| work_plans(section))
    }

    /// `ask` answered off the reading whose data is this very `section`; `None` for one not remembered - the empty
    /// data of a document that holds none, or a section let go since.
    fn known<A>(&self, section: &CamSection, ask: impl FnOnce(&mut ReadOnce) -> A) -> Option<A> {
        let mut read = self.read.lock().unwrap_or_else(PoisonError::into_inner);
        let same = |once: &&mut ReadOnce| once.data.as_ref().is_ok_and(|data| std::ptr::eq(&raw const **data, section));
        read.iter_mut().find(same).map(ask)
    }

    /// `ask` answered off what was read of the bytes of `section` before, or of the bytes read now.
    fn once<A>(&self, section: &Section, ask: impl FnOnce(&mut ReadOnce) -> A) -> A {
        let bytes = section.main();
        let mut read = self.read.lock().unwrap_or_else(PoisonError::into_inner);
        let same = same_bytes(bytes);
        let found = taken(&mut read, |once| same(&once.bytes));
        let mut once = found.unwrap_or_else(|| ReadOnce::new(Arc::clone(bytes), read_section(bytes).map(Arc::new)));
        let answer = ask(&mut once);
        remember(&mut read, once, REMEMBERED);
        answer
    }

    /// THE PART `T` OF A COPY OF A KIT READ FROM `bytes`: what was read of them before, or the bytes read now; `None`
    /// for bytes that do not read.
    pub(crate) fn kit_read<T: KitPartRead>(&self, bytes: &Arc<[u8]>) -> Option<Arc<T>> {
        let mut kits = self.kits.lock().unwrap_or_else(PoisonError::into_inner);
        let same = same_bytes(bytes);
        let found = taken(&mut kits, |once| once.part == T::PART && same(&once.bytes));
        let once = found.unwrap_or_else(|| KitOnce {
            part: T::PART,
            bytes: Arc::clone(bytes),
            read: T::parsed(bytes).map(|read| T::kept(Arc::new(read))),
        });
        let read = once.read.as_ref().and_then(T::of_kept).cloned();
        remember(&mut kits, once, KITS_REMEMBERED);
        read
    }

    /// The change an operation makes of the section, its data remembered with the bytes it writes: they are not read
    /// back.
    pub(crate) fn changed(&self, applied: Applied) -> SectionChange {
        let Applied { section, change, made: _ } = applied;
        let mut read = self.read.lock().unwrap_or_else(PoisonError::into_inner);
        let once = ReadOnce::new(Arc::clone(&change.main), Ok(Arc::new(section)));
        remember(&mut read, once, REMEMBERED);
        change
    }
}

/// The keys of the paths of `section`, worked out.
fn work_keys(section: &CamSection) -> Arc<PathKeys> {
    Arc::new(PathKeys::of(section))
}

/// The programs of `section`, worked out.
fn work_plans(section: &CamSection) -> Arc<[ProgramPlan]> {
    Arc::from(section.program_plans())
}

/// Whether bytes held are `bytes`: the same address, or the same bytes.
fn same_bytes(bytes: &Arc<[u8]>) -> impl Fn(&Arc<[u8]>) -> bool + '_ {
    move |held| Arc::ptr_eq(held, bytes) || **held == **bytes
}

/// The reading among `readings` that is `same`, taken out to be put first again by [`remember`].
fn taken<R>(readings: &mut VecDeque<R>, same: impl Fn(&R) -> bool) -> Option<R> {
    readings.iter().position(same).and_then(|at| readings.remove(at))
}

/// `once` put first among the readings, the oldest past `most` let go.
fn remember<R>(readings: &mut VecDeque<R>, once: R, most: usize) {
    readings.push_front(once);
    readings.truncate(most);
}
