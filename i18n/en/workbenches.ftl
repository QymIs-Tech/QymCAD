### The words the Sketch, Part and Assembly workbenches name and the other files of this folder do not hold.

## qymcad-sketch

# A name the Sketch workbench declares is not a valid one: a fault of the program, shown when the workbench list is built.
# The name of a diameter or a radius dimension in the list of constraints.
con-name-diameter = Diameter
con-name-radius = Radius
# Angle dimension: the way of measuring next to "by 3 points".
sk-angle-two-lines = by 2 lines
# Angle dimension by 3 points: after point A, then after the vertex.
sk-angle-pick-vertex = Point A is picked — click the vertex of the angle
sk-angle-pick-end = The vertex is picked — click point C
# Paste with nothing copied.
sk-paste-nothing-held = There is nothing to paste: copy sketch geometry first
# Linear pattern: the switch that adds a second row direction.
sk-pattern-second-direction = Second direction
sk-pattern-along-line = Along a line
sk-pattern-pick-line = Select a line for the direction
sk-path-pick = Click the path: a curve, and every curve joined to it
sk-path-fill-whole = Whole path
sk-path-fill-spacing = Spacing
sk-path-turn = Turn along the path
# The caption of a dimension drawn on the sheet: a length, a radius, a diameter, an angle, a gap between the edges of
# two circles; a reference dimension shows its caption in brackets.
sk-dim-caption-length = { $value }
sk-dim-caption-radius = R{ $value }
sk-dim-caption-diameter = Ø{ $value }
sk-dim-caption-angle = { $value }°
sk-dim-caption-edge = T { $value }
sk-dim-caption-reference = ({ $caption })
sk-dim-caption-led = { $lead } = { $caption }

## qymcad-part

# The ask of a slot that takes a body (mirror, patterns, move).
part-pick-body = Pick a body
part-pick-features = Or pick features in the tree to repeat them on the body
# A pick on a part other than the one being edited (pattern edge, revolve axis, datum).
part-element-other-part = This belongs to another part. Pick an edge, a face or a vertex of the part being edited
# A fillet, chamfer or other finish holds elements of one body only.
part-pick-other-body = This is on another body. Pick edges or faces of the same body as the ones already picked
# Linear pattern: switches, the direction along an edge and the edge ask.
part-array-second = Second direction
part-array-third = Third direction
part-along-edge = Edge
part-array-pick-edge = Pick the edge to step along
msg-up-to-faces-one-body = Hold Shift to add faces of one body only, up to a face; a plain click picks another target instead
# Extrude: the extent that ends at a face, and its ask.
cmd-to-face = Up to a face
cmd-along-face = Along a face
cmd-walls = Walls
cmd-walls-straight = Straight
cmd-walls-normal = Normal to the face
part-pick-face-up-to = Click the face the extrusion goes up to
# Thread: switches that replace the standard values with own ones.
# Measure: two items that give no distance and no angle.
m3-no-value = There is no number for this pair: a curved edge, for example, has no single distance. Pick vertices, straight edges or flat faces
# Measure: the two items picked, first and second.
m3-pair = { $first } - { $second }
# Measure: the run from the first point to the second along X, Y and Z.
m3-delta = Δ { $dx } / { $dy } / { $dz }
# Sketch on a face of another part while "In context" is off.
part-sketch-needs-in-context = This face belongs to another part. Turn on "In context" in the path bar to sketch on it
part-axis-needs-in-context = This edge belongs to another part. Turn on "In context" in the path bar to take it as the axis
part-face-needs-in-context = This face belongs to another part. Turn on "In context" in the path bar to take it
part-body-needs-in-context = This body belongs to another part. Turn on "In context" in the path bar to take it
# The title of a properties card the Part does not know.
part-card-unknown = Unknown properties card
# Faults of the program in what the Part workbench declares, shown when the workbench list is built.
workbench-bad-article = The help article path "{ $path }" is not valid. This is a fault of the program.
workbench-bad-binding = The default key "{ $text }" is not a key. This is a fault of the program.
workbench-bad-action = The command "{ $code }" names no action. This is a fault of the program.
workbench-no-row = No command takes the tool "{ $tool }", whose head its command gives. This is a fault of the program.
workbench-bad-section = The help section "{ $name }" is not valid. This is a fault of the program.
workbench-bad-setting = The setting "{ $name }" has no valid range. This is a fault of the program.
part-bad-groove = Part: the thread groove of the standard { $standard } is not a closed profile. This is a fault of the program.

