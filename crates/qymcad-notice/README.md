# qymcad-notice

Layer: 5 view

## Owns
What the program tells the person outside a field, and the one door it goes through. A notice is a phrase with its
tone, and the tone belongs to the code that produced the message, never to the place that shows it (the `Notice` type
and `Notice::of`, which takes both from a `Said` value, are `qymcad-phrase`'s, handed on from here). `NoticeBoard` is
the one door: every message is said on it with its `Source` (the document, the tool in hand, the rebuild, a file, a
window, the program, a step the tool applied). The frame opens a new event at each action of the person. The board
keeps what that action said ordered by tone, so a lower tone said later never hides a higher one, and a step's own words
take the place of the document's plain word for that step. It gives the status line (what the last rebuild said
when it ended after the action's words, else the heaviest notice of the latest action, kept while an action says
nothing), the line of the last rebuild on its own, and a history bounded at
`HISTORY_LIMIT` for the faults window, with a running count so a reader finds what was said since it last looked. The
crate also holds three rules: what a node of the tree says (`node_notice`: the heavier of its error and its warning,
so the tree, the properties and the faults window agree), what the end of a rebuild says (`rebuild_said`: one notice
per run whichever way it ended, with the failed nodes and the references found by place), and the list of every fault
of a document and of its rebuild for the faults window and its badge (`faults`, remembered until the document or its
derived data change). Among those faults it finds the components grounded inside a sub-assembly that a joint moves.

## Doors
- `NoticeBoard`, `NoticeBoard::new`, `NoticeBoard::say`, `Source`, `Source::ALL` - the one door: tell the person a notice, filed by who says it
- `NoticeBoard::new_event`, `NoticeBoard::event`, `EventNo`, `EventNo::number` - open a new event at each action of the person, and the number of the current one
- `NoticeBoard::status` - the status line: what the last rebuild said until the next action says something, else the heaviest notice of the latest action, or what the line showed before when that action said nothing
- `NoticeBoard::rebuild_ended` - says how a rebuild ended, from its report: the notice of `rebuild_said` on the rebuild line, or "Done" when the rebuild built something, had nothing to say, and nothing but the rebuild spoke since the last one ended
- `NoticeBoard::rebuild_line` - what the last rebuild said, whichever action it ended in
- `NoticeBoard::last_event` - everything the latest action said except the rebuild, heaviest first, for a check to read by key and tone
- `NoticeBoard::history`, `Told`, `HISTORY_LIMIT` - everything said, oldest first and bounded, each with its source and its action, for the faults window
- `NoticeBoard::told`, `NoticeBoard::told_since` - how many notices were ever said, and what was said after a count a reader remembered
- `node_notice`, `NodeHealth` - the one rule of what a node of the tree says, over its error and its warning
- `rebuild_said` - the one rule of what the end of a rebuild says, read from the rebuild's report, before it goes to the board through `NoticeBoard::rebuild_ended`
- `faults`, `FaultCache`, `FaultRow`, `FaultSource` - every fault of the document and of its rebuild with its notice, heaviest first, remembered per document content and derived revision, the revision after one without a fault checked by what was written since; a row says where it comes from (the document check, a value, a node, the assembly, what opening the file left out) so a click leads there
- `grounded_inside_moving` - the components grounded inside a sub-assembly that a joint moves in its parent, said in the faults and under the grounding list of the mates

## Must not
- depend on egui, eframe, wgpu or `qymcad-words`
- turn a phrase into text or a tone into a colour or an icon: the words crate and the UI do that at the edge
- let the place that shows a message choose its tone
- let a lower tone said later in an action hide a higher one
- keep an unbounded history
