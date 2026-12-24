//! What a document keeps of the files a person brought in: the embedded originals of imports, their bytes with a digest
//! taken once ([`FileBytes`]), and the colours the files gave to parts, faces and mesh triangles. Authored data only:
//! the meshes, the faces of a body as last built, whether a body is a sheet, are derived by the rebuild (and cached in
//! the bundle for opening without a rebuild).

use std::collections::{BTreeMap, HashMap};
use std::sync::Arc;

use serde::{Deserialize, Deserializer, Serialize, Serializer};

use qymcad_math::{Rgb, digest_of_file};

use crate::Id;
use crate::records::{ComponentRec, NameId};

/// THE BYTES OF A FILE AND THEIR DIGEST ([`digest_of_file`]), taken once, when the file is read: the job that reads a
/// file makes this value, and the key of the document and the recipe of the node that reads the file take the digest as
/// it stands. Taken anew by each of them, a STEP of 374 MB was passed over at its landing, at the tick after it and
/// again by the job, two of the three in a frame of the window.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FileBytes {
    bytes: Arc<[u8]>,
    digest: u128,
}

impl FileBytes {
    /// The bytes of a file, their digest taken.
    #[must_use]
    pub fn new(bytes: Arc<[u8]>) -> FileBytes {
        let digest = digest_of_file(&bytes);
        FileBytes { bytes, digest }
    }

    /// The bytes, shared: a reader that remembers what it read knows the same file by their address.
    #[must_use]
    pub fn bytes(&self) -> &Arc<[u8]> {
        &self.bytes
    }

    /// The digest of the bytes.
    #[must_use]
    pub fn digest(&self) -> u128 {
        self.digest
    }

    /// Whether both are the one buffer: the same file, not another of equal content.
    #[must_use]
    pub fn shares(&self, other: &FileBytes) -> bool {
        Arc::ptr_eq(&self.bytes, &other.bytes)
    }
}

/// No bytes: what an entry of a file holds until its bundle puts its bytes in.
impl Default for FileBytes {
    fn default() -> FileBytes {
        FileBytes::new(Arc::default())
    }
}

impl From<Vec<u8>> for FileBytes {
    fn from(bytes: Vec<u8>) -> FileBytes {
        FileBytes::new(Arc::from(bytes))
    }
}

/// As one run of bytes, not as a sequence of numbers. A text form keeps the sequence, which is what its reader takes.
/// The key of a document does not come here: it is fed the digest (`key/sources.rs`).
impl Serialize for FileBytes {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        if serializer.is_human_readable() {
            self.bytes.serialize(serializer)
        } else {
            serializer.serialize_bytes(&self.bytes)
        }
    }
}

impl<'de> Deserialize<'de> for FileBytes {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<FileBytes, D::Error> {
        Vec::<u8>::deserialize(deserializer).map(FileBytes::from)
    }
}

/// The embedded original of an imported file (a drawing, an exact model, a mesh). An import node and a sketch made
/// from a file name it, so the file can be read again and a reopened document does not depend on a path that may be
/// gone.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SourceRec {
    /// The id.
    pub id: Id<SourceRec>,
    /// The original file name, for example `frame.dxf`.
    pub file_name: String,
    /// The extension the bundle stores the bytes under, for example `dxf`. Kept apart from the name: a file brought in
    /// without one still has a format the reader chose.
    pub extension: String,
    /// The bytes of the file as read. Shared, so an undo step, a copy of the document and the file schema hold the
    /// one buffer of an embedded original of tens of megabytes instead of copying it. The file schema writes them to
    /// the bundle beside the document, not into the document text.
    pub bytes: FileBytes,
    /// The files it read beside itself when it came in, in the order read; none for a file that reads alone.
    #[serde(default)]
    pub side: Vec<SideRec>,
}

/// A file an embedded original reads beside itself - a glTF's buffers and pictures, an OBJ's materials - under the
/// name the original gives it, so the original reads again with no folder beside it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SideRec {
    /// The name the original gives it, relative to the original: `scene.bin`, `textures/wood.png`.
    pub name: String,
    /// The bytes, shared as the original's are.
    pub bytes: FileBytes,
}

