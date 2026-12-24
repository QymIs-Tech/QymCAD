//! The one door into the kernel: [`OcctFactory`] sets the process up once and opens a session per document.
//!
//! Setting the process up checks the build of OCCT the bridge runs on: one known failure of OCCT and one converted
//! fault are provoked inside the guard of the bridge and must come back as typed reasons. An OCCT built with its
//! checks taken out returns from the first with nothing said, and one without converted signals ends the process on
//! the second; either way it would fail silently on a real body. Such a build is refused here, in words, and the
//! program opens no document on it.

use qymcad_kernel_port::{Diagnostic, DiagnosticSink, KernelFactory, KernelSession, KernelSettings, OpKind};
use qymcad_phrase::{Phrase, Said, Tone, key};
use qymcad_threads::{ThreadBudget, ThreadCount};

use crate::bridge;
use crate::memo::SharedMemo;
use crate::session::OcctSession;

/// The factory of kernel sessions over OCCT. Made only by [`OcctFactory::start`], which checks the build first, so a
/// factory that exists stands on a kernel that refuses in words.
#[derive(Debug)]
pub struct OcctFactory {
    /// The outcomes of blends and solids of meshes, kept for every session the factory opens: a trial on a session of
    /// its own answers the Enter on the document's (`crate::memo`). Nothing outside the crate makes a factory but
    /// [`OcctFactory::start`].
    memo: SharedMemo,
}

/// Why the kernel cannot be used on this machine.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum StartRefusal {
    /// The OCCT the bridge runs on was built with its exceptions disabled or its signals not converted: its failures
    /// would not come back as refusals. Said as `kernel-built-without-exceptions`.
    BuiltWithoutExceptions {
        /// What the check said, with the version of OCCT: developer detail for the problem report, never shown.
        detail: String,
    },
}

impl Said for StartRefusal {
    fn phrase(&self) -> Phrase {
        match self {
            StartRefusal::BuiltWithoutExceptions { .. } => Phrase::new(key!("kernel-built-without-exceptions")),
        }
    }

    fn tone(&self) -> Tone {
        match self {
            StartRefusal::BuiltWithoutExceptions { .. } => Tone::Error,
        }
    }
}

impl OcctFactory {
    /// The process set up once: OCCT's handlers chained before the program's own for the faults it turns into
    /// exceptions (never the signals a person sends), its pool sized to [`ThreadBudget::occt_share`], and the build
    /// checked. A later start in the same process changes nothing and gives the same answer; the pool follows the budget
    /// of every call that holds one whole (`OcctSession::call`). What the check said when
    /// it failed goes to `diagnostics` as well, under [`OpKind::ProcessStart`].
    ///
    /// # Errors
    ///
    /// [`StartRefusal::BuiltWithoutExceptions`] when the check of the build fails: `qym_process_init` answers
    /// `KernelFault` with the words of `process/self-test`.
    pub fn start(budget: &ThreadBudget, diagnostics: &DiagnosticSink) -> Result<OcctFactory, StartRefusal> {
        let pool = qymcad_value::count32(budget.occt_share().get());
        bridge::init(pool).map_err(|refused| {
            let version = bridge::version().map_or_else(
                |_| String::from("OCCT of no version"),
                |v| format!("OCCT {}.{}.{}", v.major, v.minor, v.maintenance),
            );
            let detail = format!("{version}: {}", refused.detail);
            diagnostics.note(Diagnostic { op: OpKind::ProcessStart, step: refused.step, detail: detail.clone() });
            StartRefusal::BuiltWithoutExceptions { detail }
        })?;
        Ok(OcctFactory { memo: SharedMemo::default() })
    }

    /// HOW MANY THREADS OCCT'S OWN POOL STANDS AT NOW, the calling one counted: the size of the budget the last call
    /// that held a budget whole ran on (`OcctSession::call`), the first start's before any. One when the pool cannot
    /// be asked.
    #[must_use]
    pub fn pool_threads(&self) -> ThreadCount {
        ThreadCount::new(bridge::pool_threads().map_or(1, |n| usize::try_from(n).unwrap_or(usize::MAX)))
    }
}

impl OcctFactory {
    /// HOW MANY TIMES A FILLET BUILT AN EDGE ALONE on a body asked, for every session of the factory: the work a fillet
    /// whose edges do not take together does to say which edge refuses (`ops::blend`), answers of the memory not
    /// counted. A trial and every edge added after it ask the same edges of the same body; this is what says they
    /// were built once.
    #[must_use]
    pub fn edges_built_alone(&self) -> u64 {
        self.memo.built_alone()
    }

    /// HOW MANY BLENDS AND SOLIDS OF MESHES WERE WORKED OUT, built or refused, for every session of the factory,
    /// answers of the memory and stops not counted: a fillet asked again of a body in the same state, or a solid of the
    /// same mesh, in this session or another (a trial, then the build of the document), is taken as it came and adds
    /// none. Reported behaviour: Enter rebuilt a fillet its trial had just
    /// built, 8.3 s for one of 66 edges.
    #[must_use]
    pub fn works_built(&self) -> u64 {
        self.memo.built_whole()
    }
}

impl OcctFactory {
    /// THE HEAPS OF THE C LIBRARY BOUNDED for the whole process, one for two threads of the processor, at
    /// least four and at most twelve, where the GNU one gives eight a core: the pieces OCCT frees scattered over a heap
    /// per thread held the peak of a rebuild of the filter of the examples at 285-305 MB against 158-176 MB with four;
    /// with four an engine of 255 bodies took a quarter more work to bring in, its threads waiting for each other's
    /// heaps. The limit is fixed when the ninth heap is made, so this is called first in `main`, before any thread
    /// starts; called later it may change nothing. A C library without the setting keeps its own way, and so does a
    /// refusal: nothing the program does depends on it.
    pub fn bound_heaps() {
        let _bounded = bridge::heaps();
    }

    /// THE PROCESS LEFT AT ONCE with success, last thing in `main`, after everything of the person is written: a call
    /// of the kernel deep in a large file cannot be broken off, and waited for it held a closed window for as long as
    /// the call ran; the ordinary way out would take the statics of OCCT down under it. Nothing after this runs.
    pub fn leave() -> ! {
        bridge::leave()
    }
}

impl KernelFactory for OcctFactory {
    fn session(&self, settings: KernelSettings) -> Box<dyn KernelSession> {
        Box::new(OcctSession::new(settings, self.memo.clone()))
    }
}
