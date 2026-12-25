# qymcad-machining

Layer: 8 workbench

## Owns
The Machining workbench: the work of a part on a machine tool. It is an add-on, off until the person ticks it on the
page of the add-ons; switched on, it is worked in when it is chosen on the path bar (the button of its name), and its
panels "Work plan" and "Tools" and its window "Programs", the ticks of those panels on its page of the settings, its section of the help and its commands come
with it, with no restart. While it is worked in the bodies of the CAD stand aside. It keeps the parts brought in in its own section of the document (`SectionUse::Own`): its
operations of that section - bring bodies in as one step, a mesh as it is among them, bring a part in again, take it out - turn a request
into an operation of the data of the CAM (`qymcad-cam`), the bodies brought in copied by the program as the kernel
saves them. "Bring part in" brings in what is selected at once - bodies, or every body under a part or an assembly - or opens the
window "Bring parts in" (`import_window.rs`): the project as a tree under a search, each body with its picture, its
size and how it stands to the machining, ticked and brought in as one step, or one by a double click or let go over the
view. A part with no body has its sketches that close a contour on rows there: each comes in as a sheet (`sheet.rs`) of
the thickness typed, a real plate the program builds for the copy alone; on it the stock is offered as thick as the
sheet, a contour through it and a pocket halfway (`cuts.rs`). What is ticked is of the document open: another one opened begins with none. What may come in, and what of
the CAD now stands for a part brought in (`sources_now`: a sheet is its sketch's alone, one of several bodies of a part is followed
itself, and one no longer standing is taken for the only body of its part not brought in, when there is one), is read in
one place (`import_rows.rs`), for the window, the selection, a part brought in again and the watch of the plan alike.
The commands that take a sketch - contour, pocket, slot, engraving, V-carving, drilling - stand in the menu of a
sketch's row in the tree of the CAD too (`on_a_sketch`, `command.rs`).
The commands of its bar stand in the groups of the work (`CamGroup`, `command.rs`): prepare, mill, holes, check, output,
library. A command too early at the stage of the work (`stage.rs`: nothing brought in, a part, a setup, an operation)
says why on its button and when pressed (`Workbench::lacks`), and the plan leads on by the buttons of the next step
(`lead.rs`). The round button of the row of a setup makes it the active one, as one step: new work goes into it and "Write
programs" opens the window "Programs" on it. The bytes of its section, as the document stands and as it stood a step
before, are read once for all who ask and remembered with what an operation wrote (`OwnSection`, `kept.rs`). A command
is named and drawn from one head (`CommandHead`): its tool, its button, its rows and the plan that leads on.
The plan is one tree (`plan.rs`): the parts brought in, and the setups, each over its operations and manual steps in the
order they are worked, with columns of the cutter, the time and the state. A double click reopens the tool of a row on
it, on the row of a part takes "Lay part" with its copy (`command::taken`), Enter changes it as one step. A record bears the name typed over its row, or one by its kind and place ("Contour 1",
"Pocket 2"; `named.rs` names a setup, an operation and a tool of the table as an item, one way for all).
What is selected in the plan (`picked.rs`) is worked on by the menu of the right button and by the keys (`menu.rs`):
edited, renamed (F2), copied (Ctrl+D), put into another setup, left out of the work and taken back into it, simulated
from there, its program written, deleted; an entry that would be refused stands greyed with why. A clamp is edited and
deleted, no more. The row of a part whose copy is out of the view - unticked, clamped in another setup - is selected and
deleted as any other. Left out, an operation
stays in the plan and is neither cut, simulated nor written. The path of what is selected stands bright in the view, the
others aside.
The program of an operation is written by `output.rs`: its path laid as a program - the tool of the table it names changed
in (said by its one name, `qymcad_tooling::shown_tool`), the spindle on, turning the way the operation asks, the coolant of the operation on,
the moves, the coolant and the spindle off - written by `qymcad-post` for the controller of the project, one file an
operation, named and numbered by its place in its program (`qymcad_cam::CamSection::program_plans`). The window "Programs" (`programs_window.rs`) says at its top that the Machining is in development (`Workbench::caution`) and shows
every program of the document as a tree (`programs_tree.rs`) - a program over its files, each with its O-number and how it stands in the
folder of programs: written, out of date, never written, refused with why - and beside it, for a program, its name,
its first number and its operations ticked, for a file its text by its numbered lines; a change of a program is a step
of the section (`program_asks.rs`). The folder of programs is chosen once, beside the project file and kept relative
to it; "Write all" writes every program not written or out of date into it by the export's job
(`BenchAsk::WriteInto`), a file shown out of date replaced at once, others of the same names after one question. A
program whose path strikes a clamp or a part, or could not be checked, is refused in words naming its operations, and
written only by "Write with clashes" beside it (`program_writes.rs`). The
files are made off the window's thread under the key of what they are made of, and each is held against the file of its
name on the disk by a second small job (`programs.rs`, `qymcad_home::OnDisk`). The menu of a setup writes its setup
sheet (`setup_sheet.rs`): the sheet of `qymcad_cam::CamSection::sheet` in the person's words, with two pictures of the
setup on its table - from the corner of the home view and from above, its stock, its zero with its axes and offset, and its paths marked
as the view marks them - and a head that names the project, the machine, its controller, the offset, the programs (by the
numbers their files carry, else by the names of the files) and the day, the changes of the cutter counted by the time the
machine says one takes, drawn by the program off the window's thread (`BenchView::picture`) - written as one printable page
(`qymcad_io::write_page`) beside its programs; asked while its paths or pictures are still being made, the sheet waits
(`programs_window.rs`, `SheetNot::Drawing`) under a bar over the plan of how many of them stand, and is written by
itself as they stand (`Workbench::ready`), with no second press; the pictures drawn while the other is still being drawn
are kept with the wait (`DrawnPicture`), as the program hands a picture once. The plan stands as the tree of the CAD: a folder of the
parts brought in, each over its sketches, over a folder of the setups, each over its operations
(`plan.rs`, `PlanFolder`). The ticks of the parts, setups, operations and folders of the plan (`eyes.rs`) leave out of
the view the copy of a part, the stock, the zero and the paths of a setup, the path of an operation, each alone, for
the document open; the tick of a folder turns every row in it; with a setup active the parts, the stocks and the paths
of the other setups are left out whatever their ticks, as setups are clamped in turn in the middle of the table; they change no record and are not saved: a tick is the person's tick of the item of the record,
kept by the one door of the ticks (`BenchAsk::HandShow`) and read back by `SketchEyes::hand_ticked`. A sheet pressed
again while it waits keeps the pictures drawn, one of another setup is refused while it waits; the folder of programs
gone meanwhile lets it go with the words why. The controller is
read off the person's shelf (`BenchView::shelves`), built in or their own; the shelf hands the bytes, read here by the post's one reader of a controller.
After every rebuild the Machining tells a part whose source changed in the CAD - by its recipe, and when the recipe
moved by copying the body and comparing its shape with the copy kept, once for each recipe - or is gone there: said
once, and marked on its row. An operation whose curves, read again from its picks on a sketch, print otherwise - the
sketch changed in the CAD - or no longer read is told the same way on its row; "Take the contour again" in its menu takes them as
they stand.
The rows of the plan say the state of what they stand for (`row_state.rs`): the path ready, being computed, refused, over
an old copy of a part changed in the CAD, cut in a piece an earlier operation let go of (`let_go.rs`, said before Enter
too), its tool striking a clamp or a part, or its path not checked for that and why (`clash_view.rs`,
`qymcad_cam::path_clashes`, derived once off the window's thread and marked on its path), or left out; a setup says the worst of its operations, with why. The menu of a
row over an old copy writes the program by the copy as it is.
A part brought in again carries its operations onto the new copy (`carry.rs`): what each was picked on of the earlier
copy - a flat face, edges, the walls of holes - is looked for on the new one by the resolver of the CAD
(`qymcad_rebuild::name_on`) and the operation taken again from it; what is not found stays on the old copy and its row
says what is gone. The tool "Compare with the CAD" (`compare_tool.rs`, `compare.rs`), in the menu of a part changed in
the CAD, shows on the copy the faces the body lost and moved, lays the body as it is now beside the copy as the copy
lies (`table::on_table`, `ToolLaid`) with the faces it gained and moved, says how many of each, the volume and the sides (`sides::sides_said`, the
one door of the sides of a box in words) before and after and how many operations are carried and how many must be picked again; Enter brings the part
in again with its operations carried.
In the view it lays its own (`Workbench::laid`): the copy of every part brought in, where its part stood in the CAD
when it came, in the colour of that part - one that would stand in another brought in before, or far from it, beside
it, its bottom on the table (`ImportedPart::laid_by`), the copies unticked in the plan taking no room - and the table of the machine under them. A copy stands whatever the CAD does to its part until the part is brought in again.
The tool "Lay part" (`lay_tool.rs`, step `CamStep::LayPart`, read by `lay_tool::lay_asked`) lays one copy where the
person wants it: the copy selected or clicked, two arrows along the X and Y of the table and three rings at its middle
(`MoveGizmo::on_table`), their fields showing where it stands and its turn; a place or a turn typed or dragged lays it
there as one step, a turn about X or Y tipping it over onto another side, resting on the table by its shape as drawn; a
flat face of the copy held clicked (`setup_face::face_picked`) sets it down on that face, its turns put into the fields;
the copy and its outline go with the handles before Enter (`Derived::carried`); fields that say where it stands make
nothing. A part tipped and brought in again rests by its new shape (`carry.rs`). The copies of a pick are read by one door of
`laid.rs` (`whole_copies`, `copy_hit`) for this tool, "Set up", "Find holes" and "Compare". What a click or a value
reads of the triangles of a heavy copy - those near a place, the farthest corner along a way, the outline seen from a
side - it reads through a hierarchy grown once by a job (`copy_index.rs`), not by a walk over all of them.
The tool "Set up" takes the copies selected before it at once, or waits for a click on one - a sketch, or a contour of it
lying on the sheet it cuts, means the copy of its part (`laid.rs`, `sketch_rows.rs`), as in "Find holes": their stock stands around
them as a veil - the kind of stock chosen on its bar: the box of the copies grown by a side, a top and a bottom margin,
each a field at its arrow on a face of the box, the top one offered as none over sheets alone and else as the last
setup of the document that holds a body has it; a box of its own sizes with the height of the parts in it; a round bar
standing up or lying along X or Y, its diameter and length, and how far its top is over the parts while it stands; a body of the CAD clicked; or the rest of a setup before
(`setup_stock.rs`, `setup_sizes.rs`) - with the side the parts are cut from (as in the CAD, turned over, or on a flat
face of a part clicked, its X as in the model or along an edge clicked, either way - `setup_face.rs`), the work zero at one of the 27 points of the box of the stock - a ball clicked
(`setup_zero.rs`) - or at a vertex, a hole, an edge or a face of a part clicked, and the work offset among those the controller has words for, chosen on its bar; Enter makes the
setup as one step,
its three operations of the section (make, change, remove a setup) read from one request by `setups.rs`. At rest
every setup is laid over the view (`Workbench::layouts`): its stock a veil a click passes through to the copy inside -
a box and a bar by their measure, a body by the copy of it standing round the parts as in the CAD, a rest by the block
the setup before leaves at the end of its run (`marks.rs` `stock_shape`, `sim_view.rs` `rest_seen`) -
its zero three arrows of a constant size with their letters and the word its controller writes its work offset by
("G54"), the number of the offset ("Offset 1") where the controller does not read or has no such word.
The tools "Face", "Cut contour", "Clear pocket", "Clear flat areas" and "Cut slot" (one tool of each sort of cut, `cut_tool.rs`) and the tool "Engrave" take their
curves through one door (`taken.rs`), selected before the tool or clicked: a flat face of a copy - its outer loop, for a
pocket with what stands up in it - or edges of a copy, read off the copy the view shows (`chain.rs`), one edge or
one wall of a window, of a recess or of the part standing for the whole loop of the level face it bounds, with the
bosses standing in it for a pocket (`rim.rs`), or - for a contour and a pocket - a wall that bounds no level face, the
round side of a cylinder laid down, standing for the outline of the whole part as the spindle sees it, convex
(`chain.rs` `outline_loops`), a contour offered down through the part and a pocket down to its top, or a curve, a text,
a region or the whole of a sketch of a part brought in, read by `qymcad_ops::sketch_runs` and carried into the frame
of the part. Each tool says what it asks (`CurvesAsk`): a contour the outline of a region and closed runs, a pocket the
region round what stands in it, a facing the outline of the face whose level it goes down to - faces of a copy none of which is
level (round, or standing up), or the copy picked whole, face down to the top of that part (`chain.rs`), its depth at
first the stock over that top, said where another part of the setup stands higher, an engraving and a slot any run; a contour
takes a line of a sketch that does not close too and cuts beside it, an edge that does not close is refused.
The sketches of the parts brought in stand on the copies while the CAD stands aside (`sketch_rows.rs`), carried with
the copy, and each has its row under its part in the plan: its tick shows and hides it as the tree of the CAD does, a
click selects it, a double click opens it.
The depth of a contour and of a pocket stands at an arrow down at the curves, shown from the top of the stock as it
stands now and kept against the chain (`qymcad_cam::HeightRefs`), so a margin changed leaves the bottom where it was
in the part; taken by an edge or a wall it is offered down to the highest level face under it, or through the part,
the shallowest of several windows for a contour, a pocket over parts at unlike levels or depths going down to a bottom of
each part of its own (`cuts.rs::bottoms_each`), told before Enter; a facing is held against every part of its setup; flat areas have no depth, each its own level: every level face of
the part picked that looks up the spindle with nothing of the part over it, or the faces picked alone, with the slice
of the part just over each to keep off (`flats.rs`), and a part hanging over them or another part of the setup beside
them in the way of the cutter is told (`cuts.rs`); a cut deeper than the part stands
where the cutter goes - the face picked, the floor of a pocket of the part, the shelf or the rounding round a boss -
is said to go into the part before Enter, along its leads and its helix as well as its passes, weighed by the shape of
its tip (`swept.rs`); a wall of a contour, a slot or a pocket cut through by a rounded tip is said to keep a foot,
with the overcut or the depth that takes it away (`foot.rs`); the cutter's diameter, the step down and the stepover of
a pocket and of a facing in the box; the side of a contour and of a chamfer turned over by a click on its arrow or chosen in the box (`cut_side.rs`); "Tabs" on the bar of a contour, the number, the width and the height
of its tabs in the box (`tab_fields.rs`), "One way" on the bar of a facing; the stock left on the walls, the finishing
pass of a contour and of a pocket, the width of a slot, the overcut and "Conventional" stand in `wall_fields.rs`; the folded section "Entry and exit" of the box holds
the way down, the leads of a contour, of the walls of a pocket and of flat areas, the relief of inner corners and the run past the edge of a facing (`entry_fields.rs`), and
the place a contour begins at, clicked on its part (`start_pick.rs`); "Clearing" of a pocket - by rings or adaptive, the
stepover called the optimal load while adaptive is chosen - heads the section of the passes (`clear_fields.rs`), and so do "Side passes" of a contour -
one, or to the edge of the stock with the stepover between them (`aside_fields.rs`), which with one pass says before Enter how thick the thin walls are
that stay round it. A group of choices kept by a record - the
coolant, the turn of the spindle (`op_spindle.rs`), the cycle, the ways in and out - is one table (`OpChoice`, `op_choice.rs`). The path is drawn before Enter as
`qymcad_cam::operation_path` computes it (`path_view.rs`, the one path of any operation for the preview, the view at
rest and the program) and `Toolpath::drawn` lays it, in the four colours of a path (cut, rapid, lead, plunge). The
path of the tool in hand is asked of the session's seat of derived values (`draft_seen`) under the key its operation
will have at rest, so it is computed once off the window's thread for its preview and its check alike, and the path
at rest after Enter is the one computed; a path refused is said and Enter makes nothing, nor while it is still being
computed; a part with no setup is said.
Enter adds the cut to the setup chosen as one step, read from one request by `cuts.rs`. At
rest the path of every operation stands in the view beside the setups, drawn as the preview drew it and derived once
by a job of the session under the digest of the operation, its part and its setup (`Paths::seen`), never every frame; the operation
the tool reopened is shown by its preview alone.
The feed along the cut, the feed down into the material and the speed of the spindle stand in the box of every operation
(`op_rates.rs`, one set of fields for the cuts, the engraving and the drilling), read into its record and back. A rate is offered by the material of the setup, the cutter and the machine
(`qymcad_cam::offered_rates`) until the person types it, and again when its field is cleared; what the offer had to give up is said beside it. The
material is chosen on the bar of "Set up" from the libraries of the shelf (`shelved.rs`, the one list of records for the
bars, off the libraries the shelf read when it was loaded: a frame reads none again). The box
stands in sections - the tool, the heights, the passes - laid by one rule for all of them (`op_layout.rs`). The heights
(`op_heights.rs`) are the clearance, the retract - the plane R of a drilling - the feed height and the top of a cut with
what it is measured from, and where a drill returns between holes; a fresh take starts from the usual top and return.
The tool "Drill holes" (`drill_tool.rs`) takes holes of a copy - the wall of a hole or the circle of its rim - read by
`qymcad_ops::holes_along` (`drills.rs`), or points and circles of a sketch on a part and the row of a sketch, read by
`qymcad_ops::sketch_spots` and drilled through the part under each (`sketch_holes.rs`, a lone point as wide as the
cutter; told changed after a rebuild, "Take the holes again" in its menu), feeds one cutter down them - a drill, a spot drill, a countersink, a tap, a reamer, a
counterbore - in the cycle chosen on its bar (by the tool, drill, dwell, peck, chip break, tap, ream, ream with a pause), to
the bottom of the holes, to a width at the top or to a depth, the cutter's diameter, the peck, the pause, the width and
the depth in its box, "Same
diameter" on its bar (`same_diameter.rs`, of the boring and the thread milling as well) taking every hole of the copy,
or every circle of the sketch, of the diameter picked; its row "Drill 1" reopens it. Holes picked on
several copies make a drilling to each copy as one step (`cuts::operations_added`, the request split by
`drills::by_copy` through `cuts::asks_of`); its preview draws every one (`tool_parts::operations_drafted`,
`tool_parts::with_rest`) and Enter waits for the path of each (`tool_parts::checked_each`); "Bore" and "Mill a thread"
do the same. "Find holes"
(`find_tool.rs`) takes a copy, finds every hole drilled from the top of the setup chosen and adds a drilling to each
diameter as one step - a counterbore for the flat step a narrower hole opens under, then the countersinking of the
countersunk holes - the holes left out counted.
The tools "Bore" and "Mill a thread" (`helical_tool.rs`, `helicals.rs`, `HelicalSort`) take holes as "Drill holes" does
and go round them on a helix: a boring with an end mill, the whole hole or its wall, its pitch typed, its finishing pass
switched (`wall_fields::put_finishing`); a thread milling
with a thread mill, in a hole or on a rod as chosen (`THREAD_SIDE`; the rods of the copy by `rods_along` of
`qymcad-ops`), the size, the pitch and the passes typed, the hand chosen; conventional milling switched; their rows
"Bore 1" and "Thread 1" reopen them.
The tool "Engrave" (`engrave_tool.rs`) cuts along its curves (`engraves.rs`) at the depth typed below them; its row "Engraving 1" reopens it, and Enter takes the sketch again as it stands.
The tool "V-carve" (the same `engrave_tool.rs`, `LineSort::VCarve`) cuts the regions its curves close by a cone, each place as deep as its stroke is wide, no deeper than the depth typed; its row "V-carving 1" reopens it.
The tool "Chamfer" (`chamfer_tool.rs`, `chamfers.rs`) bevels the top edges taken by a cone in one pass, outside or inside, from the width and the offset of the point typed; its row "Chamfer 1" reopens it.
Every operation and manual step is put into the setup chosen on the bar of its tool - the active one until another is
chosen, or, for a part the active one does not hold, the only setup that does, said before Enter; one reopened stays in its own - listed and read back by `op_setup.rs`; the groups of the tool and of the
setup are put on the bar of every operation by `op_bar.rs`, the coolant (`op_coolant.rs`) and the turn of the spindle (`op_spindle.rs`, its buttons "M3" and "M4") in a section of its box folded under the tool - not for a drilling nor for holes found, a drill and a tap turning the one way their flutes ask. Where its tool is touched off for the Z zero stands among its heights (`op_zero.rs`): as in the setup, as set, on the faced top or on a face clicked; the choice, the slot of the face, the doubt of a face not bare yet and the words of the program and of the sheet are read there for all of them. The floor of a pocket picked by its face
gives for islands only the holes round which the part stands up; a hole going down into it is passed over, or gone round where "Round windows" is on.
The tool "Clamp" (`fixture_tool.rs`, `fixtures.rs`) puts a strap, a jaw of a vise, a block, a bolt or the copy of a body
by the stock of a setup: it opens on the active setup with a strap over the right edge of the stock, the kind, what it
stands on and the setup on its bar; a click on the stock, the table or any face between puts it there and says what it
stands on - the table, the top of the stock or a face at its height over the table; a body stands where it is drawn.
Its sizes are fields at arrows on its faces (`box_arrows.rs`, shared with the stock of "Set up"), two arrows and a ring
move and turn it; before Enter the plate counts the operations of the setup whose paths strike it
(`fixture_strikes.rs`); Enter puts it as one step, its row under its setup reopens it. Every path of the setup is
checked against its clamps and against the nose of the spindle a machine tells, and the simulation holds the tool
against them. The parts and the clamps of a setup are read once for the
simulation, the check of a path and the preview of a tool (`setup_bodies.rs`).
The walls of a contour are told to the controller by the compensation chosen at its tool (`op_compensation.rs`): in
the computer, in the control, by the wear or by the wear turned round; how it goes from one level of a loop to the next
by the choice beside it (`op_between.rs`): up and down again, or on round the loop; an engraving, a slot and flat areas
take it too; a pocket takes the same choice: up
and down again, or back over its cleared floor.
The tool "Pattern" (`pattern_tool.rs`, `patterns.rs`) cuts the operations selected again at copies in a row, a grid,
round a centre or at the points and circles of a sketch (`pattern_points.rs`; the row says it when they move in the CAD) - parts on one sheet, the pockets of a flange - or once again; the centre is typed or clicked - a hole,
an end of an edge, a point of a face (`pattern_centre.rs`) - and stands in its fields alone; the path of every copy is drawn before
Enter; operations standing one after another are cut each at all its copies, or whole parts one after another - a file
for every copy of each (`CamSection::cuts_in` of `qymcad-cam`); the count of the copies stands on the row of the plan, and the tool taken on operations cut at copies shows
those (`patterns::copies_shown`). "Save as template" in the menu of rows keeps them as a template of operations in a library of the person's
(`templates.rs`); the tool "Apply template" (`template_tool.rs`) lays one on a part, each step on the geometry its rule
finds there - the curves selected, the flat areas of the parts of the setup, the holes of a diameter - the bottom a
cut was offered offered anew there (`cuts::bottom_again`, `surfaces::foot_again`), a depth typed kept; its rows added to the setup as one step, the steps that found nothing said before Enter. "Order by tools" in the menu of a setup puts its
operations in the order of their cutters, saying the changes of the cutter before and after.

The tool "Manual step" (`manual_tool.rs`) picks nothing: words for the machinist typed, the setup they stand in chosen
on its bar, the active one first; Enter puts the step last in the plan, read from one request by `manuals.rs`. Its
row says its words and has no program of its own: the program of the operation it stands by says them ("Before this:
...", past the last operation "After this: ..."). The operations are numbered among themselves, the steps not counted.
The Machining counts the records of its section (`Workbench::section_records`): the parts, the setups, the
operations and the manual steps.

The rows selected are carried in the tree of the plan before or after another row, or onto a setup: the order the work is
done in, as one step. A setup is carried before or after another setup the same way, its rows with it.
A contour runs along the loops picked on every part, in the order the parts were first picked; a pocket
clears the regions of every part, one taking to a part.
The machine and its controller are the project's (`kit.rs`), chosen by the tool "Choose machine" (`machine_tool.rs`):
its two lists, read off the shelf, stand on its bar - a machine or a controller whose id is no code by a digest of
it, one chosen and gone from the shelf by the name its copy tells, else its id - the table of the machine chosen in
the view at once. The Machining
entered with none ever chosen asks for it (`Workbench::entered`); what Enter chose is remembered by the program
(`Remember::AppliedModes`) and goes into a project with its first setup. Enter asks the copy of the machine and of its
controller off the shelf, each read by its kind's reader where it enters; a machine no longer on the shelf writes on
by the copy the project keeps. A project of an older version whose setups have machines of their own is written by them
until one is chosen. The plan leads with the row of the machine, a double click takes the tool. A program is written by
the kit of its setup and held against its machine first (`Machine::refused`, the box of its path as the view draws
it): what does not fit is refused in words, no file offered.
The table (`table.rs`) is as large as the maker says, else as the axes travel, else it reaches past the parts by a
fifth of them, and the bar says which. A setup lies on it where the setup says (`stand_of`): moved by two arrows and
turned by a ring, or by the numbers in the box; the parts stay in the world and the view is seated in the frame of the
table, so on the screen the table stands and the parts, the stock, the zero and the paths move, turn and turn over with
them. What of the stock goes past the table or the travels is said in words and stops nothing. The stand is that of
the active setup at rest while its row is ticked - unticked, the table stands under the middle of the parts shown, so
a part brought in then stands in the middle; with no part ticked, under the parts the active setup leaves in turn
(`PartsSeen`), so the view does not jump -, of the setup a tool works in while it is in hand, before its Enter too; a setup of the other
side is marked in the view only then.

The tool "Simulate" (`simulate_tool.rs`) plays the operations of a setup without a machine, from its start or from the
operation selected: it makes nothing and lays the stock, cut as far as the time it stands at, and the cutter in place of
the copies (`sim_view.rs`), the edges of the copies drawn through the stock, the table under the whole stock. The time is its one field and the line of its bar; the buttons of the bar play, pause and go by moves
and operations; the setup, the speed and "Stop at problems" stand in its box, and what goes wrong on a move is said in
the corner of the view. Its cuts are held against the copies of the parts as the seat of drawings has them: what is cut
into a part is laid red, and a part that does not draw is said to be unchecked; the shank and the holder of the cutter
are held against the stock and the whole tool against the clamps of the setup, the holder drawn with the cutter. The run
starts from the stock of its kind: a round bar, the body of the CAD as drawn, or the rest of the setup before, run first. The run (`qymcad_cam::simulate`) is computed by a job of the session under the digest of what
it is made from, and it takes the paths the view shows as they are; only the tiles of the stock a step changed are meshed again, side by side on the threads of the program; the run asked before another one is
let go. `derived.rs` is the one reading of a value computed so - ready, waited for or refused - for the paths and for
the run.

"Colours" in the box of "Simulate" (`sim_colours.rs`) colours the stock by what is left on the parts within the
tolerance typed: material left, within it, cut into, with the legend and the greatest values at the end of the work in
the corner of the view; the comparison is `qymcad_cam::PartsCompared`, worked out in the job of the session and laid tile by tile
(`sim_tiles.rs`).

"What is cut" of a pocket and of a roughing (`op_cuts.rs`) - all of it, or only what is left. An operation by the rest
is asked for with the stock the worked operations before it in its setup leave (`stock_found`, a value of its own in the
seat, `setup_work.rs`), and only its key holds the keys of those operations in their order (`PathKeys`).

An operation is cut with a tool of the table of its section, chosen on its bar from a live list (`tools.rs`): a fresh
tool of the diameter typed, a tool of the table as it is, or a cutter of a library of the shelf copied into the table
under the next number, where it came from kept; a reopened operation opens on its own tool.
The panel "Tools" (`tool_table.rs`) shows the table, each tool one folded card "T1 Flat end mill 6 mm, 2 flutes": it
reads its cutter, what it is made of, where it came from and what cuts with it, takes its number, its place in the
changer (the operation of the section "tool-number"), and bears its buttons: "Take out of the table" for a tool no
operation cuts with (the operation "tool-remove") and, for a tool copied from a library, "Update from the library",
its cutter copied again as the library of the shelf holds it now (the operation "tool-update", one change of the tool
for every operation naming it); the buttons send the codes `tool-update-<id>` and `tool-remove-<id>`, read by
`tool_table::button_asked`. The card of a
cutter holds its holder too (`cutter_card.rs`): how many steps and the height and the diameters at the bottom and the
top of each, the same fields as the card of a holder of the library (`holder_card.rs`); a step added copies the top
one, or a usual collet chuck. Under **Own feeds and speeds** the card of a cutter keeps its presets
(`preset_card.rs`): the stock each is for, its speed, its chip and its plunge, a preset added and removed by buttons.

The window "Libraries" (`library_window.rs`) has six tabs: the cutters, the holders, the materials, the templates of
operations, the machines, the controllers. The first four are one desk (`library_desk.rs`, `RecordDesk`) over the libraries of the shelf: one bar of
buttons over it, a button that may not be pressed now greyed with its reason; the libraries on the left, their records
in a table under a search in the middle, its columns headed by the kind of the record (`CardRecord::HEADS`) and
ordered by a click on a head, the card of the record shown on the right, a size not known an empty field, its fields named by the kind of
the record (`CardRecord`: `cutter_card.rs`, `holder_card.rs`, `material_card.rs`, `template_card.rs` - its steps read, its name changed); the card of a cutter is headed by its drawing in its holder, the pieces the simulation draws (`ToolReach::pieces`). A built-in record is read; a copy of it goes into a library of the
person's and is edited there, the changes held until "Write" writes every changed library. A record is taken for the
operation in hand (`ToolRequest::Choose`), and a cutter put in place of a tool of the project in every operation that
cuts with it, as one step (the operation of the section "tool-replace"). Under the card of a cutter of the person's
the holders of every library are listed, and the button beside one puts the cutter in it, to be written. A library
begun or a record copied is listed and shown once the shelf holds it, unless the person picked another meanwhile: a
write the disk refuses leaves the card and the library listed where they stood. A library put in, edited or taken
out of the folder by hand shows as it is in the open window; one taken out goes with what was changed in it.
"Import..." brings a library file the person chooses into their folder (`ShelfAsk::Import`, the program asks for the
file); "Export..." writes the file of the library listed, as the shelf holds it, into a folder they choose.
Its tabs of the machines and of the controllers (`kit_window.rs`, one for each `KitKind`) list the files of the shelf
of their kind; a file is edited by a card of fields - of a machine `machine_card.rs`, the nose of the spindle one
cylinder in two fields, the time of one change of the cutter; of a controller `controller_card.rs`, its everyday
fields - each field put by `Machine::rewritten` or `Controller::rewritten`, the parts drawn by the one door of a card,
`card_fields::part_rows`; a switch over the card shows the whole text of the file in its place; a built-in
one is read, a copy of it (`kit_text.rs`) is the person's own and is edited in place, written, deleted after a
question, and beside the text stands the program of an operation of the plan as that text writes it, or why it is
refused, made by a job of the session (`kit_sample.rs`). What is typed and not written is kept by file while the program runs.
The cuts over a surface - "Rough 3D", "Waterline", "Parallel", "Project" and "Pencil" - are one tool of five sorts
(`surface_tool.rs`): one table of what each is called by (`surface_sorts.rs`), one of the numbers and the choices of its
box (`surface_fields.rs`). A part is taken whole by a click on any place of it, a drawing by its curves. The path at rest,
the preview, the run of the setup and the check against the part read one mesh of a part (`surfaces.rs`, `meshes_of`,
`FinestCuts`), drawn as finely as the finest cut over it asks, and the surface those meshes make in a setup, laid once by a job. The steps of undo of the section are named in one table
(`cam_step.rs`).

## Doors
- `MachiningBench::new`, `MachiningBench` - the workbench, as the program's list of built-in workbenches holds it
- `CODE` - the code of the Machining: its workbench, settings, panels and section of the document are kept under it

## Must not
- depend on another workbench, the session, the shell or egui: what it reads comes through `BenchView`
- change the document itself: every change is an operation request
- take the window from the CAD by itself: it is active only when chosen
