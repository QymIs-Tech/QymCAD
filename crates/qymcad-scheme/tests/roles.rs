//! The one list of roles holds together: every role has one name, one catalogue key derived from it, one group, and
//! the icon tokens map onto the icon roles and back.

use std::collections::BTreeSet;

use qymcad_scheme::{Role, RoleGroup};

#[test]
fn every_role_has_a_unique_name_and_a_key_spelled_from_it() {
    let mut names = BTreeSet::new();
    let mut keys = BTreeSet::new();
    for role in Role::ALL {
        assert!(names.insert(role.name()), "{role:?}: the name {} is used twice", role.name());
        assert!(keys.insert(role.key().as_str()), "{role:?}: the key {} is used twice", role.key().as_str());
        let spelled = format!("scheme-color-{}", role.name().replace('_', "-"));
        assert_eq!(role.key().as_str(), spelled, "{role:?}: the key is not spelled from the file name");
        assert_eq!(Role::from_name(role.name()), Some(*role), "{role:?}: the file name does not read back");
    }
    assert_eq!(Role::from_name("sketch_lien"), None, "a typo was taken for a role");
}

#[test]
fn the_groups_cover_every_role_once_in_editor_order() {
    let walked: Vec<Role> = RoleGroup::ALL.iter().flat_map(|group| group.roles()).collect();
    assert_eq!(walked, Role::ALL.to_vec(), "the editor order and the role order differ");
    let mut keys = BTreeSet::new();
    for group in RoleGroup::ALL {
        assert!(!group.roles().is_empty(), "the group {group:?} is empty");
        assert!(group.key().as_str().starts_with("scheme-group-"), "{group:?}: {}", group.key().as_str());
        assert!(keys.insert(group.key().as_str()), "{group:?}: the key is used twice");
    }
}

#[test]
fn the_roles_nothing_drew_are_gone() {
    // 145 roles, of which the twelve machining roles and the axis-pick role had no reader; then nine of the map of
    // the settings: the lines and the points of a sketch by state, a constraint and a dimension in conflict, the
    // edges of the model; the edges of the model then went back to the one role the released program drew them in,
    // `edge_idle`; then the edges a blend takes along its chain before Enter, `taken`, drawn by the tools of blends;
    // then the edges of the other sets of a rounding, `other_set`; then the table the copies of the parts brought into
    // the Machining stand on, `machine_table`, drawn by the scene under them; then the stock of a setup of the
    // Machining, `machine_stock`, laid as a veil over the parts in it (`OverlayRole::Stock`); then the four looks of a
    // toolpath, `toolpath_cut`, `toolpath_rapid`, `toolpath_lead`, `toolpath_plunge`, drawn by the preview of the
    // Contour of the Machining (`OverlayRole::PathCut` .. `PathPlunge`); then the cutter of the simulation of a setup,
    // `machine_cutter`, laid over the stock it cuts; then the places it cuts into a part, `machine_gouge`;
    // then the paths set aside while another is selected, `toolpath_aside` (`OverlayRole::PathAside`);
    // then the edges of a part seen through the stock of a simulation, `machine_part` (`OverlayRole::PartInStock`);
    // then the clamps of a setup, `machine_fixture` (`LaidLook::Fixture`), and the moves of a path that strike them,
    // `toolpath_clash` (`OverlayRole::PathClash`); then the stock of a simulation coloured by the part under it,
    // `machine_left` where material still stands over it and `machine_within` where it is off by no more than the
    // tolerance (`LaidLook::StockLeft`, `LaidLook::StockWithin`), beside the `machine_gouge` cut into it
    assert_eq!(Role::ALL.len(), 156, "a role was added or removed: update this count with the reason");
    for gone in [
        "cam_op1",
        "cam_plunge",
        "cam_rapid",
        "cam_table",
        "cam_stock",
        "cam_stock_idle",
        "axis_pick_idle",
        "model_edge",
    ] {
        assert_eq!(Role::from_name(gone), None, "{gone} is back");
    }
}

#[test]
fn every_icon_token_is_answered_by_one_icon_role_and_back() {
    let tokens = Role::tokens();
    assert_eq!(tokens.len(), 14);
    for token in &tokens {
        let role = Role::from_token(token).expect("the token has a role");
        assert_eq!(Role::from_token(&format!("--{token}")), Some(role), "{token}: the CSS spelling is not taken");
        assert_eq!(role.token(), Some(*token), "{token}: the role does not answer it back");
        assert_eq!(role.group(), RoleGroup::Icons, "{token}: answered by a role outside the icon group");
    }
    for role in RoleGroup::Icons.roles() {
        assert!(role.token().is_some(), "{role:?}: an icon role without a token");
    }
    assert_eq!(Role::from_token("icon-nonsense"), None);
}
