//! PLY: the format of 3D scanners - a header that says what follows, then vertices and faces, in text or in binary
//! of either byte order.
//!
//! Of a vertex its x, y, z and colour are taken, of a face its list of corners and its colour; everything else a
//! scanner writes is read past, since its size is in the header. PLY names no unit and holds one mesh. Nothing is
//! reserved by a count the file gives: reported behaviour, a list count of 4,294,967,295 reserved 34 GB before any
//! check and the program aborted. A count is checked against the bytes left first.

use qymcad_math::{Point3, Rgb};
use qymcad_mesh::Triangle;
use qymcad_value::{CountRange, count_of};

use crate::format::FormatId;
use crate::limits::Budget;
use crate::mesh::MeshBuild;
use crate::numbers::{index_u32, whole_index};
use crate::refusal::{CountWhat, ElementKind, FileRefusal, FileSpot};
use crate::tree::{MeshPiece, MeshTree, majority, several_colours, top_piece};
use crate::unit::FileUnitSeen;

/// The word that ends the header.
const END_HEADER: &[u8] = b"end_header";

/// How the body is written.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Encoding {
    Text,
    Little,
    Big,
}

/// A scalar type of PLY.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Scalar {
    I8,
    U8,
    I16,
    U16,
    I32,
    U32,
    F32,
    F64,
}

impl Scalar {
    fn of(name: &str) -> Option<Scalar> {
        Some(match name {
            "char" | "int8" => Scalar::I8,
            "uchar" | "uint8" => Scalar::U8,
            "short" | "int16" => Scalar::I16,
            "ushort" | "uint16" => Scalar::U16,
            "int" | "int32" => Scalar::I32,
            "uint" | "uint32" => Scalar::U32,
            "float" | "float32" => Scalar::F32,
            "double" | "float64" => Scalar::F64,
            _ => return None,
        })
    }

    fn width(self) -> usize {
        match self {
            Scalar::I8 | Scalar::U8 => 1,
            Scalar::I16 | Scalar::U16 => 2,
            Scalar::I32 | Scalar::U32 | Scalar::F32 => 4,
            Scalar::F64 => 8,
        }
    }

    fn real(self) -> bool {
        matches!(self, Scalar::F32 | Scalar::F64)
    }
}

/// A property: a scalar, or a list of scalars after its count.
#[derive(Clone, Copy)]
enum Prop {
    One(Scalar),
    List { count: Scalar, item: Scalar },
}

/// A property with its name.
struct NamedProp {
    name: String,
    prop: Prop,
}

/// An element of the header: its name, how many, and its properties.
struct Element {
    name: String,
    count: usize,
    props: Vec<NamedProp>,
}

/// Reads values off the body one by one, whatever the encoding.
struct Cursor<'a> {
    bytes: &'a [u8],
    at: usize,
    encoding: Encoding,
}

