# qymcad-library

Layer: 4 resources

## Owns
The parts library and the document templates, kept as resources of the one resource engine of `qymcad-home`. The crate
reads the built-in library (embedded from `library/parts` beside the crate) and the person's own library (or the
portable one beside the program) into two shelves: standard parts (`.qpart` bundles, `LibraryPart`) and category
folders with their optional `category.ron` (`Category`). From the shelves it builds the category tree of each tier
(built-in, then the person's) with the parts of each category in order, and lists the files that did not read. It
saves a part bundle into a category of the person's library under a title made safe for a file name, and saves a
document as a template on the templates shelf. It checks that a part or a template is a bundle at all (the archive
signature) and names it by its file; it never opens one: the bytes go to the session and the file crate. A built-in
category is titled by a catalogue key, a person's category by the title they typed.

## Doors
- `Library::load` - read the built-in and the person's shelves of parts and categories, once, in the caller's job
- `Library::trees`, `LibraryTree`, `Tier`, `Tier::title`, `CategoryNode`, `PartEntry` - the category tree of each tier with its parts, as the parts library window lists them
- `Library::save_part`, `PartPlace` - save a part bundle into a category of the person's library under the title typed
- `Library::my_categories` - the categories of the person's tier, every folder of it an empty one too, sorted, for choosing where to save a part
- `Library::rejected` - every file of either shelf that did not read, with its refusal
- `CategoryPath`, `CategoryPath::top`, `CategoryPath::parse`, `CategoryPath::child`, `CategoryPath::parent`, `CategoryPath::folder`, `CategoryPath::parts` - the place of a category in the tree, as folder names from the top
- `Category`, `Category::of_folder` - a category folder and what its `category.ron` says: title, order, icon
- `LibraryPart`, `LibraryPart::category`, `LibraryPart::title`, `LibraryPart::bytes` - a standard part on the shelf: where it lies, its shown name, its bundle
- `built_in_parts`, `built_in_categories` - the built-in parts and category descriptions embedded in the binary, as the resource engine takes them
- `Template`, `Template::title`, `Template::bytes` - a document a new one starts from, on the templates shelf
- `save_template` - save a document as a template under a title made safe

## Must not
- depend on egui, eframe, wgpu or `qymcad-words`
- read or write a file by its own means: the shelf of `qymcad-home` is the one engine
- open a part or a template as a document: it holds the bytes, the session opens them
- title a built-in category with a literal: the title is a catalogue key
- depend on a resource crate other than `qymcad-home`
