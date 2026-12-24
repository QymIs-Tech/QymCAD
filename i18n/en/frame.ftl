### The frame of the program: the host of tools, the command registry, plugins, the drawing of the view, the shell
### of panels, settings and the common widgets. { $name } placeholders carry data from the program - keep them.

## qymcad-tool: what the host of tools says

tool-pick-not-taken = The tool does not take what was clicked. Click what the bar asks for
tool-slot-full = { $count ->
    [one] One item is picked, as many as this tool takes. Click the picked item to release it, then pick another
   *[other] { $count } items are picked, as many as this tool takes. Click a picked item to release it, then pick another
}
tool-no-such-item = { $count ->
    [0] Nothing is picked yet, so the value has no item to go to. Pick the items first
    [one] Only one item is picked, so the value has no item to go to
   *[other] Only { $count } items are picked, so the value has no item to go to
}
tool-wants-value = Enter a value for { $field }
tool-nothing-to-apply = This tool only measures: there is nothing to apply. Esc closes it
tool-nothing-changed = Nothing changed: the values are the same as before
tool-session-busy = A document is being opened. Apply again once it is open
tool-applying = The previous Apply is still running. Wait for it to finish
tool-not-registered = The tool asked for is not in the program. Report it through Help -> Report a problem
tool-product-mismatch = The tool produced a result of a kind it does not declare. Report it through Help -> Report a problem
tool-unknown-key = The tool was sent the key { $key }, which it does not declare. Report it through Help -> Report a problem
tool-no-section = The workbench this request belongs to is switched off or not installed
tool-registered-twice = { $count ->
    [one] One tool is registered twice under the same name
   *[other] { $count } tools are registered twice under the same name
}
name-set-numbered = { $name }: set { $n } ({ $count })
name-numbered = { $name } ({ $n })

## qymcad-tool: commands

cmd-unknown = This command is not in the program. Report it through Help -> Report a problem
cmd-needs-sketch = This command works in an open sketch. Open a sketch first
cmd-needs-part = This command works in a part. Open a part first
cmd-needs-assembly = This command works in an assembly. Open an assembly first
cmd-needs-pick = Select what the command acts on, then run it again
cmd-bench-off = This command belongs to a workbench that is switched off. Switch the workbench on in the settings
cmd-press-without-tool = This key works only while a tool with this button is active

## qymcad-tool: the command registry

registry-kind-bench = workbench
registry-kind-tool = tool
registry-kind-command = command
registry-kind-action = action
registry-kind-card = card
registry-kind-panel = panel
registry-kind-path-switch = path switch
registry-kind-section = section
registry-kind-section-op = section operation
registry-kind-contract = contract
registry-bench-refused = The workbench { $bench } was not registered: { $why }
registry-bad-spec = The description of the tool { $tool } holds a fault: { $why }
registry-duplicate = The { $what } { $code } is registered twice
registry-foreign-id = The workbench { $bench } registers the { $what } { $code } under the name of another workbench
registry-two-reopeners = Several tools reopen the same kind of record: { $tools }. Only one of them may
registry-unknown-tool = The command { $command } runs the tool { $tool }, which is not in the program
registry-missing-article = The help article { $article } is named but is not in the help
registry-missing-word = The key { $key } is shown but has no English words in the catalogue
registry-action-outside-area = The command { $command } runs the action { $action }, which lies outside its workbench
registry-section-on-cad = The workbench { $bench } belongs to the CAD itself and cannot keep a section of its own in the document
registry-contract-of-no-tool = A contract is given for the tool { $tool }, which is not in the program
registry-contract-gap = The contract of the tool { $tool } is incomplete: { $why }
registry-grab-of-no-tool = The workbench { $bench } hands a click in the view to the tool { $tool }, which is not in the program
registry-two-grabs = The workbench { $bench } names two tools for the same click in the view
registry-unknown-press = The command { $command } presses the button { $key }, which no tool of its workbench has
registry-downstream-of-no-tool = The contract of the tool { $tool } names { $downstream } as the tool of the node downstream, and it is not in the program

## qymcad-tool: faults of a tool's description