impl Cursor<'_> {
    fn left(&self) -> usize {
        self.bytes.len().saturating_sub(self.at)
    }

    fn word(&mut self) -> Option<&str> {
        while self.bytes.get(self.at).is_some_and(u8::is_ascii_whitespace) {
            self.at += 1;
        }
        let start = self.at;
        while self.bytes.get(self.at).is_some_and(|b| !b.is_ascii_whitespace()) {
            self.at += 1;
        }
        (self.at > start).then(|| self.bytes.get(start..self.at).and_then(|w| std::str::from_utf8(w).ok())).flatten()
    }

    fn take<const N: usize>(&mut self) -> Option<[u8; N]> {
        let b: [u8; N] = self.bytes.get(self.at..self.at.checked_add(N)?)?.try_into().ok()?;
        self.at += N;
        Some(b)
    }

    fn value(&mut self, s: Scalar) -> Option<f64> {
        if self.encoding == Encoding::Text {
            return self.word()?.parse().ok();
        }
        let big = self.encoding == Encoding::Big;
        macro_rules! read {
            ($t:ty, $n:literal) => {{
                let b = self.take::<$n>()?;
                f64::from(if big { <$t>::from_be_bytes(b) } else { <$t>::from_le_bytes(b) })
            }};
        }
        Some(match s {
            Scalar::I8 => read!(i8, 1),
            Scalar::U8 => read!(u8, 1),
            Scalar::I16 => read!(i16, 2),
            Scalar::U16 => read!(u16, 2),
            Scalar::I32 => read!(i32, 4),
            Scalar::U32 => read!(u32, 4),
            Scalar::F32 => read!(f32, 4),
            Scalar::F64 => read!(f64, 8),
        })
    }

    /// A list's count, checked against the bytes left (each item takes at least one).
    fn list_count(&mut self, count: Scalar) -> Result<usize, FileRefusal> {
        let n = self.value(count).ok_or(FileRefusal::Truncated { format: FormatId::Ply })?;
        let n = whole_index(n)
            .and_then(|n| usize::try_from(n).ok())
            .ok_or(FileRefusal::Broken { format: FormatId::Ply, at: FileSpot::Byte { offset: self.at } })?;
        if n > self.left() {
            return Err(FileRefusal::Truncated { format: FormatId::Ply });
        }
        Ok(n)
    }

    fn skip(&mut self, p: Prop) -> Result<(), FileRefusal> {
        let truncated = FileRefusal::Truncated { format: FormatId::Ply };
        match p {
            Prop::One(s) => self.value(s).map(|_| ()).ok_or(truncated),
            Prop::List { count, item } => {
                let n = self.list_count(count)?;
                if self.encoding == Encoding::Text {
                    for _ in 0..n {
                        self.word().ok_or(truncated.clone())?;
                    }
                } else {
                    let end = n.checked_mul(item.width()).and_then(|w| self.at.checked_add(w));
                    self.at = end.filter(|e| *e <= self.bytes.len()).ok_or(truncated)?;
                }
                Ok(())
            }
        }
    }

    /// A coordinate of the vertex numbered `vertex` from 1: a finite number, or a refusal naming its line and word
    /// (text) or its vertex, byte and value (binary).
    fn coordinate(&mut self, s: Scalar, vertex: usize) -> Result<f64, FileRefusal> {
        let start = self.at;
        let v = self.value(s).ok_or(FileRefusal::Truncated { format: FormatId::Ply })?;
        if v.is_finite() {
            return Ok(v);
        }
        if self.encoding == Encoding::Text {
            let before = self.bytes.get(start..self.at).unwrap_or_default();
            let word_start = start + before.iter().take_while(|b| b.is_ascii_whitespace()).count();
            // the pieces between newlines before here: one more than the newlines
            let line = self.bytes.get(..self.at).unwrap_or_default().split(|b| *b == b'\n').count();
            let word = String::from_utf8_lossy(self.bytes.get(word_start..self.at).unwrap_or_default()).into_owned();
            return Err(FileRefusal::NotFinite { format: FormatId::Ply, at: FileSpot::Line { line }, read: word });
        }
        let at = FileSpot::ElementAt { kind: ElementKind::Vertex, number: vertex, offset: start };
        Err(FileRefusal::NotFinite { format: FormatId::Ply, at, read: v.to_string() })
    }

    /// A colour channel: an integer as it stands, a real number as a share of full.
    fn channel(&mut self, s: Scalar) -> Result<u8, FileRefusal> {
        let v = self.value(s).ok_or(FileRefusal::Truncated { format: FormatId::Ply })?;
        let byte = if s.real() { (v.clamp(0.0, 1.0) * 255.0).round() } else { v.clamp(0.0, 255.0).floor() };
        Ok(count_of(byte, CountRange { min: 0, max: 255 }).and_then(|b| u8::try_from(b).ok()).unwrap_or(0))
    }
}

/// The header: the encoding and the elements, and where the body starts.
struct Header {
    encoding: Encoding,
    elements: Vec<Element>,
    body: usize,
}

