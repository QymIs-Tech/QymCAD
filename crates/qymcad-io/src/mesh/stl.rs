//! STL, text and binary.
//!
//! A text file brings a piece per `solid`, named by the rest of its line; a binary file one piece in the colours it
//! carries. Binary is told by its length (84 bytes, then 50 a triangle), never by its first word: a binary header
//! may begin with "solid", as several writers put the part's name there. Corners are welded where they are the same
//! point to the bit (-0 is 0). The writer writes binary, every triangle of the tree in the world, one piece: STL
//! keeps no names, no tree and (in the writer) no colours.

use std::collections::HashMap;

use qymcad_math::{Point3, Rgb, single};
use qymcad_mesh::Triangle;

use crate::format::FormatId;
use crate::limits::Budget;
use crate::mesh::{MeshBuild, le_u32};
use crate::numbers::index_u32;
use crate::refusal::{CountWhat, ElementKind, FileRefusal, FileSpot};
use crate::tree::{MeshPiece, MeshTree, majority, several_colours, top_piece};
use crate::unit::FileUnitSeen;

/// The bytes of the header of a binary file before its triangle count.
const HEADER: usize = 80;

/// The bytes of one triangle of a binary file: normal, three corners, attribute word.
const FACET: usize = 50;

/// The bytes before the first triangle.
const BODY: usize = HEADER + 4;

/// Bit 15 of the attribute word: in the rule where the header names no object colour, a triangle with it set has a
/// colour of its own, blue in the low bits.
const COLOUR_BIT: u16 = 0x8000;

/// The marker after which a binary header gives the colour of the whole object, red first; a triangle with bit 15
/// CLEAR then has a colour of its own, red in the low bits.
const OBJECT_COLOUR: &[u8] = b"COLOR=";

/// The tree of an STL file.
pub(crate) fn read(bytes: &[u8], budget: &mut Budget) -> Result<MeshTree, FileRefusal> {
    let counted = le_u32(bytes, HEADER)
        .and_then(|n| usize::try_from(n).ok())
        .and_then(|n| n.checked_mul(FACET))
        .and_then(|n| n.checked_add(BODY));
    let text = counted != Some(bytes.len()) && bytes.trim_ascii_start().starts_with(b"solid");
    let mut pieces = if text { ascii(bytes, budget)? } else { binary(bytes, budget)? };
    pieces.retain(|p| !p.piece.mesh.is_empty());
    // A lone solid is named after its file: the name on its line is most often the writer's stamp, and the file's
    // own name says more. A name is kept where it tells solids apart.
    if let [lone] = pieces.as_mut_slice() {
        lone.name = None;
    }
    let nodes = pieces.into_iter().map(|p| top_piece(p.name, p.piece)).collect();
    MeshTree::new(nodes, FileUnitSeen::NotStated)
}

/// A piece read, with its name.
struct Named {
    name: Option<String>,
    piece: MeshPiece,
}

/// A corner as the bits of its three numbers: the key the weld meets corners by.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
struct CornerBits {
    x: u32,
    y: u32,
    z: u32,
}

/// Triangles welded where their corners meet.
#[derive(Default)]
struct Weld {
    at: HashMap<CornerBits, u32>,
    mesh: MeshBuild,
}

/// A corner as the file stores it.
#[derive(Clone, Copy)]
struct Corner {
    x: f32,
    y: f32,
    z: f32,
}

impl Weld {
    fn corner(&mut self, p: Corner) -> Result<u32, FileRefusal> {
        // `+ 0.0` turns -0 into 0, so the two meet
        let key = CornerBits { x: (p.x + 0.0).to_bits(), y: (p.y + 0.0).to_bits(), z: (p.z + 0.0).to_bits() };
        if let Some(&index) = self.at.get(&key) {
            return Ok(index);
        }
        let index = self.mesh.base()?;
        self.mesh.verts.push(Point3 { x: f64::from(p.x), y: f64::from(p.y), z: f64::from(p.z) });
        self.at.insert(key, index);
        Ok(index)
    }

    fn triangle(&mut self, corners: [Corner; 3]) -> Result<(), FileRefusal> {
        let [a, b, c] = corners;
        let t = [self.corner(a)?, self.corner(b)?, self.corner(c)?];
        self.mesh.tris.push(Triangle::from(t));
        Ok(())
    }
}

