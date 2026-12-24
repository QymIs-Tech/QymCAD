# qymcad

Layer: 10 app

## Owns
The program and its binary: it composes the crates of the workspace and holds no logic of theirs. One value owns the
session, the registry of every workbench (the built-in ones and the plugins'), the tool in hand, the words, the settings,
the home, the look and the lifecycle. Written here is the wiring of the window: the start in order (lifecycle, home,
settings, words, help, colour scheme and icon themes, fonts, kernel and its self-test, graphics chosen before the window
opens, plugins, registry) and the end on every way out; the request type of the window (`Ask`) and the one place every
request is answered; the frame run in the shell's fixed phases, with the keys the settings bind; the adapter that turns
the registry into the shell's panels, cards and windows, built again while the program runs when an add-on is switched on its
page of the settings; and the program's own places and windows - the menu bar, the path bar
with the search of the commands, the bar of tools, the tree (rename in place, drag, search, row menus), the cards of a
body, of a component (its name, the way in or up, what it holds, its place typed and turned, fixed or free, the
references it reads, its removal), of a datum plane, axis and point (how it is placed with its numbers, where it
stands, a new sketch on a plane, the face a plane is offset from picked in the view, its removal), the rebuild's
words under a sketch's card, and of a node, the line of messages with its fault badges, the window of faults, the question before a delete, the question "Unlink?" before a part tied in context is moved by hand, the question before files of a folder are replaced by the files a workbench wrote into it or a file of the person's own is deleted, the
settings window with the page of keys and the ticks of the panels, the edits of the colour schemes and the tools of a
folder icon theme, the help window with the tables it writes (keys, mouse, settings), the parameters window, the
properties of the document, the pictures of the bodies beside the rows of a workbench and of what a workbench lays,
for a document it writes, the parts library, the scale of a file brought in and the plane a drawing lands on, the
report of a problem, the check for a newer version, the start screen and the crash notice. It implements the doors the
lower crates ask the program for: a plugin's document, words and journal (through a mailbox the frame serves), the fonts
of the machine, the person's shelf of resources (the controllers and the libraries of cutters and materials, built in
and their own, read at the start, again after a file of theirs is written or deleted, and when their folder changes
on the disk under the program, watched once a second), the pictures of what a
workbench lays (`qymcad_tool::LaidPictures`: turned into bodies by the one turning the view lays them by, drawn by the
job of the picture of a body), and the system's file chooser - a folder chosen for a row of a workbench told back to
it -, the showing of a folder and the message box. It also holds the one door a check
drives the program through (`harness`): the program started on a given home, run frame by frame with the toolkit's raw
input, and read as the accessibility tree, as the session, as a picture of the 3D view and as a picture of the whole
window.

