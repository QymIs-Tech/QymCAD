# qymcad-home

Layer: 4 resources

## Owns
Where a person's files live, and the one way every resource kind is read, saved, removed and watched. `Home` is the one
folder of the program with typed sub-folders (`Folder`: config, data, cache, crashes, reports, autosave and the rest),
the settings and machine files inside them, the settings file an earlier version left, and the portable layout where the
parts library lives beside the executable. `ResourceShelf` is the one engine for built-in, personal and portable
resources of every `ResourceKind` (schemes, icon themes, templates, library parts and categories, fonts, settings
profiles, dictionaries, controllers, machines, libraries of cutters and of materials, libraries of templates of
operations): each file that does not read
becomes a `Rejected` with its words, an id met twice is marked with a `Conflict`. The crate also owns the safe file
name, the atomic write (with or without the previous file kept as a backup), the watcher of resource folders, the name
of one run of the program (`RunId`), a moment as whole seconds and its `HH:MM`, day and ISO 8601 forms (`UnixSecs`), and the
one door to the operating system: open a file or a page, show a folder, choose a file, put up a message box. It tells
a file on the disk from the bytes the program would write into it by content and against what it wrote there last, kept in a hidden ledger of the folder (`OnDisk`, `WrittenLedger`), and reads the cheap mark a
frame tells a change by - length and time changed, no byte read (`FileMark`). It owns the one reading of a RON
resource (held to its size, text, then RON, a fault placed by line and column with what is wrong there) and the one
writing of a RON text again in its place: a field of the record, a row of a list field by its key, every comment and
every other letter as it stands.

## Doors
- `Home::of_this_user`, `Home::under`, `Home::portable_beside`, `Home::portable_if_marked` - the program's folder of
  the person, any root a check puts in its place, and the portable layout
- `Home::folder`, `Folder` - the path of a typed folder of the program
- `Home::settings_file`, `Home::machine_file`, `Home::released_settings_file` - the files of the settings, of what the
  machine remembers, and the settings file an earlier version left in the same folder
- `Home::is_portable_for` - whether the folder of a kind is the portable one beside the executable
- `folders_of` - every sub-folder of a nested kind's folder, an empty one too: the places a person can save into
- `ResourceShelf::load`, `ResourceShelf::get`, `ResourceShelf::save`, `ResourceShelf::import`, `ResourceShelf::remove` -
  read the built-ins and the person's folder of a kind, find a resource by id, save one under a free name, bring a
  file from elsewhere in (refused when its id is held), remove one
- `Resource`, `ResourceKind`, `EntryRule`, `Depth`, `Limits` - what a resource crate implements to be shelved, and
  which entries of a kind's folder are resources of it; a file with an extension the rule names as a mistake (a theme
  zipped as `.zip`) is rejected with words naming the extension wanted, not passed over
- `ResourceId`, `ResourceName`, `ResourceBytes`, `Shelved`, `Source`, `Conflict`, `Rejected` - a resource's id, its
  place in its folder, its content, and how it stands on its shelf
- `BuiltIn::all_in` - every resource of a kind in a folder embedded into the program at build time
- `safe_file_stem`, `safe_file_stem_or`, `EmptyStem`, `FileStem` - a typed title turned into a file name that cannot leave its folder, `FileStem::with_extension` the name of its file; an empty one named `untitled`, or `part` for a part of the library
- `write_atomically`, `write_folder_atomically` - the one write of a person's file or folder: whole new or the old one
- `write_keeping_previous`, `Kept` - the same write, the file it replaces kept as a backup
- `made_folder` - a folder of the person's made where it is missing, so the system can show it
- `OnDisk::of`, `OnDisk`, `FileMark::of`, `FileMark::key_bytes`, `FileMark`, `WrittenLedger::read`, `WrittenLedger::noted`, `WrittenLedger::write`, `WrittenLedger::path_in`, `WrittenLedger` - how a file stands against the bytes it should hold and the ledger of its folder (the same, the program's own stale bytes, another's, missing), read whole off the window's thread; the ledger of the files the program wrote into a folder, a hidden file of digests; the mark a frame reads to tell it changed since, and its bytes for the key of a value made from the file
- `Watcher::start`, `Watcher::start_waking`, `Wake`, `Watcher::drain`, `Watcher::stop`, `Survey`, `ResourceEvent` - the one watcher of resource
  folders on a service thread; a change is decided by content, not by a clock
- `Os`, `OsTarget`, `FileAsk`, `FileFilter`, `Chosen` - open, reveal, browse, choose a file, a message box; the
  program implements it
- `Recording` - the system stood in for by a run driven from outside: nothing is started or put up, every ask recorded
- `Platform::current`, `command_for`, `start_on_system` - the system the build runs on, and the command that opens a
  target on it
- `RunId::of_this_process`, `APP_ID` - the name of one run, and the reverse-DNS name of the program
- `UnixSecs::now`, `UnixSecs::local_hh_mm`, `UnixSecs::local_date`, `UnixSecs::iso8601` - a moment, and its forms for the status line, a printed page and files
- `ron_file`, `ron_text`, `ron_format`, `RonFault`, `RonPlaced`, `RonWrong`, `RonWrong::said` - the bytes or the text of
  a resource read as RON of its shape, its `format` read before the rest; why not, placed
- `with_values` (a field inside a record named by its path, `program.spacing`), `with_field_added`, `with_rows`, `Put`, `RowPut`, `RowIs`, `quoted`, `ron_line`, `ron_comments`,
  `with_numbers_turned`, `NumberTurn` - a RON text written again in its place: values of fields, a field an older file
  leaves out, rows of a list put by their key; a value on one line; where its comments stand; every number of one
  field put into another unit under another name
- `Refusal` - what every failure of this crate and of the resource crates above it says (`read_failed`,
  `write_failed`, `remove_failed`, `at`, `failed_at`)

## Must not
- depend on egui, eframe, wgpu or `qymcad-words`
- depend on a crate of a higher layer or on a sibling resource crate except the order home -> settings -> the rest
- write outside the folder it was given: a check uses `Home::under`, never the person's real folder
- write a file in place: every write of a person's file is `write_atomically` or `write_keeping_previous`
- start a thread of its own: the watcher runs on a service thread of `qymcad-threads`
- know a document or a screen: what it cannot do it says as a `qymcad-phrase` phrase
