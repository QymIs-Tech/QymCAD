# qymcad-mesh

Layer: 1 geometry

## Owns
Triangle meshes: what the kernel hands back for a body, what a mesh file brings in and what the screen draws. `Mesh` has private fields and one constructor, `Mesh::new`, that refuses an index out of range or a coordinate that is not finite, so no later reading can panic or meet NaN; it may carry the surface's own normal at every vertex. `Built` is a body's mesh with its faces and edges, each carrying a name of the kernel's choosing as a type parameter, so this crate knows nothing of the naming. It lays a box, a field of heights and a body turned about Z as closed meshes with no kernel behind them. On a mesh the crate reads the volume and the box, places triangles in space with their normal, area and centroid, groups triangles into faces (given by the kernel or grown by angle) and lays a face's outline flat, computes the shading normals (at corners with a crease angle, at vertices), moves a mesh by an affine map (a mirror turns the winding over), joins several meshes into one, cuts the closed cap of a plane section, cuts a mesh by a plane into two meshes closed at the cut, simplifies within a deviation and reads what a cylindrical face or a rim says (radius, hole or shaft, which way it runs). It owns the one triangulation of a polygon with holes and the laying of a polygon in space onto its own plane, the one weld of points in space, the one hierarchy of boxes a ray, a reach and a cutter are answered from, and a Catmull-Clark subdivision cage with its limit points and Bezier patches.

## Doors
- `Mesh::new`, `Mesh::with_normals` - the checked constructor (deserialisation goes through the same check), and the surface's own normals at the vertices
- `Mesh::crossed` - the stretch of a line inside a mesh, from where it first crosses a triangle to where it last does: how deep a part stands under a place
- `Mesh::cuboid` - a box as a closed mesh, a plate a view lays with no kernel behind it
- `Mesh::of_heights`, `HeightField`, `Floors` - a field of heights over a bottom, or over a floor of each cell, as a closed mesh, level places merged: what is left of a block cut from above, and a layer of it over a hollow
- `Mesh::walls_lit`, `HeightsAbout` - the steps of the walls of such a field lit as the outline they are the steps of, by the heights about them; no corner moved
- `Mesh::turned` - a body turned about Z from its outline as a closed mesh: a cutter
- `Mesh::vertices`, `Mesh::triangles`, `Mesh::normals`, `Mesh::is_empty`, `Mesh::triangle_indices` - what a mesh holds
- `Mesh::placed`, `Mesh::placed_triangles`, `Triangle3::area`, `Triangle3::centroid`, `Triangle3::area_vector`, `Triangle3::facet`, `Triangle3::holds`, `Triangle3::meets`, `Triangle3::moved`, `Facet` - triangles placed in space, what each is as a piece of surface, whether a point lies on one, where a line meets one, and one carried by a placement
- `Mesh::volume`, `Mesh::bounds` - the enclosed volume and the box of a mesh
- `Triangle`, `Triangle::reversed`, `VertexIndex`, `TriangleIndex` - a triangle of a mesh by its vertex places, and the typed places
- `Mesh::transformed`, `Built::transformed`, `MeshEdge::transformed` - the one move of a mesh, a body or an edge by an `Affine3`; a mirror turns the winding over
- `Mesh::joined` - one mesh of several, their vertices one after another: the pieces of one thing (the bar and the bolt of a clamp) drawn and picked as one
- `Mesh::face_of`, `Mesh::faces_by_angle`, `MeshFace::normal`, `MeshFace::centroid`, `MeshFace::area`, `MeshFace::triangles` - a face from the kernel's triangle group or grown over shared sides by angle, and its area-weighted normal, centroid and area
- `Mesh::face_outline`, `Outline` - the border of a face stitched into loops and laid flat in a frame
- `Mesh::corner_normals`, `Mesh::vertex_normals` - the normals a mesh is shaded by, worked on the threads given or on the caller
- `Mesh::section`, `SectionCap`, `CapRegion` - the cap of a plane section from the mesh alone: outlines with their holes, and the triangles that fill them; a plane through a face with the body on both sides of it, which leaves the slice open, is taken a hair aside
- `Mesh::halves`, `MeshHalves`, `MeshSplitRefusal` - a mesh cut by a plane into the mesh below it and the mesh above it, both closed at the cut by the same corners, and how many walks along the cut were left open where the mesh itself is open
- `MeshHalves::together`, `HalvesTogether` - the two as one mesh with the triangles of the cut told apart: what a preview fills
- `Mesh::identity`, `MeshIdentity` - what tells a mesh among those standing at once, to key a table that holds the mesh
- `MeshShelf`, `MeshShelf::one_of`, `MeshShelf::body_of`, `Mesh::shares` - equal meshes read from a file or a cache handed the lists of the first, and whether two meshes stand on the same lists
- `Mesh::simplified`, `Simplifying`, `Simplifying::ALONE` - the mesh made lighter: corners welded, then sides collapsed while every corner stays within a deviation; a large mesh in parts on the threads given, the same mesh on any number of them, or none when told to stop
- `cylinders::analyse`, `cylinders::Around`, `cylinders::CylinderReading`, `cylinders::side_of_face` (hole or shaft of a named round face of a `Built`) - what a cylindrical face or a rim with nothing selected says: radius, roundness, hole or shaft, the way it runs and how far
- `Built::new`, `Built::mesh`, `Built::faces`, `Built::edges`, `Built::edge_named` (the one lookup of an edge by its name), `Built::into_parts`, `Built::face_borders`, `Built::face_corners`, `Built::face_triangles`, `BorderRun`, `FaceTriangles`, `NamedFace` - a body's mesh with its named faces and edges, and the borders of its faces chained into runs once (what a preview is outlined by), the corners of the triangles of a named face; `Built::face_plane` - the place of a flat face (its centre and outward
  normal), the one place a sketch is seated on a face from and the outline of a face of a copy is laid in
