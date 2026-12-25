# qymcad-post

Layer: 4 resources

## Owns
The writing of G-code and the controllers it writes for. A `Controller` is a dialect of G-code described as data in a
RON file: the number formats of the words, the words of the motions, units, spindle, coolant, dwell and offsets, and
a switch for each way controllers differ - tape marks and the O-word, line numbers, comments, arcs (centre by I J K
from the start or as a place, or R; the planes; the widest arc of one block; arcs spelt out in lines), drilling
cycles (the controller's own - G81, G82 with its pause, G83, G73, a tap G84 or G74 behind its rigid-tapping word where the controller asks one, a reamer G85 or G89 - or by a call in force over the holes with the values of the cycle in it (`MCALL CYCLE83(...)` of a Sinumerik) - or spelt out as `DrillCycle::spelt_out` spells them, a tap never: a controller of no tapping cycle refuses it), the first rapid after a tool change (as the program has it, XY then Z, or Z first where a cutter is changed by hand low over the part), the tool length
word, cutter compensation (the words of left, right and off - `G41`, `G42`, `G40` - and how the register of the
radius is named: a letter and the tool number, or none beside the tool change; or none read, and a program that asks it
of such a controller is refused), modal words, spacing, line end and line length - and the block templates of the start, the known state, the
tool change and the end, with closed placeholders (`{program.name}`, `{tool.number}`, `{tool.diameter}`, `{spindle.rpm}`, ...). A
controller is a resource: the built-in ones (GRBL, LinuxCNC, Fanuc 0i, Mach3, Mach4, Haas NGC, Sinumerik in its ISO
dialect and in its own language) are the same files baked in. The work offsets past the standard ones are numbered
(`G54.1 P1`, `G59 P7` - the number of the first one given) or coded each by a word of its own (`G505`). A `Machine` is
the profile of a machine tool, a resource too: the controller it is driven by, how far its axes travel, its table,
the range of its spindle, its rapids, its fastest feeds and how a tool is changed, each "not known" said as such;
the built-in
ones are the `generic-*` profiles, of which nothing is known, and machines of makers, each number with the page it was
read from. `emit`
writes the program of one operation (the steps of `qymcad-toolpath`) for one controller as the text of one file, or refuses it
whole. A comment reads at the machine: a Cyrillic letter is written in Latin letters where the controller reads ASCII
alone, and a comment on a line of its own longer than the line takes is broken between words. The written form of a number in a word (`NumberFormat`) is the crate's.

## Doors
- `Controller::parse`, `Controller::id`, `Controller::name`, `Controller::extension` - the one reader of a controller
  file, checked whole at the boundary, and what a list shows of it
- `Controller::offset_word`, `Controller::offsets`, `OffsetWord` - the word of a work offset (`G54`, `G505`), for a program and for the view alike; every work offset of the controller with its word, what a setup chooses from
- `Controller::compensates`, `CompensationRead` - whether the controller offsets the path by the radius of the tool (`G41`/`G42`): what a contour may leave to it
- `Controller::number_word` - the word of a program number as the head of a file carries it (`O1001`, `O01001`), for a program and for the setup sheet alike; none where the controller writes no number
- `Controller::file_name` - the name of a file as the controller takes it: as the operation is called, or Latin letters, digits and `_` after the first letters it asks, cut to the longest it reads (`OP01_Kontur_1` on a Sinumerik)
- `Controller::copied`, `Machine::copied`, `CopyAs` - the text of a file under another id and name, everything else in
  it left as it stands, the comments with it
- `Machine::rewritten`, `MachinePut`, `TravelsPut`, `TravelsPut::of`, `PlatePut`, `PlatePut::of`, `RpmPut`, `RpmPut::of`,
  `NosePut`, `NoseShown`, `NoseShown::of`,
  `RatesPut`, `RatesPut::of` - one field of the file of a machine written again as a card of fields puts it, every other
  letter and the comments as they stand, the text read again by the one reader; a field an older file leaves out added
- `Controller::rewritten`, `ControllerPut`, `ControllerShown`, `ControllerShown::of`, `LinesNumbered`, `LineEnd`, `Spacing`,
  `ArcCentre`, `FirstMove`, `CommentStyle` - the everyday fields of a controller as a card shows them, and one of them
  written again in the text of its file, every other letter and the comments as they stand
- `built_in_controllers` - the built-in controllers as the resource engine takes them
- `Machine::parse`, `Machine::id`, `Machine::shown`, `Machine::controller`, `Machine::travels`, `Machine::table`,
  `Machine::spindle`, `Machine::limits` (what cutting rates are held by on it), `Machine::source`, `Machine::rapid`, `Machine::feed_most`, `Machine::tool_change`, `Machine::change_time`, `Machine::spindle_nose`, `Travels`, `TravelBox`, `Table`,
  `PlateSize`, `SpindleRange`, `SpindleRange::ends`, `RpmRange`, `AxisRates`, `ToolChange`, `MachineProblem`, `built_in_machines` -
  the one reader of the profile of a machine, checked whole, what it holds and the name it is shown by
- `Machine::refused`, `MachineCheck`, `MachineRefusal`, `Axis`, `Axis::letter` - THE check of a program against its
  machine before it is written: the path along each axis, the speeds of the spindle, the feeds, the tool numbers
- `emit`, `Job`, `GCode`, `GCode::text`, `GCode::extension` - one operation written for one controller,
  the names said by the caller's words
- `ProgramInfo`, `ProgramUnits` - what names a program and how it is measured; its work offset is
  `qymcad_toolpath::WorkOffset`
- `NumberFormat::new`, `NumberFormat::write`, `NumberFormat::rounded`, `NumberFormat::unit`, `NumberFormat::same_digits`,
  `NumberFormat::spec`, `NumberSpec`, `Places`, `Zeros`, `DecimalPoint`, `LeadingZero`, `Sign`, `Same`, `MAX_DECIMALS` - the
  written form of a number in a word
- `Template::parse`, `Template::mentions`, `Placeholder`, `Placeholder::ALL`, `Placeholder::name`, `TemplateFault` -
  the grammar of a block template and its closed placeholders
- `CycleValue`, `CycleValue::ALL`, `CycleValue::name`, `CycleValue::stands_in` - the values the call of a drilling cycle may name, and in which cycles each stands
- `ControllerProblem`, `PostRefusal`, `NumberRole`, `CoolantName`, `ArcPlane`, `CycleName`, `BlockName` - why a file
  was not read and why a program was not written; each says itself through `Said`

## Must not
- run code from a controller file: what data and templates cannot say is a WebAssembly plugin's
- know a document, a session, a screen or the words of the catalogue: a name is said by the caller's words (`qymcad_phrase::ShownWords`)
- depend on egui, eframe, wgpu, `qymcad-words` or a crate of a higher layer
- write part of a file: a refusal means no text
- hold a fact of one controller in code: every word, format and switch is in the controller's file
