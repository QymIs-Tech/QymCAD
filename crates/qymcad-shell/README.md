# qymcad-shell

Layer: 9 UI (egui)

## Owns
The interface shell: it knows kinds of places (the menu, the four edges, the middle), never a list of panels, and is
generic over the request type of the program; it never names an operation, a tool, a file or a workbench, and it never
sees the document. A contribution (the program's own, the workbenches', an add-on's) registers panels into places,
cards for the place that holds cards and dialogs for the host, and is withdrawn whole (`Shell::withdraw`); the shell
asks whether a panel is wanted this frame, opens its container and hands the panel a `Ui` bounded by it. The `Shell`
owns the `Layout` (strips at each edge counted from the edge inward, panels along a strip with a border dragged between
them, tabs, hidden panels, panels standing over the view, floating panels), changed only by a `ShellChange`, edited by
hand in a mode where every movable panel carries a tab dragged to an edge, onto another panel or out into a window, and
kept as the person's changes alone (`SavedLayout`) in the record of the settings; the one window host for every
`Dialog`, a dialog opening another only by returning a request; the one `ModalStack` of every reason that holds the
person's input, the top one alone answering the keys reaching it alone and nothing it stands over; and the frame driven in fixed phases, the requests of every panel and
dialog collected and applied in one place. It also lays out a bar of buttons by its edge (one or two lines, the
captions of its groups, a "More" button for what does not fit or what the person put there), the line of messages
(badges from the right end, the message elided in what is left, words beside it never elided; `status_line` without
them), and the bar of the path (the steps from the top of the document to what is open, the button that leaves, the
switches after it, wrapped in lines at a side); and it tells a panel the edge it stands at (`edge_of`) and the middle
the view clear of the panels laid over it (`clear_view_of`). The middle is drawn first, under every strip but the
menu and the pinned ones (the line of messages): the strips stand over it, seen through as their opacity says, each
covering the view under it; a panel with an icon folds into a square at its edge and unfolds by a press on it.

## Doors
- `Shell`, `Shell::new` - an empty shell: no place, no dialog, nothing held
- `Shell::register`, `Contribution`, `ContributionId`, `RegisterRefusal` - a contribution registered whole: its panels into their places, its cards, its dialogs; refused when something of it is already there
- `Shell::frame`, `FrameHost`, `FrameReport`, `KeysTo`, `LayoutNews` - one frame in the fixed `Phase::ORDER`, the program supplying what is its own through a `FrameHost`; the report says whether the saved layout changed; `KeysTo::Program` carries where the keyboard stood as the frame before ended, so an Esc that let a field go is told as the field's
- `Shell::request`, `ShellRequest`, `ShellRefusal` - the one door of every change of the shell's state: a dialog opened, closed or toggled (`ShellRequest::Toggle`: a second press of the item that opened it closes it), the layout changed, the layout mode, input held or released
- `Shell::layout`, `Shell::shown`, `Shell::laid_out` - the layout to read, whether a dialog is open, where a panel stood in the last frame
- `ShellAsk`, `Route` - the request type of the program as the shell needs it: it carries a `ShellRequest` or goes to the program
- `Panel`, `PanelSpec`, `PanelView`, `Content`, `Live` - a panel registered into a place, what fills it, the read view it draws from, whether it is wanted this frame
- `Card`, `CardSpec`, `CardKey` - a card of the place that holds cards, shown when what is picked calls for it
- `Dialog`, `DialogId`, `DialogOutcome`, `DialogWidth`, `Modality`, `Shown` - every dialog hosted by the shell, its width kept or following what it holds; a dialog opens another only by returning `ShellRequest::Open`
- `Place`, `Slot`, `Edge`, `ContentSize`, `Hiding`, `Pin`, `Opacity`, `Over`, `Seen` - the kind of place a contribution wants and the shape of its container (`Place::new` with `fixed`, `resizable`, `framed`, `bare`, `never_hidden`, `pinned`, `margin`, `content`, `opacity`, `icon`); `Seen::Folded` a panel folded into its square
- `Layout`, `LayoutMode`, `ShellChange`, `PanelPlace`, `Target`, `Tabs` - the layout state, how it is drawn, and the one way it changes (`ShellChange::Opacity` and `ShellChange::Content` say again what the settings hold of a bar, unsaved)
- `SavedLayout`, `SavedLayout::from_settings`, `SavedLayout::to_settings` - the person's changes to the layout, read from and written to the record of the settings
- `ModalWait`, `ModalChange` - a reason that holds input and is not a dialog, held or released; `ModalWait::Work`
  holds the window while a document is read or a file brought in or written, `ModalWait::KeyCapture` names the modeless
  window that waits for a key and alone reads it
- `plan_bar`, `BarGeometry`, `BarItem`, `BarPlan`, `BarPlace`, `MoreSlot` - the plan of a bar of buttons at an edge: the buttons laid, the lines between groups, the captions, the "More" button and the room the whole takes
- `status_line_beside`, `LineWords`, `StatusLine` - the line of messages: badges first, the message elided in what is left, the words beside it never elided
- `path_bar`, `PathBar`, `Crumb`, `Step`, `Leave`, `PathAsk` - the bar of the path to what is open, and what the person asked of it
- `edge_of` - the edge the panel drawing into a `Ui` stands at, so a bar lays itself out in a row or a column
- `Layout::strips_from_outside`, `EdgeStrip`, `PanelPlace::depth` - the strips of every edge in the order they are laid from the window inward: nested by hand by their depth, else by their edge; the first takes the corners

## Must not
- name a workbench or a tool type: it sees them only through `Contribution`
- depend on a workbench, the session, the document or the kernel
- drop a request: the frame collects them all and applies them in one place
- let a panel hold anything mutable of the program: a panel reads through `PanelView` and answers with requests
- draw one window inside another: a dialog opens another only through a request
