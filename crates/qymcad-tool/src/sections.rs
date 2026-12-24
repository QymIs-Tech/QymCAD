//! The door of a request on an add-on's own section: the section the document holds, judged and changed by the
//! add-on's operation, and written back as one request of the document. The one job owned here: a change of a section
//! reaches the document only through the session's one door ([`qymcad_ops::DocOp::SetSection`] inside
//! [`OpRequest`]), so it is one undo step and the section is kept byte for byte by the document.

use qymcad_doc::{BodyRef, DocView, Refusal, Section};
use qymcad_ops::{DerivedFacts, DocOp, OpRequest, SectionWrite, ShapeCopy, ShapeOf};
use qymcad_phrase::Phrase;

use crate::said::{self, HostSaid};
use crate::{Registry, SectionCtx, SectionDoor, SectionRequest};

/// The section door of the program over its registry, the document as it stands and what its rebuild found: what the
/// host asks of a draft on a section, the add-on operation's own check, with no copy of a shape.
#[derive(Clone, Copy)]
pub struct Sections<'a> {
    /// The registry: the sections and the operations of every add-on that is on.
    pub registry: &'a Registry,
    /// The document the section is read from.
    pub doc: DocView<'a>,
    /// What its rebuild found.
    pub facts: &'a dyn DerivedFacts,
    /// The number of every value of the document.
    pub evaluation: &'a qymcad_doc::Evaluation,
    /// The person's shelf of resources.
    pub shelves: &'a dyn crate::ShelfDoor,
}

impl SectionDoor for Sections<'_> {
    /// The add-on operation's own check alone: a draft is judged before the copies it needs are taken, so it is never
    /// applied here.
    fn check(&self, request: &SectionRequest) -> Option<Refusal> {
        let ctx = SectionCtx {
            doc: self.doc,
            facts: self.facts,
            evaluation: self.evaluation,
            copies: &[],
            shelves: self.shelves,
        };
        found(self.registry, request).and_then(|found| checked(&found, request, &ctx)).err()
    }
}

/// The section and the operation a request names.
struct Found<'r> {
    code: &'r crate::SectionCode,
    op: &'r dyn crate::SectionOp,
}

/// The section of the add-on `request.bench` and its operation `request.op`.
fn found<'r>(registry: &'r Registry, request: &SectionRequest) -> Result<Found<'r>, Refusal> {
    let no_section = || said::refusal(&HostSaid::NoSection);
    let code = registry.section_of(&request.bench).ok_or_else(no_section)?;
    let op = registry.section_op(&request.bench, &request.op).ok_or_else(no_section)?;
    Ok(Found { code, op })
}

/// The add-on operation's check of `request` on the section the document holds (an empty one for a document that holds
/// none yet): the one check of a draft and of an Apply.
fn checked(found: &Found<'_>, request: &SectionRequest, ctx: &SectionCtx<'_>) -> Result<(), Refusal> {
    let empty = Section::default();
    found.op.check(request, ctx.doc.section(found.code.code()).unwrap_or(&empty), ctx).map_or(Ok(()), Err)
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
    let found = found(registry, request)?;
    checked(&found, request, ctx)?;
    let Found { code, op } = found;
    let empty = Section::default();
    let change = op.apply(request, ctx.doc.section(code.code()).unwrap_or(&empty), ctx)?;
    let step = Phrase::of_key(op.head().name);
    Ok(OpRequest::Doc(DocOp::SetSection(SectionWrite { code: code.code().clone(), change, step })))
}

/// The door the program gives to copy exact shapes as the kernel saves them, for an operation that needs the copies
/// ([`crate::SectionOp::copies_of`]) or reads them drawn ([`crate::SectionOp::drawn_of`]).
pub trait ShapeDoor {
    /// The copies of the shapes `asked`, in their order.
    ///
    /// # Errors
    ///
    /// Why they were not taken.
    fn copy_shapes(&self, asked: &[ShapeOf]) -> Result<Vec<ShapeCopy>, Refusal>;

    /// Whether the copies of `bodies` are drawn.
    ///
    /// # Errors
    ///
    /// One is still being drawn.
    fn copies_drawn(&self, bodies: &[BodyRef]) -> Result<(), Refusal>;
}

/// THE REQUEST OF THE DOCUMENT an applied request on an add-on's section makes ([`section_request`]): the copies of
/// the shapes its operation names ([`crate::SectionOp::copies_of`]) taken through `shapes` first, those it reads drawn
/// ([`crate::SectionOp::drawn_of`]) drawn.
///
/// # Errors
///
/// The refusal of the copies; the refusals of [`section_request`].
pub fn section_applied(
    sections: &Sections<'_>,
    request: &SectionRequest,
    shapes: &dyn ShapeDoor,
) -> Result<OpRequest, Refusal> {
    let bare = SectionCtx {
        doc: sections.doc,
        facts: sections.facts,
        evaluation: sections.evaluation,
        copies: &[],
        shelves: sections.shelves,
    };
    let op = sections.registry.section_op(&request.bench, &request.op);
    let asked = op.map(|op| op.copies_of(request, &bare)).unwrap_or_default();
    let copies = if asked.is_empty() { Vec::new() } else { shapes.copy_shapes(&asked)? };
    let drawn = op.map(|op| op.drawn_of(request, &bare)).unwrap_or_default();
    if !drawn.is_empty() {
        shapes.copies_drawn(&drawn)?;
    }
    let ctx = SectionCtx { copies: &copies, ..bare };
    section_request(sections.registry, request, &ctx)
}