/// The colours files gave. Keyed by the part, because a colour belongs to the part, not to a mesh or a body made by
/// one node: it stays put across every operation that rebuilds the body. A part with no entry takes the palette's
/// colour; the palette is a resource, never stored here.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Colours {
    /// The colour of a whole part.
    pub parts: BTreeMap<Id<ComponentRec>, Rgb>,
    /// The colours of single faces of a part, by the face's name. A face with no entry takes the part's colour.
    pub faces: BTreeMap<Id<ComponentRec>, Vec<FaceColour>>,
    /// The colours of the triangles of a mesh part whose file colours faces one by one.
    pub triangles: BTreeMap<Id<ComponentRec>, TriangleColours>,
}

/// The colours parts take in turn when neither a file nor a person gave one: steel, brass, green, lilac, olive, light
/// blue, terracotta, grey. Neighbouring parts of an assembly read apart, and every one stays a muted metal shade the
/// edges and the selection read on.
pub const PART_COLOURS: [Rgb; 8] = [
    Rgb { r: 150, g: 170, b: 190 },
    Rgb { r: 200, g: 160, b: 110 },
    Rgb { r: 140, g: 180, b: 150 },
    Rgb { r: 180, g: 150, b: 175 },
    Rgb { r: 170, g: 175, b: 120 },
    Rgb { r: 130, g: 165, b: 195 },
    Rgb { r: 195, g: 145, b: 135 },
    Rgb { r: 160, g: 160, b: 170 },
];

impl Colours {
    /// THE COLOUR OF A PART: the one kept for it (a file's, a person's, or the one of its turn kept when a part before
    /// it was deleted), else the colour of its turn among the parts of `parts`, in the order they were made.
    #[must_use]
    pub fn of_part(&self, part: Id<ComponentRec>, parts: &crate::ComponentTree) -> Rgb {
        self.parts.get(&part).copied().unwrap_or_else(|| turn_colour(part, parts))
    }
}

/// The colour of the turn of `part` among the parts of `parts`, in the order they were made.
fn turn_colour(part: Id<ComponentRec>, parts: &crate::ComponentTree) -> Rgb {
    let turn = parts.store().iter().filter(|c| c.kind == crate::ComponentKind::Part && c.id.raw() < part.raw()).count();
    PART_COLOURS[turn % PART_COLOURS.len()]
}

/// The parts of a document before an edit and the colours of their turns, for the parts with no colour kept: what
/// [`keep_colours_past_a_deletion`] keeps.
pub struct PartTurns {
    /// Every part.
    parts: Vec<Id<ComponentRec>>,
    /// The colour of the turn of each part with no colour kept.
    turns: BTreeMap<Id<ComponentRec>, Rgb>,
}

/// The parts of `view` and the colours of their turns.
#[must_use]
pub fn part_turns(view: crate::DocView<'_>) -> PartTurns {
    let parts = view.components();
    let colours = view.colours();
    let of_parts: Vec<Id<ComponentRec>> =
        parts.store().iter().filter(|c| c.kind == crate::ComponentKind::Part).map(|c| c.id).collect();
    let turns = of_parts
        .iter()
        .filter(|part| !colours.parts.contains_key(part))
        .map(|part| (*part, turn_colour(*part, parts)))
        .collect();
    PartTurns { parts: of_parts, turns }
}

/// A PART DELETED CHANGES NO COLOUR OF ANOTHER: when the edit took a part of `before` away, every part left with no
/// colour kept keeps the colour of its turn before the edit. Nothing is written by an edit that took no part away.
/// Reported behaviour: a body or a part deleted, every body of the document took another colour.
pub fn keep_colours_past_a_deletion(edit: &mut crate::Edit<'_>, before: PartTurns) {
    let kept: BTreeMap<Id<ComponentRec>, Rgb> = {
        let view = edit.view();
        let view = view.as_view();
        let parts = view.components();
        if before.parts.iter().all(|part| parts.get(*part).is_some()) {
            return;
        }
        before.turns.into_iter().filter(|(part, _)| parts.get(*part).is_some()).collect()
    };
    if !kept.is_empty() {
        edit.colours().parts.extend(kept);
    }
}

