//! The table of the program's size limits, each with the reason for its value.
//!
//! A limit that a spec, a check or a file reader needs is read from here, so the field, the rebuild and the reader
//! of a document stop at the same number. A new limit is added here, named for what it bounds, with the measurement
//! or the rule that chose its value.

use qymcad_math::Length;

/// The size limits of the program. A namespace of constants: it holds no value of its own.
#[derive(Clone, Copy, Debug)]
pub struct Limits;

impl Limits {
    /// The deepest a formula may nest: parentheses, function calls, signs and powers inside one another, counted
    /// together, so `-(` is two levels. The parser goes down one call per level. Measured (release build): a formula
    /// of 4,375 nested parentheses (8,751 characters) ran a 2 MB thread's stack out, and 17,628 the 8 MB main
    /// thread on Linux. Formulas people write nest a few levels; this leaves room for generated ones, and a formula
    /// at the limit is read on the 2 MB thread of a check in a debug build, a quarter of the 8 MB every thread of the
    /// program has (`qymcad_threads::THREAD_STACK`, the window's thread by the link of the program).
    pub const MAX_FORMULA_DEPTH: usize = 256;

    /// The deepest the reader follows the text of a document file, counted as the text reader counts: every
    /// structure, list, map, variant and element one level. A stored topological query nests a few levels and stands
    /// about ten levels down in a document, so a query at the deepest a document allows still reads back. Past this a
    /// file is refused rather than read down a stack it may run out of: a hand-made file nests as deep as its author
    /// likes.
    pub const MAX_FILE_DEPTH: usize = 128;

    /// The deepest components nest, the root counted as the first level. A person nests assemblies a few levels; a
    /// file of 20 000 assemblies each inside the one before took 189 s to be checked in a debug build and ran the
    /// stack of a reader out. Past this a document is refused as built by no person.
    pub const MAX_COMPONENT_DEPTH: usize = 256;

    /// The longest length a dimension of a sketch takes: 10 m, where the fields of the tool bars end.
    pub const MAX_SKETCH_LENGTH: Length = Length::mm(10_000.0);

    /// The most instances a body or component pattern holds, all directions multiplied together.
    ///
    /// Without a limit a count multiplied in 32 bits wrapped (65,536 x 65,536 gave 0, and the next rebuild divided
    /// by it), and a circular count of 4,000,000,000 reserved 384,000,000,000 bytes before any check. The rebuild
    /// grows with the size and no faster: measured on a grid of separate 5 mm boxes (test build, 4 cores), 1,000
    /// instances rebuilt in 3.1-3.5 s at 0.22 GB, 5,000 in 16 s at 0.95 GB, 10,000 in 33-34 s at 1.8 GB. Real
    /// patterns hold tens to a few hundred copies; at this limit a count past real use costs half a minute and
    /// memory an ordinary machine has.
    pub const MAX_PATTERN_INSTANCES: u32 = 10_000;

    /// The most instances one count field of a pattern takes - along one direction, about one axis, along one path -
    /// in a sketch, a part and an assembly alike, the source counted. A pattern of a part or a sketch holds tens of
    /// copies; a count typed past 150 is a slip of the keys whose rebuild takes half a minute. Reported
    /// behaviour: no pattern had a most count; it should be 100 or 150.
    pub const MAX_PATTERN_ALONG: u32 = 150;

    /// The most starts (separate helices) a thread or an auger has. A multi-start thread has a handful; every start
    /// is a groove whose faces are named before anything is built, and a thread of a billion starts was still being
    /// named after five minutes (measured).
    pub const MAX_HELIX_STARTS: u32 = 64;

    /// The most turns a thread makes. Every turn is a swept groove the kernel builds and names; 400 turns cover a
    /// thread of 0.8 mm pitch over 320 mm, past what a threaded feature of a part holds.
    pub const MAX_THREAD_TURNS: u32 = 400;

    /// The deepest an XML element sits, the root counting as one. A 3MF model nests 6 levels and an AMF 7, measured
    /// on files laid out as the formats describe; a document past this is refused rather than read into a tree
    /// nobody wrote.
    pub const MAX_DEPTH_XML: usize = 1024;

    /// The deepest an SVG element sits below the outermost one, as the SVG library counts it. Its XML parser
    /// recurses once per level: 3,466 nested groups (a 24 KB file) ran a 2 MB stack out, so the text is scanned for
    /// its depth first and refused past this.
    pub const MAX_DEPTH_SVG: usize = 1024;

    /// The deepest a `glTF` node sits in its node tree. A node that holds itself would recurse without end; real
    /// scenes nest a few levels.
    pub const MAX_DEPTH_GLTF_NODES: usize = 64;

    /// The deepest a 3MF object sits through components that place other objects. A component that places itself
    /// would recurse without end.
    pub const MAX_DEPTH_3MF_COMPONENTS: usize = 32;

    /// The deepest an AMF constellation sits through instances of other constellations.
    pub const MAX_DEPTH_AMF_CONSTELLATIONS: usize = 32;

    /// The deepest a DXF block sits through INSERT entities that place other blocks. A block that inserts itself
    /// would recurse without end.
    pub const MAX_DEPTH_DXF_INSERTS: usize = 16;

    /// The deepest an IGES subfigure sits through subfigures that contain other subfigures; a subfigure that
    /// contains itself is cut here.
    pub const MAX_DEPTH_IGES_SUBFIGURES: usize = 32;

    /// The longest chain of IGES transforms of transforms an entity's placement is followed through.
    pub const MAX_DEPTH_IGES_TRANSFORMS: usize = 16;

    /// The most placements (nodes, components, instances, inserts, array positions) one imported file makes. Depth
    /// alone does not bound the fan-out. Reported behaviour: a DXF INSERT of 65,536 x 65,536 copies, a glTF node
    /// tree of two children per level 64 levels deep, and an IGES 412 array of 2^32 positions each passed every depth
    /// limit and froze the window or ran the memory out. The largest real file measured placed 138 bodies, and an
    /// assembly of thousands of parts is real; 1,000,000 is past any of them and still a second of walking for a file
    /// that reaches it.
    pub const MAX_FILE_PIECES: u64 = 1_000_000;

    /// The most triangles one mesh file brings. A scanned room from a phone is one to five million triangles; at 50
    /// million the vertices and triangles take about 1.8 GB, which a desktop of today holds.
    pub const MAX_FILE_TRIANGLES: u64 = 50_000_000;

    /// The most curves one drawing brings. A detailed sheet of a building runs to a few hundred thousand entities; a
    /// sketch of a million curves is past what a person edits.
    pub const MAX_FILE_CURVES: u64 = 1_000_000;

    /// The most bytes one entry of a package unpacks to. An embedded original measured 89 MB; 4 GiB is past every
    /// real one and refuses a deflate bomb (a few kilobytes that unpack to terabytes) before it takes the memory.
    pub const MAX_ENTRY_BYTES: u64 = 4 << 30;
}
