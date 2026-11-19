//! THE WORDS THE RELEASED PROGRAM SAID when it did not read or write a file. Reading: a [`FileRefusal`] of a mesh
//! reader said in the key the released catalogue holds for its format and the kind of fault (`io-stl-not-finite-line`
//! with the line and the word, `io-gltf-bad-accessor`, `io-3mf-no-object` with the id, ...). Writing: a [`FileRefusal`] of a writer said in the key the
//! released catalogue holds for its kind and its format (`io-stl-no-triangles`, `io-3mf-write-failed`, ...), so the
//! person reads the sentence the released program showed. A refusal the released writers had no words for (a number
//! not finite, a count past what a format holds) is said as the format's failed write, with the crate's own phrase
//! as its cause.

use qymcad_phrase::{Arg, Key, Phrase, Said, key};

use qymcad_value::Limits;

use crate::format::FormatId;
use crate::refusal::{CountWhat, ElementKind, FileRefusal, FileSpot};

/// The keys of the released catalogue for one format's writing.
struct WriteKeys {
    /// The format.
    format: FormatId,
    /// Nothing to write: no triangle, no curve.
    nothing: Key,
    /// The write failed; `$v` is why.
    failed: Key,
}

/// The released keys of every format a writer of this crate writes.
const WRITE_KEYS: [WriteKeys; 8] = [
    WriteKeys { format: FormatId::Stl, nothing: key!("io-stl-no-triangles"), failed: key!("io-stl-write-failed") },
    WriteKeys { format: FormatId::Obj, nothing: key!("io-obj-no-triangles"), failed: key!("io-obj-write-failed") },
    WriteKeys { format: FormatId::Ply, nothing: key!("io-ply-no-triangles"), failed: key!("io-ply-write-failed") },
    WriteKeys { format: FormatId::Glb, nothing: key!("io-gltf-no-triangles"), failed: key!("io-gltf-write-failed") },
    WriteKeys { format: FormatId::ThreeMf, nothing: key!("io-3mf-no-triangles"), failed: key!("io-3mf-write-failed") },
    WriteKeys { format: FormatId::Amf, nothing: key!("io-amf-no-triangles"), failed: key!("io-amf-write-failed") },
    WriteKeys { format: FormatId::Dxf, nothing: key!("io-dxf-empty-sketch"), failed: key!("io-dxf-write-failed") },
    WriteKeys { format: FormatId::Svg, nothing: key!("io-svg-empty-sketch"), failed: key!("io-svg-write-failed") },
];

impl FileRefusal {
    /// The words the released program said when it did not write `format`: its key for this kind of refusal, the
    /// crate's own phrase where it had none.
    #[must_use]
    pub fn released_write_words(&self, format: FormatId) -> Phrase {
        let Some(keys) = WRITE_KEYS.iter().find(|k| k.format == format) else { return self.phrase() };
        match self {
            FileRefusal::Empty { .. } => Phrase::new(keys.nothing),
            FileRefusal::TooMany { what: CountWhat::Triangles, .. } if format == FormatId::Stl => {
                Phrase::new(key!("io-stl-too-many-triangles"))
            }
            FileRefusal::Disk { refusal } => {
                Phrase::new(keys.failed).with("v", Arg::Phrase(Box::new(refusal.phrase.clone())))
            }
            other @ (FileRefusal::TooMany { .. }
            | FileRefusal::NotThisFormat { .. }
            | FileRefusal::NotReadHere { .. }
            | FileRefusal::NotWrittenHere { .. }
            | FileRefusal::Truncated { .. }
            | FileRefusal::Broken { .. }
            | FileRefusal::NotFinite { .. }
            | FileRefusal::IndexOutOfRange { .. }
            | FileRefusal::TooDeep { .. }
            | FileRefusal::UnknownUnit { .. }
            | FileRefusal::SideFile { .. }
            | FileRefusal::Mesh { .. }
            | FileRefusal::Tree { .. }
            | FileRefusal::Document { .. }
            | FileRefusal::Schema { .. }
            | FileRefusal::EmptyOverFull { .. }) => {
                Phrase::new(keys.failed).with("v", Arg::Phrase(Box::new(other.phrase())))
            }
        }
    }
}

/// The keys of the released catalogue for one format's reading: the file could not be read off the disk (`$v` the
/// words of the system), and the file holds nothing to draw.
struct ReadKeys {
    /// The format.
    format: FormatId,
    /// The file could not be read; `$v` is why.
    unreadable: Key,
    /// The file holds no triangle.
    nothing: Key,
}