/// The colour of one face, by its topological name, so it follows the face through rebuilds above it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct FaceColour {
    /// The face.
    pub face: NameId,
    /// Its colour.
    pub colour: Rgb,
}

/// The most colours a triangle palette holds: the place of a colour is one byte, and the view keeps one value free for
/// "the body's own colour". A mesh of more colours is cut to this many by [`TriangleColours::of_triangles`].
pub const MAX_PALETTE: usize = 255;

/// The colours of the triangles of a mesh: the distinct colours, and for every triangle the place of its colour among
/// them. Private, because every place must stand in the palette and the palette must fit [`MAX_PALETTE`]; made only by
/// [`TriangleColours::new`]. A file read back is checked by the document audit ([`TriangleColours::is_sound`]).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct TriangleColours {
    palette: Vec<Rgb>,
    #[serde(serialize_with = "place_bytes")]
    places: Vec<u8>,
}

/// The places of the colours as one run of bytes, by the rule of [`FileBytes`]: a mesh of a million triangles holds a
/// million of them.
fn place_bytes<S: Serializer>(places: &[u8], serializer: S) -> Result<S::Ok, S::Error> {
    if serializer.is_human_readable() { places.serialize(serializer) } else { serializer.serialize_bytes(places) }
}

impl TriangleColours {
    /// The colours of a mesh, when every place stands in `palette` and the palette holds at most [`MAX_PALETTE`].
    #[must_use]
    pub fn new(palette: Vec<Rgb>, places: Vec<u8>) -> Option<TriangleColours> {
        let made = TriangleColours { palette, places };
        made.is_sound().then_some(made)
    }

    /// Whether every place stands in the palette and the palette fits [`MAX_PALETTE`].
    #[must_use]
    pub fn is_sound(&self) -> bool {
        self.palette.len() <= MAX_PALETTE && self.places.iter().all(|p| usize::from(*p) < self.palette.len())
    }

    /// The distinct colours.
    #[must_use]
    pub fn palette(&self) -> &[Rgb] {
        &self.palette
    }

    /// For every triangle, in the order of the mesh, the place of its colour in [`TriangleColours::palette`].
    #[must_use]
    pub fn places(&self) -> &[u8] {
        &self.places
    }

    /// THE COLOURS OF A MESH FROM ONE COLOUR PER TRIANGLE: while the distinct colours fit [`MAX_PALETTE`] they stand in
    /// the order they come; past it - a scan, whose colours run to thousands - [`MAX_PALETTE`] are cut out of them by
    /// median, and every triangle takes the nearest. `None` for a mesh of no triangles.
    #[must_use]
    pub fn of_triangles(colours: &[Rgb]) -> Option<TriangleColours> {
        let mut place: HashMap<Rgb, usize> = HashMap::new();
        let mut distinct: Vec<Counted> = Vec::new();
        for colour in colours {
            let at = *place.entry(*colour).or_insert_with(|| {
                distinct.push(Counted { colour: *colour, triangles: 0 });
                distinct.len() - 1
            });
            if let Some(counted) = distinct.get_mut(at) {
                counted.triangles += 1;
            }
        }
        if distinct.is_empty() {
            return None;
        }
        let palette: Vec<Rgb> = if distinct.len() <= MAX_PALETTE {
            distinct.iter().map(|c| c.colour).collect()
        } else {
            median_cut(distinct)
        };
        let nearest: HashMap<Rgb, u8> = place.keys().map(|colour| (*colour, nearest_in(&palette, *colour))).collect();
        let places = colours.iter().map(|colour| nearest.get(colour).copied().unwrap_or(0)).collect();
        TriangleColours::new(palette, places)
    }

