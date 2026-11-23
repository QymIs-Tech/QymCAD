// Writes the stored body the probe of a solid stored inside out reads (`tests/data/inside_out_block.qymb`): a block
// of 10 on the origin whose shell faces in, in the blob format of the released kernel, no names. Build against the
// installed OCCT and run with the path:
//
//     g++ -std=c++17 -I$HOME/Develop/occt-801-install/include/opencascade gen_inside_out_block.cpp -o gen \
//         -L$HOME/Develop/occt-801-install/lib -lTKBRep -lTKPrim -lTKTopAlgo -lTKGeomAlgo -lTKGeomBase -lTKG3d -lTKG2d -lTKMath -lTKernel \
//         && LD_LIBRARY_PATH=$HOME/Develop/occt-801-install/lib ./gen inside_out_block.qymb
#include <BRepPrimAPI_MakeBox.hxx>
#include <BRep_Builder.hxx>
#include <BinTools.hxx>
#include <TopExp_Explorer.hxx>
#include <TopoDS.hxx>
#include <TopoDS_Shell.hxx>
#include <TopoDS_Solid.hxx>
#include <cstdint>
#include <cstdio>
#include <fstream>
#include <sstream>

int main(int argc, char** argv) {
    if (argc < 2) return 1;
    const TopoDS_Shape box = BRepPrimAPI_MakeBox(10.0, 10.0, 10.0).Shape();
    TopExp_Explorer shells(box, TopAbs_SHELL);
    TopoDS_Shell shell = TopoDS::Shell(shells.Current());
    shell.Reverse();
    BRep_Builder b;
    TopoDS_Solid solid;
    b.MakeSolid(solid);
    b.Add(solid, shell);
    std::ostringstream os(std::ios::binary);
    BinTools::Write(solid, os, Standard_False, Standard_False, BinTools_FormatVersion_CURRENT);
    const std::string brep = os.str();
    const uint32_t head[3] = {2u, 0u, 0u}; // version 2, no faces and no edges named
    std::ofstream out(argv[1], std::ios::binary);
    out.write("QYMB", 4);
    out.write(reinterpret_cast<const char*>(head), sizeof head);
    out.write(brep.data(), static_cast<std::streamsize>(brep.size()));
    std::printf("wrote %s: %zu bytes\n", argv[1], 4 + sizeof head + brep.size());
    return 0;
}
