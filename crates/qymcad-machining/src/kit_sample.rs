//! THE SAMPLE OF A PROGRAM beside the text of a machine or a controller being edited: the program an operation would be
//! written as with that text, line by line. The one job owned here: the sample asked of the seat of derived values
//! under what it is made from, so it is made by a job - 93 000 lines take 0.4 s, too long for a key typed - and every
//! frame after reads it.

use std::any::Any;
use std::sync::Arc;

use qymcad_cam::{CamSection, OperationId};
use qymcad_doc::Refusal;
use qymcad_kernel_port::Stop;
use qymcad_math::Fnv128;
use qymcad_notice::Notice;
use qymcad_ops::{Derive, DeriveAsk, Keeps};
use qymcad_phrase::{Phrase, ShownWords, key};
use qymcad_tool::BenchView;

use crate::derived::{Seen, seen};
use crate::kept::OwnSection;
use crate::kit::KitRead;
use crate::kit_text::{KitFile, KitKind};
use crate::output::{FileFrom, OutputSaid, file_from, numbered_of};
use crate::path_view::PathFound;
use crate::setup_bodies::BodiesOf;

/// What tells a sample apart from another value the Machining derives under its digest; one is kept at a time.
const SAMPLE_TAG: &str = "machining-sample";

/// What a sample is asked of.
pub(crate) struct SampleAsk<'a> {
    /// The file being edited, read.
    pub(crate) file: &'a KitFile,
    /// Its text.
    pub(crate) text: &'a str,
    /// The section of the Machining.
    pub(crate) section: &'a CamSection,
    /// The Machining's own section: the keys of its paths.
    pub(crate) own: &'a OwnSection,
    /// The operation.
    pub(crate) operation: OperationId,
}

/// THE PROGRAM OF AN OPERATION WRITTEN WITH THE FILE of `ask`, line by line: the bytes the operation would be written
/// as, by the one door that writes it ([`file_from`]), or why it would not be.
pub(crate) fn sample_seen(ask: &SampleAsk<'_>, view: &BenchView<'_>) -> Seen<Arc<[String]>> {
    let Some(held) = ask.section.operation_entry(ask.operation) else { return Seen::Waiting };
    let of = BodiesOf { held: ask.section, sides: view.doc.section(ask.own.code()) };
    let found = match ask.own.paths_of(of).seen(held, view.facts) {
        Seen::Ready(found) => found,
        Seen::Waiting => return Seen::Waiting,
        Seen::Refused(phrase) => return Seen::Refused(phrase),
    };
    let mut hash = Fnv128::new();
    hash.bytes(SAMPLE_TAG.as_bytes());
    hash.bytes(ask.text.as_bytes());
    hash.bytes(&ask.operation.raw().to_le_bytes());
    // the document tells the path, the tool, the steps done by hand and the place of the operation in its setup
    hash.bytes(&view.key.bits().to_le_bytes());
    // the words of a program are those of the language the program is read in: a sentence of it tells it from another
    hash.bytes(view.words.say(&Phrase::new(key!("cam-kit-sample-no-operation"))).as_bytes());
    if matches!(ask.file, KitFile::Machine(_)) {
        // a machine is written with the controller of the shelf it names
        crate::kit::shelf_in(&mut hash, view.shelves, &[KitKind::Controller]);
    }
    let make = || -> Arc<dyn Derive> {
        Arc::new(SampleMade {
            section: ask.section.clone(),
            operation: ask.operation,
            path: Arc::clone(&found),
            kit: ask.file.kit(view.shelves),
            words: view.words.owned(),
        })
    };
    let asked = DeriveAsk { key: hash.value(), make: &make, keeps: Keeps::Last(SAMPLE_TAG) };
    seen(view.facts, &asked, key!("cam-path-unfinished"))
}

/// A sample made off the window's thread.
struct SampleMade {
    section: CamSection,
    operation: OperationId,
    path: Arc<PathFound>,
    /// The machine and the controller, or why the text gives none.
    kit: Result<KitRead, Refusal>,
    words: Arc<dyn ShownWords + Send + Sync>,
}

impl Derive for SampleMade {
    fn derive(&self, _stop: &dyn Stop) -> Result<Arc<dyn Any + Send + Sync>, Phrase> {
        let said = |refusal: &Refusal| Notice::of(refusal).phrase;
        let kit = self.kit.as_ref().map_err(said)?;
        let from = FileFrom { path: &self.path.path, kit, words: self.words.as_ref() };
        // the operation numbered as its program writes it: the sample and the file written are the same bytes
        let at = numbered_of(&self.section, self.operation)
            .ok_or_else(|| crate::section::told(&OutputSaid::LeftOut))
            .map_err(|refusal| said(&refusal))?;
        let written = file_from(&self.section, qymcad_cam::OpCut::every(self.operation), at, from)
            .map_err(|refusal| said(&refusal))?;
        let lines: Arc<[String]> = String::from_utf8_lossy(&written.bytes).lines().map(str::to_owned).collect();
        Ok(Arc::new(lines))
    }
}