/// The released keys of every mesh format a reader of this crate reads.
const READ_KEYS: [ReadKeys; 6] = [
    ReadKeys { format: FormatId::Stl, unreadable: key!("io-stl-read-failed"), nothing: key!("io-stl-no-faces") },
    ReadKeys { format: FormatId::Obj, unreadable: key!("io-obj-read-failed"), nothing: key!("io-obj-no-faces") },
    ReadKeys { format: FormatId::Ply, unreadable: key!("io-ply-read-failed"), nothing: key!("io-ply-no-faces") },
    ReadKeys { format: FormatId::Glb, unreadable: key!("io-gltf-read-failed"), nothing: key!("io-gltf-no-meshes") },
    ReadKeys { format: FormatId::ThreeMf, unreadable: key!("io-3mf-read-failed"), nothing: key!("io-3mf-no-meshes") },
    ReadKeys { format: FormatId::Amf, unreadable: key!("io-amf-read-failed"), nothing: key!("io-amf-no-meshes") },
];

/// A count as the released words wrote it: the number, in no language. The released readers put the digits into
/// the text; a count of the phrase would let the catalogue format it, and no `io-*` key of the released words picks a
/// form by its number.
fn number(n: usize) -> Arg {
    Arg::Text(n.to_string())
}

/// A text as the released words wrote it.
fn text(t: &str) -> Arg {
    Arg::Text(t.to_owned())
}

impl FileRefusal {
    /// The words the released program said when it did not read a mesh file of `format`: its key for this kind of
    /// refusal at this kind of place, with the line, the triangle, the byte and the word it named. A refusal the
    /// released readers had no words for (a count past a limit, a node whose transform is not finite) is said as
    /// the format's failed read, with the crate's own phrase as its cause.
    #[must_use]
    pub fn released_read_words(&self, format: FormatId) -> Phrase {
        if let Some(said) = self.drawing_words(format) {
            return said;
        }
        let Some(keys) = READ_KEYS.iter().find(|k| k.format == format) else { return self.phrase() };
        let failed = || Phrase::new(keys.unreadable).with("v", Arg::Phrase(Box::new(self.phrase())));
        if let FileRefusal::Empty { .. } = self {
            return Phrase::new(keys.nothing);
        }
        let said = match format {
            FormatId::Stl => self.stl_words(),
            FormatId::Obj => self.obj_words(),
            FormatId::Ply => self.ply_words(),
            FormatId::Glb => self.gltf_words(),
            FormatId::ThreeMf => self.threemf_words(),
            FormatId::Amf => self.amf_words(),
            FormatId::Qcad | FormatId::Qpart | FormatId::Step | FormatId::Iges | FormatId::Dxf | FormatId::Svg => None,
        };
        said.unwrap_or_else(failed)
    }

    /// The released words of the drawing readers. IGES: its keys for a file of no IGES and one of no curve, its failed
    /// read with the crate's phrase as the cause for the rest. SVG: its key for a drawing nested too deep. The rest of
    /// a DXF and an SVG is said in the crate's phrase: the released readers showed the text of the library that read
    /// the file ("DXF load: ...", "SVG parse: ..."), words of no language of the program and no hint of what to do.
    fn drawing_words(&self, format: FormatId) -> Option<Phrase> {
        match (format, self) {
            (FormatId::Iges, FileRefusal::NotThisFormat { .. }) => Some(Phrase::new(key!("io-iges-not-iges"))),
            (FormatId::Iges, FileRefusal::Empty { .. }) => Some(Phrase::new(key!("io-iges-no-curves"))),
            (FormatId::Iges, other) => {
                Some(Phrase::new(key!("io-iges-read-failed")).with("v", Arg::Phrase(Box::new(other.phrase()))))
            }
            (FormatId::Svg, FileRefusal::TooDeep { limit, .. }) => {
                Some(Phrase::new(key!("io-svg-too-deep")).with("v", number(*limit)))
            }
            (FormatId::Dxf | FormatId::Svg, other) => Some(other.phrase()),
            (
                FormatId::Qcad
                | FormatId::Qpart
                | FormatId::Step
                | FormatId::Stl
                | FormatId::Obj
                | FormatId::Ply
                | FormatId::Glb
                | FormatId::ThreeMf
                | FormatId::Amf,
                _,
            ) => None,
        }
    }

