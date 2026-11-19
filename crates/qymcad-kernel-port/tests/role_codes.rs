//! THE ONE NUMBERING OF THE ROLES: every role has its own code, from 1 with no gap, and the code reads back as the
//! role. A face name's hash is made of the code and the bridge carries the role by it, so a role read back as another
//! names faces after the wrong recipe.

use qymcad_kernel_port::FaceRole;

/// The place of a role in the enum. Exhaustive, so a new role does not compile here until it has a place.
fn place(role: FaceRole) -> usize {
    match role {
        FaceRole::CapStart => 0,
        FaceRole::CapEnd => 1,
        FaceRole::Wall => 2,
        FaceRole::Revolved => 3,
        FaceRole::Swept => 4,
        FaceRole::Lofted => 5,
        FaceRole::Side => 6,
        FaceRole::Hole => 7,
        FaceRole::HoleTool => 8,
        FaceRole::Blend => 9,
        FaceRole::Corner => 10,
        FaceRole::ShellWall => 11,
        FaceRole::ThreadGroove => 12,
        FaceRole::ThreadRelief => 13,
        FaceRole::DraftSide => 14,
        FaceRole::Seam => 15,
        FaceRole::Patch => 16,
        FaceRole::CutSection => 17,
        FaceRole::Thickened => 18,
        FaceRole::ThickenWall => 19,
        FaceRole::Instance => 20,
        FaceRole::Placed => 21,
    }
}

#[test]
fn every_role_has_its_own_code_that_reads_back_as_it() {
    let mut faults = Vec::new();
    for (at, role) in FaceRole::EVERY.into_iter().enumerate() {
        if place(role) != at {
            faults.push(format!("{role:?} stands at {at} of the list, at {} of the enum", place(role)));
        }
        let code = usize::from(role.code());
        if code != at + 1 {
            faults.push(format!("{role:?} has the code {code}, not {}", at + 1));
        }
        if FaceRole::of_code(role.code()) != Some(role) {
            faults.push(format!("the code of {role:?} reads back as {:?}", FaceRole::of_code(role.code())));
        }
    }
    assert_eq!(FaceRole::of_code(0), None, "0 is no role");
    assert_eq!(FaceRole::of_code(23), None, "23 is no role");
    assert!(faults.is_empty(), "{}", faults.join("\n"));
}
