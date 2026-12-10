//! WHICH EDGES LIE ON A FACE OF A BODY AS BUILT: those the kernel lists with the face on one of their sides now
//! ([`qymcad_kernel_port::EdgeLine::faces`]), whatever faces an edge's name was made between - the edges of a strip of
//! a face split by a piece added on it do not all name the strip. The one rule of "an edge lies on a face" for the
//! outline a projection takes, the faces a face shares an edge with, the rims a hole or a thread is offered, and the
//! side a chamfer leg turns to.

use qymcad_doc::NameId;
use qymcad_kernel_port::EdgeLine;

use super::BodyDerived;

impl BodyDerived {
    /// THE EDGES ON THE FACE `face` as the body was last built, in the order the kernel listed its lines.
    pub fn edges_on(&self, face: NameId) -> impl Iterator<Item = NameId> + '_ {
        self.lines.iter().filter(move |line| line.faces.contains(&face)).map(|line| line.name)
    }
}

/// THE FACES SHARING AN EDGE WITH `face` among `lines` - the lines of a body as the kernel listed them - each once, in
/// order: what a witness keeps to find a face once its name and its place are both lost.
pub(crate) fn faces_beside(lines: &[EdgeLine], face: NameId) -> Vec<NameId> {
    let mut out: Vec<NameId> = lines
        .iter()
        .filter(|line| line.faces.contains(&face))
        .flat_map(|line| line.faces.iter().copied())
        .filter(|other| *other != face)
        .collect();
    out.sort();
    out.dedup();
    out
}
