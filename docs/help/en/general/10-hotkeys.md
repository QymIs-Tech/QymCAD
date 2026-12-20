# Keyboard shortcuts

The full list is in **Settings -> Keyboard**; **Keyboard shortcuts** on the start screen opens it. Keys are
reassigned there too.

![The keys in the settings: the key on the left, what it does on the right.](img/hotkeys.png)

## General

`Esc` cancels a command, `Enter` applies, `Ctrl+Enter` finishes the sketch, part or subassembly,
`Delete` or `Backspace` removes the selection, `F2` renames the selection in the tree, `F1` opens the help on what
is in hand, `Ctrl+Z` and `Ctrl+Y` undo and redo, `Ctrl+S` saves, `Ctrl+Shift+S` saves as. `W` held sees through
the near faces, `V` and `Shift+V` select the face behind or before.

`Esc`, `Enter`, `Delete`, `Backspace`, `F2`, `Ctrl+Enter`, `Space` and `F1` **cannot be reassigned**; the others
can.

`Ctrl+Enter` goes one level up: out of a sketch into the part, out of a part into the assembly, out of a
subassembly into the assembly holding it. The same as the **Finish** button at the top, without taking your
hands off the keyboard. While a command or an array is open it leaves them alone — there `Enter` applies,
and you leave afterwards.

`F2` opens the name right in the tree row — a part, a subassembly, a sketch, a feature, a body or a
datum. `Enter` confirms the name, `Esc` cancels. With nothing selected, `F2` does nothing.

## Per workbench

Workbench keys are a single letter without modifiers, because the other hand is on the mouse. The
same letter means different things in different workbenches: `C` is a circle in Sketch and a chamfer
in Part. There is no confusion: only one workbench is active at a time.

Part: `E` extrude, `Q` cut, `R` revolve, `F` fillet, `C` chamfer, `H` shell, `O` hole, `M` mirror,
`B` box, `Y` cylinder, `D` datum plane, `K` new sketch, `I` measure.

Sketch: `L` line, `R` rectangle, `C` circle, `A` arc, `P` point, `G` polygon, `O` slot, `E` ellipse,
`N` spline, `T` text, `D` dimension, `F` fillet, `K` trim, `M` mirror, `X` construction, `S`
select.

Assembly: `I` insert a component, `N` new part, `U` new subassembly, `J` rigid joint, `D` datum plane.

## The key of a tool pressed again

By default the key of the tool in hand, pressed again, puts the tool down. In **Settings -> Keyboard** choose
**Cycles through its modes** under **A tool's key pressed again**, and the key takes the next mode of
the tool instead: `C` gives the circle by two points, then touching two curves, then by three points, then by its centre
and radius again. The rectangle, the arc and the polygon go through their modes the same way. The status bar names the
mode taken. A mode picked on the options bar is where the next press goes on from, and the tool is taken next time
in that mode; a mode reached by the key is not kept. A drawing tool is not put down this way: with one mode it stays
in hand as it is, and its button clicked again leaves it in the mode it is in. Put it down with `Esc`. A command of
Part or Assembly pressed again is put down under either choice.

## When the cursor is in a text field

While the cursor is in a field — the extrusion depth, a name, the search box — **a letter is typed**:
fields take expressions like `w*2`.

To call a tool straight from a field, **hold Alt**: `Alt+U` instead of `U`.

| Where the cursor is | How to call a tool |
| --- | --- |
| in the scene, in the tree, anywhere outside a field | the bare letter: `U` |
| in a text field | `Alt` + the letter: `Alt+U` |

There is no need to click away to free the keyboard.

`Ctrl+K` opens the command search **always**, including from a field. Space does the same, but only
while the cursor is outside a field — inside one it types a space.

## Reassigning

In **Settings -> Keyboard** click the key of an action, then press the one you want. If it is already
taken in the same workbench, the program says which command has it and asks what to do — see below.

Reassignments are kept in the settings and travel with the profile. A changed key has an arrow
button beside it, "Default key: ...", which returns it; **Reset this section** returns the keys of one area, **Reset
every key to the default** all of them.

Instead of a single key you can press a combination with `Ctrl` or `Shift`: a letter, a digit or `F3`–`F12` —
`W`, `Shift+W`, `Ctrl+Shift+F5`. `Alt` cannot be part of a key: it is what reaches the keys from a text field.
A `Ctrl` combination types nothing, so it works from a text field as it is. On a Mac `Ctrl` here means `Cmd`,
`Alt` means `Option`, and the window writes the keys the Mac way, with the symbols of these keys. A Mac also
takes combinations with its own `Control` key, `Control+J` or `Control+Cmd+J`; they work only on a Mac, and on
another system the window shows such a key crossed out. `Esc` while the window waits leaves the key as it was,
`Backspace` leaves the action without a key.

Some combinations cannot be taken. `Ctrl` with `A`, `C`, `V`, `X`, `Y` or `Z` - with or without `Shift` - is what
a text field takes on every system: selection, the clipboard, undo. The rest depends on the system. On Linux and Windows `Ctrl+H`, `Ctrl+U` and
`Ctrl+W` erase text in a field. On a Mac those are free, but `Cmd+H` hides the program, `Cmd+Q` quits it,
macOS takes `Shift+Cmd+Q`, `Control+Cmd+Q`, `Shift+Cmd+3`, `Shift+Cmd+4`, `Shift+Cmd+5` and
`Control+F3`–`Control+F8`, and in a field `Control+H`, `Control+K`, `Control+U`, `Control+W` erase text while
`Control+A`, `Control+E`, `Control+B`, `Control+F`, `Control+P`, `Control+N` move the cursor. Hover over a
crossed-out key to see why.

When the key is taken, the window offers **Swap** (that command gets the key you are replacing), **Take
it** (that command is left without a key) or **Keep as it was**. The filter above the table finds a command
by a word of its description or by its key. In an interface in another language it also finds a command by
its English name: `mirror` finds Mirror. The command search (Ctrl+K) finds the same way.