tool-key-slot = slot
tool-key-field = field
tool-key-mode = mode
tool-key-choice = choice
tool-key-switch = switch
tool-key-press = button
tool-key-handle = handle
spec-duplicate-key = The { $what } { $key } is declared twice
spec-unknown-key = The { $what } { $key } is named but not declared
spec-no-choices = The mode { $key } has no choices
spec-default-not-a-choice = The default of the mode { $key } is not one of its choices
spec-kept-without-memory = The field { $key } keeps its last value, but the tool keeps nothing between uses
spec-own-field-on-operation = The field { $key } declares a range of its own, but the tool makes an operation, and the range belongs to the operation
spec-op-field-without-operation = The field { $key } names a value of an operation, but the tool makes no operation
spec-field-not-held = The field { $key } names a value the operation holds under none of its choices
spec-field-of-other-kind = The field { $key } names a value of another kind of operation than the tool makes
spec-slot-takes-nothing = The slot { $key } takes nothing: it names no kind of thing, no place and no row
spec-slot-of-none = The slot { $key } takes at most zero items
spec-drag-without-handles = The tool applies on a drag, yet it has no handle to drag and no drag in the view starts it, so it never applies
spec-action-without-slots = The tool applies once its slots are filled, yet none of its slots is required, so it would apply as soon as it is taken
spec-reopens-without-operation = The tool reopens records but makes no operation, so what it reopens could not be changed
spec-words-with-number = The text field { $key } has a number as its default; its text comes from the start of the tool
spec-handle-on-words = A handle drives the text field { $key }, but a drag gives a length or an angle, not text
spec-direction-on-arrow = The handle { $key } is an arrow driving a direction; a direction is turned, and only a ring turns
# A fault of a tool spec: a handle driving each item of a field that is not given per item.
spec-items-of-one-field = The handle drives each value of the field { $key }, which is given once, not for each value of a slot
spec-product-set-too-few = A tool that makes one of several kinds names two kinds at least; a single kind is declared as itself
spec-product-set-twice = A kind is named twice among the kinds a tool makes
spec-product-set-nested = The kinds a tool makes hold another set of kinds

## qymcad-tool: gaps of a tool's contract

contract-other-tool = The contract is written for another tool
contract-no-wrong-picks = The tool takes picks, yet the contract describes no wrong pick
contract-no-typical = The field { $key } has no typical value in the contract
contract-typical-of-no-field = The contract gives a typical value for { $key }, a field the tool does not have
contract-mode-of-no-mode = The contract describes the mode choice { $key }, which the tool does not have
contract-undo-not-one-step = The tool changes the document without exactly one named undo step per Apply
contract-node-not-reopened = Reopened, the tool puts back another kind of node, or none
contract-view-tool-changes = The tool changes only the view or nothing, yet the contract expects the document to change
contract-no-upstream = The tool makes a node, yet the contract describes no change of an earlier node
contract-no-dependency = The tool makes a node, yet the contract describes no later node that depends on it
contract-skip-contradicted = The contract skips a check for a reason that does not hold for this tool
contract-switch-of-no-switch = The contract describes the switch { $key }, which the tool does not have
contract-no-words = The text field { $key } has no text in the contract
contract-words-of-no-field = The contract gives text for { $key }, which is not a text field of the tool
contract-reopened-of-no-field = The contract types a value for { $key } on a reopened record, but the tool has no such field or reopens nothing
contract-press-of-no-press = The contract clicks the button { $key }, which the bar of the tool does not have
contract-item-of-no-field = The contract gives a value per item for { $key }, a field that takes no value per item
contract-held-of-no-slot = The contract fills the slot { $key } with clicks, and the tool has no such slot
contract-sequence-without-slots = The contract gives a run of clicks to a tool with no slot, so a click takes nothing
contract-mode-without-case = The mode choice { $key } has no case in the contract
contract-no-contexts = The tool changes the document, yet the contract describes no context it works in
contract-no-curve-case = The tool takes sketch curves, yet the contract describes no case of the curve kind { $key }
contract-curve-of-no-slot = The contract describes the curve kind { $key }, yet no slot of the tool takes sketch curves

## qymcad-value: codes (names of tools, commands, fields and workbenches)

code-empty = A code cannot be empty
code-bad-start = A code starts with a lower-case Latin letter or a digit, not "{ $found }"
code-bad-char = A code holds only lower-case Latin letters, digits and hyphens; "{ $found }" is not one of them
code-too-long = A code is at most { $limit } characters long
code-reserved = The code { $code } is kept for the program itself. Choose another

## qymcad-plugin-host: why a plugin was not loaded

plugin-refused-no-manifest = The folder holds no manifest.ron, so it is not a plugin
plugin-refused-twice = Another plugin with the id { $plugin } is already loaded, so this one is skipped. Remove one of the two folders
plugin-refused-no-english = The plugin brings no English words, and every language falls back to English. Install a complete build of the plugin
plugin-refused-not-component = The file of the plugin is not a WebAssembly component. Install a build of the plugin made for this program
plugin-refused-imports-unasked = The plugin calls interfaces its manifest does not ask for: { $capabilities }
plugin-refused-imports-foreign = The plugin needs what this program does not provide: { $imports }
plugin-refused-not-granted = The plugin needs permissions that are not granted: { $capabilities }. Grant them in the plugin's row of the settings, or leave the plugin off
plugin-refused-imports-mismatched = The plugin was built for another form of the plugin interface than the version it names. Install a build of the plugin made for this version of the program
plugin-refused-missing-exports = The plugin lacks what every plugin provides: its start, its tools and its workbench answers
plugin-refused-start-faulted = The plugin failed while starting: { $fault }
plugin-refused-start-refused = The plugin refused to start: { $said }
plugin-start-refused-unreadable = The plugin refused to start, and its reason could not be read
plugin-no-engine = Plugins cannot run on this computer. The program works on without them

