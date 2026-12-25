# qymcad-ui

Layer: 9 UI (egui)

## Owns
The widgets of the program, drawn with egui. Every widget is pure: it is drawn from read-only data and a state its
caller owns, and it answers what the person did as a typed event; none writes the document, the settings or the tool
host. That covers the one value field (a number or a formula, the completion of value names, Esc, Enter, Tab, the
refusal said under it, the text judged by the caller through the document's own check); a number with limits and step
buttons through the same field (`number_field`); one of named variants from a drop-down list (`choice` of `Labelled` items, one that cannot be taken now dimmed by its `Offer`); a button with
an icon and words on hover, an icon alone, and the image loaders its SVG icons need; a notice in words with the icon
and colour of its tone, its mark alone (`tone_mark`), or its words laid out for a place that lays text itself; the one
place a tone picks its colour and icon, the one conversion of a scheme colour into a toolkit colour, and the toolkit's
look made from a colour scheme; the drawing of a help article from its parsed blocks; the settings window drawn from
the rows of the settings (pages, search across them, a page spread over the whole window, the reset of a page, the
rows a panel of the program draws itself); the page of the colour schemes (the schemes side by side with a sample, the
editor of the person's own); the page of the icon themes (the cascade of the themes turned on, a theme inspected, its
gallery, a theme whose id another took first with why and how to mend it) with the tools of a theme's author (a folder cleaned, packed into a package); the frame of the tool in hand:
its bar of options, the bar of a workbench with nothing in hand, the box of fields at the geometry laid by one rule
beside what it stands by and clear of the handles - a ball as the square of a point - or, where no side is clear,
at the clear place nearest the point (`place_box`), and clear of the fields at the geometry, which step aside where the
view has no room for both, the plate of its words in the lower left corner of the
view (`plate_words`), its keys Enter and Esc, a field of words searched in a list; the one list of the names under a field that hold what is typed (`names_under`); and the declared
panels and cards of the workbenches drawn row by row, with the glyph of a declared item; and the one edge between
the toolkit and the view: a point and a rectangle of the screen both ways, the keys held as a selection reads them
(Ctrl or the command key adds), and a key pressed as a chord of the settings and back; and the one carry of a row
of a list by dragging (`RowCarry`); and the one search over rows drawn as a tree: its field and which rows it keeps.

## Doors
- `pos_of`, `screen_of`, `rect_of`, `screen_rect_of` - the one edge between the toolkit's `f32` points and the view's `f64`: a point or a rectangle crosses here, narrowed once
- `view_seen_at` - whether the view itself is seen at a point: inside its rectangle and under no box, popup or window; a carried row lands there, a tool's box keeps clear of the place clicked there
- `RowCarry`, `RowCarry::take`, `RowCarry::follow`, `Drops`, `LaidRow`, `Aim`, `Landed`, `LetGo`, `CarryNews`, `zone_at` - the one carry of a row of a list by dragging: taken past the toolkit's threshold, its aim drawn, the list scrolled at its edges, the drop answered once - on a row, or beside the list where it was let go -, Esc giving it up; the tree, the buttons of a bar and the lists of the workbenches
- `SearchField`, `SearchField::draw`, `FieldWidth`, `kept_rows`, `FoundRow` (its name, and other words it is found by), `FoundRow::found`, `FoundName`, `Kept` - the one search over rows: its field with its cross, cleared by Esc, and the rows what is typed keeps - those found and those they stand under; the tree of the document, a list of a workbench, the keys, the parts library, the settings, the parameters, the help, the fonts and the icons of a theme (the search of the commands alone has a field of its own: its arrows and Enter walk the commands found)
- `DeclaredState::searches_cleared` - the searches of a declared panel taken away, when its window opens again or over another document
- `tick_box` - the box of a tick, half ticked over items of which some are; the tree of the document and a list of a workbench
- `selection_modifiers` - the modifiers a selection reads from the toolkit's: Shift, and Ctrl or the command key of a Mac, alike in the view and in the tree
- `Pressed`, `pressed_chord`, `press_of` - a key with its modifiers as a chord of the settings and back, the Mac's Control as itself, through one table of the keys both ways
- `expr_field`, `FieldState`, `FieldState::typed`, `FieldContext`, `FieldEvent` (Escape told apart from a field left, `FieldEvent::Escaped`), `Focus`, `Completion`, `Drivers` - the one value field: a number or a formula, with completion of value names, Esc, Enter, Tab and a refusal said under it
- `number_field`, `NumberView`, `NumberEvent`, `NumberEvent::followed`, `NumberGiven`, `NumberGiven::number`, `Step` - a number with its limits and its step buttons, through the one value field; left empty where the number may be unknown (`NumberEmpty::Unknown`) it is told as `NumberEvent::Emptied` and given as `NumberGiven::Unknown`, and shows no step buttons
- `Judged`, `Judged::of_check`, `Judged::of_refusal`, `Judged::refused`, `Refused` - what the caller's judge says of a text; the check of a value written (`qymcad_ops::value_checked`) turned into it; a refusal of the document with what it says under the pointer, or words alone
- `icon_button`, `IconButton`, `ButtonIcon`, `ButtonState` (`ButtonState::Lacking`: faded and still pressed, as `faded` draws anything with nothing to work on yet), `ButtonTip`, `CommandTip`, `ThemeIcon` - a button with a glyph of the icon font or a theme's icon, pressed in or not, its words on hover: what it does, or the name of its command, what it does and why it may not run now
- `glyph_words` - the text of a button, an item or a title: the glyph of the icon font, one space, the words
- `icon_widget`, `install_loaders` - an icon alone (the head of a bar, a row of a list of buttons); the toolkit's image loaders that draw SVG icons
- `spinner_at`, `Ring`, `QUIET_RING`, `CARD_RING` - the spinner of dots over a rebuilding view, eight dots with a brightness running round them, on the ring of a quiet rebuild or of the card of a loud one
- `start_splash_up`, `start_splash_passed_over`, `START_SPLASH` - whether the splash of the start stands this frame (two seconds from the first), and passing it over for a check of the window
- `sign_since`, `SignMoment`, `SignTimes`, `REBUILD_SIGN`, `SAVE_WAIT`, `save_wait_now` - the one rule of a sign of work in time (unseen before it has run its pause, held its time once up), and the card of a save a leaving waits for (120 ms, held 400 ms)
- `rebuild_sign`, `rebuild_sign_now`, `rebuild_sign_shown`, `RebuildRunning`, `RebuildSign`, `SignLook`, `SIGN_AFTER`, `SIGN_HOLDS` - when the sign of a rebuild is painted: not before it has run 300 ms, held at least 300 ms once up and through the next rebuild of a run of edits; `rebuild_sign_shown` reads the sign the last frame painted, which outlives its rebuild
- `say`, `notice_job`, `NoticeSize` - a notice in words with the mark of its tone, or its words laid out for a place that lays the text itself (the line of messages)
- `work_look` - the mark and the colour of the state of a piece of work (`qymcad_tool::WorkState`); `left_out` - the words of a thing left out
- `look_of`, `tone_colour_in` - the only place a tone picks its colour and icon; the tone's colour where a colour alone is drawn
- `visuals_of`, `colour` - the toolkit's look from a colour scheme; the only conversion of a scheme colour to a toolkit colour
- `markdown`, `MarkdownView`, `Pictures` - the drawing of a help article from its parsed blocks, answering the link clicked
- `settings_window`, `settled_page`, `SettingsView`, `SettingsHost` (with `SettingsHost::caution`, the warning at the top of the page of a workbench), `SettingsWindowState`, `SettingsWindowState::show_page`, `SettingsAsk`, `Card`, `CardSamples`, `CardSamples::offered`, `CardSamples::differs` - the settings window drawn from the rows of the settings, opened on a page when asked, answering a change of a row or the reset of a page; `settled_page` - the page shown, or the one it hung under when its rows left
- `scheme_page`, `SchemePageView`, `SchemePageState`, `SchemeEdit` - the page of the colour schemes and the editor of the person's scheme
- `icon_page`, `IconPageView`, `IconPageState`, `IconPageAsk` - the page of the icon themes
- `FolderAsk`, `FolderTool`, `FolderNote`, `PackageAsk` - what a theme's author asked of a folder theme, and what the cleaning or the packing came to
- `names_under`, `names_matching`, `NamedRow`, `Listed` - the names under a field that hold what is typed, found as the tree finds a name (a made one by its English words too), the first rows drawn and the rest counted, the row pressed: the field of words of a tool and the field that brings a component into the context
- `draw_bar`, `BarLook`, `Tally` - the bar of the tool in hand, answering `ToolEvent`s, with the count it tells beside Apply and Cancel,
  and the line of a value the tool plays (`Derived::track`), where a press beside a mark takes the mark
- the plate in the corner of the view with what the tool says and the legend of its colours (`Derived::legend`)
- `draw_rest_bar`, `RestChip` - the bar of a workbench with nothing in hand (`RestBar`), with the switches of the workbench it holds (construction of the sketch), answering the switch set
- `draw_box`, `BoxLook`, `BoxPlacing`, `Spot`, `SlotSpot`, `HandleOnScreen`, `ToolFrameState`, `ToolFrameState::new`, `ToolFrameState::box_spot` - the box of the tool in hand at the geometry, laid beside what it stands by and clear of the handles and of the fields at the geometry (with no such room, clear of the handles, the fields stepping aside), holding the options of the tool, each on a line of its own, over its values where `BoxLook` carries them; the point a zoom holds still while it stands
- `stood_by` - whether a box or a field may stand by a slot, asked before the slot is laid
- `shape_spot` - what a box by a drawn shape stands by and keeps clear of: a handle of the tool (a ball by the square of a point), the caption of a dimension laid over the view
- `draw_plate`, `PlateLook` - the plate of the tool's words in the lower left corner of the view; where it stands is kept in the `ToolFrameState`, and the boxes of `draw_box` keep off it
- `tool_keys` - Enter and Esc of the tool in hand while no widget holds the keyboard (the focus of the frame, given by the caller)
- `ToolIcons` - the icons of the tools as the icon themes resolved them, for the head of a bar
- `PressTips`, `NoPressTips` - the key that presses a button of a tool now ("U", "Alt+U" while a field holds the
  keyboard), named at the end of the button's hint; the program answers it from the bindings
- `menu_rows` - the rows of a menu or a submenu each on one line, called first in the filling of every one
- `declared_panel`, `declared_card`, `DeclaredLook`, `DeclaredState`, `DeclaredValues`, `DeclaredEvent`, `ItemSelected`, `ItemLetGo`, `MenuPlace`, `BodyPictures`, `PictureAsk`, `PictureSide` - a workbench's declared rows drawn, answering `DeclaredEvent`s; an item of a list standing for the record a glyph of the view under the pointer stands for (`DeclaredLook::pointed`) is drawn lit; a list whose items are carried answers where an item was let go, and Esc during a carry is said (`DeclaredEvent::Said`), an item carried out of a list answers where it was let go (`DeclaredEvent::LetGo`); the pictures of the bodies come from the program (`DeclaredLook::pictures`), asked for the items in sight alone; a list whose items stand under others folds them, its cells stand in columns at the right edge with the mark of the state after them, and an item of a record of an add-on answers a click as a selection (`DeclaredEvent::Selected`) and the right button as a menu asked (`DeclaredEvent::MenuAsked`); a number a workbench keeps typed in its row (`UiRow::Number`) through `number_field`, its field empty for a number not known and left empty to make it so (`NumberEmpty::Unknown`, given as `NumberGiven::Unknown`); a text edited beside the numbers of its lines, words of many lines laid out only where they are in sight, parts beside each other, buttons on one line; a choice of the look of tabs drawn as a strip of real tabs, the one shown open into the body; a list with heads (`ListRow::heads`) under a row of them, a click on a head ordering its items by it - by the numbers of the cells where they have them - a second click the other way, a tree never reordered; a button that may not be pressed (`ButtonCan::Closed`) greyed in its place, saying why under the pointer; a bar of how far a work stands (`UiRow::Progress`) filled by its share done, its words and count on it, the window drawn again while it shows; a figure (`UiRow::Profile`) drawn with each part mirrored about one upright axis and filled, scaled into the panel
- `stored_field`, `StoredField` - the one field of a value the document stores: the text it holds, judged by its own check, names offered, a commit of another text answered as the input to set (a declared row, the parameters window, a card's number)
- `stored_number` - the `stored_field` of a number, led by the mark `ƒ=` of a formula (a declared row, a card's number;
  the table of parameters draws its formulas without it)
- `stored_name` - the name of a value the document stores, typed beside its field: judged by the document's check of a name while typed, the refusal under the field, a commit answered as the request that gives the name or takes it away (a card's number)
- `RowRename`, `RowRename::open`, `RowRename::draw`, `RenameLook`, `RenameNews`, `ItemRenaming`, `ItemRenamed` - the field a name is typed over in, in place of the words of a row: of the tree of the document and of an item of a declared list alike
- `TypedName`, `TypedName::given` - the name a typed text gives, or none when it is empty or the name shown (a card, a tree row, a declared name row)
- `glyph_of` - the icon-font glyph of a declared item (`ItemGlyph`)
- `ToolIcons::themed`, `ToolIcons::icon` - the icon of an `IconRef`: a glyph of the font as it is, a theme's or a plugin's icon as the themes resolve it; the one place a glyph is drawn for an icon

## Must not
- write the document or the settings; a widget keeps its state in the state its caller owns, the toolkit's memory holding only the focus and the widths a box measured in the frame before
- hard-code a string shown to the person: every word comes from the catalogue through `Words`, every glyph from the icon font or a resolved theme
- pick the colour or icon of a warning or an error anywhere but `look_of`
- depend on a workbench, the session or the kernel
- draw handles of its own in the tool frame: the handles are the view's own
