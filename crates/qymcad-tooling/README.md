# qymcad-tooling

Layer: resources (4)

## Owns

The libraries of cutters, of holders and of materials a machining reads, as resources a person brings: a library is
one RON file of records each keyed within it - cutters (`ToolRecord`: a kind with its sizes and what it is made of),
holders (`Holder`: the steps of cones a cutter stands out of) or materials
(`MaterialRecord`: a family, other names it goes by, cutting data by class of cutter, each with the source of its
numbers) - read at the boundary by its parse and checked record by record by the one law of `qymcad-toolpath`. One
shape serves both (`Library<R>`, what differs in `Shelvable`): a library is changed record by record into another one
and written as the text of its file, read back by the reader of any library before it is handed out. A library of the
person's is written over the text it was read from: a record changed in the place of its row, one gone with its line, a
new one after the last row, so the comments typed into the file by hand stay - those inside a record changed or on
its line go with it, one on a line of its own above it stays. A library is written in format 2: its angles in degrees
(`(degrees: 118.0)`, the shortest digits that read back to the same angle); a file of format 1 in radians still
reads. A file of a newer format (its format read before the rest, so a word of a newer build is no fault of the text), a bad id or key, a
key twice, a cutter whose sizes are none or a material whose data do not read is refused in words. The built-in
libraries - "Router, starting set" of 36 cutters and "Materials, starting set" of 22 materials - are the same files
baked in. A library of records of another kind (the templates of operations of `qymcad-cam`) is read and written by
the same reader and writer of RON (`of_ron`, `to_ron`, both on the one reader of `qymcad-home`), its records refused by
their own law.

## Doors

- `Library`, `Library::parse`, `Library::id`, `Library::name`, `Library::records`, `Library::record`, `LibraryEntry`, `LibraryFile`, `Shelvable`, `ToolLibrary`, `HolderLibrary`, `MaterialLibrary` - a library read: of cutters, of holders, of materials
- `Library::new`, `Library::with`, `Library::without`, `Library::named`, `Library::written`, `Library::written_over` - a library begun, changed by one record or renamed, the
  text of its file, and that text written over the text it was read from, its comments kept
- `of_ron`, `to_ron`, `row_ron` - the file of a library read as RON, its fault placed by line and column, its text written, every record on lines of its own, and one record on one line, angles in degrees: what every `Shelvable` reads and writes with
- `built_in_tool_libraries`, `built_in_holder_libraries`, `built_in_material_libraries` - the built-in libraries as the resource engine takes them
- `LibraryProblem` - why a file is no library, a record of it is refused by its own law (`LibraryProblem::Record`), or a library is not written, said
- `shown_tool`, `shown_material`, `shown_or_key` (a record by its name, else its key: a material, a template of operations), `LibraryEntry::shown`, `Library::shown`, `described`, `made_of` - the names a person reads: typed as typed, built-in by the catalogue, a cutter with no name by its kind and sizes, what a cutter is made of

## Must not

- depend on a crate above the resources; the records and their law are `qymcad-toolpath`'s, not this crate's
- write a file: a library is saved through the shelf of `qymcad-home`