## qymcad-plugin-host: the manifest

plugin-manifest-malformed = The manifest cannot be read: line { $line }, column { $column }: { $wrong }
plugin-manifest-bad-id = The plugin id { $id } is not of the form vendor.name in lower-case letters, digits and hyphens
plugin-manifest-bad-version = The plugin version { $version } is not of the form major.minor.patch, such as 1.2.0
plugin-manifest-api-not-served = The plugin is built for version { $api } of the plugin interface; this program serves { $served }. Install a build of the plugin made for this version
plugin-manifest-bad-component = The path { $path } leaves the plugin folder or is not a relative path of a file
plugin-manifest-bad-origin = The address { $origin } is not of the form https://host or https://host:port
plugin-manifest-asked-twice = The manifest asks for the same permission twice: { $capability }

## qymcad-plugin-host: what a plugin may be granted

plugin-may-read = May read the document
plugin-may-change = May change the document
plugin-may-show = May show workbenches, commands, tools, panels and cards
plugin-may-reach = May reach the internet addresses its manifest lists
plugin-may-listen = May be reached from this computer on the ports its manifest lists
plugin-may-log = May write to the journal of the program
plugin-may-word = May put its messages into the language of the interface

## qymcad-plugin-host: how a call of a running plugin failed

plugin-faulted = Plugin { $plugin }: { $fault }. It starts afresh on its next call
plugin-fault-out-of-time = The plugin did not answer { $hook } in time and was stopped
plugin-fault-trap-unreachable = The plugin stopped on an error of its own in { $hook }
plugin-fault-trap-out-of-bounds = The plugin crashed in { $hook }: it read or wrote outside its memory
plugin-fault-trap-stack = The plugin crashed in { $hook }: its stack overflowed
plugin-fault-trap-arithmetic = The plugin crashed in { $hook }: a division by zero or a number out of range
plugin-fault-trap-other = The plugin crashed in { $hook }
plugin-fault-answer-state = The plugin answered { $hook } with a tool state that cannot be read
plugin-fault-answer-slot-value = The plugin answered { $hook } with a picked value that cannot be read
plugin-fault-answer-code = The plugin answered { $hook } with a name that is not valid or that it never registered
plugin-fault-answer-phrase = The plugin answered { $hook } with a message whose parts do not nest
plugin-fault-answer-request = The plugin answered { $hook } with a request this program does not carry, or one naming records of the wrong kind
plugin-fault-answer-handle = The plugin answered { $hook } with a handle the program never gave, or one that is gone
plugin-fault-no-instance = The plugin could not be started again
plugin-still-thinking = The plugin { $plugin } is still working on the previous answer. Wait for it to finish
plugin-other-words = A message of another plugin
plugin-hook-unserved = The plugin does not provide this
plugin-state-unwritable = The state of the tool cannot be handed to the plugin
plugin-state-unreadable = The plugin could not read the state of its tool
plugin-reopen-not-carried = This record cannot be reopened by a tool of a plugin in this version of the program
plugin-door-timed-out = The plugin asked for the document, and the window did not answer in time. Run the command again

## qymcad-plugin-host: registering workbenches, commands and tools

plugin-register-too-late = A plugin registers its workbenches, commands and tools only while it starts
plugin-register-unreadable = What the plugin registers as { $code } cannot be read
plugin-register-duplicate = { $code } is registered twice
plugin-register-unknown-bench = The workbench { $code } is not registered by this plugin
plugin-register-missing-icon = The icon { $icon } is not among the files of the plugin
plugin-register-missing-article = The help article { $article } is not among the files of the plugin
plugin-register-needs-write = The tool { $tool } changes the document, but the plugin is not allowed to change the document
plugin-register-unknown-tool = The command runs the tool { $tool }, which the plugin has not registered
plugin-register-contract-not-carried = This version of the program does not take the contract of the tool { $tool } from a plugin

## qymcad-plugin-host: changes of the document by a plugin

plugin-step-name = From { $plugin }: { $step }
plugin-request-unreadable = The request of the plugin cannot be read
plugin-request-not-carried = This version of the program does not carry the request of the plugin
plugin-write-in-hook = The plugin tried to change the document while answering a question; it may change it only from a command or an action
plugin-step-open = The plugin already has a step open and finishes it before it begins another
plugin-step-name-unreadable = The name of the plugin's step cannot be read
plugin-step-expired = The plugin's step stayed open too long and was cancelled
plugin-step-moved = The document changed while the plugin's step was open, so the step was cancelled
plugin-step-gone = The plugin's step is already closed