fn header(bytes: &[u8]) -> Result<Header, FileRefusal> {
    let not_ply = FileRefusal::NotThisFormat { format: FormatId::Ply };
    let bad =
        FileRefusal::Broken { format: FormatId::Ply, at: FileSpot::Element { kind: ElementKind::Header, number: 1 } };
    let end = bytes.windows(END_HEADER.len()).position(|w| w == END_HEADER).ok_or(not_ply.clone())?;
    let head = std::str::from_utf8(bytes.get(..end).unwrap_or_default()).map_err(|_| not_ply.clone())?;
    let mut lines = head.lines().map(str::trim);
    if lines.next() != Some("ply") {
        return Err(not_ply);
    }
    let mut encoding = None;
    let mut elements: Vec<Element> = Vec::new();
    for line in lines {
        let w: Vec<&str> = line.split_whitespace().collect();
        match w.as_slice() {
            ["format", "ascii", ..] => encoding = Some(Encoding::Text),
            ["format", "binary_little_endian", ..] => encoding = Some(Encoding::Little),
            ["format", "binary_big_endian", ..] => encoding = Some(Encoding::Big),
            ["element", name, n] => {
                let count = n.parse().map_err(|_| bad.clone())?;
                elements.push(Element { name: (*name).to_owned(), count, props: Vec::new() });
            }
            ["property", "list", c, i, name] => {
                let prop =
                    Prop::List { count: Scalar::of(c).ok_or(bad.clone())?, item: Scalar::of(i).ok_or(bad.clone())? };
                elements.last_mut().ok_or(bad.clone())?.props.push(NamedProp { name: (*name).to_owned(), prop });
            }
            ["property", t, name] => {
                let prop = Prop::One(Scalar::of(t).ok_or(bad.clone())?);
                elements.last_mut().ok_or(bad.clone())?.props.push(NamedProp { name: (*name).to_owned(), prop });
            }
            // comments, obj_info
            _ => {}
        }
    }
    let encoding = encoding.ok_or(bad)?;
    // the body starts after the line that ends the header
    let mut at = end + END_HEADER.len();
    while bytes.get(at).is_some_and(|b| *b != b'\n') {
        at += 1;
    }
    Ok(Header { encoding, elements, body: at + 1 })
}

/// What the body gives.
#[derive(Default)]
struct Body {
    mesh: MeshBuild,
    face_colours: Vec<Rgb>,
    vertex_colours: Vec<Option<Rgb>>,
}

/// The tree of a PLY file: one piece, its colour the one most of its triangles have, a colour per triangle where
/// they have more than one.
pub(crate) fn read(bytes: &[u8], budget: &mut Budget) -> Result<MeshTree, FileRefusal> {
    let body = body_of(bytes, budget)?;
    let vertices = body.mesh.verts.len();
    for (k, t) in body.mesh.tris.iter().enumerate() {
        if t.corners.iter().any(|c| crate::numbers::place_of(c.get()) >= vertices) {
            let at = FileSpot::Element { kind: ElementKind::Triangle, number: k + 1 };
            return Err(FileRefusal::IndexOutOfRange { format: FormatId::Ply, at });
        }
    }
    let per = per_triangle(&body);
    let colour = majority(&per);
    let triangle_colours = several_colours(&per, colour);
    let mesh = body.mesh.finish()?;
    MeshTree::new(vec![top_piece(None, MeshPiece { mesh, colour, triangle_colours })], FileUnitSeen::NotStated)
}

/// The body of the file read element by element after its header: the vertices and the faces taken, every other
/// element passed over property by property.
fn body_of(bytes: &[u8], budget: &mut Budget) -> Result<Body, FileRefusal> {
    let Header { encoding, elements, body: start } = header(bytes)?;
    let mut cur = Cursor { bytes, at: start, encoding };
    let mut body = Body::default();
    for element in &elements {
        // every item of an element takes at least one byte of the body: a count past what is left is a file cut
        // short, refused before anything is read by it
        if element.count > cur.left() {
            return Err(FileRefusal::Truncated { format: FormatId::Ply });
        }
        for item in 0..element.count {
            match element.name.as_str() {
                "vertex" => vertex(&mut cur, element, &mut body)?,
                "face" => face(&mut cur, element, &mut body, budget)?,
                _ => {
                    if item == 0 && element.props.is_empty() {
                        break;
                    }
                    for p in &element.props {
                        cur.skip(p.prop)?;
                    }
                }
            }
        }
    }
    Ok(body)
}

