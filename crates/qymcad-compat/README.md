# qymcad-compat

Layer: 4 files

## Owns
The schema of the document file and the steps that bring a file of an earlier schema to it. A document file carries
the number of its schema: `SCHEMA` is the one this build writes, `EARLIEST` the oldest a step starts from (schema 2,
the files of the released program). `upgrade` takes the text of the document and the schema the bundle names. A file of
the current schema is read as it is; an older one runs every step from its number up and comes out as the document of
the current schema with an `UpgradeNote`. A newer schema, an unknown older one, bytes that are no text, a text its
schema does not read, or an old document whose records do not hang together is refused as an `UpgradeRefusal`, and
nothing of the file is taken. The one step today, schema 2 -> 3, reads the old shapes as types of its own. It carries
over the sketches (points, curves, constraints and dimensions, figures, patterns, texts, projections, offsets,
contours), the free contours, the datum planes, points and axes, every kind of timeline node with the bodies it makes,
the assembly (components, connectors, joints, mates), the references to faces, edges and vertices translated into the
names of this build, and the parameters, value names, colours, embedded originals, properties and settings. Items
numbered twice across sketches are set apart by fresh ids, and a datum plane made after its sketch is moved up before
it. What finds no place in the current schema is counted by kind (`LeftWhat`, `LeftOut`) in the note, which says
itself to the person once on opening, so nothing is dropped in silence. Derived data the old file kept beside its
document is not carried into the document; the meshes and faces it kept of its bodies are read under the names of this
build (`kept_body`, `stored_mesh`), with the yellow warnings it kept beside its nodes, so the file shows its bodies the
moment it opens while the rebuild runs.

## Doors
- `upgrade`, `Upgraded` - the one door: the text of a document and the schema the bundle names in; the document of the current schema, the note of what the steps did and the names its kept bodies are read by out
- `SCHEMA`, `EARLIEST` - the schema this build writes and the earliest one a step starts from
- `UpgradeRefusal` - why a document file was not brought to the current schema (newer, older, not text, unreadable, broken, a mesh that is no mesh, refused by the document reader), with its words and tone through `Said`
- `UpgradeNote`, `LeftOut`, `LeftWhat`, `LeftWhat::key`, `LeftWhat::ALL` - what bringing a file up did: from which schema to which, and each kind of saved data left out with its count; told to the person once through `Said`, a plain word when nothing was left out and a warning listing each kind when something was
- `kept_body`, `KeptFiles`, `KeptBody`, `KeptFace` - the mesh and faces an old bundle kept for one body (`meshes/<id>.ron`, `faces/<id>.ron`), under the body and face names of this build; `None` for a body whose node the step did not keep
- `stored_mesh` - the mesh an old bundle stored for a body, as the tessellation the released program showed
- `KeptNames`, `KeptNames::body`, `KeptNames::ids` - the body of this build each old body id became, and the old ids that became one
- `KeptNames::released` - every face and edge descriptor the released program wrote beside a body's shape, with the name of this build it translates to, for the kernel to load the kept shapes by
- `KeptNames::held`, `KeptNames::table` - every face and edge name of the old table with its recipe, for the table of names the file opens with, and that table as a part of the old schema reads its faces by
- `KeptNames::refused` - the nodes the released program refused in its last rebuild, by the node of schema 3
- `KeptNames::warnings`, `KeptWarning` - the warnings the released program kept beside its nodes and showed in yellow on opening (edges of a blend dropped, a reference found by its place, an imported body kept as it came, a blend a hair short of its size)

## Must not
- carry derived data of an old file into the document: the rebuild makes it again from the converted document
- guess at a file of a newer schema
- share types between steps: each step keeps the old shapes as its own types
- depend on egui, eframe, wgpu, `qymcad-words` or a crate of a higher layer than files