## qymcad-plugin-host: the network

plugin-net-bad-url = The plugin asked for { $url }, which is not a valid https address
plugin-net-origin-not-asked = The plugin asked for { $origin }, which its manifest does not list
plugin-net-person-refused = The plugin is not allowed to reach { $origin }. It can be allowed in the plugin's row of the settings
plugin-net-too-big = The answer from the network is too large for a plugin
plugin-net-timed-out = The network did not answer in time. Check the connection and try again
plugin-net-failed = { $origin } could not be reached. Check the connection and try again
plugin-listen-port-not-asked = The plugin asked to be reached on port { $port }, which its manifest does not list
plugin-listen-not-carried = This version of the program does not open port { $port } for plugins

## qymcad-gpu: why the graphics card does not draw

gpu-no-adapter = No graphics adapter was found that this window can be drawn on. Most often no graphics driver is installed, or the installed one does not work. Install or update the graphics driver
gpu-device-not-opened = The graphics card could not be opened: { $driver }. Updating the graphics driver may put it right
gpu-samples-unsupported = The graphics card does not draw with antialiasing of { $samples } samples. Choose another antialiasing level in the settings
gpu-device-lost = The graphics driver took the card away: { $driver }. Restart the program; if it happens again, update the graphics driver
gpu-device-destroyed = The graphics card stopped drawing: { $driver }. Restart the program
gpu-out-of-memory = The graphics card ran out of memory: { $driver }. Close other programs that use the card, or hide part of the model
gpu-call-refused = The graphics card refused a drawing call: { $driver }. Report it through Help -> Report a problem
gpu-driver-failed = The graphics driver failed: { $driver }. Updating the graphics driver may put it right

## qymcad-raster: why a picture was not made

picture-empty = A picture of { $width } x { $height } pixels is empty: both sides must be above zero
picture-too-large = A picture of { $width } x { $height } pixels is too large: at most { $most } pixels are allowed
picture-pixels-mismatch = A picture of { $width } x { $height } pixels was given { $given } pixels
picture-unreadable = The file is not a PNG picture this program reads ({ $bytes } bytes)
picture-not-written = The picture of { $width } x { $height } pixels could not be written as PNG
picture-nothing-shown = Nothing is shown, so there is nothing to picture. Show a body first
picture-unfinished = Drawing stopped part way, so the picture was not finished. Try again
picture-not-drawn = No frame of { $width } x { $height } pixels has been drawn yet to take the picture from
picture-card-lost = The graphics card stopped drawing: the processor draws the view now. Restart the program to draw with the card again
window-card-lost = The graphics card stopped answering, and no window opens on another. The program has ended. Work not saved is offered at the next start
picture-card-faulted = The graphics card failed while drawing the picture. Try again; if it happens again, update the graphics driver
free-words = { $text }

## qymcad-viewport: the axis triad beside the navigation cube

viewport-axis-x = X
viewport-axis-y = Y
viewport-axis-z = Z

## qymcad-shell: panels, cards and dialogs

shell-unknown-panel = There is no panel { $panel }
shell-not-in-layout = The panel { $panel } stands in the menu or the middle of the window and cannot be moved, hidden or resized
shell-panel-pinned = The panel { $panel } stays at its own edge of the window
shell-panel-never-hidden = The panel { $panel } cannot be hidden
shell-over-only-top-bottom = Only a panel at the top or the bottom can stand over the view; the panel { $panel } is at the side
shell-unknown-dialog = There is no dialog { $dialog }
shell-contribution-taken = { $contribution } is already registered
shell-panel-taken = A panel { $panel } is already registered
shell-card-taken = A card { $card } is already registered
shell-dialog-taken = A dialog { $dialog } is already registered

## qymcad-settings and qymcad-ui: settings

settings-language-follow = Same as the system

## qymcad-ui: fields, lists and help

field-comes-to = = { $value }{ $unit }
field-path-join = { $outer } -> { $inner }
frame-field-refused = { $field }: { $why }
field-step-down = Decrease by one step
field-step-up = Increase by one step
words-list-more = { $n ->
    [one] and one more
   *[other] and { $n } more
}
help-list-number = { $number }.
help-picture-missing = The picture { $path } cannot be shown

## qymcad-words: joining a list

list-join = { $head }, { $tail }

## qymcad-diag - the run journal, the crash report and the problem report