/// The colour of each triangle: the faces' colours where every face has one. Colours on some faces only are no
/// colours of the mesh; the vertices' colours then, where every vertex has one: a triangle takes the colour most of
/// its corners have, its first corner's where all three differ. Empty where neither gives one to all.
fn per_triangle(body: &Body) -> Vec<Option<Rgb>> {
    if body.face_colours.len() == body.mesh.tris.len() {
        return body.face_colours.iter().copied().map(Some).collect();
    }
    if body.vertex_colours.is_empty() || !body.vertex_colours.iter().all(Option::is_some) {
        return Vec::new();
    }
    let of =
        |v: qymcad_mesh::VertexIndex| body.vertex_colours.get(crate::numbers::place_of(v.get())).copied().flatten();
    body.mesh
        .tris
        .iter()
        .map(|t| {
            let [a, b, c] = t.corners.map(of);
            if b == c { b } else { a }
        })
        .collect()
}

/// The colour channels an item gives, each where it gives it.
#[derive(Clone, Copy, Default)]
struct Channels {
    r: Option<u8>,
    g: Option<u8>,
    b: Option<u8>,
}

impl Channels {
    /// The channel a property of `name` gives, read from `cur` where it names one as a single scalar.
    fn read(&mut self, name: &str, prop: Prop, cur: &mut Cursor<'_>) -> Result<ChannelProp, FileRefusal> {
        let Prop::One(s) = prop else { return Ok(ChannelProp::Other) };
        let slot = match name {
            "red" | "diffuse_red" => &mut self.r,
            "green" | "diffuse_green" => &mut self.g,
            "blue" | "diffuse_blue" => &mut self.b,
            _ => return Ok(ChannelProp::Other),
        };
        *slot = Some(cur.channel(s)?);
        Ok(ChannelProp::Read)
    }

    /// The colour, where all three channels are given.
    fn colour(self) -> Option<Rgb> {
        Some(Rgb { r: self.r?, g: self.g?, b: self.b? })
    }
}

/// One vertex.
fn vertex(cur: &mut Cursor<'_>, element: &Element, body: &mut Body) -> Result<(), FileRefusal> {
    let mut p = Point3::ORIGIN;
    let mut rgb = Channels::default();
    let number = body.mesh.verts.len() + 1;
    for NamedProp { name, prop } in &element.props {
        match (name.as_str(), prop) {
            ("x", Prop::One(s)) => p.x = cur.coordinate(*s, number)?,
            ("y", Prop::One(s)) => p.y = cur.coordinate(*s, number)?,
            ("z", Prop::One(s)) => p.z = cur.coordinate(*s, number)?,
            _ => {
                if rgb.read(name, *prop, cur)? == ChannelProp::Other {
                    cur.skip(*prop)?;
                }
            }
        }
    }
    body.mesh.verts.push(p);
    body.vertex_colours.push(rgb.colour());
    Ok(())
}

/// One face, fanned from its first corner; its colour, where it carries one, on every triangle of the fan.
fn face(cur: &mut Cursor<'_>, element: &Element, body: &mut Body, budget: &mut Budget) -> Result<(), FileRefusal> {
    let from = body.mesh.tris.len();
    let mut rgb = Channels::default();
    for NamedProp { name, prop } in &element.props {
        match (name.as_str(), prop) {
            ("vertex_indices" | "vertex_index", Prop::List { count, item }) => {
                fan(cur, ListProp { count: *count, item: *item }, &mut body.mesh.tris, budget)?;
            }
            _ => {
                if rgb.read(name, *prop, cur)? == ChannelProp::Other {
                    cur.skip(*prop)?;
                }
            }
        }
    }
    if let Some(colour) = rgb.colour() {
        let made = body.mesh.tris.len() - from;
        body.face_colours.extend(std::iter::repeat_n(colour, made));
    }
    Ok(())
}

