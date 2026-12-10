//! The rows of the matrix for the work on faces and bodies: faces pushed, removed and split, bodies split and taken,
//! patterns, a mirror, a move, faces trimmed, copied, offset, patched, replaced and stitched, booleans, meshes and
//! imports.

use super::*;

/// The row "the top of the block pushed up by 2".
pub(super) fn the_top_of_the_block_pushed_up_by_2() -> Row {
    Row {
        name: "the top of the block pushed up by 2",
        kind: OpKind::PushFace,
        run: |k| {
            with_block(k);
            let work = Work::PushFace(PushAsk { face: top(k), distance: Length::mm(2.0) });
            k.apply(Ask::on(Lands { body: OUT, from: BLOCK }, work, Intent::AddsVolume))
        },
        body: OUT,
        expect: Expect::Volume { mm3: 1200.0, within: 1e-6 },
    }
}

/// The row "the round of a fillet removed gives the block back".
pub(super) fn the_round_of_a_fillet_removed_gives_the_block_back() -> Row {
    Row {
        name: "the round of a fillet removed gives the block back",
        kind: OpKind::RemoveFaces,
        run: |k| {
            with_block(k);
            let edge = k.edge(BLOCK, Point3 { x: 10.0, y: 5.0, z: 10.0 });
            k.apply(Ask::on(Lands { body: 3, from: BLOCK }, fillet(vec![edge], 1.0), Intent::ChangesFaces))?;
            let round: Vec<_> =
                k.faces(3).into_iter().filter(|f| f.kind == SurfaceKind::Cylinder).map(|f| f.name).collect();
            k.apply(Ask::on(
                Lands { body: OUT, from: 3 },
                Work::RemoveFaces(FaceSet { faces: round }),
                Intent::ChangesFaces,
            ))
        },
        body: OUT,
        expect: Expect::Volume { mm3: 1000.0, within: 1e-6 },
    }
}

/// The row "the faces of the block split at half height".
pub(super) fn the_faces_of_the_block_split_at_half_height() -> Row {
    Row {
        name: "the faces of the block split at half height",
        kind: OpKind::SplitFaces,
        run: |k| {
            with_block(k);
            k.apply(Ask::on(
                Lands { body: OUT, from: BLOCK },
                Work::SplitFaces(SplitFacesAsk { plane: level(5.0) }),
                Intent::ChangesFaces,
            ))
        },
        body: OUT,
        expect: Expect::Volume { mm3: 1000.0, within: 1e-6 },
    }
}

/// The row "the block split in two at half height".
pub(super) fn the_block_split_in_two_at_half_height() -> Row {
    Row {
        name: "the block split in two at half height",
        kind: OpKind::SplitBody,
        run: |k| {
            with_block(k);
            let intent = Intent::SplitsInto { pieces: PieceCount::of(2) };
            k.apply(Ask::on(Lands { body: OUT, from: BLOCK }, Work::SplitBody(SplitAsk { plane: level(5.0) }), intent))
        },
        body: OUT,
        expect: Expect::Volume { mm3: 1000.0, within: 1e-6 },
    }
}

/// The row "a split asked in three that falls in two is refused".
pub(super) fn a_split_asked_in_three_that_falls_in_two_is_refused() -> Row {
    Row {
        name: "a split asked in three that falls in two is refused",
        kind: OpKind::SplitBody,
        run: |k| {
            with_block(k);
            let intent = Intent::SplitsInto { pieces: PieceCount::of(3) };
            k.apply(Ask::on(Lands { body: OUT, from: BLOCK }, Work::SplitBody(SplitAsk { plane: level(5.0) }), intent))
        },
        body: OUT,
        expect: Expect::Refused { reason: "SplitPieceCount" },
    }
}