    /// The colour of triangle `triangle`, when the mesh has it.
    #[must_use]
    pub fn of_triangle(&self, triangle: usize) -> Option<Rgb> {
        let place = self.places.get(triangle)?;
        self.palette.get(usize::from(*place)).copied()
    }
}

/// A distinct colour of a mesh and how many of its triangles carry it.
#[derive(Clone, Copy)]
struct Counted {
    colour: Rgb,
    triangles: u64,
}

/// A channel of a colour.
#[derive(Clone, Copy)]
enum Channel {
    Red,
    Green,
    Blue,
}

impl Channel {
    const ALL: [Channel; 3] = [Channel::Red, Channel::Green, Channel::Blue];

    /// The channel of `colour`.
    fn of(self, colour: Rgb) -> u8 {
        match self {
            Channel::Red => colour.r,
            Channel::Green => colour.g,
            Channel::Blue => colour.b,
        }
    }
}

/// The box of colours to cut next: where it stands and the channel its colours spread widest along.
struct Widest {
    at: usize,
    channel: Channel,
    spread: u8,
}

/// [`MAX_PALETTE`] colours cut out of `distinct`: the box whose colours spread widest along a channel is cut at the
/// median of its triangles until there are [`MAX_PALETTE`] boxes, and each box gives the mean of its colours weighed by
/// their triangles. The first [`MAX_PALETTE`] colours met would leave a colour met later with nothing like it.
fn median_cut(distinct: Vec<Counted>) -> Vec<Rgb> {
    let spread = |cut: &[Counted], channel: Channel| {
        let values = || cut.iter().map(|c| channel.of(c.colour));
        values().max().unwrap_or(0) - values().min().unwrap_or(0)
    };
    let mut boxes = vec![distinct];
    while boxes.len() < MAX_PALETTE {
        let widest = boxes
            .iter()
            .enumerate()
            .filter(|(_, cut)| cut.len() > 1)
            .flat_map(|(at, cut)| Channel::ALL.map(|channel| Widest { at, channel, spread: spread(cut, channel) }))
            .max_by_key(|widest| widest.spread);
        let Some(Widest { at, channel, .. }) = widest else { break };
        let mut low = boxes.swap_remove(at);
        low.sort_unstable_by_key(|c| channel.of(c.colour));
        let total: u64 = low.iter().map(|c| c.triangles).sum();
        let mut below = 0;
        let median = low
            .iter()
            .position(|c| {
                below += c.triangles;
                below * 2 >= total
            })
            .map_or(1, |k| k + 1)
            .clamp(1, low.len() - 1);
        let high = low.split_off(median);
        boxes.push(low);
        boxes.push(high);
    }
    boxes.iter().map(|cut| weighed_mean(cut)).collect()
}

/// The mean of the colours of `cut`, each weighed by its triangles, rounded to the nearest step.
fn weighed_mean(cut: &[Counted]) -> Rgb {
    let total: u64 = cut.iter().map(|c| c.triangles).sum::<u64>().max(1);
    let mean = |channel: Channel| {
        let sum: u64 = cut.iter().map(|c| u64::from(channel.of(c.colour)) * c.triangles).sum();
        u8::try_from((sum + total / 2) / total).unwrap_or(u8::MAX)
    };
    Rgb { r: mean(Channel::Red), g: mean(Channel::Green), b: mean(Channel::Blue) }
}

/// The place in `palette` of the colour nearest `colour`, by the sum of the squares of the channels apart.
fn nearest_in(palette: &[Rgb], colour: Rgb) -> u8 {
    let apart = |other: &Rgb| {
        Channel::ALL.iter().map(|ch| u32::from(ch.of(*other).abs_diff(ch.of(colour))).pow(2)).sum::<u32>()
    };
    let at = palette.iter().enumerate().min_by_key(|(_, other)| apart(other)).map_or(0, |(at, _)| at);
    u8::try_from(at).unwrap_or(0)
}
