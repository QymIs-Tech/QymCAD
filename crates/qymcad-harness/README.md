# qymcad-harness

Layer: dev tests

## Owns
The driver of the program in a check, and the checks that stand on it. `Driver` starts the program on a fresh home of
the checks (`Machine`, `CheckHome`) and drives it only through the program's one door for checks (`qymcad::harness`),
with real frames of the toolkit: the pointer comes, rests, presses and lets go in frames of their own (clicks, double
clicks, drags, chord drags, the wheel), keys go down and up in frames of their own, text is typed, and buttons, rows and
fields are found in the accessibility tree by their words. A point of the model or of a sketch's sheet is aimed at
through the camera the window draws with; a tool is taken by each of its doors (its button, its key, its name in the
search, a press of the view, a button of a panel); the settings window is opened at a page and the language switched
and back. On the driver stand: the person's steps (a tool used with its modes, clicks and values; a new document, open,
save as, import; a selection; the rows of the tree and of the panel of joints), the checks after every step
(`check_all`, and `Watch` over a chain), the measures of what the view shows (volumes, faces, edges, areas of faces,
boxes, the solids a mesh holds, the counts of a sketch) against what a contract states, pictures of the view, the
fixtures every tool contract starts from, the runner of the points of a contract, the chain of real use with the tour
of every registered tool, generated chains of edits with their round trips, and the tier a run checks at.