/// The row "the lower half of a split taken as a body".
pub(super) fn the_lower_half_of_a_split_taken_as_a_body() -> Row {
    Row {
        name: "the lower half of a split taken as a body",
        kind: OpKind::TakeSolid,
        run: |k| {
            with_block(k);
            let intent = Intent::SplitsInto { pieces: PieceCount::of(2) };
            k.apply(Ask::on(Lands { body: 3, from: BLOCK }, Work::SplitBody(SplitAsk { plane: level(5.0) }), intent))?;
            let work = Work::TakeSolid(TakeSolidAsk { solid: SolidIndex { index: 0 }, pieces: PiecesTaken::AsCarried });
            k.apply(Ask::on(Lands { body: OUT, from: 3 }, work, Intent::ChangesFaces))
        },
        body: OUT,
        expect: Expect::Volume { mm3: 500.0, within: 1e-6 },
    }
}

/// The row "two copies of the block apart".
pub(super) fn two_copies_of_the_block_apart() -> Row {
    Row {
        name: "two copies of the block apart",
        kind: OpKind::Pattern,
        run: |k| {
            with_block(k);
            let copies = vec![Placement::IDENTITY, Placement::shift(Vec3 { x: 20.0, y: 0.0, z: 0.0 })];
            k.apply(Ask::on(
                Lands { body: OUT, from: BLOCK },
                Work::Pattern(PatternAsk { joins: qymcad_kernel_port::PatternJoins::United, copies }),
                Intent::Places,
            ))
        },
        body: OUT,
        expect: Expect::Volume { mm3: 2000.0, within: 1e-6 },
    }
}

/// The row "a hole of 2 by a corner repeated twice 3 apart".
pub(super) fn a_hole_of_2_by_a_corner_repeated_twice_3_apart() -> Row {
    Row {
        name: "a hole of 2 by a corner repeated twice 3 apart",
        kind: OpKind::FeaturePattern,
        run: |k| {
            with_block(k);
            let drilled = Lands { body: 3, from: BLOCK };
            k.apply(Ask::on(drilled, hole(2.0, Point3 { x: 2.0, y: 5.0, z: 10.0 }), Intent::RemovesVolumeInside))?;
            let features = vec![FeatureCopy { before: Some(BodyKey::from_bits(BLOCK)), after: BodyKey::from_bits(3) }];
            let copies = [0.0, 3.0, 6.0].map(|x| Placement::shift(Vec3 { x, y: 0.0, z: 0.0 })).to_vec();
            let work = Work::FeaturePattern(FeaturePatternAsk { features, copies });
            k.apply(Ask::on(Lands { body: OUT, from: 3 }, work, Intent::ChangesFaces))
        },
        body: OUT,
        expect: Expect::Volume { mm3: 1000.0 - 3.0 * PI * 10.0, within: 1e-6 },
    }
}

/// The row "a boss of 2 on the top repeated once 4 apart".
pub(super) fn a_boss_of_2_on_the_top_repeated_once_4_apart() -> Row {
    Row {
        name: "a boss of 2 on the top repeated once 4 apart",
        kind: OpKind::FeaturePattern,
        run: |k| {
            with_block(k);
            let boss = block_at(Vec3 { x: 2.0, y: 2.0, z: 2.0 }, Point3 { x: 1.0, y: 1.0, z: 10.0 }, Combine::NewBody);
            k.apply(Ask::new_body(2, boss))?;
            let united = Work::Boolean(BooleanAsk {
                tool: BodyKey::from_bits(2),
                joining: Joining::Add,
                carry: Placement::IDENTITY,
            });
            k.apply(Ask::on(Lands { body: 3, from: BLOCK }, united, Intent::AddsVolume))?;
            let features = vec![FeatureCopy { before: Some(BodyKey::from_bits(BLOCK)), after: BodyKey::from_bits(3) }];
            let copies = [0.0, 4.0].map(|x| Placement::shift(Vec3 { x, y: 0.0, z: 0.0 })).to_vec();
            let work = Work::FeaturePattern(FeaturePatternAsk { features, copies });
            k.apply(Ask::on(Lands { body: OUT, from: 3 }, work, Intent::ChangesFaces))
        },
        body: OUT,
        expect: Expect::Volume { mm3: 1016.0, within: 1e-6 },
    }
}

