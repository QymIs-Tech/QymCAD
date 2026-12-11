//! The data of the Machining: the CAM section of a document and the operations that change it. The one job owned
//! here: what the CAM keeps of a document - the parts brought in as copies of bodies of the CAD, each with where it
//! came from and its fingerprint - and the pure check and write of every change of it, as a change of the add-on's
//! section ([`qymcad_doc::SectionChange`]). No kernel, no session, no words of the interface: the shape bytes come in
//! as values, the refusals go out as phrases.
//!
//! - [`CamSection`], [`ImportedPart`], [`PartCopyId`], [`PartSource`]: the section's data and its invariants (one copy
//!   per source body, ids never reused, one side file per copy).
//! - [`Fingerprint`], [`drift`]: whether a part changed in the CAD since it was copied, or was only rebuilt.
//! - [`CamOp`], [`check`], [`apply`]: bring parts in, bring one in again, take one out.
//! - [`read_section`], [`write_section`]: the bytes of the section, with a version of their own, so a change of the
//!   CAM's data never raises the schema of the document.
//! - [`CamRefusal`]: why, in words.

mod codec;
mod op;
mod print;
mod refusal;
mod section;
mod v1;

pub use codec::{SECTION_VERSION, read_section, write_section};
pub use op::{Applied, Bring, CamOp, CopyHeld, ImportAsk, ReimportAsk, RemoveAsk, apply, check};
pub use print::{Drift, Fingerprint, Seen, drift};
pub use refusal::CamRefusal;
pub use section::{CamSection, ImportedPart, PartCopyId, PartEntry, PartSource, copy_name};
