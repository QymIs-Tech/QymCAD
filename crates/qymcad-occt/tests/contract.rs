//! The contract of the one kernel, checked through [`qymcad_kernel_port::KernelSession`] only: the operation matrix and
//! the cross matrix of every work on every body family, every refusal reachable, the naming contract, threads equal
//! one, the blob and exchange round trips, the check of the build. One binary, so the fixture is shared and OCCT is set
//! up once.

#[expect(dead_code, reason = "the samples are shared whole with the probes of the session, compat and ops")]
#[path = "../../qymcad-session/tests/common/samples.rs"]
mod private_samples;

mod contract {
    /// The build door (`KernelSession::apply`): a blend answers alike wherever the seam of a round face stands, a
    /// result lands sound or is refused, an operation leaves the bodies it was handed as they were.
    mod along_face;
    mod apply {
        mod a_blend_on_a_seam;
        mod a_body_moved_is_not_meshed_again;
        mod a_body_stands_under_two_keys;
        mod a_result_lands_sound_or_is_refused;
        mod an_operation_leaves_its_inputs;
        mod rounding_a_plate_of_pockets_does_work_as_its_edges;
    }
    /// The body and the bridge: a blend kept by the state of its body, a fault of OCCT is a refusal, a union is a
    /// monolith, every entry of the bridge is guarded, the legs of a bevel follow the axes.
    mod body {
        mod a_bevel_by_a_leg_and_an_angle_reaches_the_other_face_by_their_angle;
        mod a_bevel_turned_on_an_edge_lays_its_first_leg_on_the_other_face;
        mod a_bevel_under_an_overhang_ends_flat_on_its_end_faces;
        mod a_blend_built_sound_with_a_tolerance_of_millimetres_is_refused;
        mod a_blend_is_kept_by_the_state_of_its_body;
        mod a_blend_leaves_its_body_within_the_ceiling;
        mod a_blend_not_built_names_the_edges_it_stopped_at;
        mod a_blend_not_built_says_where_it_stopped;
        mod a_blend_of_a_thin_wall_lands_exact_or_is_refused;
        mod a_blend_of_the_edges_picked_stops_at_their_ends;
        mod a_blend_past_its_face_says_the_largest_it_holds;
        pub(crate) mod a_blend_stopping_inside_a_tangent_chain_is_cut_square_or_refused_in_words;
        mod a_blend_that_made_no_face_is_refused;
        mod a_boolean_of_faces_a_hair_apart_comes_clean;
        mod a_boss_on_the_round_corner_of_a_plate_rounds_and_bevels_at_its_root;
        mod a_chamfer_of_sets_bevels_each_set_at_its_own_size;
        mod a_corner_of_roundings_of_different_radii_meets_in_one_patch;
        mod a_corner_of_three_roundings_is_a_ball;
        mod a_corner_set_back_stops_each_rounding_at_its_distance;
        mod a_fault_of_occt_is_a_refusal;
        mod a_full_round_replaces_the_top_of_a_rib_by_the_round_touching_its_three_faces;
        mod a_housing_with_a_rim_rounding_cut_square_is_walled_under_every_face;
        mod a_loft_along_a_path_runs_its_sections_along_it;
        mod a_loft_of_sections_with_holes_carries_every_hole_through;
        mod a_mitred_corner_of_bevels_meets_along_mitre_lines;
        mod a_pattern_apart_lays_every_copy_a_solid_of_its_own;
        mod a_radius_at_a_point_along_an_edge_is_laid_there_from_either_end;
        mod a_radius_of_zero_at_a_vertex_brings_a_rounding_to_a_point;
        mod a_rounded_body_splits_across_its_rounding;
        mod a_rounding_by_a_chord_keeps_its_width_across_its_edge;
        mod a_rounding_kept_on_its_surface_and_a_span_of_an_edge_land_as_drawn;
        pub(crate) mod a_rounding_of_two_legs_lays_its_first_leg_on_the_face_asked;
        mod a_rounding_refused_counts_the_smooth_junctions_it_was_named;
        mod a_rounding_takes_the_profile_asked;
        mod a_rounding_that_cannot_end_at_its_radius_runs_out_to_nothing;
        mod a_rounding_the_kernel_builds_unsound_leaves_out_the_edges_that_do_not_take_together;
        mod a_union_is_a_monolith;
        mod a_union_of_copies_glues_only_bodies_that_merely_touch;
        mod a_wall_too_thick_for_any_body_is_refused_as_not_built_whatever_the_tolerance_of_its_body;
        mod an_edge_between_rounded_boss_feet_rounded_after_them_lands_sound;
        mod every_class_of_body_shells_sound_or_refused_in_words;
        mod every_class_of_input_blends_exact_sound_and_within_the_ceiling;
        mod every_entry_of_the_bridge_is_guarded;
        mod sewn_half_discs_rounded_at_every_shift_land_sound_or_are_refused;
        mod the_legs_of_a_bevel_follow_the_axes;
    }
    /// What the thread probes and the probes of measures and files stand on: rods, sleeves, thread asks, a mesh read.
    mod kit;
    /// Threads (their section, their ends, a mating pair), the tessellation of every face, the volume read.
    mod measure {
        mod a_corner_of_curvature_continuous_roundings_meets_them_in_curvature;
        mod a_curvature_continuous_rounding_of_the_foot_of_a_ball_meets_it_in_curvature;
        mod an_edge_tells_which_way_it_goes;
        mod recognised_bodies;
        mod recognised_volume;
        mod tessellation;
        pub(crate) mod the_curvature_across_an_edge_is_each_faces_own;
        mod the_ribbon_of_a_rounding_is_the_section_of_its_rolling_ball;
        mod thread_ends;
        mod thread_pair;
        mod thread_profile;
        mod volume;
        mod within_a_length;
    }
    mod blob;
    mod bodies;
    mod cross;
    mod cross_faces;
    mod cross_shapes;
    mod cut_ends;
    mod exact_shapes;
    mod exchange;
    mod fixture;
    mod from_mesh;
    mod fuzz;
    mod helix_ends;
    mod invariant;
    mod long_splines;
    mod matrix;
    mod memos;
    mod merges;
    mod naming;
    mod normals;
    mod pocket_blends;
    mod profiles;
    mod questions;
    mod reasons;
    /// A recognised mesh is a body with no holes near its triangles.
    mod recognised_closed;
    mod recognised_differences;
    mod recognised_kinds;
    mod refusals;
    mod seams;
    mod self_test;
    mod shells;
    mod shells_swallowed;
    mod stops;
    mod tessellation;
    mod text_prism;
    mod threads;
    mod tray_shell;
    mod up_to_face;
}