- `MeshEdge::axis`, `MeshEdge::is_circular`, `MeshEdge::is_straight`, `EdgeShape`, `EdgeCircle` - an edge of a body, a line, a circle or another curve, and the axis it gives a connector
- `triangulate`, `triangulate_every_corner` (the corners on a straight run kept too: what closes a mesh), `Triangle2`, `Corner2`, `RingCorner`, `Ring` - the one triangulation of a polygon with holes, each corner traced back to its ring and place
- `flatten` - a polygon in space laid onto its own plane (Newell's normal), before it is triangulated
- `Bvh::build`, `Bvh::build_on` (its halves grown on threads), `Bvh::bounds`, `Bvh::walk_ray`, `Bvh::walk_near`, `Bvh::walk_highest`, `Bvh::straightened`, `Line`, `HighestAsk`, `Straightened`, `Visited`, `entry`, `span_of` - the hierarchy of boxes: what a line meets nearest first, what stands within a reach, the highest of the entries by a measure of the caller, the entries laid in the order of the leaves, and how much was looked at
- `Weld::new`, `Weld::node`, `Weld::points`, `Weld::into_points`, `weld_distance` - the one weld of points in space, and the weld distance of a mesh by its size
- `subdiv::Cage::new`, `subdiv::Cage::cube`, `subdiv::Cage::grid`, `subdiv::Cage::torus` - a subdivision cage of points and polygonal faces
- `subdiv::Cage::subdivide`, `subdiv::Cage::subdivided`, `subdiv::Cage::limit_points`, `subdiv::Cage::to_bezier_patches`, `subdiv::BezierPatch::eval` - Catmull-Clark steps, the limit points, and the bicubic Bezier patches of a cage (no caller outside this crate)
- `MeshRefusal`, `MeshSplitRefusal`, `TriangulateRefusal`, `cylinders::CylinderRefusal`, `subdiv::CageRefusal` - why a mesh, a triangulation, a reading or a cage was not made; each says itself through `Said`

## Must not
- know the naming of the kernel: names are a type parameter
- allow a mesh with an index out of range or a non-finite coordinate to exist
- depend on egui, eframe, wgpu, `qymcad-words`, the kernel or a crate of a higher layer
- write words for the person: `MeshRefusal` and `TriangulateRefusal` say themselves through `Said`
