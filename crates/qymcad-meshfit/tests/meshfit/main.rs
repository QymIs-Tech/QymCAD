//! The contract of mesh recognition, through its doors only (`recognise`, `classify`, `surfaces_of`). The meshes are
//! generated
//! here - a box, a cylinder, a cone, a sphere and a torus at several deflections and noises - so every check knows the
//! surfaces the mesh was cut from and needs no kernel. One test binary: the generators are shared by every table.

mod a_border_runs_smooth;
mod a_free_form_is_told_from_a_part;
mod a_hole_where_a_bad_corner_was;
mod a_mesh_becomes_a_recognised_body;
mod a_mesh_is_prepared;
mod a_mesh_says_how_finely_it_was_made;
mod a_mesh_splits_into_its_faces;
mod a_mesh_tells_its_surfaces;
mod a_region_gets_its_edges;
mod a_region_gets_its_numbers;
mod a_smooth_wall_is_one_free_form;
mod an_edge_gets_its_curve;
mod classify_matches_recognise;
mod fit_parameters;
mod pocketed;
mod prepare_contract;
mod rounds;
mod shapes;
mod specimen_matrix;
mod specimens;
mod stop_is_heard;