## qymcad-assembly

# Faults of the program in what the Assembly workbench declares, shown when the workbench list is built.
# Drag and move of a component: why nothing moves.
asm-drag-drives-joint = The joint placing this part does not follow the drag: its motion is set by a formula, or the pointer has not moved yet. Drag farther, or change the values of the joint
asm-drag-held = This part does not move: it is grounded, or it lies outside the assembly being edited. Release the grounding or step into its assembly
asm-gizmo-joint-holds = The joint placing this component leaves it no free motion. Change the values of the joint to move it
# A plane pick that is not a known plane (mirror and other tools that take a plane).
asm-plane-not-flat = This face is not flat, or the plane is not built yet. Pick a flat face or a datum plane
# Interference check while it runs.
asm-interference-measuring = Checking for interference...
# Insert component: the tool that names the part a copy copies.
insert-pick-copy = Click the part that is a copy
insert-pick-source = Click the part it should copy
insert-not-a-copy = This part is not a copy of another part. Click a part brought in as a copy
# Component pattern: switches and axis choices.
comp-create-clones = Create clones
comp-create-clones-hint = On: every copy follows each change of the source part. Off: every copy is a part of its own and is edited apart.
comp-second-direction = Second direction
comp-third-direction = Third direction
dir-x = X
dir-y = Y
dir-z = Z
# Joint: the first anchor.
jt-pick-anchor-a = Pick an anchor on the first part
# Joint: the degrees of freedom, the switch that fixes each and the value it is fixed at.
j-lock-first = Fix degree of freedom 1
j-lock-second = Fix degree of freedom 2
j-lock-third = Fix degree of freedom 3
j-reads-length = { $value }
j-reads-angle = { $value }°
j-fault-said = { $said } { $hint }
j-limit-of = { $what }: min
j-drive-first = Degree of freedom 1
j-drive-second = Degree of freedom 2
j-drive-third = Degree of freedom 3
# Joint animation with nothing to play.
j-anim-no-range = This motion has no range to play: the joint does not move here, the part is not built, or the limits leave no room. Check the kind of the joint and its limits
# Joint being edited: the words of each end, tagged A or B, as both ends show at once.
j-axis-pick-a = Pick an edge or a face the axis of anchor A follows
j-axis-pick-b = Pick an edge or a face the axis of anchor B follows
j-axis-auto-a = Automatic axis (A)
j-axis-auto-b = Automatic axis (B)
j-roll-90 = 90°
j-point-a = Point (A)
j-point-b = Point (B)
j-turn-a = Turn (A)
j-turn-b = Turn (B)
j-offset-x-a = Offset X (A)
j-offset-y-a = Offset Y (A)
j-offset-z-a = Offset Z (A)
j-offset-x-b = Offset X (B)
j-offset-y-b = Offset Y (B)
j-offset-z-b = Offset Z (B)
# Joints panel: rows of the lists and group titles.
jp-stop-of-slot = { $stop } — { $slot }
jp-part-row = { $name }
jp-conn-row = { $name } — { $part }
jp-mate-row = { $name }
jp-mate-kind-parts = { $kind }: { $parts }
jp-mate-kind-parts-ratio = { $kind }: { $parts }; { $what }: { $value }
jp-parts-joined = { $a } <-> { $b }
jp-rule-said = { $name }: { $said }
