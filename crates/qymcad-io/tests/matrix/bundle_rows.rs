//! The bundle rows: a project and a library part written and read back whole, and bytes that are no bundle.

use std::sync::Arc;

use qymcad_doc::{
    ComponentKind, ComponentRec, Document, DocumentFile, Grounding, IdAlloc, Name, Producer, SourceEntry, SourceRec,
    Visibility, to_file,
};
use qymcad_io::{
    Bundle, BundleCache, BundleKind, CacheBytes, FileRefusal, FormatId, PartManifest, PngBytes, ReadLimits, Writing,
    read_bundle, read_part_manifest, read_thumbnail, write_bundle,
};
use qymcad_kernel_port::{BodyBlob, BodyBlobs, BodyKey, ShapeBytes};
use qymcad_math::Placement;

use crate::{Damage, Damaged, Expect};

/// The file of a document of the root assembly and one embedded original.
pub(crate) fn document() -> DocumentFile {
    let mut ids = IdAlloc::past(1, None);
    let root = ComponentRec {
        id: ids.fresh(),
        name: Name::Given("Root".to_owned()),
        kind: ComponentKind::Assembly,
        parent: None,
        order: 0,
        placement: Placement::IDENTITY,
        visibility: Visibility::Shown,
        grounding: Grounding::Grounded,
        context_hidden: qymcad_doc::HiddenInContext::default(),
    };
    let source = ids.fresh::<SourceRec>();
    let doc = Document::new(root).expect("a root assembly");
    let mut file = to_file(&doc, &Producer { build: "QymCAD test build".to_owned() }, &ids);
    let bytes: Arc<[u8]> = Arc::from(b"0\nEOF\n".to_vec());
    file.sources.insert(
        source,
        SourceEntry { file_name: "frame.dxf".to_owned(), extension: "dxf".to_owned(), bytes, side: Vec::new() },
    );
    file
}

/// A bundle of `kind` with every section filled.
fn bundle(kind: BundleKind) -> Bundle {
    let blob = |bits: u64| BodyBlob { body: BodyKey::from_bits(bits), shape: ShapeBytes::new(vec![1, 2, 3]) };
    Bundle {
        kind,
        document: document(),
        cache: Some(BundleCache {
            derived: CacheBytes { bytes: vec![9, 8, 7] },
            blobs: BodyBlobs { blobs: vec![blob(3), blob(17)] },
        }),
        part: (kind == BundleKind::Part).then(|| PartManifest {
            name: "Bracket".to_owned(),
            description: "A bracket of 3 mm sheet".to_owned(),
            tags: vec!["sheet".to_owned()],
            author: "QymCAD".to_owned(),
        }),
        thumbnail: Some(PngBytes { bytes: b"\x89PNG\r\n\x1a\n".to_vec() }),
        upgraded: None,
        kept: None,
        names: None,
    }
}

/// A project and a library part read back exactly as written; the manifest and the picture read alone.
pub(crate) fn round_trip(id: FormatId) -> Vec<String> {
    let kind = if id == FormatId::Qpart { BundleKind::Part } else { BundleKind::Project };
    let written = bundle(kind);
    let bytes = match write_bundle(&written, Writing::default()) {
        Ok(bytes) => bytes,
        Err(refusal) => return vec![format!("{id:?}: the bundle was not written: {refusal:?}")],
    };
    let mut out = Vec::new();
    match read_bundle(&bytes, &ReadLimits::STANDARD) {
        Ok(read) if read == written => {}
        other => out.push(format!("{id:?}: read back {other:?}")),
    }
    if kind == BundleKind::Part && read_part_manifest(&bytes, &ReadLimits::STANDARD).ok() != written.part {
        out.push(format!("{id:?}: the manifest alone did not read"));
    }
    if read_thumbnail(&bytes, &ReadLimits::STANDARD).ok().flatten() != written.thumbnail {
        out.push(format!("{id:?}: the picture alone did not read"));
    }
    out
}

/// Bytes that are no bundle, for both rows: the kind is read from the bundle, so the refusal names the project.
pub(crate) fn damages() -> Vec<Damage> {
    [FormatId::Qcad, FormatId::Qpart]
        .into_iter()
        .map(|format| Damage {
            format,
            damaged: Damaged::Empty,
            bytes: Vec::new(),
            limits: ReadLimits::STANDARD,
            expect: Expect::Refused(FileRefusal::NotThisFormat { format: FormatId::Qcad }),
        })
        .collect()
}