/// The row "a boss on a hole of the copy before, laid copy by copy": a boss of 4 x 4 x 10 against the end of the block
/// (x -4 .. 0) and a hole of 2 through it at (2, 5), repeated 4 along X: the copy's boss stands at x 0 .. 4 over the
/// first hole and fills it, then its own hole at x 6 is cut - 1000 + 160 - 10 pi. Every addition laid before any
/// removal, the first hole was cut again through the boss filling it: 10 pi less.
pub(super) fn a_boss_on_a_hole_of_the_copy_before_laid_copy_by_copy() -> Row {
    Row {
        name: "a boss on a hole of the copy before, laid copy by copy",
        kind: OpKind::FeaturePattern,
        run: |k| {
            with_block(k);
            let boss = block_at(Vec3 { x: 4.0, y: 4.0, z: 10.0 }, Point3 { x: -4.0, y: 3.0, z: 0.0 }, Combine::NewBody);
            k.apply(Ask::new_body(2, boss))?;
            let united = Work::Boolean(BooleanAsk {
                tool: BodyKey::from_bits(2),
                joining: Joining::Add,
                carry: Placement::IDENTITY,
            });
            k.apply(Ask::on(Lands { body: 3, from: BLOCK }, united, Intent::AddsVolume))?;
            let drilled = Lands { body: 4, from: 3 };
            k.apply(Ask::on(drilled, hole(2.0, Point3 { x: 2.0, y: 5.0, z: 10.0 }), Intent::RemovesVolumeInside))?;
            let features = vec![
                FeatureCopy { before: Some(BodyKey::from_bits(BLOCK)), after: BodyKey::from_bits(3) },
                FeatureCopy { before: Some(BodyKey::from_bits(3)), after: BodyKey::from_bits(4) },
            ];
            let copies = [0.0, 4.0].map(|x| Placement::shift(Vec3 { x, y: 0.0, z: 0.0 })).to_vec();
            let work = Work::FeaturePattern(FeaturePatternAsk { features, copies });
            k.apply(Ask::on(Lands { body: OUT, from: 4 }, work, Intent::ChangesFaces))
        },
        body: OUT,
        expect: Expect::Volume { mm3: 1160.0 - 10.0 * PI, within: 1e-6 },
    }
}

/// The row "a hole of 2 by a corner mirrored to the other": the hole at x = 2 through the block of 10, its image in the
/// plane x = 5 at x = 8 - the block keeps itself and both holes, 1000 - 2 x 10 pi.
pub(super) fn a_hole_of_2_by_a_corner_mirrored_to_the_other() -> Row {
    Row {
        name: "a hole of 2 by a corner mirrored to the other",
        kind: OpKind::Mirror,
        run: |k| {
            with_block(k);
            let drilled = Lands { body: 3, from: BLOCK };
            k.apply(Ask::on(drilled, hole(2.0, Point3 { x: 2.0, y: 5.0, z: 10.0 }), Intent::RemovesVolumeInside))?;
            let features = vec![FeatureCopy { before: Some(BodyKey::from_bits(BLOCK)), after: BodyKey::from_bits(3) }];
            let plane = Plane { origin: Point3 { x: 5.0, y: 0.0, z: 0.0 }, normal: Unit3::X };
            let work = Work::Mirror(MirrorAsk { plane, of: MirrorOf::Features { features }, with: Vec::new() });
            k.apply(Ask::on(Lands { body: OUT, from: 3 }, work, Intent::ChangesFaces))
        },
        body: OUT,
        expect: Expect::Volume { mm3: 1000.0 - 2.0 * PI * 10.0, within: 1e-6 },
    }
}