## Doors
- `run` - the process from start to end: the lifecycle starts first and ends on every way out, the graphics are chosen before the window opens; started with the argument `CHECK_START` (`--check-start`) it makes every owner without a window and ends at once, answering by its exit code and journal
- `main` - the binary that runs the program until its window closes
- `harness::window_icon` - the icon of the window, the picture of the start page
- `StartFailure` - why a start cannot go on (the kernel among the reasons), said by the system's own message
- `harness::HistoryMove` - the way of the history an item of the Edit menu takes, which a check names the item by
- `harness::built_in_add_ons`, `harness::MACHINING` - the add-ons the program ships, which a check switches on before it starts, and the code of the Machining a check names it by
- `harness::Harness::start`, `Harness::start_on_card`, `Harness::start_greeted`, `HarnessStart`, `MachineGraphics`, `ScreenSize`, `ThisCopy`, `AnswerFrom`, `WindowDensity` - the program started for a check on a given home, language, window size, pixels a point and graphics, as a given copy (a release or not, how it is installed, whether a check of updates asks the site or is given its answer); greeted, the start screen stands as a person's start shows it
- `harness::WindowKeeper`, `WindowKeeper::keep`, `WindowKeeper::health` - the window kept through the loss of its card: the shapes taken out of a frame a lost device cannot draw, every texture brought to the renderer of the window opened after it
- `harness::WindowTexture` - the way the picture of the view goes from the card to the toolkit of the window, which a check of the graphics paints by the toolkit's own renderer
- `Harness::window_would_not_open` - a start whose window fails on the graphics it planned, ended as a failed start ends, with its report
- `Harness::frame`, `Harness::settle`, `Harness::busy`, `Busy`, `Harness::sign_shown`, `Harness::wheel_runs_on`, `Harness::ask_close`, `Harness::window_stands`, `WindowStands`, `Harness::quit` - run one frame with the toolkit's raw input, run frames until the program is at rest, whether a job runs, whether the sign of a rebuild is still painted or a turn of the wheel still moves a page, end the program as a closed window ends it
- `Harness::seen`, `Seen`, `SeenNode`, `Seen::labelled` - what the last frame showed, as the accessibility tree reads it, and the first widget with given words
- `Harness::faces_seen` - whether a click on a face takes the face in front or the one behind (the key of seeing through held)
- `Harness::panel_laid`, `Harness::tools_bar_laid`, `Harness::dialog_open`, `Harness::titles`, `Harness::copied`, `Harness::glyphs_missing` - where a panel or the bar of tools stood, whether a dialog is open, every title the window was told, every text put on the clipboard of the system, the characters the interface fonts cannot draw (none to ask before the program runs)
- `Harness::view`, `ViewSeen`, `Harness::view_open_at`, `Harness::laid_over`, `Harness::words_laid_over`, `Harness::marks_laid_over` - the 3D view as the last frame laid it (scene, camera, open sketch, the part no panel covers), whether a click at a point lands on it and not on a box over it, and what the workbenches lay over it
- `Harness::picture`, `Harness::picture_by`, `Harness::window_picture`, `WindowShot` - a picture of the 3D view by the processor's raster or by a renderer the check brings - the tool in hand (its preview, its picks, its handles) and what the workbenches lay over
  the view laid in it as the window lays them - and a picture of the whole window drawn on the processor
- `Harness::section_records` - how many records the section of an add-on holds, as the add-on counts them
- `Harness::read`, `Harness::held`, `Harness::tool_handles` (the handles of the tool in hand laid at the size of the settings), `Harness::palette`, `Harness::bench`, `Harness::recent`, `Harness::os` - a read of the session, of the tool in hand, the workbench worked in, the recent files, the system calls the program made (files chosen, messages shown)
- `Harness::hold_workers`, `WorkersHeld`, `StartSplash`, `HarnessStart::splash` - every worker of the program's pool kept busy until let go, as a machine busy elsewhere; whether the window of a check opens under the splash of the start
- `Harness::told`, `Harness::told_count`, `Harness::told_since`, `Harness::words_since`, `Harness::words_since_in`, `Told`, `Harness::say`, `Harness::is_catalogue_words`, `Harness::row_name` - what the program said on its board (all its history keeps, or since a count of notices said, the ones the history let go counted too; its words alone, or those of one tone), a phrase in the program's language, whether text is words of the catalogue, the name of a record as the tree writes its row
- `Harness::commands`, `CommandSeen`, `Harness::lacks` (why a command may not run now, as its button says it), `Harness::contracts`, `Harness::tools_without_contract`, `Harness::spec`, `Harness::kept_off_fresh`, `Harness::forget_kept`, `Harness::grab_of` - the commands of the registry with their words, every tool's contract and spec, the tools whose bars keep a choice or a switch off a fresh take's, every kept choice and every switch of the path bar forgotten as on a fresh home before a fixture, the tools that carry none, the press of the view that takes a tool no command takes
- `Harness::settings`, `Harness::setting_rows`, `SettingShown`, `Harness::key_reference`, `KeyRowSeen`, `Harness::general_actions`, `Harness::language_names`, `Harness::icon_svg` - the settings in force, the rows of the settings window with their values, the reference of the keys, the general actions, the languages listed, the picture of an icon as the window draws it
- `Harness::help_language`, `Harness::help_article`, `Harness::is_help_words` - the language the help is read in, an article as the help window shows it, whether text is words of an article

## Must not
- hold the logic of a job: every job is the door of the crate it belongs to
- change the document except through `Session::run` and its gesture doors
- hand `&mut Program` across a function boundary: a panel gets a narrow view and pushes a typed request
- hold a second route for a check: the harness door is the only one a check drives the program through
- show a string that is not from the catalogue
- name a workbench crate outside `registry`
