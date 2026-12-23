//! Each built-in controller writes each operation of the reference part byte for byte as its golden file, written
//! by hand from the facts of the controller, and writes it the same way twice.

#[expect(dead_code, reason = "each probe of the post takes what it needs of the shared reference part")]
mod common;

use common::{CatalogueNames, Operation, controller};
use qymcad_home::ResourceId;
use qymcad_post::{Job, built_in_controllers, emit};

/// One golden file.
struct Golden {
    /// The built-in controller.
    controller: &'static str,
    /// The operation of the reference part.
    operation: Operation,
    /// The file as the controller must receive it.
    text: &'static str,
    /// Its extension.
    extension: &'static str,
}

/// Every controller x every operation of the reference part: the contour and the four drilling cycles, a tap and a
/// reamer where the controller writes its cycles as calls.
const GOLDEN: &[Golden] = &[
    Golden {
        controller: "grbl",
        operation: Operation::Contour,
        text: include_str!("golden/grbl-contour.nc"),
        extension: "nc",
    },
    Golden {
        controller: "grbl",
        operation: Operation::Drill,
        text: include_str!("golden/grbl-drill.nc"),
        extension: "nc",
    },
    Golden {
        controller: "linuxcnc",
        operation: Operation::Contour,
        text: include_str!("golden/linuxcnc-contour.ngc"),
        extension: "ngc",
    },
    Golden {
        controller: "linuxcnc",
        operation: Operation::Drill,
        text: include_str!("golden/linuxcnc-drill.ngc"),
        extension: "ngc",
    },
    Golden {
        controller: "fanuc-0i",
        operation: Operation::Contour,
        text: include_str!("golden/fanuc-0i-contour.nc"),
        extension: "nc",
    },
    Golden {
        controller: "fanuc-0i",
        operation: Operation::Drill,
        text: include_str!("golden/fanuc-0i-drill.nc"),
        extension: "nc",
    },
    Golden {
        controller: "grbl",
        operation: Operation::DrillPlain,
        text: include_str!("golden/grbl-drill-plain.nc"),
        extension: "nc",
    },
    Golden {
        controller: "grbl",
        operation: Operation::DrillDwell,
        text: include_str!("golden/grbl-drill-dwell.nc"),
        extension: "nc",
    },
    Golden {
        controller: "grbl",
        operation: Operation::DrillChipBreak,
        text: include_str!("golden/grbl-drill-chip-break.nc"),
        extension: "nc",
    },
    Golden {
        controller: "linuxcnc",
        operation: Operation::DrillPlain,
        text: include_str!("golden/linuxcnc-drill-plain.ngc"),
        extension: "ngc",
    },
    Golden {
        controller: "linuxcnc",
        operation: Operation::DrillDwell,
        text: include_str!("golden/linuxcnc-drill-dwell.ngc"),
        extension: "ngc",
    },
    Golden {
        controller: "linuxcnc",
        operation: Operation::DrillChipBreak,
        text: include_str!("golden/linuxcnc-drill-chip-break.ngc"),
        extension: "ngc",
    },
    Golden {
        controller: "fanuc-0i",
        operation: Operation::DrillPlain,
        text: include_str!("golden/fanuc-0i-drill-plain.nc"),
        extension: "nc",
    },
    Golden {
        controller: "fanuc-0i",
        operation: Operation::DrillDwell,
        text: include_str!("golden/fanuc-0i-drill-dwell.nc"),
        extension: "nc",
    },
    Golden {
        controller: "fanuc-0i",
        operation: Operation::DrillChipBreak,
        text: include_str!("golden/fanuc-0i-drill-chip-break.nc"),
        extension: "nc",
    },
    Golden {
        controller: "mach3",
        operation: Operation::Contour,
        text: include_str!("golden/mach3-contour.tap"),
        extension: "tap",
    },
    Golden {
        controller: "mach3",
        operation: Operation::Drill,
        text: include_str!("golden/mach3-drill.tap"),
        extension: "tap",
    },
    Golden {
        controller: "mach4",
        operation: Operation::Contour,
        text: include_str!("golden/mach4-contour.tap"),
        extension: "tap",
    },
    Golden {
        controller: "mach4",
        operation: Operation::Drill,
        text: include_str!("golden/mach4-drill.tap"),
        extension: "tap",
    },
    Golden {
        controller: "haas-ngc",
        operation: Operation::Contour,
        text: include_str!("golden/haas-ngc-contour.nc"),
        extension: "nc",
    },
    Golden {
        controller: "haas-ngc",
        operation: Operation::Drill,
        text: include_str!("golden/haas-ngc-drill.nc"),
        extension: "nc",
    },
    Golden {
        controller: "sinumerik-iso",
        operation: Operation::Contour,
        text: include_str!("golden/sinumerik-iso-contour.mpf"),
        extension: "mpf",
    },
    Golden {
        controller: "sinumerik-iso",
        operation: Operation::Drill,
        text: include_str!("golden/sinumerik-iso-drill.mpf"),
        extension: "mpf",
    },
    Golden {
        controller: "sinumerik",
        operation: Operation::Contour,
        text: include_str!("golden/sinumerik-contour.mpf"),
        extension: "mpf",
    },
    Golden {
        controller: "sinumerik",
        operation: Operation::Drill,
        text: include_str!("golden/sinumerik-drill.mpf"),
        extension: "mpf",
    },
    Golden {
        controller: "haas-ngc",
        operation: Operation::DrillDwell,
        text: include_str!("golden/haas-ngc-drill-dwell.nc"),
        extension: "nc",
    },
    Golden {
        controller: "sinumerik",
        operation: Operation::DrillDwell,
        text: include_str!("golden/sinumerik-drill-dwell.mpf"),
        extension: "mpf",
    },
    Golden {
        controller: "sinumerik",
        operation: Operation::DrillPlain,
        text: include_str!("golden/sinumerik-drill-plain.mpf"),
        extension: "mpf",
    },
    Golden {
        controller: "sinumerik",
        operation: Operation::DrillChipBreak,
        text: include_str!("golden/sinumerik-drill-chip-break.mpf"),
        extension: "mpf",
    },
    Golden {
        controller: "sinumerik",
        operation: Operation::Tap,
        text: include_str!("golden/sinumerik-tap.mpf"),
        extension: "mpf",
    },
    Golden {
        controller: "sinumerik",
        operation: Operation::TapLeft,
        text: include_str!("golden/sinumerik-tap-left.mpf"),
        extension: "mpf",
    },
    Golden {
        controller: "sinumerik",
        operation: Operation::Ream,
        text: include_str!("golden/sinumerik-ream.mpf"),
        extension: "mpf",
    },
    Golden {
        controller: "sinumerik",
        operation: Operation::ReamDwell,
        text: include_str!("golden/sinumerik-ream-dwell.mpf"),
        extension: "mpf",
    },
];

