//! The code of a status: what an entry of the bridge answers, [`QymReason::Ok`] or one refusal of the kernel port.
//! Its numbers are fixed here and in `cpp/ffi_codes.hpp`, starting at 1 like every other code of the bridge.

codes! {
    /// What a status says: [`QymReason::Ok`], one code per [`qymcad_kernel_port::RefusalReason`] variant in the order
    /// of the port's enum, and three codes of the exchange entries that map to
    /// [`qymcad_kernel_port::ExchangeError`]. The facts of a code with a payload are the member of
    /// [`crate::ffi::QymReasonFacts`] named after it.
    QymReason {
        /// The entry did its work; its outputs are written.
        Ok = 1,
        /// [`qymcad_kernel_port::RefusalReason::NeedsSourceBody`].
        NeedsSourceBody = 2,
        /// [`qymcad_kernel_port::RefusalReason::SourceUnused`].
        SourceUnused = 3,
        /// [`qymcad_kernel_port::RefusalReason::BodyNotHeld`].
        BodyNotHeld = 4,
        /// [`qymcad_kernel_port::RefusalReason::NeedsSolid`].
        NeedsSolid = 5,
        /// [`qymcad_kernel_port::RefusalReason::NotAboveZero`].
        NotAboveZero = 6,
        /// [`qymcad_kernel_port::RefusalReason::NothingNamed`].
        NothingNamed = 7,
        /// [`qymcad_kernel_port::RefusalReason::EdgesNotFound`].
        EdgesNotFound = 8,
        /// [`qymcad_kernel_port::RefusalReason::FacesNotFound`].
        FacesNotFound = 9,
        /// [`qymcad_kernel_port::RefusalReason::PathEdgesLost`].
        PathEdgesLost = 10,
        /// [`qymcad_kernel_port::RefusalReason::PathEdgesApart`].
        PathEdgesApart = 11,
        /// [`qymcad_kernel_port::RefusalReason::AllEdgesSmooth`].
        AllEdgesSmooth = 12,
        /// [`qymcad_kernel_port::RefusalReason::BodyHasNoEdges`].
        BodyHasNoEdges = 13,
        /// [`qymcad_kernel_port::RefusalReason::FilletRadiusTooBig`].
        FilletRadiusTooBig = 14,
        /// [`qymcad_kernel_port::RefusalReason::FilletEdgesOneByOne`].
        FilletEdgesOneByOne = 15,
        /// [`qymcad_kernel_port::RefusalReason::ChamferTooBig`].
        ChamferTooBig = 16,
        /// [`qymcad_kernel_port::RefusalReason::BlendNotBuilt`].
        BlendNotBuilt = 18,
        /// [`qymcad_kernel_port::RefusalReason::BlendSeamStuck`].
        BlendSeamStuck = 19,
        /// [`qymcad_kernel_port::RefusalReason::BlendPastBody`].
        BlendPastBody = 20,
        /// [`qymcad_kernel_port::RefusalReason::BlendVolumeWrong`].
        BlendVolumeWrong = 21,
        /// [`qymcad_kernel_port::RefusalReason::ShellThicknessOverRound`].
        ShellThicknessOverRound = 22,
        /// [`qymcad_kernel_port::RefusalReason::ShellOfMultiShellBody`].
        ShellOfMultiShellBody = 23,
        /// [`qymcad_kernel_port::RefusalReason::ShellNotBuilt`].
        ShellNotBuilt = 24,
        /// [`qymcad_kernel_port::RefusalReason::ThickenNotBuilt`].
        ThickenNotBuilt = 25,
        /// [`qymcad_kernel_port::RefusalReason::PlateNotJoined`].
        PlateNotJoined = 26,
        /// [`qymcad_kernel_port::RefusalReason::DraftFailed`].
        DraftFailed = 27,
        /// [`qymcad_kernel_port::RefusalReason::DraftFaceCannotTilt`].
        DraftFaceCannotTilt = 28,
        /// [`qymcad_kernel_port::RefusalReason::PushCurvedFace`].
        PushCurvedFace = 29,
        /// [`qymcad_kernel_port::RefusalReason::PushNotBuilt`].
        PushNotBuilt = 30,
        /// [`qymcad_kernel_port::RefusalReason::RemoveFacesNotClosed`].
        RemoveFacesNotClosed = 31,
        /// [`qymcad_kernel_port::RefusalReason::RemovedNoFace`].
        RemovedNoFace = 32,
        /// [`qymcad_kernel_port::RefusalReason::PlaneCrossesNoFace`].
        PlaneCrossesNoFace = 33,
        /// [`qymcad_kernel_port::RefusalReason::SplitPieceCount`].
        SplitPieceCount = 34,
        /// [`qymcad_kernel_port::RefusalReason::SolidMissing`].
        SolidMissing = 35,
        /// [`qymcad_kernel_port::RefusalReason::TrimDividesNothing`].
        TrimDividesNothing = 36,
        /// [`qymcad_kernel_port::RefusalReason::TrimKeepsNothing`].
        TrimKeepsNothing = 37,
        /// [`qymcad_kernel_port::RefusalReason::MirrorOfHollowBody`].
        MirrorOfHollowBody = 38,
        /// [`qymcad_kernel_port::RefusalReason::OffsetPastRadius`].
        OffsetPastRadius = 39,
        /// [`qymcad_kernel_port::RefusalReason::SurfaceDoesNotClose`].
        SurfaceDoesNotClose = 40,
        /// [`qymcad_kernel_port::RefusalReason::StitchNothingJoined`].
        StitchNothingJoined = 41,
        /// [`qymcad_kernel_port::RefusalReason::PatchBoundaryOpen`].
        PatchBoundaryOpen = 42,
        /// [`qymcad_kernel_port::RefusalReason::PatchNotBuilt`].
        PatchNotBuilt = 43,
        /// [`qymcad_kernel_port::RefusalReason::HelixProfilePastAxis`].
        HelixProfilePastAxis = 44,
        /// [`qymcad_kernel_port::RefusalReason::HelixTooShort`].
        HelixTooShort = 45,
        /// [`qymcad_kernel_port::RefusalReason::HelixNotBuilt`].
        HelixNotBuilt = 46,
        /// [`qymcad_kernel_port::RefusalReason::TooManyStarts`].
        TooManyStarts = 47,
        /// [`qymcad_kernel_port::RefusalReason::RecessNotWider`].
        RecessNotWider = 48,
        /// [`qymcad_kernel_port::RefusalReason::TorusThroughItself`].
        TorusThroughItself = 49,
        /// [`qymcad_kernel_port::RefusalReason::NoProfile`].
        NoProfile = 50,
        /// [`qymcad_kernel_port::RefusalReason::ProfileNotClosed`].
        ProfileNotClosed = 51,
        /// [`qymcad_kernel_port::RefusalReason::WireVersion`].
        WireVersion = 52,
        /// [`qymcad_kernel_port::RefusalReason::ProfileCrossesAxis`].
        ProfileCrossesAxis = 53,
        /// [`qymcad_kernel_port::RefusalReason::AxisAcrossProfilePlane`].
        AxisAcrossProfilePlane = 54,
        /// [`qymcad_kernel_port::RefusalReason::LoftNeedsTwoSections`].
        LoftNeedsTwoSections = 55,
        /// [`qymcad_kernel_port::RefusalReason::SectionNotClosed`].
        SectionNotClosed = 56,
        /// [`qymcad_kernel_port::RefusalReason::LoftNotBuilt`].
        LoftNotBuilt = 57,
        /// [`qymcad_kernel_port::RefusalReason::PathBroken`].
        PathBroken = 58,
        /// [`qymcad_kernel_port::RefusalReason::SweepNotBuilt`].
        SweepNotBuilt = 59,
        /// [`qymcad_kernel_port::RefusalReason::SweepProfileLost`].
        SweepProfileLost = 60,
        /// [`qymcad_kernel_port::RefusalReason::FaceNotAhead`].
        FaceNotAhead = 61,
        /// [`qymcad_kernel_port::RefusalReason::NothingRemoved`].
        NothingRemoved = 62,
        /// [`qymcad_kernel_port::RefusalReason::NothingAdded`].
        NothingAdded = 63,
        /// [`qymcad_kernel_port::RefusalReason::NothingInCommon`].
        NothingInCommon = 64,
        /// [`qymcad_kernel_port::RefusalReason::EmptyResult`].
        EmptyResult = 65,
        /// [`qymcad_kernel_port::RefusalReason::BrokenSolid`].
        BrokenSolid = 66,
        /// [`qymcad_kernel_port::RefusalReason::MeshNotSewn`].
        MeshNotSewn = 67,
        /// [`qymcad_kernel_port::RefusalReason::MeshNotRecognised`].
        MeshNotRecognised = 68,
        /// [`qymcad_kernel_port::RefusalReason::ShapeBytesUnreadable`].
        ShapeBytesUnreadable = 69,
        /// [`qymcad_kernel_port::RefusalReason::NotTessellated`].
        NotTessellated = 70,
        /// [`qymcad_kernel_port::RefusalReason::Stopped`].
        Stopped = 71,
        /// [`qymcad_kernel_port::RefusalReason::KernelFault`].
        KernelFault = 72,
        /// [`qymcad_kernel_port::RefusalReason::HoleWiderThanFace`].
        HoleWiderThanFace = 73,
        /// [`qymcad_kernel_port::RefusalReason::AugerOuterNotAboveShaft`].
        AugerOuterNotAboveShaft = 74,
        /// [`qymcad_kernel_port::RefusalReason::ThreadNotOfFace`].
        ThreadNotOfFace = 75,
        /// [`qymcad_kernel_port::RefusalReason::ToleranceOverCeiling`].
        ToleranceOverCeiling = 76,
        /// [`qymcad_kernel_port::RefusalReason::ChamferReferenceApart`].
        ChamferReferenceApart = 77,
        /// [`qymcad_kernel_port::RefusalReason::ChamferAngleOpen`].
        ChamferAngleOpen = 78,
        /// [`qymcad_kernel_port::RefusalReason::ChordFacesTangent`].
        FilletChordTangent = 79,
        /// [`qymcad_kernel_port::ExchangeError::NotReadable`]: the bytes are not a file of the format.
        FileNotReadable = 80,
        /// [`qymcad_kernel_port::ExchangeError::NothingInside`]: the file was read and holds no shape.
        FileNothingInside = 81,
        /// [`qymcad_kernel_port::ExchangeError::WriteFailed`]: the writer failed.
        FileWriteFailed = 82,
        /// [`qymcad_kernel_port::RefusalReason::FilletRadiiAlongOneChain`].
        FilletRadiiAlongOneChain = 83,
        /// [`qymcad_kernel_port::RefusalReason::ChamferSizesAlongOneChain`].
        ChamferSizesAlongOneChain = 84,
        /// [`qymcad_kernel_port::RefusalReason::BlendStopAngleVaries`].
        BlendStopAngleVaries = 85,
        /// [`qymcad_kernel_port::RefusalReason::FullRoundNotFound`].
        FullRoundNotFound = 86,
        /// [`qymcad_kernel_port::RefusalReason::LoftHolesUnmatched`].
        LoftHolesUnmatched = 87,
        /// [`qymcad_kernel_port::RefusalReason::BodyTooLoose`].
        BodyTooLoose = 88,
    }
}
