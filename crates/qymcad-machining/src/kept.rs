//! THE SECTION OF THE MACHINING AND WHAT WAS READ OF IT: its code and the data last read from its bytes, shared by the
//! workbench, its tools and its operations. The one job owned here: the bytes of the document as it stands and as it
//! stood a step before are read once, whoever asks for the data and however often. Every panel, button and mark asks in
//! every frame, and the reading of 200 contours (1.25 MB) takes 2 s: the reader looks through the rest of the text at
//! every number.

use std::collections::VecDeque;
use std::sync::{Arc, Mutex, PoisonError};

use qymcad_cam::{Applied, CamRefusal, CamSection, CutLoose, read_section};
use qymcad_doc::{DocView, Refusal, Section, SectionChange};
use qymcad_tool::SectionCode;
use qymcad_tool::kit::KitFault;
use qymcad_value::Code;

use crate::section::told;

/// How many readings are remembered: the document as it stands and as it stood a step before, so undo and redo, and a
/// step the program turns down after its bytes were written, read nothing.
const REMEMBERED: usize = 2;

/// What was read of the bytes of a section.
#[derive(Debug)]
struct ReadOnce {
    /// The bytes read: held, so a section of the same bytes is known by their address.
    bytes: Arc<[u8]>,
    /// Their data, or why they do not read.
    data: Result<Arc<CamSection>, CamRefusal>,
    /// The operations of them cut in a piece let go before them ([`CamSection::cut_loose`]); `None` till asked.
    loose: Option<Arc<[CutLoose]>>,
}

/// THE SECTION THE MACHINING KEEPS IN A DOCUMENT: its code, and the data last read. A clone shares what was read.
#[derive(Clone, Debug)]
pub(crate) struct OwnSection {
    code: SectionCode,
    /// The readings, the last asked first.
    read: Arc<Mutex<VecDeque<ReadOnce>>>,
}

impl OwnSection {
    /// The section of the Machining, nothing read yet.
    ///
    /// # Errors
    ///
    /// Its code is no code: a fault of this crate's own data.
    pub(crate) fn new() -> Result<OwnSection, KitFault> {
        Ok(OwnSection { code: SectionCode::new(crate::CODE)?, read: Arc::default() })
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

    /// `ask` answered off what was read of the bytes of `section` before, or of the bytes read now.
    fn once<A>(&self, section: &Section, ask: impl FnOnce(&mut ReadOnce) -> A) -> A {
        let bytes = section.main();
        let mut read = self.read.lock().unwrap_or_else(PoisonError::into_inner);
        let same = |once: &ReadOnce| Arc::ptr_eq(&once.bytes, bytes) || once.bytes == *bytes;
        let found = read.iter().position(same).and_then(|at| read.remove(at));
        let mut once = found.unwrap_or_else(|| ReadOnce {
            bytes: Arc::clone(bytes),
            data: read_section(bytes).map(Arc::new),
            loose: None,
        });
        let answer = ask(&mut once);
        remember(&mut read, once);
        answer
    }

    /// The change an operation makes of the section, its data remembered with the bytes it writes: they are not read
    /// back.
    pub(crate) fn changed(&self, applied: Applied) -> SectionChange {
        let Applied { section, change, made: _ } = applied;
        let mut read = self.read.lock().unwrap_or_else(PoisonError::into_inner);
        remember(&mut read, ReadOnce { bytes: Arc::clone(&change.main), data: Ok(Arc::new(section)), loose: None });
        change
    }
}

/// `once` put first among the readings, the oldest past [`REMEMBERED`] let go.
fn remember(read: &mut VecDeque<ReadOnce>, once: ReadOnce) {
    read.push_front(once);
    read.truncate(REMEMBERED);
}
