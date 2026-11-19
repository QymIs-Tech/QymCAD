//! What opening a file of an older schema left out stays among the faults while the document is open; what the
//! references of such a file hold stays readable by the rebuild.

use std::fs;
use std::io::{Cursor, Read, Write};
use std::path::{Path, PathBuf};

use qymcad_doc::FeatureKind;
use qymcad_notice::FaultSource;
use qymcad_phrase::Said;
use qymcad_rebuild::BodyKey;
use qymcad_session::{FileOutcome, FileRequest, NewKind};
use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, ZipArchive, ZipWriter};

use crate::bench::Bench;

/// One change of the text of a document: the first `from` becomes `to`.
struct TextEdit {
    from: &'static str,
    to: &'static str,
}

/// The example of a cooler the released program shipped, written again as `name` in `folder` with its document's text
/// changed by `edit`.
fn cooler_edited(folder: &Path, name: &str, edit: &TextEdit) -> PathBuf {
    cooler_edited_by(folder, name, std::slice::from_ref(edit))
}

/// The example of a cooler written again as `name` in `folder` with its document's text changed by every one of
/// `edits` in turn.
fn cooler_edited_by(folder: &Path, name: &str, edits: &[TextEdit]) -> PathBuf {
    let example = Path::new(env!("CARGO_MANIFEST_DIR")).join("../qymcad-compat/tests/fixtures/cooler.qcad");
    let copy = BundleCopy { from: example, to: folder.join(name) };
    rewritten(&copy, &|entry: &Entry| {
        let mut text = entry.document()?;
        for edit in edits {
            assert!(text.contains(edit.from), "the document holds no {:?}", edit.from);
            text = text.replacen(edit.from, edit.to, 1);
        }
        Some(text.into_bytes())
    });
    copy.to
}

/// A bundle and where a copy of it is written.
pub(crate) struct BundleCopy {
    pub(crate) from: PathBuf,
    pub(crate) to: PathBuf,
}

/// An entry of a bundle as a rewrite reads it: its name and its bytes.
pub(crate) struct Entry {
    pub(crate) name: String,
    pub(crate) bytes: Vec<u8>,
}

impl Entry {
    /// The text of the document, when this entry is the document.
    pub(crate) fn document(&self) -> Option<String> {
        (self.name == "document.ron").then(|| String::from_utf8(self.bytes.clone()).expect("a text"))
    }
}

/// The bundle of `copy.from` written again at `copy.to`, every entry as it was but where `edit` gives new bytes.
pub(crate) fn rewritten(copy: &BundleCopy, edit: &dyn Fn(&Entry) -> Option<Vec<u8>>) {
    let bytes = fs::read(&copy.from).expect("the bundle");
    let mut old = ZipArchive::new(Cursor::new(bytes)).expect("a zip");
    let mut zip = ZipWriter::new(fs::File::create(&copy.to).expect("a file"));
    let stored = SimpleFileOptions::default().compression_method(CompressionMethod::Stored);
    for index in 0..old.len() {
        let mut entry = old.by_index(index).expect("an entry");
        let name = entry.name().to_owned();
        let mut bytes = Vec::new();
        let _read = entry.read_to_end(&mut bytes).expect("the entry read");
        let read = Entry { name, bytes };
        let bytes = edit(&read).unwrap_or(read.bytes);
        let name = read.name;
        zip.start_file(name, stored).expect("an entry");
        zip.write_all(&bytes).expect("the entry written");
    }
    let _done = zip.finish().expect("the bundle closed");
}

/// The example of a cooler with two parameters added to its document: one named `pi`, a name a formula reads as the
/// constant, and one whose formula reads a name no parameter holds.
fn old_bundle(folder: &Path) -> PathBuf {
    let edit = TextEdit {
        from: "parameters: [],",
        to: r#"parameters: [(name: "pi", expr: "3", value: 3.0), (name: "w", expr: "nowhere*2", value: 6.0)],"#,
    };
    cooler_edited(folder, "cooler-with-pi.qcad", &edit)
}

/// A parameter named as a constant opens under the nearest name a formula reads, `pi_v`, and is no fault; the formula
/// that reads a name no parameter holds is left out, keeps its number, and is listed among the faults while the
/// document is open, and no longer once another document replaces it.
#[test]
fn a_formula_left_out_on_opening_stays_among_the_faults() {
    let mut bench = Bench::new("opened");
    let path = old_bundle(&bench.folder());
    assert!(matches!(bench.session.file(FileRequest::Open(path)), FileOutcome::Started(_)));
    bench.settle();
    let opened = |bench: &mut Bench| {
        bench
            .session
            .faults()
            .iter()
            .filter(|r| r.source == FaultSource::Opened)
            .map(|r| format!("{:?}", r.notice.phrase))
            .collect::<Vec<_>>()
    };
    let names: Vec<String> = bench.doc(|doc| doc.params().iter().map(|p| p.name.as_str().to_owned()).collect());
    assert!(names.iter().any(|n| n == "pi_v") && names.iter().any(|n| n == "w"), "the parameters opened: {names:?}");
    let rows = opened(&mut bench);
    assert_eq!(rows.len(), 1, "{rows:?}; said {:?}", bench.said());
    assert!(rows[0].contains("upgrade-left-formula"), "{rows:?}");
    assert_eq!(bench.session.file(FileRequest::New(NewKind::Assembly)), FileOutcome::Done);
    assert_eq!(opened(&mut bench), Vec::<String>::new());
}