/// The row "a boss of 2 on the top mirrored": the boss of 2 at x 1 .. 3 on the top, its image in the plane x = 5 at
/// x 7 .. 9 - 1000 + 2 x 8.
pub(super) fn a_boss_of_2_on_the_top_mirrored() -> Row {
    Row {
        name: "a boss of 2 on the top mirrored",
        kind: OpKind::Mirror,
        run: |k| {
            with_block(k);
            let boss = block_at(Vec3 { x: 2.0, y: 2.0, z: 2.0 }, Point3 { x: 1.0, y: 1.0, z: 10.0 }, Combine::NewBody);
            k.apply(Ask::new_body(2, boss))?;
            let united = Work::Boolean(BooleanAsk {
                tool: BodyKey::from_bits(2),
                joining: Joining::Add,
                carry: Placement::IDENTITY,
            });
            k.apply(Ask::on(Lands { body: 3, from: BLOCK }, united, Intent::AddsVolume))?;
            let features = vec![FeatureCopy { before: Some(BodyKey::from_bits(BLOCK)), after: BodyKey::from_bits(3) }];
            let plane = Plane { origin: Point3 { x: 5.0, y: 0.0, z: 0.0 }, normal: Unit3::X };
            let work = Work::Mirror(MirrorAsk { plane, of: MirrorOf::Features { features }, with: Vec::new() });
            k.apply(Ask::on(Lands { body: OUT, from: 3 }, work, Intent::ChangesFaces))
        },
        body: OUT,
        expect: Expect::Volume { mm3: 1016.0, within: 1e-6 },
    }
}

/// The row "the block mirrored, kept with its image".
pub(super) fn the_block_mirrored_kept_with_its_image() -> Row {
    Row {
        name: "the block mirrored, kept with its image",
        kind: OpKind::Mirror,
        run: |k| {
            with_block(k);
            let plane = Plane { origin: Point3 { x: -1.0, y: 0.0, z: 0.0 }, normal: Unit3::X };
            let work =
                Work::Mirror(MirrorAsk { plane, of: MirrorOf::Body { keeps: MirrorKeeps::Both }, with: Vec::new() });
            k.apply(Ask::on(Lands { body: OUT, from: BLOCK }, work, Intent::Places))
        },
        body: OUT,
        expect: Expect::Volume { mm3: 2000.0, within: 1e-6 },
    }
}

/// The row "the block moved".
pub(super) fn the_block_moved() -> Row {
    Row {
        name: "the block moved",
        kind: OpKind::Move,
        run: |k| {
            with_block(k);
            let work = Work::Move(MoveAsk {
                by: Placement::shift(Vec3 { x: 3.0, y: 4.0, z: 5.0 }),
                names: qymcad_kernel_port::MovedNames::Kept,
                with: Vec::new(),
            });
            k.apply(Ask::on(Lands { body: OUT, from: BLOCK }, work, Intent::Places))
        },
        body: OUT,
        expect: Expect::Volume { mm3: 1000.0, within: 1e-6 },
    }
}

/// The row "a copy of the top face trimmed by a block across its middle, the near half kept".
pub(super) fn a_copy_of_the_top_face_trimmed_by_a_block_across_its_middle_the_near_half_kept() -> Row {
    Row {
        name: "a copy of the top face trimmed by a block across its middle, the near half kept",
        kind: OpKind::Trim,
        run: |k| {
            with_block(k);
            top_copy(k, 3);
            k.block(4, 30.0, Point3 { x: 5.0, y: -10.0, z: -10.0 });
            let work = Work::Trim(TrimAsk { tool: BodyKey::from_bits(4), keep: Point3 { x: 2.0, y: 5.0, z: 10.0 } });
            k.apply(Ask::on(Lands { body: OUT, from: 3 }, work, Intent::ChangesFaces))
        },
        body: OUT,
        expect: Expect::Sheet,
    }
}

/// The row "the top face copied into a sheet".
pub(super) fn the_top_face_copied_into_a_sheet() -> Row {
    Row {
        name: "the top face copied into a sheet",
        kind: OpKind::CopyFaces,
        run: |k| {
            with_block(k);
            let faces = vec![top(k)];
            k.apply(Ask::on(Lands { body: OUT, from: BLOCK }, Work::CopyFaces(FaceSet { faces }), Intent::ChangesFaces))
        },
        body: OUT,
        expect: Expect::Sheet,
    }
}

/// The row "the top face offset into a sheet".
pub(super) fn the_top_face_offset_into_a_sheet() -> Row {
    Row {
        name: "the top face offset into a sheet",
        kind: OpKind::OffsetFaces,
        run: |k| {
            with_block(k);
            let work = Work::OffsetFaces(OffsetAsk { faces: vec![top(k)], distance: Length::mm(1.0) });
            k.apply(Ask::on(Lands { body: OUT, from: BLOCK }, work, Intent::ChangesFaces))
        },
        body: OUT,
        expect: Expect::Sheet,
    }
}

