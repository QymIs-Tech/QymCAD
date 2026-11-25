# qymcad-tool

Layer: 7 tools

## Owns
The contract every tool of every workbench and every plugin tool is written against, and the machinery that runs it.
A tool is data (`ToolSpec`: its slots, fields, modes, switches, presses, handles, box layout and what it makes) plus
pure hooks (`Tool`, `FrameHooks`) over a read view (`ToolRead`); `ToolState` is what the tool in hand holds. `ToolHost`
is the one stage machine that holds the tool in hand: it takes a tool with the selection made before, routes picks,
typed values, handle drags and keys to it, asks previews and Apply as jobs, steps back on Esc, puts it down, and answers
the effects the frame performs. `Commands` is the one catalogue of commands every bar, menu, search, key and help link
runs through, and arranges the bar a person set up. The registry collects what every workbench contributes through the
`Registrar` (commands, tools, cards, panels, path-bar switches, help and settings sections, plugin words and icons,
presses of the view, tool contracts, add-on section operations), picks the workbench worked in, finds the tool that
reopens a record, and asks the workbenches for their cards, panels, view menu, looks, layouts, bars and status words.
Shared tool parts live here too: the move gizmo, handle specs, the box layout of fields, the expansion menu of edges
and faces, the section tool of the view (one tool for Part and Assembly), the turn of a plane, the reach of a pick, the
check whether a sketch step held, and the add-on section door. What every workbench repeats is written once in `usual`
(start from the selection, fill slots, step back, reopen from stored values, inputs, field specs, where a refusal
lands) and `kit` (ids, heads, choices, the contract fixtures and the block they are built on). The contract a tool
passes, with its check points made from the spec and the values and bad texts a field must take or refuse, is data
here for the harness to drive. No egui and no words: the frame is drawn by the interface crates.

## Doors
- `ToolHost::new`, `ToolHost::take`, `ToolHost::step`, `ToolHost::put_down`, `ToolHost::replace_tools`, `ToolHost::let_go_gone`, `ToolHost::landed` - the one place a tool is held: take it, feed it one event, put it down, swap the tools of a new registry, put it down when the record it edits or the pick a click on a body took it on went (else let go of its picks with words when one of them went), work it out again when jobs of the session landed; each answers `HostEffect`s
- `TakeRequest`, `TakeRequest::fresh`, `TakeAnswer`, `Origin`, `StartKind`, `GrabStart`, `ToolEvent`, `HostEffect`, `PutDownWhy` - what a take asks and answers, the events the frame feeds, the effects it performs
- `ToolHost::held`, `ToolHost::standing`, `ToolHost::drafted`, `ToolHost::held_tool`, `ToolHost::held_origin`, `ToolHost::holds`, `ToolHost::undo_at_box`, `ToolHost::animates` - the tool in hand as the frame draws it, the view tool left on, the request it would apply, whether a command's tool is in hand, where Undo stands for it, whether it is told every frame
- `ToolHost::aim`, `ToolHost::wants`, `Aiming` - the slot the next pick fills and the kinds the picker filters by
- `switch_lit`, `Standing`, `BoxField::stands_as_reference` - where a switch stands (as set, else worked out, else the default), the one reading by the bar, the box, the handles and the order of the box; whether a value stands as a reference
- `ToolView::lit`, `ToolView::chosen`, `ToolView::choice_word`, `ToolView::ends`, `ToolView::gate`, `ToolView::shown_fields`, `ToolView::readout`, `ToolView::ask`, `ToolView::refusal_at`, `ToolView::steps_back` (whether Esc steps the tool back), `ToolView::lets_go_at_esc` (whether the first Esc lets a record opened for editing go, a field holding the keyboard or not), `ToolView::ghost` (the ghost of a rounding the kernel refused, while the refusal stands), `DraggedHandle` (the handle dragged and the value it stands for, `ToolView::dragged`), `Gate`, `Stage` - what the bar, the box and the plate of the tool in hand show
- `usual::Referable`, `usual::Referable::of`, `usual::lock_switched`, `usual::value_mode`, `usual::stored_key`, `usual::mode_of`, `usual::lit_of`, `usual::when_existing` - a number a record keeps and its "ref.": shown, read on reopen, locked at the number it stands at while on
- `usual::value_words`, `usual::slot_said`, `usual::slot_asks`, `usual::slot_words`, `usual::slot_readout`, `usual::named_readout`, `usual::SlotNaming`, `OptionOf::Slot` - what a slot holds
  named on the bar (or at the foot of the box, `BoxOption::Readout`): a base plane, a datum, a record, a face of a part, in the words of the tool's readout, built by one door
  (`ToolView::readout` reads them first, else counts)