    /// The released words of the STL reader.
    fn stl_words(&self) -> Option<Phrase> {
        if let FileRefusal::NotFinite { at: FileSpot::Line { line }, read, .. } = self {
            return Some(Phrase::new(key!("io-stl-not-finite-line")).with("v", number(*line)).with("w", text(read)));
        }
        if let FileRefusal::NotFinite { at: FileSpot::ElementAt { number: triangle, offset, .. }, read, .. } = self {
            let phrase = Phrase::new(key!("io-stl-not-finite-triangle"));
            return Some(phrase.with("v", number(*triangle)).with("w", number(*offset)).with("x", text(read)));
        }
        if let FileRefusal::Broken { .. } = self {
            return Some(Phrase::new(key!("io-stl-bad-facet")));
        }
        if let FileRefusal::Truncated { .. } = self {
            return Some(Phrase::new(key!("io-stl-truncated")));
        }
        None
    }

    /// The released words of the OBJ reader.
    fn obj_words(&self) -> Option<Phrase> {
        if let FileRefusal::NotFinite { at: FileSpot::Line { line }, read, .. } = self {
            return Some(Phrase::new(key!("io-obj-not-finite-line")).with("v", number(*line)).with("w", text(read)));
        }
        if let FileRefusal::Broken { at: FileSpot::Line { line }, .. } = self {
            return Some(Phrase::new(key!("io-obj-bad-line")).with("v", number(*line)));
        }
        if let FileRefusal::IndexOutOfRange { at: FileSpot::Line { line }, .. } = self {
            return Some(Phrase::new(key!("io-obj-bad-index")).with("v", number(*line)));
        }
        None
    }

    /// The released words of the PLY reader. The released words counted vertices from 0.
    fn ply_words(&self) -> Option<Phrase> {
        if let FileRefusal::NotFinite { at: FileSpot::Line { line }, read, .. } = self {
            return Some(Phrase::new(key!("io-ply-not-finite-line")).with("v", number(*line)).with("w", text(read)));
        }
        if let FileRefusal::NotFinite { at: FileSpot::ElementAt { number: vertex, offset, .. }, read, .. } = self {
            let phrase = Phrase::new(key!("io-ply-not-finite-vertex")).with("v", number(vertex.saturating_sub(1)));
            return Some(phrase.with("w", number(*offset)).with("x", text(read)));
        }
        if let FileRefusal::NotThisFormat { .. } = self {
            return Some(Phrase::new(key!("io-ply-not-ply")));
        }
        if let FileRefusal::Broken { at: FileSpot::Element { kind: ElementKind::Header, .. }, .. } = self {
            return Some(Phrase::new(key!("io-ply-bad-header")));
        }
        if let FileRefusal::Truncated { .. } = self {
            return Some(Phrase::new(key!("io-ply-truncated")));
        }
        if let FileRefusal::IndexOutOfRange { .. } = self {
            return Some(Phrase::new(key!("io-ply-bad-index")));
        }
        None
    }

    /// The released words of the glTF reader. The released words counted accessors and their items from 0.
    fn gltf_words(&self) -> Option<Phrase> {
        if let FileRefusal::NotFinite { at: FileSpot::ItemAt { number: accessor, item, offset, .. }, read, .. } = self {
            let phrase = Phrase::new(key!("io-gltf-not-finite"))
                .with("v", number(accessor.saturating_sub(1)))
                .with("w", number(item.saturating_sub(1)));
            return Some(phrase.with("x", number(*offset)).with("y", text(read)));
        }
        if let FileRefusal::SideFile { name, .. } = self {
            return Some(Phrase::new(key!("io-gltf-missing-buffer")).with("v", text(name)));
        }
        let element =
            |at: &FileSpot| if let FileSpot::Element { kind, number } = at { Some((*kind, *number)) } else { None };
        let key = match self {
            FileRefusal::NotThisFormat { .. } => key!("io-gltf-not-gltf"),
            FileRefusal::Truncated { .. } => key!("io-gltf-truncated"),
            FileRefusal::TooDeep { .. } => key!("io-gltf-bad-node"),
            FileRefusal::Broken { at, .. } => match element(at)? {
                (ElementKind::Accessor, 0) => key!("io-gltf-no-positions"),
                (ElementKind::Accessor, _) => key!("io-gltf-bad-accessor"),
                (ElementKind::Node, _) => key!("io-gltf-bad-node"),
                (ElementKind::Buffer, _) => key!("io-gltf-bad-buffer"),
                (
                    ElementKind::Vertex
                    | ElementKind::Triangle
                    | ElementKind::Object
                    | ElementKind::Component
                    | ElementKind::Constellation
                    | ElementKind::Header
                    | ElementKind::Curve
                    | ElementKind::Transform
                    | ElementKind::ModelPart,
                    _,
                ) => return None,
            },
            FileRefusal::IndexOutOfRange { at, .. } => match element(at) {
                Some((ElementKind::Buffer, _)) => key!("io-gltf-no-buffer"),
                Some(_) | None => key!("io-gltf-bad-index"),
            },
            FileRefusal::NotReadHere { .. }
            | FileRefusal::NotWrittenHere { .. }
            | FileRefusal::NotFinite { .. }
            | FileRefusal::TooMany { .. }
            | FileRefusal::Empty { .. }
            | FileRefusal::UnknownUnit { .. }
            | FileRefusal::SideFile { .. }
            | FileRefusal::Mesh { .. }
            | FileRefusal::Tree { .. }
            | FileRefusal::Document { .. }
            | FileRefusal::Schema { .. }
            | FileRefusal::EmptyOverFull { .. }
            | FileRefusal::Disk { .. } => return None,
        };
        Some(Phrase::new(key))
    }

