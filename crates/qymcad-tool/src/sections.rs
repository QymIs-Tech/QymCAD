//! The door of a request on an add-on's own section: the section the document holds, judged and changed by the
//! add-on's operation, and written back as one request of the document. The one job owned here: a change of a section
//! reaches the document only through the session's one door ([`qymcad_ops::DocOp::SetSection`] inside
//! [`OpRequest`]), so it is one undo step and the section is kept byte for byte by the document.

use qymcad_doc::{BodyRef, DocView, Refusal, Section};
use qymcad_ops::{BodyCopy, DerivedFacts, DocOp, OpRequest, SectionWrite};
use qymcad_phrase::Phrase;

use crate::said::{self, HostSaid};
use crate::{Registry, SectionCtx, SectionDoor, SectionNeeds, SectionRequest};

/// The section door of the program over its registry, the document as it stands and what its rebuild found: what the
/// host asks of a draft on a section, the add-on operation's own check, with no copy of a body.
#[derive(Clone, Copy)]
pub struct Sections<'a> {
    /// The registry: the sections and the operations of every add-on that is on.
    pub registry: &'a Registry,
    /// The document the section is read from.
    pub doc: DocView<'a>,
    /// What its rebuild found.
    pub facts: &'a dyn DerivedFacts,
}

impl SectionDoor for Sections<'_> {
    fn check(&self, request: &SectionRequest) -> Option<Refusal> {
        let ctx = SectionCtx { doc: self.doc, facts: self.facts, copies: &[] };
        section_request(self.registry, request, &ctx).err()
    }
}

/// The request of the document that writes what `request` makes of the add-on's section: the section the document
/// holds (an empty one for a document that holds none yet), the add-on's check, its change. The frame hands the answer
/// to the session as any request.
///
/// # Errors
///
/// No add-on that is on keeps a section under `request.bench`, or it has no such operation; the add-on operation's
/// refusal.
pub fn section_request(
    registry: &Registry,
    request: &SectionRequest,
    ctx: &SectionCtx<'_>,
) -> Result<OpRequest, Refusal> {
    let no_section = || said::refusal(&HostSaid::NoSection);
    let code = registry.section_of(&request.bench).ok_or_else(no_section)?;
    let op = registry.section_op(&request.bench, &request.op).ok_or_else(no_section)?;
    let empty = Section::default();
    let held = ctx.doc.section(code.code()).unwrap_or(&empty);
    if let Some(refusal) = op.check(request, held, ctx) {
        return Err(refusal);
    }
    let change = op.apply(request, held, ctx)?;
    let step = Phrase::of_key(op.head().name);
    Ok(OpRequest::Doc(DocOp::SetSection(SectionWrite { code: code.code().clone(), change, step })))
}

/// The door the program gives to copy bodies as the kernel saves them, for an operation that needs the copies
/// ([`SectionNeeds::BodyCopies`]).
pub trait BodyShapes {
    /// The copies of `bodies`, in their order.
    ///
    /// # Errors
    ///
    /// Why they were not taken.
    fn copy_bodies(&self, bodies: &[BodyRef]) -> Result<Vec<BodyCopy>, Refusal>;
}

/// THE REQUEST OF THE DOCUMENT an applied request on an add-on's section makes ([`section_request`]): the copies of
/// the bodies it picks taken through `shapes` first when its operation needs them.
///
/// # Errors
///
/// The refusal of the copies; the refusals of [`section_request`].
pub fn section_applied(
    sections: &Sections<'_>,
    request: &SectionRequest,
    shapes: &dyn BodyShapes,
) -> Result<OpRequest, Refusal> {
    let needs = sections.registry.section_op(&request.bench, &request.op).map(|op| op.head().needs);
    let copies = match needs {
        Some(SectionNeeds::BodyCopies) => {
            let bodies: Vec<BodyRef> = request.picks.iter().filter_map(|put| put.value.body()).collect();
            shapes.copy_bodies(&bodies)?
        }
        Some(SectionNeeds::Nothing) | None => Vec::new(),
    };
    let ctx = SectionCtx { doc: sections.doc, facts: sections.facts, copies: &copies };
    section_request(sections.registry, request, &ctx)
}