# A run journal file could not be written, set aside or cleared
diag-journal-not-written = The journal of the run cannot be written. Check that the disk has free space.
# A crash report file could not be written
diag-report-not-written = The crash report cannot be written. Check that the disk has free space.
# Report a problem: the folder for the gathered files could not be created
report-folder-not-made = The folder for the report cannot be created.
# Report a problem: the ticked picture of the window was not gathered
report-missing-screenshot = The picture of the window was not attached.
# Report a problem: the ticked build and machine details were not gathered
report-missing-environment = The details of the build and the machine were not attached.
# Report a problem: the ticked last crash file was not gathered
report-missing-crash = The last crash file was not attached: there is none, or it cannot be read.
# Report a problem: the ticked document was not gathered
report-missing-document = The document was not attached: it has not been saved, or its file cannot be read.
# Report a problem: a file to attach could not be read
report-not-read = The file to attach cannot be read.

## qymcad-fonts - a font file that was not taken

# A font file chosen by the person cannot be read
font-unreadable = The font file { $path } cannot be read. Check that the file exists and the program may read it.
# A font file past the size limit, sizes in whole megabytes
font-too-big = The file { $path } takes { $megabytes } MB; a font file may take at most { $limit } MB. Select a font file.
# A file chosen as a font holds no font face
font-not-a-font = The file { $path } is not a font. Select a TTF, OTF or TTC file.

## qymcad-home - the person's files and resources

# Saving over or removing a resource that is built into the program
home-built-in-kept = { $id } is built into the program and cannot be changed or removed.
home-import-id-held = You already have { $id }: rename or delete it, then import again.
# Saving a resource whose content carries another id than the one asked
home-bytes-not-the-item = The content does not hold { $id }: the id written in it is different. Nothing was saved.
# The reason inside a read, write or remove failure: the data is damaged
home-cause-damaged = the file is damaged
# The reason inside a read, write or remove failure: no permission
home-cause-denied = access is denied
# The reason inside a read, write or remove failure: the name is taken
home-cause-exists = such a file already exists
# The reason inside a read, write or remove failure: no space left
home-cause-full = the disk is full
# The reason inside a read, write or remove failure: nothing at the path
home-cause-not-found = the file or folder does not exist
# The reason inside a read, write or remove failure: any other system error
home-cause-other = the system refused
# The reason inside a read, write or remove failure: a read-only disk
home-cause-read-only = the disk is read-only
# Saving a resource whose id cannot become a file name
home-id-not-a-name = { $id } cannot be used as a file name. Choose a name of letters and digits.
# Writing a folder whose file name points outside it
home-name-leaves-folder = The name { $name } leads outside its folder. Use a name without .. and without a leading slash.
# The system gives the program no per-user folder
home-no-folder = The system gives the program no folder for user files: settings and resources cannot be kept.
# Every numbered name for a new file is taken
home-no-free-name = No free file name is left. Remove or rename old copies and try again.
# Writing to a path that has no folder above it
home-no-parent = The path { $path } has no folder to write into. Choose a path inside a folder.
# Removing a resource that is not among the person's own
home-no-such-resource = { $id } is not found.
# A program of the system (file manager, browser) could not be started
home-os-start-failed = The program { $program } cannot be started. Check that it is installed.
# Removing a resource whose file lies outside its folder
home-outside-folder = { $path } lies outside the folder of resources and is not removed.
# A file or folder could not be read; the cause is one of the home-cause-* words
home-read-failed = { $path } cannot be read: { $cause }.
# A file or folder could not be removed; the cause is one of the home-cause-* words
home-remove-failed = { $path } cannot be removed: { $cause }.
# A resource past its size limit, the limit in whole kilobytes
home-too-big = { $path } is larger than { $kilobytes } KB and is not read.
# A file of a resource folder with an extension given to the kind by mistake (a theme zipped as .zip)
home-wrong-extension = { $path } is not read: files of this folder end in { $wanted }.
# A resource folder holding more files than its kind allows
home-too-many-files = { $limit ->
    [one] { $path } holds more than one file and is not read.
   *[other] { $path } holds more than { $limit } files and is not read.
}
# A file or folder could not be written; the cause is one of the home-cause-* words
home-write-failed = { $path } cannot be written: { $cause }.
# Saving a folder where the kind keeps a file, or a file where it keeps a folder
home-wrong-shape = { $id } has the wrong form: a folder was given where a file is kept, or a file where a folder is kept.

## qymcad-icons - the manifest of an icon theme

