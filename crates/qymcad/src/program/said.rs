//! WHAT THE PROGRAM SAYS of a sketch entered and of a profile of the settings written or read, as the released window
//! said it.

use qymcad_doc::{AnyId, DocView, Id, SketchRec};
use qymcad_home::FileFilter;
use qymcad_notice::Notice;
use qymcad_phrase::{Arg, Phrase, Said, Tone, key};

/// WHAT THE LINE SAYS ON ENTERING A SKETCH, as the released line said it: its name and what can be done in it, or, for
/// a sketch on a face of another part, whose face it stands on and that an edit of that part drives this one.
pub(super) fn entry_said(doc: DocView<'_>, sketch: Id<SketchRec>) -> Option<Phrase> {
    let record = doc.sketch(sketch)?;
    let own = qymcad_doc::node_holding(doc, AnyId::Sketch(sketch)).map(|node| node.part);
    if let qymcad_doc::SketchPlane::Face { body, face: _ } = &record.plane {
        let owner = qymcad_doc::part_of_body(doc, *body);
        if let Some(owner) = owner.filter(|owner| Some(*owner) != own) {
            let name = qymcad_doc::display_name(&doc, AnyId::Component(owner));
            return Some(Phrase::new(key!("g-sketch-on-foreign-face")).with("name", Arg::from(name)));
        }
    }
    let name = qymcad_doc::display_name(&doc, AnyId::Sketch(sketch));
    Some(Phrase::new(key!("g-editing-sketch")).with("name", Arg::from(name)))
}

/// The name a profile of the settings is offered under, as released.
pub(super) const PROFILE_NAME: &str = "qym-cad-settings.ron";

/// The chooser's filter of a profile of the settings: a RON file.
pub(super) fn profile_filter() -> Vec<FileFilter> {
    vec![FileFilter {
        name: Phrase::new(key!("settings-profile")),
        extensions: vec!["ron".to_owned(), "RON".to_owned()],
    }]
}

/// A profile of the settings not written or not read, said as the released window said it.
pub(super) fn profile_failed(refusal: &impl Said) -> Notice {
    let error = Arg::Phrase(Box::new(refusal.phrase()));
    Notice { tone: Tone::Error, phrase: Phrase::new(key!("settings-profile-failed")).with("error", error) }
}