/// A text file: a piece per `solid`. A facet is its corners - the normal the file writes is taken again from them
/// - and a loop of more than three corners is fanned from its first.
fn ascii(bytes: &[u8], budget: &mut Budget) -> Result<Vec<Named>, FileRefusal> {
    let text = String::from_utf8_lossy(bytes);
    let mut out = Vec::new();
    let mut solid: Option<Open> = None;
    let mut corners: Vec<Corner> = Vec::new();
    for (no, line) in text.lines().map(str::trim).enumerate() {
        let at = FileSpot::Line { line: no + 1 };
        let mut words = line.split_whitespace();
        match words.next() {
            Some("solid") => {
                if let Some(done) = solid.take() {
                    out.push(done.finish()?);
                }
                solid = Some(Open {
                    name: line.get("solid".len()..).unwrap_or("").trim().to_owned(),
                    weld: Weld::default(),
                });
            }
            Some("endsolid") => {
                if let Some(done) = solid.take() {
                    out.push(done.finish()?);
                }
            }
            Some("vertex") => {
                // the three numbers are read before any is judged, as the released reader did: a corner with a word
                // that is no number is a broken facet even where an earlier one is `nan`
                let mut read = Vec::with_capacity(3);
                for _ in 0..3 {
                    let word = words.next().ok_or(FileRefusal::Broken { format: FormatId::Stl, at: at.clone() })?;
                    let value: f32 =
                        word.parse().map_err(|_| FileRefusal::Broken { format: FormatId::Stl, at: at.clone() })?;
                    read.push(ReadNumber { word, value });
                }
                // `NaN` and `inf` parse as f32, and "1e39" overflows into an infinity
                if let Some(bad) = read.iter().find(|n| !n.value.is_finite()) {
                    return Err(FileRefusal::NotFinite { format: FormatId::Stl, at, read: bad.word.to_owned() });
                }
                if let [x, y, z] = read.as_slice() {
                    corners.push(Corner { x: x.value, y: y.value, z: z.value });
                }
            }
            Some("endloop") => {
                if corners.len() < 3 {
                    return Err(FileRefusal::Broken { format: FormatId::Stl, at });
                }
                budget.triangles(corners.len() - 2)?;
                let weld = &mut solid.get_or_insert_with(|| Open { name: String::new(), weld: Weld::default() }).weld;
                for k in 1..corners.len() - 1 {
                    if let (Some(first), Some(b), Some(c)) = (corners.first(), corners.get(k), corners.get(k + 1)) {
                        weld.triangle([*first, *b, *c])?;
                    }
                }
                corners.clear();
            }
            _ => {}
        }
    }
    // a file that ends without its last `endsolid` keeps what it holds
    if let Some(done) = solid.take() {
        out.push(done.finish()?);
    }
    Ok(out)
}

/// A number of a text file: its word and its value.
struct ReadNumber<'t> {
    word: &'t str,
    value: f32,
}

/// A solid of a text file being read.
struct Open {
    name: String,
    weld: Weld,
}

impl Open {
    fn finish(self) -> Result<Named, FileRefusal> {
        let mesh = self.weld.mesh.finish()?;
        Ok(Named {
            name: crate::tree::authored(&self.name),
            piece: MeshPiece { mesh, colour: None, triangle_colours: Vec::new() },
        })
    }
}

/// Five bits of a channel spread over the byte (31 is 255).
fn five(v: u16) -> u8 {
    let v = v & 31;
    u8::try_from((v << 3) | (v >> 2)).unwrap_or(u8::MAX)
}