# An icon theme manifest that is not RON text
icon-manifest-not-ron = The theme manifest cannot be read: an error at line { $line }, column { $column }: { $wrong }.
# A required field of the manifest is empty; the field is its caption
icon-manifest-empty = The field { $field } is empty. Fill it in.
# A field of the manifest past its length; the translation tag is empty for the manifest's own text
icon-manifest-too-long = { $limit ->
    [one] The field { $field } (translation { $locale }) is longer than one character. Shorten it.
   *[other] The field { $field } (translation { $locale }) is longer than { $limit } characters. Shorten it.
}
# The theme id breaks its character rule
icon-manifest-id-characters = The theme id may hold only lowercase Latin letters, digits, hyphens and underscores, and starts and ends with a letter or a digit.
# A one-line field of the manifest carries a line break or a control character
icon-manifest-control-characters = The field { $field } (translation { $locale }) holds a line break or a control character. Remove it.
# A field of the manifest stacks combining marks over one letter
icon-manifest-stacked-marks = The field { $field } (translation { $locale }) stacks several combining marks over one letter. Remove the extra marks.
# The manifest carries more translations than allowed
icon-manifest-too-many-translations = { $limit ->
    [one] The manifest holds more than one translation. Remove the extra ones.
   *[other] The manifest holds more than { $limit } translations. Remove the extra ones.
}
# A translation of the manifest is keyed by something that is not a language tag
icon-manifest-bad-locale = { $tag } is not a language tag. Write a tag such as en or pt-BR.
# The manifest could not be turned into text
icon-manifest-not-written = The theme manifest cannot be written.

## qymcad-icons - an SVG file of an icon theme that is refused

