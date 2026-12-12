//! The name an export is offered under in the chooser: the path of the row of what is written, made a safe file name.
//! The one job owned here: the offered name of an export.

use qymcad_doc::AnyId;

use crate::program::Program;

/// The most characters the name an export is offered under holds before its outer assemblies are left out: the cut
/// [`qymcad_home::safe_file_stem`] makes, so the name of what is written is never the part cut away.
const EXPORT_STEM_MOST: usize = 120;

impl Program {
    /// THE NAME AN EXPORT OF `of` IS OFFERED UNDER (at most [`EXPORT_STEM_MOST`] characters, the outer assemblies left
    /// out first): for one component or one sketch, the names of its row's path in the tree - the assemblies down to
    /// it, then it - each made a safe part of a file name and joined by `_` (`Torso_Head_Ear.step`, a sketch
    /// `Torso_Head_Ear_Sketch 1.svg`); `None` for the whole document or its root, offered under the document's own
    /// name. Reported behaviour: a part exported from its row was offered under the name of the project.
    pub(super) fn export_stem(&self, of: &crate::ask::ExportOf) -> Option<qymcad_home::FileStem> {
        let read = self.world.session.read();
        let view = read.doc();
        let record = match of {
            crate::ask::ExportOf::Everything => return None,
            crate::ask::ExportOf::Component(component) if *component == view.root() => return None,
            crate::ask::ExportOf::Component(component) => AnyId::Component(*component),
            crate::ask::ExportOf::Sketch(sketch) => AnyId::Sketch(*sketch),
        };
        let words = &self.world.words;
        let mut pieces: Vec<String> = qymcad_doc::record_place(view, record)?
            .path
            .steps
            .iter()
            .map(|step| {
                let name = crate::panels::said_name(words, view, step.item);
                qymcad_home::safe_file_stem(&name).as_str().to_owned()
            })
            .collect();
        // a path too long for a file name loses its outer assemblies first: the name of what is written stays
        while pieces.len() > 1 && pieces.join("_").chars().count() > EXPORT_STEM_MOST {
            pieces.remove(0);
        }
        (!pieces.is_empty()).then(|| qymcad_home::safe_file_stem(&pieces.join("_")))
    }
}