- `ToolView::undo_at_box`, `UndoAtBox`, `ToolEvent::Undo`, `Derived::box_undo`, `BoxUndo` - what Undo does while the box of a
  tool that declares it (a shape just drawn, a dimension) stands: the tool starts again, empty, and the document's last step
  is taken back when the box stood at a record of it
- `HostView`, `HostView::read`, `ToolTable::of`, `ToolTable::get`, `ToolSettings::drag_steps`, `ToolSettings::setting`, `ToolSettings::setting_number`, `ToolSettings::setting_switch`, `ToolSettings::declared`, `ToolSettings::setting_choice` - what the host reads to answer an event; the tools by id; the snap steps of a drag and the decimals a number dragged into a field is rounded to (`ToolSettings::numbers`) and held to its range (`ValueSpec::held`); the value of a workbench's setting, which a hook reads through `ToolRead::settings` and a workbench through `BenchView::settings`
- `PreviewJob`, `ApplyJob`, `PreviewTicket`, `ApplyTicket`, `PreviewAnswer`, `ApplyAnswer`, `ApplyOutcome`, `GestureJob`, `GestureStage` - the preview and Apply jobs the frame runs and the answers it feeds back
- `Tool`, `FrameHooks` - the hooks of a tool, pure functions of the state, the event and a read view (a mode chosen, a switch set and the state it moves the tool to among them); a hook not answered keeps its default
- `ToolRead::checking`, `ToolRead::component`, `ToolRead::part`, `ToolRead::worked_world`, `ToolRead::number`, `ToolRead::stored`, `ToolRead::switch`, `ToolRead::drag_snap` - what a hook reads: the check context, the component and part worked in and where the component stands, a typed value as a number, a stored value, a path-bar switch, the drag snap
- `ToolStart`, `HitAnswer`, `PressAnswer`, `Follow`, `Derived` (with `Derived::choice_words`, `Derived::switch_words`, `Derived::words_of`, `Derived::field_words` - the caption of a field for this take, `Derived::bar_says` - words of no option on the bar, `OptionWords`, `OptionOf`, `OptionShown`: the words an option of the bar or the box shows for a take), `Draft`, `DraftRefusal`, `Wanted`, `Product`, `Back`, `After`, `Made`, `ViewRequest`, `SectionRequest` - what a hook is handed at the start and what it answers
- `SNAP_SWITCH`, `IN_CONTEXT_SWITCH`, `SKETCH_BODIES_SWITCH`, `HIDE_SKETCH_SETTING` - the codes of the path-bar switches of the drag snap, of work in context and of the bodies behind a sketch, and the name of the setting that hides a sketch once an operation is made of it
- `ToolSpec`, `ToolHead`, `SlotSpec`, `SlotSpec::takes_clicks`, `FieldSpec`, `ModeGroup`, `GroupPlace`, `SwitchSpec`, `SwitchLook`, `HeldFaces`, `HeldFace`, `PressSpec`, `Ends`, `AfterApply`, `Reopens`, `Shown`, `Condition`, `Naming`, `Naming::has_row`, `NameReach` - a tool as data (a mode group a drop-down list, first on the bar or in its row; a slot shown on the bar and, apart, when it takes a click; a switch a tick box or a glyph held pressed in; a press with the words it says under the pointer and a glyph of the icon font before its words; a field with a name row, its name going to the one number of the value or to every number it lays)
- `ToolSpec::slot`, `ToolSpec::field`, `ToolSpec::mode`, `ToolSpec::switch`, `ToolSpec::press`, `ToolSpec::handle`, `ToolSpec::words`, `Shown::holds`, `Condition::holds`, `Condition::reveal`, `Condition::revealable`, `Reveal`, `Lit::flipped` - find a part of a spec; whether a part is shown over a state, and the modes and switches that show it
- `ToolSpec::faults`, `SpecFault` - what is wrong with a spec, checked when it is registered
- `ProductSet::of`, `ProductKind::each`, `ProductKind::operations`, `ProductKind::operates`, `OpKind::of` - what a tool makes and which operations it may lay
- `SlotValue::stands_on` (the thing of the document a value of a slot stands on), `ToolState::empty`, `ToolState::taken_at`, `ToolState::choice`, `ToolState::lit`, `ToolState::values`, `ToolState::toggle`, `ToolState::entry`, `ToolState::input`, `ToolState::words`, `ToolState::remembered`, `ToolState::set_fact`, `ToolState::sketches_held`, `ToolState::records_held`, `SlotValue::sketch`, `Found` - what the tool in hand holds: modes, switches, slot values (a pick put in or let go), field entries, the facts its conditions read, what it keeps for the next take
- `ToolState::untouched`, `ToolState::given`, `ToolState::item_entry`, `ToolState::item_input` - whether a field holds only a default, the value the person gave, the field of one value of a slot
- `Grouping` (a number per value of a slot or per set of its values), `SlotSets` (`SlotSets::set_of`, `SlotSets::current`, `SlotSets::standing`, `SlotSets::held_by`, `SlotSets::current_holds`, `SlotSets::open_new`, `SlotSets::choose`, `SlotSets::put`; each value keeps its set whatever is taken out or laid again), `ToolState::item_number`, `ToolEvent::NewSet`, `ToolEvent::SetChosen`, `SetAt` - the sets of the values of a slot a person makes with "Add a set" in the box, each with a number of its own
- `FieldEntry::typed`, `FieldEntry::of_input`, `FieldEntry::words`, `FieldEntry::named`, `FieldInput::value`, `NameEntry` - a field holding typed text (a formula with a unit of another quantity than the field's does not read), a stored value, words, a name (typed, kept from the document, or emptied: taken away with the step)
- `SlotFill::of`, `SlotFill::described`, `SlotFill::values`, `SlotFill::values_mut`, `SlotFill::query` - what a slot holds and the description its values were found by; every change of the values goes through `values_mut`, which lets the description go
- `SlotValue`, `SlotFill`, `Editing::kind`, `Editing::record`, `ReopenTarget::editing`, `ReopenTarget::record`, `Memo::of_numbers`, `Memo::numbers`, `Preset`, `Remembered`, `InputRef` - slot values, what a tool edits, the tool's own record, the preset of a command
- `usual::start_from_selection`, `usual::slots_accept`, `usual::sort_into_slots`, `usual::has_room`, `usual::fill_by_wants`, `usual::let_go_again` - the usual start and the usual filling of slots by the selection and by picks
- `usual::release_every_pick` - the step back on Esc of every tool: the first Esc lets every pick go, the next puts the tool down
- `usual::reopen_from_values`, `usual::reopened_field`, `usual::reopens_no_record`, `usual::value_key`, `usual::axis_values` - the usual reopen of a record from its stored values
- `usual::inputs`, `usual::Inputs::state`, `usual::Inputs::described`, `usual::field_number`, `usual::feature_request`, `usual::makes_nothing`, `usual::put_derived_defaults`, `usual::is_waiting` - the inputs of a state or what it still waits for; the request of a feature; derived defaults
- `usual::field_value_spec`, `usual::refusal_place`, `usual::pick_not_taken`, `usual::name_apart` - the spec a field is judged by, where a refusal lands, the refusal of a pick no slot takes, a name apart from the shown names
- `usual::pointer_on_sheet`, `usual::sheet_point_at` - the pointer and a sketch hit as a point of the sheet
- `Pick`, `Pick::off_view`, `Pick::same_place`, `Gesture`, `PointerPlace`, `SheetPlace`, `GrabReach::at_zoom`, `GrabReach::least`, `GrabReach::on_screen`, `GrabReach::joins` - a pick of the tool in hand and the distance within which two places are one, with the vertex of a body a pointer over a plane stands by (`Pick::corner`)
- `BoxLayout`, `BoxLayout::leads`, `BoxSection::plain`, `BoxSection::titled`, `BoxRow::of`, `BoxRow::captioned`, `BoxRow::tagged`, `BoxRow::led`, `BoxRow::field`, `BoxRow::option`, `BoxOption`, `section_open`, `box_order`, `waits_for_its_slot` - the layout of the box of a tool (its options and a slot's readout at its foot), the order a person meets its fields drawn - the round of Tab and the only fields given the keyboard - and whether a field at a slot waits for it
- `pattern_directions`, `PatternDirection` - the one box layout of the directions of a pattern, for every workbench
- `HandleSpec::of_command`, `HandleKind` (re-exported from `qymcad-pick`), `Drives` (`Drives::EachItem`: the item of a field given per item its handle stands for, `HandleItem`; `Drives::FlipsLeg`: an arrow of a first leg laid from the preview, clicked to flip its edge, `HandleItem::Edge`; `Drives::Clicked`: a handle only clicked, the tool answering, `HandleItem::EdgeEnd`), `Drives::fields`, `Drives::moves`, `HandleHeld`, `HandleRate` (a drag scaled into a field that is not a length) - a handle at the geometry and the fields its drag moves, and whether the handles stand where the press found them for the time of a drag
- `MoveGizmo::new`, `MoveGizmo::fields`, `MoveGizmo::handles`, `MoveGizmo::placed`, `GizmoMoves`, `GizmoFrame`, `gizmo_typical` - the one move gizmo: its numbers, fields, handles and their places
- `ViewSection::of`, `SectionOf`, `SectionBy`, `section_plane`, `SECTION_PLANE`, `SECTION_OFFSET`, `SECTION_FLIP` - the section tool of the view a workbench registers under its own id, and the plane it cuts at
- `Turned::of`, `Turned::other`, `turned_over` - the way a plane is turned and the state Flip leaves
- `expansions`, `expand_into`, `Expansion::query`, `ExpandAt`, `ExpandMenu`, `DescribedFill` (its `query` kept in the slot beside the elements found) - the menu that widens a picked edge or face to a description (a chain, a face's edges, between two faces)
- `BodyGrab::takes`, `GrabBy`, `GrabHands` - the tool a press or drag on the view takes with nothing in hand
- `Carried::held`, `Carried`, `CarriedPoint`, `HeldBy`, `SaidHeld` - whether a step on sketch points was held back by constraints, and what is said then
- `Commands::run` - every door (bar, menu, search, key, help) runs a `CommandRow` through it
- `Commands::of`, `Commands::row`, `Commands::rows`, `Commands::lit`, `Commands::presser` - the commands in order, one row, whether it is lit, the row that presses a tool's button
- `Commands::bar`, `Arranged`, `BarItem` - the bar of a workbench as the person arranged it
- `Commands::search`, `CommandMatch`, `CommandHit`, `MatchRank`, `SEARCH_ROWS` - the command search: a name before a hint, within each the commands of the workbench worked in first, at most `SEARCH_ROWS`
- `Commands::hotkey_rows`, `Commands::by_action`, `Commands::for_chord` - the table of keys and the command a chord runs
- `CommandRow`, `Runs`, `Needs`, `Shelf`, `CommandPlace`, `CommandPlace::over_canvas`, `CanvasSpot`, `OnPiece` (the menu over a thing: a face, an edge or a vertex of a body counts as the body; `CommandPlace::PieceMenu` over a piece), `MenuPath`, `RunView`, `Ran`, `RunOutcome` - one command, what it does and needs, where it is offered, what running it answers
- `Workbench`, `Workbench::act` (run with the `Origin` of the command, a tool it takes taken from there), `BenchView`, `BenchHead`, `BenchKind`, `Claim`, `ActOutcome`, `BenchAsk`, `MakeAsk`, `AfterMade`, `ToolRequest`, `FileAsk`, `SwitchSet` - a workbench: what it reads (the records the tool in hand holds among it, `BenchView::held`, and the record it reopened, `BenchView::editing`), how it claims the context, what its actions ask (a change with what follows what it made: selected, or the component made entered)
- `RestBar`, `BarTells`, `ToolHint`, `OpenFreedom`, `PointsShown`, `ViewLayout`, `ViewOver` - the bar with nothing in hand, the hint of a tool, the freedom of the open sketch, the points its arguing constraints tie (`OpenFreedom::arguing`) and which of its points the view draws at rest, the layouts laid over the view
- `Registrar::command`, `Registrar::tool`, `Registrar::card`, `Registrar::panel`, `Registrar::path_switch`, `Registrar::help`, `Registrar::settings`, `Registrar::words`, `Registrar::icons`, `Registrar::grab`, `Registrar::contract`, `Registrar::section_op` - a workbench contributes only through the registrar
- `Registry::build`, `AddOnSwitches`, `Shelves`, `ArticleShelf`, `WordShelf`, `RegistryError` - the registry of the workbenches that are on, built and checked once
- `Registry::benches`, `Registry::add_ons`, `Registry::active`, `Registry::commands`, `Registry::tools`, `Registry::cards`, `Registry::panels`, `Registry::path_switches`, `Registry::help`, `Registry::settings`, `Registry::words`, `Registry::icons`, `Registry::contracts` - what the registry holds and which workbench is worked in
- `Registry::reopen`, `Registry::reopener`, `Reopens::of`, `Reopens::choices_of`, `RowKind::of`, `SketchReopen::of`, `MateReopen::of`, `PrimitiveKind::of` - the tool that reopens a record (the tree's double click, Edit)
- `Registry::again`, `StartKind::Again` - the tool of a record opened with its values as a new operation, its elements taken again on the body its part ends in now (a node pasted)
- `ToolEvent::HandleClicked`, `HandleClick`, `Tool::handle_clicked` - a handle clicked and not dragged, with what it stands for: the number it drives asked alone, the edge of an arrow of a first leg flipped
- `Derived::taken` - what the operation takes beyond what the slots hold, lit apart from the picks before Enter (the tangent chain of a blend)
- `OptionOf::Press`, `Derived::press_words`, `Derived::lit`, `Derived::withheld` - a one-shot button named, lit or withheld for a take (the pick of a contour, "contour 2/3 - pick", lit while it goes on, offered past one contour only)
- `SlotItem`, `ItemAt`, `ItemPick`, `ItemEvent`, `ItemDoes`, `Derived::items`, `ToolEvent::Item`, `FrameHooks::item_picked` - the values of a slot laid on the bar one by one (the sections of a loft: words, the pick of what each holds, a cross that takes it out)
- `ViewRequest::Space`, `ViewRequest::GiveBack` - the space borrowed while a command picks on bodies, and a view borrowed given back whole, a section left on standing
- `OptionOf::Reset`, `SwitchShown::RestBar` - the words of the reset of a slot ("X/Y" of a revolution); a switch of the workbench on the bar with nothing in hand, set with the tools' switch of the same key
- `Registry::nodes_without_reopener`, `Registry::tools_without_contract` - kinds of node no tool reopens; tools with no contract
- `Registry::grab`, `Registry::grabs`, `Registry::press_takes`, `Registry::picked_said` - what a press on the view takes and says with nothing in hand
- `Registry::card`, `Registry::record_card`, `Registry::panel`, `Registry::ui_event`, `Registry::view_menu`, `Registry::looks`, `Registry::outlines`, `Registry::faces_seen` (with `KeyHeld`: whether a tool waiting for a face takes it through the near faces), `Registry::layouts`, `Registry::rest_bar`, `Registry::bar_tells`, `Registry::tool_hint`, `Registry::status_words`, `Registry::open_freedom` - ask the workbench for its card, panel, row event, view menu, looks, layouts, bars and status words
- `CardSpec`, `PanelSpec`, `PanelSlot`, `DeclaredCard`, `DeclaredPanel`, `UiRow`, `ListItem`, `ItemExtras`, `ItemSaid`, `ItemButton`, `ItemChoice`, `ItemChosen`, `UiEvent`, `SettingsSectionSpec` - the cards, panels and settings sections a workbench declares, as rows of data (an item of a list with its mark, value, button, words under the pointer, a weak note after it, the states it says after that, and a button of its own, pressed or a menu of entries)
- `value_request` - the request an edit of a stored value on a card or a panel makes, by its key, through the document's one door for a value
- `PathSwitchSpec::setting_to`, `PathSwitches::of`, `PathSwitches::lit`, `PathSwitchRef` - the switches of the path bar and their states
- `SwitchHeld::Shared`, `Registry::held_as` - a switch of the path bar held once for every workbench declaring its key ("In context"), and the switches a chip sets
- `ViewMenu`, `MenuItem`, `MenuEntry`, `SubMenu`, `MenuDoes` - the menu of the right button over the view a workbench lays out
- `SectionUse`, `SectionCodec`, `SectionState::open`, `SectionState::bytes`, `SectionOp`, `Registry::section_codec`, `Registry::section_of`, `Registry::section_op` - an add-on's own section of the document: its reader and writer and its operations
- `Sections`, `section_request`, `SectionDoor`, `NoSections` - the check and the document request of an operation on an add-on's section
- `WorkbenchId::new`, `ToolId`, `CommandId`, `IconRef`, `ArticleRef`, `SlotKey::answers`, `FieldKey::answers`, `ModeKey::answers` - the ids of workbenches, tools, commands, icons, articles; whether a refusal names a slot, field or mode
- `FontDoor`, `FontDoor::window_draws`, `NoFonts::new`, `ShownWords`, `NoWords`, `FileWanted` - what a tool reads besides the document: font faces, whether the window draws a letter, shown words, a file to choose
- `ToolContract`, `contract_points`, `mode_walk_pair` (`ModeWalkPair`), `ContractGap`, `CheckPoint`, `Outcome` - the contract of a tool and the points the harness checks, made from the spec
- `ModeCase`, `SwitchCase`, `ItemCase`, `SequenceCase`, `SequenceOutcome`, `SlotHeld`, `FixtureCase` - the cases a contract lists: a choice, a switch, a value of an item, a run of clicks (on another document, a choice set first; the values held, the edges lit, what it builds or the refusal of its last click), the tool on another document - a choice and a switch set before each where the field or button it reaches is offered so
- `value_sweep`, `bad_texts`, `number_text` - the numbers of a field's range that must be taken, the texts it must refuse, a number as typed
- `RefusalKind::of`, `RefusalKind::every_of` (the family and a kernel refusal's reason), `RefusalKind::pick_not_taken`, `RefusalKind::Missed` (a click on nothing, a miss), `Aim`, `WrongAim`, `FixtureRef`, `CurveKind`, `EntryDoor` - the parts a contract is written with
- `kit::KitFault`, `kit::ToolGroup`, `kit::bench_id`, `kit::tool_id`, `kit::article`, `kit::action`, `kit::binding`, `kit::head`, `kit::choice`, `kit::hinted`, `kit::builtin` - the checked ids, heads and choices every workbench builds its tools with
- `kit::fixture`, `kit::with_contexts`, `kit::BLOCK`, `kit::WIDER`, `kit::NOWHERE` - the contract fixtures, the contexts of work of a tool and the block they are built on
- `FrameHooks::typed` - the state a field typed moves the tool to (a lock closed by its value typed), beside `chose` and `switched`
- `Product::request` - the change of the document a product is, when it is one
- `TakesBack`, `Derived::takes_back`, `HostEffect::TakeBack` - a step the take made, taken back and forgotten when the tool is let go and it is still the last step (a joint made
  at its second click)
- `BarGroup`, `BarGroup::of`, `BarGroup::builtin`, `BarItem::Caption` - a group of the bar with the words of its
  caption; `builtin` for a group whose code is the catalogue key of its caption
- `SwitchLook::Pressed`, `ItemGlyph::{Turn, Aim, Play}` - a switch drawn as a glyph and words pressed in while on ("Pick axis")
- `LitBy`, `CommandRow::lit_by`, `Commands::lit` - what lights a row: its tool in hand (its preset standing as the bar
  reads it), a switch of the path bar it shows the light of, or an empty hand (the arrow of the sketch)

## Must not
- depend on egui, eframe, wgpu, `qymcad-words`, the session, the shell, a workbench or the kernel
- hold logic of one workbench: a hook a workbench needs is added here with a default answer, the workbench answers it
- write words for the person: it returns `Phrase` values and `Notice`s
- change the document: a tool answers a request, the session runs it