#[test]
fn every_controller_writes_every_reference_operation_as_its_golden_file_byte_for_byte() {
    let names = CatalogueNames::english();
    for golden in GOLDEN {
        let controller = controller(golden.controller);
        let program = golden.operation.program();
        let info = golden.operation.info();
        let job = Job { program: &program, info: &info, names: &names };
        let first = emit(job, &controller).expect("the reference is written");
        assert_eq!(first.text(), golden.text, "{} / {:?}", golden.controller, golden.operation);
        assert_eq!(first.extension(), golden.extension, "{}", golden.controller);
        let second = emit(job, &controller).expect("the reference is written again");
        assert_eq!(first, second, "{} / {:?} writes the same twice", golden.controller, golden.operation);
    }
}

#[test]
fn every_built_in_controller_reads_and_is_known_by_its_file_name() {
    let built_in = built_in_controllers();
    let known = "GRBL, grblHAL, LinuxCNC, PathPilot, Fanuc 0i, Mach3, Mach4, Haas NGC, Sinumerik ISO and Sinumerik";
    assert_eq!(built_in.len(), 10, "{known}");
    for file in built_in {
        let controller = controller(file.name.as_str());
        assert_eq!(controller.id().as_str(), file.name.as_str());
        assert_eq!(ResourceId::new(controller.id().as_str()).as_ref(), Some(controller.id()));
    }
}