/// The row "a patch spanned over the rim of the top face".
pub(super) fn a_patch_spanned_over_the_rim_of_the_top_face() -> Row {
    Row {
        name: "a patch spanned over the rim of the top face",
        kind: OpKind::Patch,
        run: |k| {
            with_block(k);
            let edges = vec![
                k.edge(BLOCK, Point3 { x: 5.0, y: 0.0, z: 10.0 }),
                k.edge(BLOCK, Point3 { x: 10.0, y: 5.0, z: 10.0 }),
                k.edge(BLOCK, Point3 { x: 5.0, y: 10.0, z: 10.0 }),
                k.edge(BLOCK, Point3 { x: 0.0, y: 5.0, z: 10.0 }),
            ];
            let work = Work::Patch(PatchAsk { edges, continuity: Continuity::Position });
            k.apply(Ask::on(Lands { body: OUT, from: BLOCK }, work, Intent::ChangesFaces))
        },
        body: OUT,
        expect: Expect::Sheet,
    }
}

/// The row "the top face replaced by a copy of itself".
pub(super) fn the_top_face_replaced_by_a_copy_of_itself() -> Row {
    Row {
        name: "the top face replaced by a copy of itself",
        kind: OpKind::ReplaceFaces,
        run: |k| {
            with_block(k);
            top_copy(k, 3);
            let work = Work::ReplaceFaces(ReplaceAsk { faces: vec![top(k)], surface: BodyKey::from_bits(3) });
            k.apply(Ask::on(Lands { body: OUT, from: BLOCK }, work, Intent::ChangesFaces))
        },
        body: OUT,
        expect: Expect::Volume { mm3: 1000.0, within: 1e-6 },
    }
}

/// The row "two copied faces of the block stitched along their common edge".
pub(super) fn two_copied_faces_of_the_block_stitched_along_their_common_edge() -> Row {
    Row {
        name: "two copied faces of the block stitched along their common edge",
        kind: OpKind::Stitch,
        run: |k| {
            with_block(k);
            top_copy(k, 3);
            let side = k.face(BLOCK, Vec3 { x: 1.0, y: 0.0, z: 0.0 }, Point3 { x: 10.0, y: 5.0, z: 5.0 });
            k.apply(Ask::on(
                Lands { body: 4, from: BLOCK },
                Work::CopyFaces(FaceSet { faces: vec![side] }),
                Intent::ChangesFaces,
            ))?;
            let sheets = vec![BodyKey::from_bits(3), BodyKey::from_bits(4)];
            let work = Work::Stitch(StitchAsk { sheets, gap: Length::mm(1e-3) });
            k.apply(Ask { intent: Intent::ChangesFaces, ..Ask::new_body(OUT, work) })
        },
        body: OUT,
        expect: Expect::Sheet,
    }
}

/// The row "two overlapping blocks united".
pub(super) fn two_overlapping_blocks_united() -> Row {
    Row {
        name: "two overlapping blocks united",
        kind: OpKind::Boolean,
        run: |k| {
            with_block(k);
            k.block(3, 10.0, Point3 { x: 5.0, y: 0.0, z: 0.0 });
            let work = Work::Boolean(BooleanAsk {
                tool: BodyKey::from_bits(3),
                joining: Joining::Add,
                carry: Placement::IDENTITY,
            });
            k.apply(Ask::on(Lands { body: OUT, from: BLOCK }, work, Intent::AddsVolume))
        },
        body: OUT,
        expect: Expect::Volume { mm3: 1500.0, within: 1e-6 },
    }
}