# The viewBox is not four numbers
icon-svg-bad-viewbox = Line { $line }, column { $column }: the viewBox is not four numbers.
# A DOCTYPE or an entity declaration
icon-svg-doctype = Line { $line }, column { $column }: a DOCTYPE or an entity declaration is not allowed.
# An attribute of an editor's metadata
icon-svg-editor-attribute = Line { $line }, column { $column }: the editor attribute { $name } is not allowed. Save the file as plain SVG.
# A namespace of an editor's metadata
icon-svg-editor-namespace = Line { $line }, column { $column }: the editor namespace { $name } is not allowed. Save the file as plain SVG.
# A viewBox without a positive width and height
icon-svg-empty-viewbox = Line { $line }, column { $column }: the viewBox has no positive width and height.
# An event handler attribute such as onclick
icon-svg-event-handler = Line { $line }, column { $column }: the event handler { $name } is not allowed.
# A CSS @import or url() that reaches outside the file
icon-svg-external-css = Line { $line }, column { $column }: a style loads something from outside the file (@import or url()); this is not allowed.
# A reference outside the file
icon-svg-external-reference = Line { $line }, column { $column }: a reference leads outside the file; only a reference inside it, such as #shape, is allowed.
# An element the policy forbids (script, foreign object, editor metadata)
icon-svg-forbidden-element = Line { $line }, column { $column }: the element { $name } is not allowed.
# No svg root element
icon-svg-missing-root = Line { $line }, column { $column }: there is no svg root element.
# No viewBox on the root
icon-svg-missing-viewbox = Line { $line }, column { $column }: the root element has no viewBox.
# More than one root element
icon-svg-multiple-roots = Line { $line }, column { $column }: the file holds more than one root element.
# The cleaner cannot make the file pass
icon-svg-needs-manual-repair = Line { $line }, column { $column }: the file cannot be cleaned automatically. Correct it in an SVG editor.
# An icon whose viewBox is not square
icon-svg-not-square = Line { $line }, column { $column }: the viewBox of an icon must be square.
# A file that is not UTF-8 text
icon-svg-not-utf8 = Line { $line }, column { $column }: the file is not UTF-8 text.
# Text that is not well-formed XML
icon-svg-not-xml = Line { $line }, column { $column }: the text is not well-formed XML.
# A NUL byte in the file
icon-svg-nul-byte = Line { $line }, column { $column }: the file holds a NUL byte, which no SVG text has.
# Text, CDATA or a reference outside the root element
icon-svg-outside-root = Line { $line }, column { $column }: content stands outside the root element.
# A processing instruction
icon-svg-processing-instruction = Line { $line }, column { $column }: a processing instruction is not allowed.
# An embedded raster image
icon-svg-raster-image = Line { $line }, column { $column }: an embedded raster image is not allowed; draw the icon with vector shapes.
# The root element is another element
icon-svg-root-not-svg = Line { $line }, column { $column }: the root element is { $name }, not svg.
# A javascript: address
icon-svg-script = Line { $line }, column { $column }: a javascript: address is not allowed.
icon-file-too-big = The file is larger than an icon may be.
icon-file-not-text = The file is not text.
# A colour variable not written --name
icon-svg-token-not-dashed = Line { $line }, column { $column }: a colour variable must be written --name.
# A var( without its closing parenthesis
icon-svg-token-unclosed = Line { $line }, column { $column }: var( has no closing parenthesis.
# A colour token without a fallback colour
icon-svg-token-without-fallback = Line { $line }, column { $column }: a colour token has no fallback colour. Write var(--name, #rrggbb).
# var() nested deeper than ten levels
icon-svg-tokens-too-deep = Line { $line }, column { $column }: var() is nested deeper than ten levels.
# An SVG file past the size of its use, the limit in bytes
icon-svg-too-big = { $limit ->
    [one] Line { $line }, column { $column }: the file is larger than one byte.
   *[other] Line { $line }, column { $column }: the file is larger than { $limit } bytes.
}
# The root element is not closed
icon-svg-unclosed-root = Line { $line }, column { $column }: the root element is not closed.
# An entity that is neither one of the five XML ones nor a character reference
icon-svg-undeclared-entity = Line { $line }, column { $column }: an undeclared entity; only the five XML entities and character references are allowed.
# A closing tag with nothing open
icon-svg-unexpected-close = Line { $line }, column { $column }: a closing tag closes nothing.
# A colour token the program does not have
icon-svg-unknown-token = Line { $line }, column { $column }: the program has no colour token { $name }.
# An xml:base attribute
icon-svg-xml-base = Line { $line }, column { $column }: the xml:base attribute is not allowed.

## qymcad-icons - an icon theme package or folder that is refused

# A file of a theme package that inflates far past its packed size
icon-theme-bomb = The file { $path } in the package unpacks to far more than it takes packed. The package is not opened.
# A file of a theme package larger than any file a theme carries
icon-theme-file-too-big = The file { $path } in the package is too large for an icon theme.
# A folder of an icon theme could not be read
icon-theme-folder-not-read = The folder of the icon theme cannot be read.
# The manifest.ron of a theme is not UTF-8 text
icon-theme-manifest-not-text = The file manifest.ron of the theme is not UTF-8 text.
# The manifest.ron of a theme is larger than any manifest
icon-theme-manifest-too-big = The file manifest.ron of the theme is too large.
# A theme without its manifest.ron
icon-theme-no-manifest = The theme has no manifest.ron file.
# A theme package could not be written
icon-theme-not-written = The icon theme package cannot be written.
# A file taken for a theme package whose archive cannot be read
icon-theme-not-zip = The file is not an icon theme package: its archive cannot be read.
# A theme package larger than any package
icon-theme-too-big = The icon theme package is too large.
# A theme package with more files than any theme
icon-theme-too-many-files = The package holds more files than an icon theme can.
# All files of a theme package together unpack past the limit
icon-theme-unpacked-too-big = The files of the package together unpack to more than an icon theme can hold.
# A path in a theme package that climbs out of the theme or is absolute
icon-theme-unsafe-path = The package holds the path { $path }, which leads outside the theme. The package is not opened.

## qymcad-jobs - background work and its end

# The name of a background job: saving a copy for recovery
job-kind-autosave = Autosave
# The name of a background job: writing a file of another format
job-kind-export = Export
# The name of a background job: reading a file of another format
job-kind-import = Import
# The name of a background job: checking placed bodies for interference
job-kind-interference = Interference check
# The name of a background job: opening a project file
job-kind-load = Opening
# The name of a background job: one long calculation
job-kind-question = Calculation
# The name of a background job: loading the exact shapes of imported bodies after an open
job-kind-raise-imports = Loading imported bodies
# The name of a background job: rebuilding the bodies and placements
job-kind-rebuild = Rebuild
# The name of a background job: recognising the faces of a mesh for a preview
job-kind-recognise = Face recognition
# The name of a background job: saving the project
job-kind-save = Saving
# The name of a background job: building the preview of the command in hand
job-kind-trial = Preview
# The name of a background job: looking for and removing the autosaves the program keeps
job-kind-upkeep = Tidying its files
# A job that never ran: the program was closing
job-not-run = { $job }: not started, the program is closing.
# A stop asked for a job that is no longer running
job-not-running = This task is no longer running.
# A stop asked for a job that is all or nothing
job-not-stoppable = { $job } cannot be stopped midway. Wait for it to finish.
# A job ended with an internal error
job-panicked = { $job }: ended with an internal error. Save the document under a new name and report the problem.
# A job stopped at the person's request
job-stopped = { $job }: stopped.

## qymcad-library - parts library and templates

# A category file of the parts library that does not read
library-category-broken = The category file of the library cannot be read.
# A library category given without its folder
library-category-unnamed = A library category needs a folder of its own.
# A file put into the parts library that is not a QymCAD document
library-not-a-bundle = The file is not a QymCAD document and cannot go into the library.
# A library part without a name or a category
library-part-unnamed = The library part has no name or category. Enter a name and choose a category.
# A file taken for a template that is not a QymCAD document
template-not-a-document = The file is not a QymCAD document and cannot be a template.
# A template without a name
template-unnamed = The template has no name. Enter a template name.

## qymcad-scheme - a colour scheme file or change that is refused

# Changing a built-in colour scheme
scheme-built-in-is-fixed = A built-in colour scheme cannot be changed. Make a copy and change the copy.
# A colour scheme given a blank name
scheme-name-empty = The scheme name is empty. Enter a name.
# Every numbered copy name of a colour scheme is taken
scheme-no-free-id = No free name is left for another copy of the scheme. Remove old copies and try again.
# A colour scheme file with neither an id nor a name
scheme-no-id-nor-name = The scheme file has neither an id nor a name.
# A folder given where a colour scheme is one file
scheme-not-a-file = A colour scheme is one file, not a folder.
# A colour scheme file that is not RON text
scheme-not-ron = The scheme file cannot be read: an error at line { $line }, column { $column }: { $wrong }.
# A colour scheme file that is not text
scheme-not-text = The scheme file is not text.
# A colour scheme could not be turned into text
scheme-not-written = The colour scheme cannot be written.
# A shading number of a scheme outside 0..1; the number is named by its caption
scheme-shading-out-of-range = { $what } must be between 0 and 1.
# A colour scheme file past the size limit, the limit in bytes
scheme-too-big = { $limit ->
    [one] The scheme file is larger than one byte.
   *[other] The scheme file is larger than { $limit } bytes.
}
# A colour name in a scheme file the program does not know
scheme-unknown-colour = The program has no colour { $name }. Check the spelling.

## qymcad-settings - choices, the settings file and refused changes

# Binding a key to an action no row declares
hotkeys-no-such-action = There is no action { $action } to bind a key to.
# Settings, autosave interval: the value zero
settings-autosave-off = Off
# Settings, where the buttons of the bar stand
settings-bar-align-centre = In the middle
# Settings, where the buttons of the bar stand
settings-bar-align-end = At the end
# Settings, where the buttons of the bar stand
settings-bar-align-start = At the start
# Settings, lines of buttons in the bar
settings-bar-lines-one = One
# Settings, lines of buttons in the bar
settings-bar-lines-two = Two
# A settings file that does not read and could not be moved aside; factory settings are used
settings-file-broken = The settings file { $path } is damaged and could not be moved to { $aside }. The factory settings are used.
# A settings file that does not read, moved aside; factory settings are used
settings-file-put-aside = The settings file { $path } was damaged and has been moved to { $aside }. The factory settings are used.
# Settings, antialiasing samples
settings-msaa-eight = 8x
# Settings, antialiasing samples
settings-msaa-four = 4x
# Settings, antialiasing samples
settings-msaa-two = 2x
# A change of a setting the program does not have
settings-no-such-row = There is no such setting.
settings-row-not-a-code = The setting { $name } is named so that no tool can read it.
# The settings could not be turned into text for their file
settings-not-written = The settings cannot be written to { $path }.
# Load from a file: the file is not a settings profile
settings-profile-broken = The file { $path } is not a settings profile. Select a file written by Save to a file.
# Load from a file: the file is larger than any settings profile
settings-profile-too-big = The file { $path } is too large to be a settings profile.
# A change of a choice setting to a choice it does not have
settings-unknown-choice = This setting has no choice { $code }.
# A number outside the range of its setting; the reason says the range
settings-value-refused = The value of { $setting } is not taken: { $why }
# A stored number outside its range, put back to the factory value at load
settings-value-reset = The stored value of { $setting } was out of range and is back to the factory value.
# A change of a setting with a value of another kind
settings-wrong-kind = This setting does not take a value of this kind.

## qymcad-threads - the threads of a calculation

# One item of a parallel calculation ended with an internal error; items counted from 1
threads-item-panicked = Item { $index } of the calculation ended with an internal error.
# One item of a parallel calculation got no answer; items counted from 1
threads-item-unanswered = Item { $index } of the calculation got no answer.
# No thread of a calculation could be started
threads-no-thread-started = The program could not start threads for the calculation (requested: { $count }). Close other programs to free memory and try again.

## qymcad-update - why the update check got no answer

# The update site answered with an error status
update-failure-http = The update site answered with error { $status }. Try again later.
# The thread of the update check could not be started
update-failure-no-thread = The update check could not be started. Close other programs to free memory and try again.
# An install that cannot ask for updates itself (a sandbox without network)
update-failure-not-in-this-install = This installation cannot check for updates itself. Update the program the same way it was installed.
# The update site answered with something other than the release record
update-failure-not-our-record = The update site gave an unexpected answer. Try again later.
# The update site did not answer within the time allowed
update-failure-timeout = The update site did not answer in time. Check the network connection and try again.
# The answer of the update site was longer than any release record
update-failure-too-big = The update site answered with too much data. Try again later.
# No network, an address that does not resolve, or a refused connection
update-failure-unreachable = The update site cannot be reached. Check the network connection.

## qymcad-view - the names of standard views

# View cube and status line: a view from a corner of the cube
view-corner = Corner view
# View cube and status line: a view from an edge of the cube
view-edge = Edge view
# View cube and status line: the home view
view-home = Home view
