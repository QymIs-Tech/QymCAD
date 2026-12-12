# qymcad-select

Layer: 5 view

## Owns
What the person has selected, and the one door that changes it. It owns the selected thing as a stable reference
(`Picked`: an item of the document by its id and, for a face, an edge or a vertex, a `SubRef` holding the body and the
topological name, never a place in a list, because a list is renumbered by the next rebuild), and where on it the click
stood when that matters to the tool taken next (the middle of a line); the selection itself (`Selection`: the picked
things in the order they were picked and the anchor a range runs from, its fields private), changed by the tree, the 3D
view, the sheet of a sketch and a list through the same door (replace, add, toggle, range, clear); the one table from
the held Shift and command keys to that change for each kind of place; the check after every change of topology that
drops what no longer exists (gone, not built, split, merged into a neighbour) and says why for each; and the hand-over
of a selection to the tool taken next, split into what the tool's wish takes and what it leaves, with the words for
what was left.

## Doors
Reading and changing the selection:
- `Selection::apply`, `SelectionChange`, `SelectionChange::of`, `SelectionOp`, `SelectionOp::ALL` - the only writer:
  an operation (replace, add, toggle, range, clear) over the things it applies to
- `RowOrder`, `NoRows` - the order of the rows of a place a range is cut from; a place with no rows (the 3D view, the
  sheet of a sketch)
- `Selection::items`, `Selection::anchor`, `Selection::contains`, `Selection::is_empty` - the picked things in the
  order they were picked, where a range runs from, whether a thing is selected, whether nothing is
- `Selection::places` - where on the things selected the clicks that picked them stood, for those whose place means
  something

What one selected thing is:
- `Picked`, `Picked::whole`, `Picked::element` - one selected thing: a whole item of the document, or a face, an edge
  or a vertex of a body
- `SubRef`, `SubRef::on`, `SubRef::of`, `SubRef::face`, `SubRef::edge`, `SubRef::vertex`, `SubRef::body` (`None` for an element of what a workbench lays), `SubRef::kind`, `SubRef::name` - an
  element of a body held by its topological name, never by an index
- `PlacedPick`, `PickedAt` - a thing of the selection and where on it the click stood (the middle of a line)

Modifier keys:
- `selection_op`, `SELECTION_KEYS`, `KeyRow` - the one table from the keys held during a click in a kind of place to
  the change it makes
- `Modifiers`, `Modifiers::NONE`, `Modifiers::SHIFT`, `Modifiers::COMMAND`, `Modifiers::BOTH`, `Modifiers::ALL`,
  `Modifiers::adds`, `Shift`, `Command` - the modifier keys as the selection reads them: Shift, and Ctrl or Cmd as the
  command key; whether a click adds to what is picked
- `PlaceKind`, `PlaceKind::ALL` - the kind of place a click selects in: the tree, the 3D view, the sheet of a sketch,
  a flat list of a panel

After a change of topology:
- `Selection::revalidate`, `Dropped`, `DropReason` - drops every selected thing that no longer exists and gives each
  with its reason, said as a phrase with its tone
- `Picked::fate` - why one thing no longer exists, by the same judge, for a thing held outside the selection (a slot of
  the tool in hand)

Handing the selection to a tool:
- `Selection::for_tool`, `ToolStart`, `ToolStart::left_said` - the selection split for the tool taken next: what it
  takes at once, what it leaves, and the words for what it left
- `Accepts` - the wish of a tool that decides what it takes of a selection

## Must not
- depend on egui, eframe, wgpu or `qymcad-words`
- depend on the pick: a tool's wish comes in as the trait `Accepts`
- keep a selection by list position: a pick holds an id and a name
- change a selection outside `Selection::apply`
- keep a dropped pick in silence: `revalidate` returns each with its reason
- change the document