    /// The released words of the 3MF reader.
    fn threemf_words(&self) -> Option<Phrase> {
        if let FileRefusal::IndexOutOfRange { at: FileSpot::Named { kind: ElementKind::Object, name }, .. } = self {
            return Some(Phrase::new(key!("io-3mf-no-object")).with("v", text(name)));
        }
        if let FileRefusal::NotFinite { at: FileSpot::Line { line }, read, .. } = self {
            return Some(Phrase::new(key!("io-3mf-not-finite-line")).with("v", number(*line)).with("w", text(read)));
        }
        if let FileRefusal::UnknownUnit { word, .. } = self {
            return Some(Phrase::new(key!("io-3mf-unknown-unit")).with("v", text(word)));
        }
        if let FileRefusal::TooDeep { limit: Limits::MAX_DEPTH_XML, .. } = self {
            return Some(Phrase::new(key!("io-xml-too-deep")).with("v", number(Limits::MAX_DEPTH_XML)));
        }
        if let FileRefusal::NotThisFormat { .. } = self {
            return Some(Phrase::new(key!("io-3mf-not-3mf")));
        }
        if let FileRefusal::IndexOutOfRange { at: FileSpot::Named { kind: ElementKind::ModelPart, .. }, .. } = self {
            return Some(Phrase::new(key!("io-3mf-no-model")));
        }
        if let FileRefusal::IndexOutOfRange { .. } = self {
            return Some(Phrase::new(key!("io-3mf-bad-index")));
        }
        if let FileRefusal::Broken { at: FileSpot::ElementOnLine { kind: ElementKind::Transform, .. }, .. } = self {
            return Some(Phrase::new(key!("io-3mf-bad-transform")));
        }
        // a broken model, and components nested past the depth the released reader followed
        if let FileRefusal::Broken { .. } | FileRefusal::TooDeep { .. } = self {
            return Some(Phrase::new(key!("io-3mf-bad-model")));
        }
        None
    }

    /// The released words of the AMF reader.
    fn amf_words(&self) -> Option<Phrase> {
        if let FileRefusal::IndexOutOfRange { at: FileSpot::Named { name, .. }, .. } = self {
            return Some(Phrase::new(key!("io-amf-no-object")).with("v", text(name)));
        }
        if let FileRefusal::NotFinite { at: FileSpot::Line { line }, read, .. } = self {
            return Some(Phrase::new(key!("io-amf-not-finite-line")).with("v", number(*line)).with("w", text(read)));
        }
        if let FileRefusal::UnknownUnit { word, .. } = self {
            return Some(Phrase::new(key!("io-amf-unknown-unit")).with("v", text(word)));
        }
        if let FileRefusal::TooDeep { limit: Limits::MAX_DEPTH_XML, .. } = self {
            return Some(Phrase::new(key!("io-xml-too-deep")).with("v", number(Limits::MAX_DEPTH_XML)));
        }
        if let FileRefusal::IndexOutOfRange { .. } = self {
            return Some(Phrase::new(key!("io-amf-bad-index")));
        }
        // constellations nested past the depth the released reader followed
        if let FileRefusal::TooDeep { .. } = self {
            return Some(Phrase::new(key!("io-amf-bad-constellation")));
        }
        if let FileRefusal::Broken {
            at: FileSpot::Element { kind, .. } | FileSpot::ElementOnLine { kind, .. }, ..
        } = self
        {
            if *kind == ElementKind::Vertex {
                return Some(Phrase::new(key!("io-amf-bad-vertex")));
            }
            if *kind == ElementKind::Triangle {
                return Some(Phrase::new(key!("io-amf-bad-triangle")));
            }
            if *kind == ElementKind::Constellation {
                return Some(Phrase::new(key!("io-amf-bad-constellation")));
            }
        }
        // what is no AMF: a package that does not unpack, markup that does not read
        if let FileRefusal::NotThisFormat { .. } | FileRefusal::Broken { .. } = self {
            return Some(Phrase::new(key!("io-amf-not-amf")));
        }
        None
    }
}
