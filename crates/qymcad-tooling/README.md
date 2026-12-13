# qymcad-tooling

Layer: resources (4)

## Owns

The libraries of cutters and of materials a machining reads, as resources a person brings: a library is one RON file
of records each keyed within it - cutters (`ToolRecord`: a kind with its sizes and what it is made of) or materials
(`MaterialRecord`: a family, cutting data by class of cutter, the sources of its numbers) - read at the boundary by its
parse and checked record by record by the one law of `qymcad-toolpath`. A file of a newer format, a bad id or key, a
key twice, a cutter whose sizes are none or a material whose data do not read is refused in words. The built-in
libraries - "Router, starting set" of 17 cutters and "Materials, starting set" of 9 materials - are the same files
baked in.

## Doors

- `ToolLibrary::parse`, `ToolLibrary::id`, `ToolLibrary::name`, `ToolLibrary::tools`, `ToolEntry` - a library of cutters
- `MaterialLibrary::parse`, `MaterialLibrary::id`, `MaterialLibrary::name`, `MaterialLibrary::materials`, `MaterialEntry` - a library of materials
- `built_in_tool_libraries`, `built_in_material_libraries` - the built-in libraries as the resource engine takes them
- `LibraryProblem` - why a file is no library, said
- `shown_tool`, `ToolEntry::shown`, `MaterialEntry::shown`, `ToolLibrary::shown`, `MaterialLibrary::shown`, `described`, `made_of` - the names a person reads: typed as typed, built-in by the catalogue, a cutter with no name by its kind and sizes, what a cutter is made of

## Must not

- depend on a crate above the resources; the records and their law are `qymcad-toolpath`'s, not this crate's
- write a file: a library is saved through the shelf of `qymcad-home`