/// The row "a block cut by a block apart carried 5 into it": the tool made 10 to the left of the block (x -10 .. 0,
/// apart) and carried 5 along X by the placement of its part, as a body of another part is cut seen from the part
/// worked in, takes x 0 .. 5 out: 500 mm^3 left. Without the carry the two stand apart and nothing is cut.
pub(super) fn a_block_cut_by_a_block_apart_carried_5_into_it() -> Row {
    Row {
        name: "a block cut by a block apart carried 5 into it",
        kind: OpKind::Boolean,
        run: |k| {
            with_block(k);
            k.block(3, 10.0, Point3 { x: -10.0, y: 0.0, z: 0.0 });
            let work = Work::Boolean(BooleanAsk {
                tool: BodyKey::from_bits(3),
                joining: Joining::Cut,
                carry: Placement::shift(Vec3 { x: 5.0, y: 0.0, z: 0.0 }),
            });
            k.apply(Ask::on(Lands { body: OUT, from: BLOCK }, work, Intent::RemovesVolumeInside))
        },
        body: OUT,
        expect: Expect::Volume { mm3: 500.0, within: 1e-6 },
    }
}

/// The row "the common part of two blocks apart is refused".
pub(super) fn the_common_part_of_two_blocks_apart_is_refused() -> Row {
    Row {
        name: "the common part of two blocks apart is refused",
        kind: OpKind::Boolean,
        run: |k| {
            with_block(k);
            k.block(3, 10.0, Point3 { x: 50.0, y: 0.0, z: 0.0 });
            let work = Work::Boolean(BooleanAsk {
                tool: BodyKey::from_bits(3),
                joining: Joining::Intersect,
                carry: Placement::IDENTITY,
            });
            k.apply(Ask::on(Lands { body: OUT, from: BLOCK }, work, Intent::KeepsVolumeInside))
        },
        body: OUT,
        expect: Expect::Refused { reason: "NothingInCommon" },
    }
}

/// The row "a cube mesh made a body".
pub(super) fn a_cube_mesh_made_a_body() -> Row {
    Row {
        name: "a cube mesh made a body",
        kind: OpKind::FromMesh,
        run: |k| {
            let work = Work::FromMesh(MeshAsk { mesh: Arc::new(box_mesh(Vec3 { x: 10.0, y: 10.0, z: 10.0 })) });
            k.apply(Ask { intent: Intent::ChangesFaces, ..Ask::new_body(OUT, work) })
        },
        body: OUT,
        expect: Expect::Volume { mm3: 1000.0, within: 1e-6 },
    }
}

/// The row "a cube mesh recognised into planes".
pub(super) fn a_cube_mesh_recognised_into_planes() -> Row {
    Row {
        name: "a cube mesh recognised into planes",
        kind: OpKind::Recognise,
        run: |k| {
            let work = Work::Recognise(RecogniseAsk {
                mesh: Arc::new(box_mesh(Vec3 { x: 10.0, y: 10.0, z: 10.0 })),
                tolerance: Relative::of(1.0),
                sharp: Angle::degrees(30.0),
                within: Length::mm(0.0),
            });
            k.apply(Ask { intent: Intent::ChangesFaces, ..Ask::new_body(OUT, work) })
        },
        body: OUT,
        expect: Expect::Volume { mm3: 1000.0, within: 1e-6 },
    }
}

/// The row "a saved block landed as an import at twice its size".
pub(super) fn a_saved_block_landed_as_an_import_at_twice_its_size() -> Row {
    Row {
        name: "a saved block landed as an import at twice its size",
        kind: OpKind::LandImport,
        run: |k| {
            with_block(k);
            let blobs = k.session().save_bodies(&[BodyKey::from_bits(BLOCK)])?;
            let shape = blobs.blobs[0].shape.clone();
            let work = Work::LandImport(ImportAsk { shape, scale: Relative::of(2.0) });
            k.apply(Ask { intent: Intent::ChangesFaces, ..Ask::new_body(OUT, work) })
        },
        body: OUT,
        expect: Expect::Volume { mm3: 8000.0, within: 1e-6 },
    }
}

/// The row "a block primitive made from a source is refused as malformed".
pub(super) fn a_block_primitive_made_from_a_source_is_refused_as_malformed() -> Row {
    Row {
        name: "a block primitive made from a source is refused as malformed",
        kind: OpKind::Primitive,
        run: |k| {
            with_block(k);
            let work = block_work(5.0, Point3::ORIGIN, Combine::NewBody);
            k.apply(Ask::on(Lands { body: OUT, from: BLOCK }, work, Intent::AddsVolume))
        },
        body: OUT,
        expect: Expect::Refused { reason: "SourceUnused" },
    }
}
