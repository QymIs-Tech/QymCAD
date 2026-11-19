# qymcad-fonts

Layer: 4 resources

## Owns
The fonts a person can write with, and the face of the view labels. The crate lists the folders fonts lie in on each
system (Windows, macOS, Linux, the host fonts as the Flatpak and Snap sandboxes show them, and the person's own font
folder of the program); walks them into a shelf of faces, one row per face, namesakes told apart by their file;
reads the faces of one font file the person chose; picks the face a text tool falls back to when none was chosen (a
plain face of a common sans family, else the bundled face); keeps the bytes of the faces in use in a cache bounded in
bytes; tells whether a face can write every character of a text; refuses a font file past `LARGEST_FONT_FILE` or one
that holds no face; carries the bundled face of the view cube, axis and dimension labels (`LABEL_FONT`); and bakes a
line of text into a picture of coverage for a caption stretched over a face of the view cube. Face names are read
through the text door of `qymcad-curve2`. The walk is blocking and runs as a job of the caller.

## Doors
- `font_folders`, `FontPlaces`, `FontPlaces::of_this_machine` - every folder fonts may lie in on this machine, the program's own folder first
- `FontShelf::scan`, `FontShelf`, `FontShelf::faces` - every face under those folders, sorted by family and style
- `FontShelf::read_file` - the faces of one font file the person chose
- `FontShelf::from_faces` - a shelf of faces found elsewhere, sorted, namesakes noted
- `FontShelf::fallback` - the face a text tool writes with when the person chose none
- `FontFace`, `FontSource` - a face a person can write with, and where its bytes come from (a file, or the bundled face)
- `FontCache`, `FontCache::new`, `FontCache::bytes`, `CacheLimit` - the bytes of the faces in use, read once and evicted past the bound
- `FontCache::coverage`, `Coverage` - whether a face can write every character of a text
- `FontCache::holds`, `FontCache::held_bytes` - what the cache holds now
- `FontRefusal`, `LARGEST_FONT_FILE` - why a font file was not taken, and the largest file read
- `LABEL_FONT` - the bundled face of the view labels
- `bake_line`, `BakedLine` - a line of text in a face at a height in pixels, baked into coverage

## Must not
- depend on egui, eframe, wgpu or `qymcad-words`
- hold a search: a search box over faces asks the words crate's rule about each face's name
- read a font file past `LARGEST_FONT_FILE`
- keep every face in memory: the cache evicts past its limit
- depend on a resource crate other than `qymcad-home`