/// The types of a list property: of its count and of its items.
#[derive(Clone, Copy)]
struct ListProp {
    count: Scalar,
    item: Scalar,
}

/// A face's list of corners read and fanned from its first corner into `tris`, the budget counted first.
fn fan(cur: &mut Cursor<'_>, list: ListProp, tris: &mut Vec<Triangle>, budget: &mut Budget) -> Result<(), FileRefusal> {
    let n = cur.list_count(list.count)?;
    budget.triangles(n.saturating_sub(2))?;
    let mut corners = Vec::new();
    for _ in 0..n {
        let at = FileSpot::Element { kind: ElementKind::Triangle, number: tris.len() + 1 };
        let raw = cur.value(list.item).ok_or(FileRefusal::Truncated { format: FormatId::Ply })?;
        corners.push(whole_index(raw).ok_or(FileRefusal::IndexOutOfRange { format: FormatId::Ply, at })?);
    }
    if let Some((&first, rest)) = corners.split_first() {
        for pair in rest.windows(2) {
            if let [b, c] = pair {
                tris.push(Triangle::from([first, *b, *c]));
            }
        }
    }
    Ok(())
}

/// Whether a property was a colour channel.
#[derive(Clone, Copy, PartialEq, Eq)]
enum ChannelProp {
    /// A channel, read.
    Read,
    /// Another property, not read.
    Other,
}

/// The binary PLY of the tree: every triangle in the world in one mesh, coordinates as doubles so they read back
/// to the bit, and a colour on every face where any triangle has one (a triangle of no colour in such a file takes
/// the first colour met).
pub(crate) fn write(tree: &MeshTree) -> Result<Vec<u8>, FileRefusal> {
    let pieces = tree.flattened()?;
    let vertices: usize = pieces.iter().map(|p| p.piece.mesh.vertices().len()).sum();
    let faces: usize = pieces.iter().map(|p| p.piece.mesh.triangles().len()).sum();
    let too_many = FileRefusal::TooMany { what: CountWhat::Triangles, limit: u64::from(u32::MAX) };
    index_u32(vertices).ok_or(too_many.clone())?;
    index_u32(faces).ok_or(too_many)?;
    let mut per: Vec<Option<Rgb>> = Vec::with_capacity(faces);
    for p in &pieces {
        let count = p.piece.mesh.triangles().len();
        if p.piece.triangle_colours.len() == count {
            per.extend(p.piece.triangle_colours.iter().map(|c| c.or(p.piece.colour)));
        } else {
            per.extend(std::iter::repeat_n(p.piece.colour, count));
        }
    }
    let fill = per.iter().flatten().next().copied();
    let colour_props =
        if fill.is_some() { "property uchar red\nproperty uchar green\nproperty uchar blue\n" } else { "" };
    let mut out = format!(
        "ply\nformat binary_little_endian 1.0\ncomment QymCAD\nelement vertex {vertices}\nproperty double x\n\
         property double y\nproperty double z\nelement face {faces}\nproperty list uchar uint vertex_indices\n\
         {colour_props}end_header\n"
    )
    .into_bytes();
    for p in &pieces {
        for v in p.piece.mesh.vertices() {
            for c in [v.x, v.y, v.z] {
                out.extend_from_slice(&c.to_le_bytes());
            }
        }
    }
    let mut base = 0u32;
    let mut colours = per.into_iter();
    for p in &pieces {
        for t in p.piece.mesh.triangles() {
            out.push(3);
            for c in t.corners {
                out.extend_from_slice(&(c.get() + base).to_le_bytes());
            }
            let colour = colours.next().flatten().or(fill);
            if let Some(Rgb { r, g, b }) = fill.and(colour) {
                out.extend_from_slice(&[r, g, b]);
            }
        }
        base += index_u32(p.piece.mesh.vertices().len()).unwrap_or(0);
    }
    Ok(out)
}
