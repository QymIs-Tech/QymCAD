### Error messages. The core reports a CODE; these are the words for it.
### { $name } placeholders carry data from the core — keep them, they are not decoration.

## Operation failed in the geometry kernel.
## The hint in parentheses is the usual cause — it saves a support round-trip.

## The operation needs the real OCCT kernel (a stub answered).
## The user normally never sees these — they mean the build has no kernel.

## Inputs that are missing or stale

## Reference planes

## Values that make no sense

error-surface-does-not-close = The surface does not match the opening: { $n } edges are left unpaired. The boundaries differ — build the patch on the same edges that bound the face being replaced

## Threads and augers

warn-edges-dropped = { $dropped } of the { $asked } edges could not be taken and are left sharp; the rest are done — double-click the node to pick other edges or another size
warn-ref-found-by-place = A reference of this step was not found by its name: it was taken by its position, or as the other piece of the face it was cut from — check that the right face or edge is taken, then press Accept in the properties, or pick it again
warn-import-kept-as-it-came = The body brought in from the file did not pass the checks and could not be repaired, so it is kept exactly as the file holds it; an operation on it may refuse — open the file in the program that made it and export it again, or check its tolerance
warn-built-stepped-back = Built a hair short of its size, by no more than 0.001%: at exactly this size a face disappears whole — if the exact size matters, make it slightly smaller than that face

## Isolation: a part owns its geometry

## Results that are empty

## Assembly

## Expressions

error-expr-unknown-char = Unknown character «{ $what }»
error-expr-unknown-fn = Unknown function «{ $what }»
error-expr-unknown-name = unknown name: { $what } — there is no such parameter
error-expr-needs-one-arg = { $what }() takes one argument
error-expr-needs-two-args = { $what }() takes two arguments
error-expr-expected-paren = Expected «)»
error-expr-expected-paren-after-args = Expected «)» after the arguments
error-expr-unexpected-token = Unexpected token { $what }
error-expr-unexpected-end = the expression ends too early: a number or a name was expected
error-expr-trailing-input = Trailing input at «{ $what }»
error-expr-not-a-number = The result is not a number (division by zero?)
error-expr-too-deep = The formula nests deeper than { $limit } levels — parentheses, functions, signs or powers inside one another

## A message from the kernel itself — passed through untranslated: it is diagnostics, not prose.

io-iges-read-failed = IGES: the file cannot be read ({ $v })
io-iges-not-iges = This is not IGES: the file has none of the sections IGES is made of
io-iges-no-curves = IGES: the file holds neither surfaces nor curves that can be shown
io-obj-read-failed = OBJ: the file cannot be read ({ $v })
io-obj-bad-line = OBJ: line { $v } could not be read
io-obj-bad-index = OBJ: a face on line { $v } refers to a vertex that is not there
io-obj-no-faces = OBJ: the file holds no face
io-obj-no-triangles = OBJ: there is nothing to write
io-obj-write-failed = OBJ: writing failed ({ $v })
io-obj-not-finite-line = OBJ: the value on line { $v } is not a finite number ({ $w })
io-ply-read-failed = PLY: the file cannot be read ({ $v })
io-ply-not-ply = This is not PLY: the file does not start with a PLY header
io-ply-bad-header = PLY: the header could not be read
io-ply-truncated = PLY: the file ends before its header says it should
io-ply-bad-index = PLY: a face refers to a vertex that is not there
io-ply-no-faces = PLY: the file holds no face
io-ply-no-triangles = PLY: there is nothing to write
io-ply-write-failed = PLY: writing failed ({ $v })
io-ply-not-finite-line = PLY: the value on line { $v } is not a finite number ({ $w })
io-ply-not-finite-vertex = PLY: a coordinate of vertex { $v } (byte { $w }) is not a finite number ({ $x })
io-gltf-read-failed = glTF: the file cannot be read ({ $v })
io-gltf-not-gltf = This is not glTF: the file holds no description of a scene
io-gltf-truncated = glTF: the binary file is cut short
io-gltf-bad-node = glTF: a node of the scene refers to something that is not there
io-gltf-no-positions = glTF: a mesh carries no vertex positions
io-gltf-bad-index = glTF: a triangle refers to a vertex that is not there
io-gltf-bad-accessor = glTF: the mesh data is described wrongly
io-gltf-no-buffer = glTF: the file lacks the binary part it names
io-gltf-bad-buffer = glTF: the embedded data cannot be decoded
io-gltf-missing-buffer = glTF: its data "{ $v }" is not beside the file
io-gltf-no-meshes = glTF: the scene holds no mesh
io-gltf-no-triangles = glTF: there is nothing to write
io-gltf-write-failed = glTF: writing failed ({ $v })
io-gltf-not-finite = glTF: item { $w } of accessor { $v } (byte { $x }) is not a finite number ({ $y })
io-3mf-read-failed = 3MF: the file cannot be read ({ $v })
io-3mf-not-3mf = This is not 3MF: the file is not a package archive
io-3mf-no-model = 3MF: the package holds no model
io-3mf-bad-model = 3MF: the model is described wrongly
io-3mf-unknown-unit = 3MF: an unknown unit "{ $v }"
io-3mf-bad-transform = 3MF: a transform is written wrongly
io-3mf-no-object = 3MF: the model refers to object { $v }, which is not there
io-3mf-bad-index = 3MF: a triangle refers to a vertex that is not there
io-3mf-no-meshes = 3MF: the model holds no mesh
io-3mf-no-triangles = 3MF: there is nothing to write
io-3mf-write-failed = 3MF: writing failed ({ $v })
io-3mf-not-finite-line = 3MF: the value on line { $v } is not a finite number ({ $w })
io-amf-read-failed = AMF: the file cannot be read ({ $v })
io-amf-not-amf = This is not AMF: the file holds no AMF markup
io-xml-too-deep = The file is nested deeper than { $v } levels and is not read
io-amf-unknown-unit = AMF: an unknown unit "{ $v }"
io-amf-bad-vertex = AMF: a vertex is written wrongly
io-amf-bad-triangle = AMF: a triangle is written wrongly
io-amf-bad-index = AMF: a triangle refers to a vertex that is not there
io-amf-bad-constellation = AMF: a constellation is described wrongly
io-amf-no-object = AMF: a constellation refers to object { $v }, which is not there
io-amf-no-meshes = AMF: the file holds no mesh
io-amf-no-triangles = AMF: there is nothing to write
io-amf-write-failed = AMF: writing failed ({ $v })
io-amf-not-finite-line = AMF: the value on line { $v } is not a finite number ({ $w })

io-stl-read-failed = STL: the file cannot be read ({ $v })
io-stl-truncated = STL: the file ends before the triangles its header counts
io-stl-bad-facet = STL: a facet could not be read
io-stl-no-faces = STL: the file holds no triangle
io-stl-no-triangles = STL: there are no triangles to export
io-stl-too-many-triangles = STL: too many triangles
io-stl-write-failed = STL: writing failed: { $v }
io-stl-not-finite-line = STL: the value on line { $v } is not a finite number ({ $w })
io-stl-not-finite-triangle = STL: a coordinate of triangle { $v } (byte { $w }) is not a finite number ({ $x })

io-svg-empty-sketch = SVG: the sketch is empty
io-svg-too-deep = SVG: the drawing is nested deeper than { $v } levels and is not read
io-svg-write-failed = SVG: writing failed: { $v }
io-dxf-empty-sketch = DXF: the sketch is empty
io-dxf-write-failed = DXF: writing failed: { $v }