/// The examples the released program shipped, and the private samples where they are (`QYMCAD_SAMPLES`, else
/// `samples` at the root of the tree; none where the folder is not): files of schema 2.
pub(crate) fn released_files() -> Vec<PathBuf> {
    let listed = |folder: &Path| -> Vec<PathBuf> {
        let mut files = Vec::new();
        let mut stack = vec![folder.to_path_buf()];
        while let Some(dir) = stack.pop() {
            let Ok(entries) = fs::read_dir(&dir) else { continue };
            for path in entries.flatten().map(|entry| entry.path()) {
                let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
                if path.is_dir() {
                    stack.push(path);
                } else if path.extension().is_some_and(|e| e == "qcad") && !name.contains(".autosave") {
                    files.push(path);
                }
            }
        }
        files.sort();
        files
    };
    let mut files = listed(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../qymcad-compat/tests/fixtures"));
    files.extend(listed(&crate::bench::samples_folder()));
    files
}

/// The bytes of the document a bundle at `path` holds.
pub(crate) fn document_bytes(path: &Path) -> Vec<u8> {
    let mut zip = ZipArchive::new(fs::File::open(path).expect("the file")).expect("a zip");
    let mut text = Vec::new();
    let _read = zip.by_name("document.ron").expect("the document").read_to_end(&mut text).expect("the document read");
    text
}

/// Every name the table of names of the released file `path` holds with a recipe; a pick of a positional number has
/// none, and no table can hold it.
fn recipes_held(path: &Path) -> std::collections::BTreeSet<qymcad_doc::NameId> {
    let text = document_bytes(path);
    let upgraded = qymcad_compat::upgrade(&text, 2).expect("the document is brought up");
    upgraded.kept.expect("the names of the file").released().iter().map(|t| t.name).collect()
}

/// Every element a rounding or a chamfer of a file of the released program picked by a name of its table (an edge, or
/// a face whose edges it takes) is held by the table of names after the first rebuild, with its recipe. The released
/// program kept its table beside the document, so a picked edge whose face a later build merges into its neighbour is
/// read by its recipe, its faces taken where they merged. The
/// first rebuild of an opened file starts from nothing, and the names the file opened with went with the rest:
/// measured on the private cooler sample, 25 edges of rounding 264 were held by names no rebuild of this build gives,
/// and the rounding was refused.
#[test]
fn every_edge_a_blend_of_a_released_file_picked_is_held_with_its_recipe_after_the_first_rebuild() {
    let mut wrong = Vec::new();
    for (index, path) in released_files().into_iter().enumerate() {
        let label = path.file_name().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
        let held = recipes_held(&path);
        let mut bench = Bench::new(&format!("opened-held-{index}"));
        let copy = bench.folder().join("released.qcad");
        fs::copy(&path, &copy).expect("a copy of the file");
        assert!(matches!(bench.session.file(FileRequest::Open(copy)), FileOutcome::Started(_)), "{label}");
        bench.settle();
        let read = bench.session.read();
        let names = read.derived().names();
        for node in read.doc().timeline().in_order() {
            let edges = if let FeatureKind::Fillet(f) = &node.kind {
                &f.edges
            } else if let FeatureKind::Chamfer(c) = &node.kind {
                &c.edges
            } else {
                continue;
            };
            let unknown =
                edges.query.picked().iter().filter(|p| held.contains(&p.name) && names.kind(p.name).is_none()).count();
            if unknown > 0 {
                wrong.push(format!("{label}: node {:?}: {unknown} picked edges unknown to the table", node.id));
            }
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// An axis on a face of a body the released program had deleted is red when the file is opened, as the released
/// program kept it (`SourceBodyDeleted`): its node says that what it reads is no longer in the document, naming the
/// body. The cooler with such an axis put first in its timeline, its body 900 among the deleted. Measured before: the
/// axis came up along Z on the origin and its node was green - the axis of issue 239 so.
#[test]
fn an_axis_on_a_deleted_body_of_a_released_file_is_red_saying_so() {
    let mut bench = Bench::new("opened-axis-on-a-deleted-body");
    let edits = [
        TextEdit {
            from: "    timeline: [\n",
            to: "    timeline: [\n        (id: 300, name: \"Axis\", kind: DatumAxis(axis: 300), parent: Some(3), dirty: false, \
                 suppressed: false),\n",
        },
        TextEdit {
            from: "datum_axes: [],",
            to: "datum_axes: [(id: 300, name: \"Axis\", def: FromFace(body: 900, face: 1073741825))],",
        },
        TextEdit { from: "dead_bodies: [],", to: "dead_bodies: [900]," },
    ];
    let path = cooler_edited_by(&bench.folder(), "cooler-axis-on-a-deleted-body.qcad", &edits);
    assert!(matches!(bench.session.file(FileRequest::Open(path)), FileOutcome::Started(_)));
    bench.settle();
    let read = bench.session.read();
    let doc = read.doc();
    let axis_node = doc.timeline().in_order().find(|n| matches!(n.kind, FeatureKind::Axis(a) if a.raw() == 300));
    let axis_node = axis_node.expect("the node of the axis").id;
    let refused: Vec<String> = read
        .derived()
        .report()
        .failed
        .iter()
        .filter(|f| f.node == axis_node)
        .map(|f| format!("{:?}", f.refusal.phrase()))
        .collect();
    assert_eq!(refused.len(), 1, "the axis is refused once: {:#?}", read.derived().report().failed);
    assert!(refused[0].contains("rebuild-input-gone") && refused[0].contains("Count(900)"), "{refused:?}");
}

/// The private sample `file` of the folder of files an older build saved with every body built, or `None` when the
/// samples are not in this tree.
fn older_sample(file: &str) -> Option<PathBuf> {
    Some(crate::bench::samples_folder().join("from-778e2bb").join(file)).filter(|path| path.is_file())
}

/// What a rounding of an older file came to: the nodes refused, and how many edges its picks find on its source.
struct RoundingRead {
    failed: Vec<u64>,
    found: usize,
}

/// The private sample `file` opened and rebuilt, and the rounding `node` read on the body it works on.
fn rounding_of_older(file: &str, node: u64) -> Option<RoundingRead> {
    let path = older_sample(file)?;
    let mut bench = Bench::new(&format!("opened-older-{node}"));
    bench.opened_copy(&path, &format!("older-{node}.qcad"));
    let read = bench.session.read();
    let derived = read.derived();
    let failed = derived.report().failed.iter().map(|f| f.node.raw()).collect();
    let doc = read.doc();
    let rounding = doc.timeline().in_order().find(|n| n.id.raw() == node).expect("the rounding");
    let FeatureKind::Fillet(fillet) = &rounding.kind else { panic!("node {node} is no rounding") };
    let found = derived.resolve(&fillet.edges, BodyKey::own(fillet.source.node)).map_or(0, |n| n.len());
    Some(RoundingRead { failed, found })
}

/// The rounding R1 of the private cooler sample picks 22 edges; the build that saved the file built it on all 22. 13
/// are found where the pick saw them; 9 stand 0.13 um and up to 6e-6 of a turn off, the curves drawn with other chords
/// than the build that saved the file drew them, within the bend of their lines. The rounding builds the body the file
/// kept (13 170.958 mm^3, the check of the private samples of `qymcad-compat`). Measured before: the 9 were lost, and
/// the rounding was refused as too big for the 13 left (R1 where they take 0.1 mm), as the released program refuses
/// it, having lost the same 9.
#[test]
fn the_rounding_of_the_old_cooler_finds_its_22_edges_where_they_stood_and_builds() {
    // the sample's name is the Russian word for a cooler, written by its letters so no Russian stands in the source
    let Some(read) = rounding_of_older("\u{43a}\u{443}\u{43b}\u{435}\u{440}.qcad", 264) else {
        println!("PASSED OVER: the private cooler sample is not in this tree");
        return;
    };
    assert_eq!(read.failed, Vec::<u64>::new(), "nodes refused");
    assert_eq!(read.found, 22, "the edges of the rounding found");
}

/// The rounding R0.7 of the private propeller sample picks 66 edges. 18 of them run on curves the build that saved the
/// file drew with other chords (the faces beside them stood split otherwise): they stand 0.03 to 1.4 um and 2e-5 to
/// 8e-5 of a turn off where the picks saw them, within the bend of their lines. Found, the rounding builds, and so
/// does every node below it. Measured before: the 18 were lost and the rounding was refused for the 48 left
/// (`FilletEdgesOneByOne`), and the five nodes below it with it.
#[test]
fn the_rounding_of_the_old_propeller_finds_its_66_edges_where_they_stood_and_builds() {
    // the sample's name is the Russian word for a propeller as its author spelled it, written by its letters
    let file = "\u{43f}\u{440}\u{43e}\u{43f}\u{435}\u{439}\u{43b}\u{435}\u{440}.qcad";
    let Some(read) = rounding_of_older(file, 412) else {
        println!("PASSED OVER: the private propeller sample is not in this tree");
        return;
    };
    assert_eq!(read.failed, Vec::<u64>::new(), "nodes refused");
    assert_eq!(read.found, 66, "the edges of the rounding found");
}

/// A rounding of a file of the released program the kernel refuses passes the body it works on through, as the released
/// program did: the rounding R3 of the shipped cooler made R300, opened, is red, and the cut, the roundings and the
/// chamfer below it are built on the body as it stood before it. Measured before: the rounding left no body, and the
/// four nodes below it were not built. Opening takes the shapes the file kept (built at R3), as the released program
/// showed them; the rounding is refused by the rebuild the person asks for, as there.
#[test]
fn a_refused_rounding_of_an_opened_file_passes_its_body_to_the_nodes_below() {
    let mut bench = Bench::new("opened-refused-rounding");
    let edit =
        TextEdit { from: "src: 247,\n                radius: 3.0,", to: "src: 247,\n                radius: 300.0," };
    let path = cooler_edited(&bench.folder(), "cooler-r300.qcad", &edit);
    assert!(matches!(bench.session.file(FileRequest::Open(path)), FileOutcome::Started(_)));
    bench.settle();
    bench.session.rebuild_everything();
    bench.settle();
    let read = bench.session.read();
    let derived = read.derived();
    let failed: Vec<u64> = derived.report().failed.iter().map(|f| f.node.raw()).collect();
    assert_eq!(failed, vec![248], "{:#?}", derived.report().failed);
    let missing: Vec<u64> = read
        .doc()
        .timeline()
        .in_order()
        .filter(|n| matches!(n.kind, FeatureKind::Fillet(_) | FeatureKind::Chamfer(_) | FeatureKind::Prism(_)))
        .map(|n| n.id)
        .filter(|id| derived.body(BodyKey::own(*id)).is_none())
        .map(qymcad_doc::Id::raw)
        .collect();
    assert_eq!(missing, Vec::<u64>::new(), "nodes left with no body");
}

/// How the first mesh kept in a file is spoilt.
#[derive(Clone, Copy, Debug)]
enum Spoilt {
    /// Turned to words that are no numbers.
    Words,
    /// Its first number made NaN, a number that is no place.
    NotFinite,
}

impl Spoilt {
    fn of(self, bytes: &[u8]) -> Vec<u8> {
        match self {
            Spoilt::Words => b"(not a number)".to_vec(),
            Spoilt::NotFinite => {
                let text = String::from_utf8_lossy(bytes);
                let at = text.find(|c: char| c.is_ascii_digit()).expect("GUARD: a kept mesh holds numbers");
                let end = at + text[at..].find(|c: char| !(c.is_ascii_digit() || c == '.')).unwrap_or(text.len() - at);
                format!("{}NaN{}", &text[..at], &text[end..]).into_bytes()
            }
        }
    }
}

/// A BODY OF A FILE OF AN EARLIER SCHEMA WHOSE KEPT MESH DOES NOT READ IS BUILT AGAIN AND SAID: the example of a cooler
/// written again with the first mesh it kept turned to words that are no numbers, or with its first number made NaN;
/// the file opens, the person is told that a body kept in it did not read and is built again, and every node of it is
/// built.
#[test]
fn a_kept_body_that_does_not_read_is_built_again_and_said() {
    let mut faults = Vec::new();
    for spoilt in [Spoilt::Words, Spoilt::NotFinite] {
        let mut bench = Bench::new(&format!("opened-kept-unread-{spoilt:?}"));
        let example = Path::new(env!("CARGO_MANIFEST_DIR")).join("../qymcad-compat/tests/fixtures/cooler.qcad");
        let copy = BundleCopy { from: example, to: bench.folder().join("cooler-unread.qcad") };
        let count = std::sync::atomic::AtomicUsize::new(0);
        rewritten(&copy, &|entry: &Entry| {
            let mesh =
                entry.name.starts_with("meshes/") && Path::new(&entry.name).extension().is_some_and(|e| e == "ron");
            (mesh && count.fetch_add(1, std::sync::atomic::Ordering::Relaxed) == 0).then(|| spoilt.of(&entry.bytes))
        });
        assert!(count.load(std::sync::atomic::Ordering::Relaxed) > 0, "GUARD: the example keeps meshes");
        assert!(matches!(bench.session.file(FileRequest::Open(copy.to.clone())), FileOutcome::Started(_)));
        bench.settle();
        let said = bench.said().join("; ");
        let failed = bench.session.read().derived().report().failed.len();
        if !said.contains("io-kept-body-unread") || failed != 0 {
            faults.push(format!("{spoilt:?}: said {said}, {failed} nodes red"));
        }
    }
    assert!(faults.is_empty(), "{faults:#?}");
}
