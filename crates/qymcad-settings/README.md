# qymcad-settings

Layer: 4 resources

## Owns
What a person sets, what the machine remembers, and the keys. `Settings` is the record by sections (general,
appearance, viewport, snapping, graphics, update, layout of panels and bars, keys), each with one `Default` that is the
factory value of every field, plus one record per workbench whose fields the workbench declares as rows. Every choice
of a setting is a typed enum through `Choice` or `Toggle`, never a bare string or `bool`. `MachineState` holds what this
machine remembers apart from preferences: the adapter, the graphics step, the last update check, the recent files, what a tool chose last (`MachineState::tool_choices`).
`SettingRow` is the table the settings window draws, searches and resets from, placed on pages and in groups
(`PageId`, `RowPlace`), and every value is judged by its row. `SettingsStore` is the only reader and writer of
`settings.ron` and `machine.ron` and the one door that changes a setting, answering with the `Effect`s the program
must perform; it also exports and imports a settings profile and carries the settings of an earlier version's
`app.ron` over once. The keys (`hotkeys`): chords and key sequences, the table of actions by area, the general rows,
the combinations each system keeps for itself, rebinding with clashes, and following a press through a sequence.

## Doors
- `SettingsStore::open` - read the settings and the machine state of a home, with what the person should be told
- `SettingsStore::apply`, `SettingsChange`, `Applied`, `ChangeRefused`, `Effect` - the one door that changes a
  setting: the request, its answer with the effects the program must perform, and its refusal
- `SettingsStore::value`, `SettingValue`, `SettingsStore::settings`, `SettingsStore::rows` - a setting as the window
  shows it, the whole record, every row
- `SettingsStore::register`, `SettingsStore::withdraw` - add a workbench's rows; take back the rows of an add-on switched off, its record kept
- `SettingsStore::workbench_values`, `WorkbenchValue` - the values of the workbenches' settings rows, read by their tools and their drawing
- `SettingsStore::reset_page` - put the rows of a page back to their factory values
- `SettingsStore::export_profile`, `SettingsStore::import_profile` - the settings, without the machine state, to and
  from a profile file
- `SettingsStore::remember`, `SettingsStore::remember_opened`, `SettingsStore::open_recent`, `RecentOpen` - change
  what the machine remembers; the recent files kept and asked for
- `add_on_places_row` - the row of the panels of an add-on on its page: their ticks, their places kept apart (`FieldId::AddOnPlaces`, `LayoutSettings::add_on_places`)
- `SettingRow`, `own_rows`, `own_row`, `FieldId`, `SectionId`, `RowKind`, `Element` - the rows of the settings window
  and how each is drawn
- `workbench_row`, `WorkbenchRow`, `WorkbenchField` - a workbench declares a field of its own with its factory value, named by a code a tool refers to it by (`ChangeRefused::NotACode` otherwise)
- `pages`, `groups`, `named_apart`, `PageId`, `RowPlace` - the list of pages and the groups of a page, read from the rows; whether a group is headed and listed (two rows or more, or one opening a page of its own)
- `effects_of` - what a change of a field asks of the program
- `Choice`, `Toggle`, `items_of`, `ChoiceItem`, `Switched` - a setting chosen among named variants or ticked on and off
- `MachineState::build_run`, `RanAs`, `BuildRun` - the build the last start on this machine ran as, and whether a start
  is of the same build or the first of another (which opens no project by itself)
- `MachineState`, `RecentFiles`, `GraphicsStep`, `AdapterChoice`, `LastAsked` - what this machine remembers, in its
  own file (the adapter picked and the one that drew last among it)
- `GeneralSettings`, `MeshDensity` - the general section; how finely bodies are drawn is chosen there, a drawing
  setting of the program and not of the document
- `SnappingSettings`, `GridStep`, `TurnStep`, `SnapInference` - what the cursor and the handles snap to
- `ViewportSettings`, `ViewcubeSize`, `GizmoSize`, `MouseNav`, `ZoomAt`, `OrbitAbout`, `PickPrecision`, `Projection` - the view and the mouse
- `AddOnStates`, `AddOnStates::of`, `AddOnStates::with` - the switches of the add-ons as the person set them, read by the registry of the workbenches
- `LayoutSettings`, `WorkbenchCode`, `PanelKey`, `BarSet`, `BarLook`, `ToolBarPlace`, `PanelOpacity` - the places of the panels, the bars of tools, where the options of the tool in hand stand (on the command bar, or in the tool's popup with the command bar hidden) and the opacity of the panels over the view
- `carried_from_released`, `released_action` - the settings and the keys an earlier version's `app.ron` holds
- `HotkeySettings::bind`, `HotkeySettings::settle`, `HotkeySettings::reset`, `HotkeySettings::reset_area` - rebind an
  action, settle a clash, put actions back to their factory keys
- `HotkeySettings::binding`, `HotkeySettings::action_for`, `HotkeySettings::follow`, `hotkeys::KeyPress` - the key of an
  action, the action of a chord pressed in an area on a system, a press followed through key sequences; a binding the
  person made onto a chord that system keeps runs nothing there and stays stored
- `hotkeys::Chord`, `hotkeys::Binding`, `hotkeys::KeyName`, `hotkeys::Modifier` - a key with its modifiers, a binding
  of one chord or a sequence, parsed and spelled
- `hotkeys::HotkeyRow`, `hotkeys::ActionId`, `hotkeys::AreaId`, `hotkeys::general_rows` - the table of actions a key
  can run, by area
- `hotkeys::chord_of`, `hotkeys::Press`, `hotkeys::KeyTrail` - the chord a press of the keyboard runs bindings with: from
  a field only with Alt or with a Ctrl chord the field of that system does not keep
- `hotkeys::PlatformKeys::of` - the combinations a system keeps, and why it will not let a chord reach a tool

## Must not
- depend on egui, eframe, wgpu or `qymcad-words`
- name a workbench or hold a field of one: a workbench declares its own rows
- accept a value its row refuses, from the window or from a file alike
- write `settings.ron` or `machine.ron` anywhere but the store, or keep machine state in a profile
- depend on a resource crate other than `qymcad-home`: the other resource crates read the enums defined here
