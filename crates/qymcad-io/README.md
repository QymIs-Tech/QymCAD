# qymcad-io

Layer: 4 files

## Owns
The files of the program apart from the exact formats: the project bundle, the one table of formats, and the readers
and writers of the mesh and drawing formats. `Bundle` is the one container of a project (`.qcad`), a library part
(`.qpart`) and a template: the authored document (brought up to the current schema through `qymcad-compat`), the
embedded originals with the side files they read, the sections add-ons keep, the exact shapes of the bodies, a picture,
the manifest of a library part and a cache section stamped with the key it is derived from. A bundle of schema 2 also
hands over the meshes and faces it kept of its bodies (`KeptGeometry`). The save keeps the previous file as a backup
and refuses to write an empty document over one that holds work. `FORMATS` is the one table of every format read or
written (`FormatId`, `Lands`, `Writes`, `Keeps`): STL, OBJ, PLY, glTF, 3MF and AMF meshes read into a checked
`MeshTree` of placed, coloured pieces and written from one; DXF, SVG and the curves of IGES read into `DrawingCurves`
(with a count of what did not come in) and written from curves. A reader finds the files a file names beside itself
(an OBJ material library, glTF buffers) through `SideFiles`, and keeps them so an embedded original reads again from
the document alone. Every reader checks what it reads at the border - numbers finite, indices in range, nesting,
count and size within `ReadLimits` - and refuses with a `FileRefusal`, never a panic. The unit a file is written in
(`FileUnit`) is read where the format says it. A printable page (`Page`: a title, facts, tables and pictures) is
written as one HTML file with its pictures inside, every text escaped, A4 when printed with the heads of its tables
repeated (`write_page`); base64 as a `data:` address carries it is the crate's one, both ways (`data_uri`). Exact
formats (STEP, IGES solids) belong to the kernel session.

## Doors
- `read_bundle`, `write_bundle`, `Writing` - the one reader and the one writer of the container's bytes: an original unchanged copied from the previous file, a shape several bodies share written once, the entries packed on the threads given, the bytes the same on any number of them
- `save_bundle`, `OverwriteGuard`, `Saved` - the one door to the disk: the previous file kept as a backup, an empty
  document refused over a file that holds work
- `open_bundle_with`, `OpenedWith`, `CacheRead` - the document checked and built, its cache handed to the rebuild's
  reader only when the stamp equals the key of the document read
- `read_part_manifest`, `read_thumbnail`, `PartManifest`, `PngBytes` - the manifest of a library part and the picture
  of a bundle, read without the document
- `KeptGeometry`, `KeptBytes::files` - the meshes and faces a bundle of schema 2 kept of its bodies, unread
- `content_weight` - how many records a document file holds beyond the root assembly
- `FORMATS`, `FormatId::format` - the one table of every format, and the row of one format
- `format_of`, `format_of_extension` - the format of a file by its extension, in any case
- `named_for` - the file a file of a format is written under: its extension added where the name typed lacks it
- `choosable`, `Choose` - the formats a chooser offers for opening, saving, importing or exporting
- `read_mesh`, `write_mesh` - bytes <-> `MeshTree`, with what the format keeps of the tree (`Keeps`)
- `MeshTree::numbered_pieces`, `MeshTree::world_places`, `MeshTree::flattened`, `MeshTree::pieces_in_groups` - the
  pieces of a mesh file numbered, placed in the world, or in the frames of their groups
- `read_drawing`, `write_drawing` - bytes <-> `DrawingCurves`, with the `LeftOutCount`s of what did not come in
- `write_page`, `Page`, `PageBlock`, `PageFact`, `PageTable`, `PageCell`, `CellAlign`, `PagePicture` - a page for a person to read and print (the setup sheet of a machining): one UTF-8 HTML file with its pictures inside
- `data_uri::base64_of`, `data_uri::bytes_of_base64` - base64 as a `data:` address carries it: a buffer read out of a glTF, a picture written into a page
- `SideFiles`, `FolderSide`, `EmbeddedSide`, `KeptSide`, `NoSideFiles`, `RelativeName` - where a reader finds the
  files a file names beside itself, and the record of what it read
- `FileUnit`, `FileUnit::length`, `FileUnitSeen`, `FileUnitSeen::length` - the unit of length of a file, whether it said one, and the units a person is offered
- `ReadLimits::STANDARD` - the bounds on size, count, nesting and fan-out every reader keeps
- `FileRefusal`, `FileRefusal::released_read_words`, `FileRefusal::released_write_words` - why a file was not read or
  written, and the words said for a refused mesh read or a refused write of a format

## Must not
- read or write an exact format: STEP and IGES solids go through `KernelSession::{read, write}`
- trust a file: every number finite, every index in range, nesting within `ReadLimits`, and none of it panics
- write words for the person: every refusal is a `FileRefusal` said through `Said`
- depend on egui, eframe, wgpu, `qymcad-words`, `qymcad-occt` or a crate of a higher layer
- write a file of the person in place: a save goes through the atomic write of `qymcad-home`
