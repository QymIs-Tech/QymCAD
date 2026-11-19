//! The door of a request on an add-on's own section: the section the document holds, read by the add-on's codec,
//! judged and changed by the add-on's operation, and written back as one request of the document. The one job owned
//! here: a change of a section reaches the document only through the session's one door
//! ([`qymcad_ops::DocOp::SetSection`] inside [`OpRequest`]), so it is one undo step and the section is kept byte for
//! byte by the document.

use std::sync::Arc;

use qymcad_doc::{DocView, Refusal};
use qymcad_ops::{DocOp, OpRequest, SectionWrite};
use qymcad_phrase::Phrase;

use crate::said::{self, HostSaid};
use crate::{Registry, SectionData, SectionDoor, SectionRequest};

/// The section door of the program over its registry and the document as it stands: what the host asks of a draft
/// on a section, the add-on operation's own check.
#[derive(Clone, Copy)]
pub struct Sections<'a> {
    /// The registry: the codec and the operations of every add-on that is on.
    pub registry: &'a Registry,
    /// The document the section is read from.
    pub doc: DocView<'a>,
}

impl SectionDoor for Sections<'_> {
    fn check(&self, request: &SectionRequest) -> Option<Refusal> {
        section_request(self.registry, request, self.doc).err()
    }
}

/// The request of the document that writes what `request` makes of the add-on's section: the section the document
/// holds read by the add-on's codec (empty bytes for a document that holds none yet, which the codec reads as its
/// empty section), the add-on's check, its write, the bytes its codec writes. The frame hands the answer to the
/// session as any request.
///
/// # Errors
///
/// No add-on that is on keeps a section under `request.bench`, or it has no such operation; the codec's refusal of
/// the bytes held; the add-on operation's refusal.
pub fn section_request(registry: &Registry, request: &SectionRequest, doc: DocView<'_>) -> Result<OpRequest, Refusal> {
    let no_section = || said::refusal(&HostSaid::NoSection);
    let codec = registry.section_of(&request.bench).ok_or_else(no_section)?;
    let op = registry.section_op(&request.bench, &request.op).ok_or_else(no_section)?;
    let code = codec.code();
    let held: SectionData = codec.read(doc.section(code.code()).unwrap_or_default())?;
    if let Some(refusal) = op.check(request, &held, &doc) {
        return Err(refusal);
    }
    let after = op.apply(request, &held, &doc)?;
    let step = Phrase::of_key(op.head().name);
    let write = SectionWrite { code: code.code().clone(), bytes: Arc::from(codec.write(&after)), step };
    Ok(OpRequest::Doc(DocOp::SetSection(write)))
}