/// A binary file: one piece, with the colours it carries. One rule writes the object's colour after `COLOR=` in the
/// header and gives a triangle a colour of its own with bit 15 of its attribute word clear, red in the low bits;
/// the other gives a triangle a colour with bit 15 set, blue in the low bits. The header says which.
fn binary(b: &[u8], budget: &mut Budget) -> Result<Vec<Named>, FileRefusal> {
    let truncated = FileRefusal::Truncated { format: FormatId::Stl };
    let count = le_u32(b, HEADER).ok_or(truncated.clone())?;
    let n = usize::try_from(count).map_err(|_| truncated.clone())?;
    if n.checked_mul(FACET).and_then(|x| x.checked_add(BODY)).is_none_or(|end| end > b.len()) {
        return Err(truncated);
    }
    budget.triangles(n)?;
    let head = b.get(..HEADER).unwrap_or_default();
    let marker = head.windows(OBJECT_COLOUR.len()).position(|w| w == OBJECT_COLOUR);
    let object = marker.and_then(|k| head.get(k + OBJECT_COLOUR.len()..k + OBJECT_COLOUR.len() + 3)).map(|c| {
        let [r, g, bl] = [c.first(), c.get(1), c.get(2)].map(|v| v.copied().unwrap_or(0));
        Rgb { r, g, b: bl }
    });
    let mut weld = Weld::default();
    let mut per: Vec<Option<Rgb>> = Vec::new();
    for k in 0..n {
        let start = BODY + FACET * k;
        let facet = b.get(start..start + FACET).ok_or(FileRefusal::Truncated { format: FormatId::Stl })?;
        let number = |j: usize| -> Result<f32, FileRefusal> {
            let at = 12 + 4 * j;
            let value = facet
                .get(at..at + 4)
                .and_then(|s| <[u8; 4]>::try_from(s).ok())
                .map(f32::from_le_bytes)
                .ok_or(FileRefusal::Truncated { format: FormatId::Stl })?;
            if !value.is_finite() {
                // nothing in the file numbers its triangles: they are counted from 1, as a person counts them
                let at = FileSpot::ElementAt { kind: ElementKind::Triangle, number: k + 1, offset: start + at };
                return Err(FileRefusal::NotFinite { format: FormatId::Stl, at, read: value.to_string() });
            }
            Ok(value)
        };
        let corner = |i: usize| -> Result<Corner, FileRefusal> {
            Ok(Corner { x: number(3 * i)?, y: number(3 * i + 1)?, z: number(3 * i + 2)? })
        };
        weld.triangle([corner(0)?, corner(1)?, corner(2)?])?;
        let word = u16::from_le_bytes([facet.get(48).copied().unwrap_or(0), facet.get(49).copied().unwrap_or(0)]);
        let low = five(word);
        let mid = five(word >> 5);
        let high = five(word >> 10);
        per.push(if marker.is_some() {
            (word & COLOUR_BIT == 0).then_some(Rgb { r: low, g: mid, b: high })
        } else {
            (word & COLOUR_BIT != 0).then_some(Rgb { r: high, g: mid, b: low })
        });
    }
    let colour = object.or_else(|| majority(&per));
    let triangle_colours = several_colours(&per, colour);
    let mesh = weld.mesh.finish()?;
    Ok(vec![Named { name: None, piece: MeshPiece { mesh, colour, triangle_colours } }])
}

/// The binary STL of every triangle of the tree, in the world.
pub(crate) fn write(tree: &MeshTree) -> Result<Vec<u8>, FileRefusal> {
    let pieces = tree.flattened()?;
    let total: usize = pieces.iter().map(|p| p.piece.mesh.triangles().len()).sum();
    let count =
        index_u32(total).ok_or(FileRefusal::TooMany { what: CountWhat::Triangles, limit: u64::from(u32::MAX) })?;
    let mut out: Vec<u8> = Vec::with_capacity(BODY + total * FACET);
    out.extend_from_slice(&[0u8; HEADER]);
    out.extend_from_slice(&count.to_le_bytes());
    for piece in &pieces {
        for t in piece.piece.mesh.placed_triangles() {
            let normal = released_normal(t);
            let mut write = |v: f64| -> Result<(), FileRefusal> {
                let narrow = single(v);
                if !narrow.is_finite() {
                    return Err(FileRefusal::NotFinite {
                        format: FormatId::Stl,
                        at: FileSpot::Whole,
                        read: narrow.to_string(),
                    });
                }
                out.extend_from_slice(&narrow.to_le_bytes());
                Ok(())
            };
            for v in [normal.x, normal.y, normal.z] {
                write(v)?;
            }
            for p in t.corners {
                for v in [p.x, p.y, p.z] {
                    write(v)?;
                }
            }
            out.extend_from_slice(&[0u8; 2]);
        }
    }
    Ok(out)
}

/// The normal of a facet as the released program wrote it: (b - a) x (c - a), each part divided by its length where that
/// is above 1e-12, else left as it is. Normalised another way (`Facet::normal`, a multiplication by the inverse length)
/// the normal of a side of a band R12.345 of eight sides came out 1.2e-8 where the released file holds 0.
fn released_normal(facet: qymcad_mesh::Triangle3) -> qymcad_math::Vec3 {
    let [first, second, third] = facet.corners;
    let along = second - first;
    let across = third - first;
    let normal = qymcad_math::Vec3 {
        x: along.y * across.z - along.z * across.y,
        y: along.z * across.x - along.x * across.z,
        z: along.x * across.y - along.y * across.x,
    };
    let length = (normal.x * normal.x + normal.y * normal.y + normal.z * normal.z).sqrt();
    if length > 1e-12 {
        qymcad_math::Vec3 { x: normal.x / length, y: normal.y / length, z: normal.z / length }
    } else {
        normal
    }
}