## Doors
- `Driver::start`, `Driver::quit`, `Driver::quit_keeping_home`, `Machine::of`, `Machine`, `Greeting`, `SCREEN`, `ThisCopy`, `CheckHome::under`, `CheckHome::path`, `CheckHome::file`, `KernelWorkers` - the program started on a fresh home of the checks (the window of the checks, English, a first start, a copy of no release, two workers of the kernel) and ended, the home removed with the driver or kept for a start again on it
- `CheckHome::change_settings`, `SettingsWritten` - the settings of a home changed before the program starts on it, as a person changes them
- `Tier`, `Tier::of_run`, `Tier::covers` - how much a run checks, read once from `QYMCAD_TIER`; a check above the run's tier is passed over
- `Driver::settle`, `Driver::frames_seen`, `Driver::calm_frames`, `Driver::worst_frame`, `Driver::worst_work`, `Driver::system_turns_to` - frames until the program rests (a turn of the view arrived and the sign of a rebuild let down too), frames watched one by one, the longest frame by the wall clock and by the processor, the theme the system says it stands in
- `Driver::click_now`, `Driver::key_now`, `StartSplash`, `WorkersHeld` - a click or a key and nothing more, the program not waited for (a press while work it started still runs); whether the window opens under the splash of the start; the workers of the program kept busy so work in flight is seen
- `Driver::harness`, `Driver::home`, `Driver::view`, `Driver::held_count`, `Driver::field_text`, `Driver::window` - the program's door for checks to read, the home of the check, the 3D view as the window draws it, how many values a slot of the tool in hand holds and the text of one of its fields, where a window titled so stands
- `Driver::move_to`, `Driver::rest_over`, `Driver::click`, `Driver::click_with`, `Driver::click_holding`, `Driver::double_click`, `Button` - the pointer: moved, rested, a click with a button or with keys held, a double click
- `Driver::drag`, `Driver::drag_holding`, `Driver::drag_seen`, `Driver::drag_given_up`, `Driver::chord_drag`, `DragPath`, `Driver::wheel` - drags in even steps a frame each, with keys held, watched, given up by Esc, with a second button, and the wheel
- `Driver::key`, `Driver::key_with`, `Driver::while_held`, `Driver::enter`, `Driver::escape`, `Driver::tab`, `Driver::undo`, `Driver::redo`, `Driver::undo_steps`, `Driver::redo_steps`, `Driver::chord`, `Driver::binding`, `KeyGiven` - keys pressed and let go in frames of their own, a key held over a frame and watched, a chord or a binding of the settings, the steps there are to undo and to redo
- `Driver::type_text`, `Driver::type_now`, `Driver::replace_text`, `Driver::type_and_enter_at_once` - text typed into the widget holding the keyboard, typed with nothing waited for, typed over, or typed with Enter while its check still runs
- `Driver::clip_key`, `ClipKey` - Ctrl+C, Ctrl+X and Ctrl+V as the windowing layer reports them: events of their own, a paste only while the clipboard of the system holds text
- `Wanted`, `words_of`, `Driver::widgets`, `Driver::widget`, `Driver::place_of`, `Driver::press`, `Driver::press_words`, `Driver::menu`, `Driver::bar_button` - widgets found by their words (an icon before them aside) and pressed, a way through the menus, the square button of a bar of the tools
- `Driver::field_after`, `Driver::field_at_geometry`, `Driver::field_in_panels`, `Driver::fill_field`, `Entry` - the field after a caption, anywhere, at the geometry or in the panels only, and text typed into it
- `Driver::slot_reset` - the cross on the bar that lets go of what a slot holds, right after the slot's readout
- `Driver::say`, `Driver::say_message` - the words of a catalogue key in the program's language
- `Driver::aim`, `Driver::click_aim`, `Driver::on_screen`, `Driver::sheet_on_screen`, `Driver::on_curve` - where a point of the model or of the sheet stands in the window, a click there, the nearest place on a curve of the open sketch
- `Driver::take`, `Driver::take_by`, `Driver::take_from_view_menu`, `DoorTaken`, `Driver::run_command`, `Driver::search_for`, `Driver::more_lists`, `MoreList`, `MoreRow`, `Driver::commands_take`, `Driver::tool_in_hand`, `Driver::values_held` (every slot together), `Driver::edges_lit`, `Driver::holds_made_step`, `Driver::put_down`, `Driver::give_up_drag` - a tool taken by its command or by one door (the menu of a row of the tree and of the view among them), a command run by its button, its row of the "More" list of the bar or its name in the search, the tool in hand - the values its slots hold, the edges it lights before Enter - and put down (`DriverError::StillInHand` where every Esc left it up), a drag held given up
- `Driver::grab`, `Driver::grab_with`, `Driver::take_by_panel`, `Driver::dragging`, `Driver::lead_to`, `Driver::let_go_held` - a tool taken by a press of the view or a button of a panel, and a held drag carried and let go
- `Driver::command_buttons`, `CommandButton` - the buttons of the commands on the bar of tools, with their words and places, in the order a person reads the bar
- `Driver::settings_window`, `Driver::settings_page`, `Driver::close_settings_if_open`, `Driver::close_windows_left_open`, `Driver::switch_language`, `Driver::switch_back`, `LanguageSwitch` - the settings window at a page, the windows a check left open closed, the language switched and chosen back
- `ToolUse`, `ToolUse::of`, `ToolUse::drawn`, `Typed`, `Typed::number`, `End`, `Driver::use_tool`, `Driver::type_field`, `Driver::type_number`, `Driver::field_spec`, `Driver::name_field`, `Driver::name_in_panels`, `Driver::type_item`, `Driver::set_mode`, `Driver::set_mode_if_shown`, `Driver::mode_shown`, `Driver::list_showing`, `Driver::listed_choices`, `Driver::popup_opened`, `Driver::choose_in_list`, `ListChoice`, `Driver::open_list`, `Driver::list_item`, `Driver::command_bar_shows`, `Driver::set_switch`, `Driver::set_switch_if_shown`, `Reached`, `Driver::new_set` - a tool used as a person uses it: taken, modes chosen where their group stands (a drop-down list, never left open; the button leading a row of the popup pressed until it shows the choice; a row of buttons; the list showing a choice, the choices the lists on screen offer; whether the bar of the command shows some words) and switches set (what stands on screen at once, a mode or a switch of the popup a pick brings up after the picks, its folded section opened), clicks in the order of its slots, values typed (a number in the unit its field is shown in, the spec of the field read) or named (at the row of a set for a field given per set, a new set opened by "Add a set"), ended; the number of a card named beside its field
- `NewDoc`, `Driver::new_document`, `Driver::save_as`, `Driver::open`, `Driver::import`, `Driver::answer_file`, `Driver::finish_open` - documents through the File menu and the chooser, what is open finished (a sketch, a part or assembly stepped into)
- `Driver::select`, `Driver::clear_selection`, `Driver::select_row`, `Driver::open_row`, `Driver::pick_list_row`, `Driver::open_list_row`, `Driver::row_words`, `Driver::tree_row_of`, `Driver::tree_row_showing`, `Driver::last_node`, `Driver::last_component` - a selection in the view, rows of the tree and of the panel of joints clicked or opened, the words of a row, where the row of a record or of some words stands in the tree, the last node or component made
- `Driver::tool`, `Driver::run_named` - a tool or a command of a workbench by its code
- `check_all`, `Snapshot`, `Snapshot::of`, `StepKind`, `Checked`, `Violation`, `Changed`, `Count`, `UndoScope` - what holds after every step: the audit, one action one undo step, a refusal changing nothing and said, the pick, the picture
- `Watch`, `Watch::start`, `Watch::step`, `Watch::now`, `Watch::steps`, `Watch::faults`, `Watch::into_faults`, `StepFault` - the watch over a chain of steps and every fault with its step
- `outcome_holds`, `measure_like`, `derived_now`, `derived_differ`, `Mismatch`, `Measured`, `Against`, `DerivedSeen` - what the view shows measured (solids and sheets, volumes, faces, edges, boxes, areas, sketch counts) against a contract's outcome or against an earlier measure
- `Driver::picture`, `Driver::picture_by`, `Driver::save_picture`, `Driver::write_picture`, `CHECK_PICTURE`, `blank` - a picture of the 3D view by the raster or a renderer the check brings, written as PNG under the home of the check or into a folder named, and whether it is one colour all over
- `Fixture`, `Fixture::ALL`, `Fixture::code`, `Fixture::of`, `Fixture::of_curve`, `Fixture::missing`, `Fixture::build`, `Fixture::build_in`, `Fixture::build_named`, `Fixture::named`, `Setup`, `Setup::PLAIN`, `Place`, `Parameter`, `PARAMETER`, `PARAMETER_VALUE`, `Driver::root_parts` - the documents the tool contracts start from, built through the driver as a person builds them, in a part of an assembly, a sub-assembly, in a part with the work done at the assembly over it (`Place::AssemblyOverPart`) or after a named value; every build first forgets the choices the tools keep, as on a fresh home; the parts an assembly fixture made
- `run_contract_only`, `Only`, `ContractReport`, `PointReport`, `PointAnswer`, `PointFault`, `AfterSeen`, `Gap`, `LeftOver` - the points of one tool's contract driven through the window from fresh fixtures, each passed, failed with why, passed over or skipped, and what the contract left of the window (the sections of the settings, windows, a tool in hand) otherwise than its own fixture found it
- `user_case`, `CaseReport`, `user_tour`, `TourPart`, `TourReport` - the chain of real use with `check_all` after every step, and the tour of the registry, a share of its tools a part
- `edit_chain`, `edit_step`, `run_chain`, `ChainBudget`, `ChainBudget::of`, `ChainReport`, `ChainReport::holds`, `EditStep`, `Heavy`, `TOOL_PLACES` - generated chains of edits for a tier, run on a new part, checked after every step and by the round trips (undo all and redo all, save and open)
- `DriverError`, `StillRuns` - why the driver could not do what a check asked, with the missing target named
- `Driver::fields_at_geometry` - every field of the view after a caption the box writes more than once (the X of an origin and of a direction)

## Must not
- be depended on by anything: nothing in the program depends on a dev crate
- reach into the program past `qymcad::harness`: no handler is called directly, no field is set
- use an invented kernel, session or tool: a check runs the real crates
- hold a rule of the program: it observes and reports violations
- let a check pass when a door is missing: it is answered as not driven, with the missing door named
