//! A PART OF A REPORTED FILE IS ONE SOUND SOLID: the document of schema 2 a fault was reported on - a box pushed up
//! 20, shelled 2 inwards, filleted, chamfered, joined and cut by sketches - put in a bundle as the released program
//! wrote it, opened through the session's own door and rebuilt from nothing: the cut by a sketch, node 293, builds,
//! and its body is one solid the kernel's check passes. The shell takes the top cap of the box (the old kernel's number
//! 2 of an extrusion), and the rounding after it, one of whose four edges the file names by a number of the old
//! kernel no recipe named and no place kept, says it left that edge out.

use std::fs;
use std::io::{Cursor, Write as _};

use qymcad_doc::{Id, Node};
use qymcad_kernel_port::{Answer, LandingNote, Question, Validity};
use qymcad_phrase::Said as _;
use qymcad_rebuild::{AskAnswer, BodyKey, NodeNote};
use qymcad_session::{FileOutcome, FileRequest};
use zip::write::SimpleFileOptions;

use crate::examples::{Bench, Jobs, folder};

/// The document the fault was reported on, as the released program saved it.
const REPORTED: &str = include_str!("../fixtures/reported_shell_cut.ron");

/// The node of the cut whose body was reported.
const CUT: u64 = 293;

/// The rounding on the shelled box, one of whose edges cannot be told.
const ROUNDING: u64 = 201;

/// `document` in a bundle of schema 2, as the released program wrote one: its document and no kept meshes.
pub(crate) fn bundle(document: &str) -> Vec<u8> {
    bundle_with(document, &[])
}

/// A file a bundle keeps beside its document: an imported original under `sources/`.
pub(crate) struct Entry<'a> {
    /// Its path in the bundle.
    pub(crate) name: &'a str,
    /// Its bytes.
    pub(crate) bytes: &'a [u8],
}

/// `document` in a bundle of schema 2 with `entries` beside it.
pub(crate) fn bundle_with(document: &str, entries: &[Entry<'_>]) -> Vec<u8> {
    let mut out = zip::ZipWriter::new(Cursor::new(Vec::new()));
    // a bundle of schema 2 is told by its meta: with the document alone it is no bundle and opens nothing
    out.start_file("meta.ron", SimpleFileOptions::default()).expect("the meta written");
    out.write_all(b"(schema_version: 2, app: \"qymcad\")\n").expect("its bytes written");
    out.start_file("document.ron", SimpleFileOptions::default()).expect("an entry written");
    out.write_all(document.as_bytes()).expect("its bytes written");
    for entry in entries {
        out.start_file(entry.name, SimpleFileOptions::default()).expect("an entry written");
        out.write_all(entry.bytes).expect("its bytes written");
    }
    out.finish().expect("a zip written").into_inner()
}

#[test]
fn the_cut_of_the_reported_file_is_one_sound_solid() {
    let home = folder("home-reported-shell-cut");
    let path = home.join("reported_shell_cut.qcad");
    fs::write(&path, bundle(REPORTED)).expect("the bundle written");
    let mut bench = Bench::with_jobs(&home, Jobs::InPlace);
    let opened = bench.session.file(FileRequest::Open(path));
    assert!(matches!(opened, FileOutcome::Started(_)), "the reported file does not open: {opened:?}");
    bench.settle();
    bench.session.rebuild_everything();
    bench.settle();
    let cut: Option<Id<Node>> = {
        let read = bench.session.read();
        read.doc().timeline().in_order().find(|node| node.id.raw() == CUT).map(|node| node.id)
    };
    let cut = cut.expect("the cut of the reported file");
    let failed: Vec<String> = {
        let read = bench.session.read();
        read.derived().report().failed.iter().map(|f| format!("{:?}: {:?}", f.node, f.refusal.phrase())).collect()
    };
    assert!(failed.is_empty(), "the reported file did not build whole: {failed:#?}");
    let dropped: Option<usize> = {
        let read = bench.session.read();
        let rounding = read.doc().timeline().in_order().find(|node| node.id.raw() == ROUNDING).map(|node| node.id);
        rounding.and_then(|id| read.derived().node(id)).and_then(|derived| {
            derived.notes.iter().find_map(|note| {
                if let NodeNote::Landing(LandingNote::EdgesDropped { dropped, .. }) = note {
                    Some(dropped.len())
                } else {
                    None
                }
            })
        })
    };
    assert_eq!(dropped, Some(1), "the rounding says the edge it cannot tell is left out");
    let body = BodyKey::own(cut);
    let held = body.kernel().expect("a body of the kernel");
    let solids = bench.asked(body, Question::SolidCount { body: held });
    let validity = bench.asked(body, Question::Validity { body: held });
    assert!(matches!(solids, AskAnswer::Answer(Answer::SolidCount(1))), "a part is one solid: {solids:?}");
    let sound = matches!(validity, AskAnswer::Answer(Answer::Validity(ref v)) if *v != Validity::Broken);
    assert!(sound, "the body of the cut is not sound: {validity:?}");
}

/// THE CONTOURS AND THE EDGES OF A FILE THAT KEPT NO LISTS OF THEM ARE FOUND: the reported file lists no curves of its
/// contours and no names of what its operations picked - the closed contours of lines and the whole circles give their
/// curves back by the geometry, and the extrusions on them build (199, 280, 283, 289, 290, 292, 293); the edges a
/// fillet and a chamfer picked by number are found where the file saw them (202, 2303). Reported behaviour: the
/// file opened with every extrusion of a closed contour refused, "the contour is not a region".
#[test]
fn the_contours_and_the_edges_of_a_file_that_kept_no_lists_of_them_are_found() {
    let home = folder("home-reported-contours");
    let path = home.join("reported_shell_cut.qcad");
    fs::write(&path, bundle(REPORTED)).expect("the bundle written");
    let mut bench = Bench::with_jobs(&home, Jobs::InPlace);
    let opened = bench.session.file(FileRequest::Open(path));
    assert!(matches!(opened, FileOutcome::Started(_)), "the reported file does not open: {opened:?}");
    bench.settle();
    bench.session.rebuild_everything();
    bench.settle();
    let wanted: [u64; 9] = [199, 280, 283, 289, 290, 292, 293, 202, 2303];
    let failed: Vec<String> = {
        let read = bench.session.read();
        read.derived()
            .report()
            .failed
            .iter()
            .filter(|f| wanted.contains(&f.node.raw()))
            .map(|f| format!("{:?}: {:?}", f.node, f.refusal.phrase()))
            .collect()
    };
    assert!(failed.is_empty(), "nodes of the reported file refused: {failed:#?}");
}
