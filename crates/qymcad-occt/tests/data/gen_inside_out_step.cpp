// Writes the STEP file the import probe reads: `inside_out_block.step`, a block of 10 on the origin whose shell the
// writer is handed facing in. Build against the installed OCCT and run in this folder:
//
//     g++ -std=c++17 -I$HOME/Develop/occt-801-install/include/opencascade gen_inside_out_step.cpp -o gen \
//         -L$HOME/Develop/occt-801-install/lib -lTKDESTEP -lTKXSBase -lTKBRep -lTKPrim -lTKTopAlgo -lTKGeomAlgo \
//         -lTKGeomBase -lTKG3d -lTKG2d -lTKMath -lTKernel && LD_LIBRARY_PATH=$HOME/Develop/occt-801-install/lib ./gen
#include <BRepPrimAPI_MakeBox.hxx>
#include <BRep_Builder.hxx>
#include <STEPControl_Writer.hxx>
#include <TopExp_Explorer.hxx>
#include <TopoDS.hxx>
#include <TopoDS_Shell.hxx>
#include <TopoDS_Solid.hxx>
#include <cstdio>

static int written(const TopoDS_Shape& shape, STEPControl_StepModelType as, const char* path) {
    STEPControl_Writer w;
    if (w.Transfer(shape, as) != IFSelect_RetDone) return std::printf("%s: not transferred\n", path), 1;
    if (w.Write(path) != IFSelect_RetDone) return std::printf("%s: not written\n", path), 1;
    return std::printf("wrote %s\n", path), 0;
}

int main() {
    const TopoDS_Shape box = BRepPrimAPI_MakeBox(10.0, 10.0, 10.0).Shape();
    TopExp_Explorer shells(box, TopAbs_SHELL);
    TopoDS_Shell shell = TopoDS::Shell(shells.Current());
    shell.Reverse();
    BRep_Builder b;
    TopoDS_Solid solid;
    b.MakeSolid(solid);
    b.Add(solid, shell);
    return written(solid, STEPControl_AsIs, "inside_out_block.step");

}
