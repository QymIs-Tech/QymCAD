// The collections of shapes the bridge keeps, by short names over the OCCT 8 containers: a list of shapes, a set and
// an indexed set of shapes by identity, a map from shapes by identity, and the index of a shape's ancestors (an edge's
// faces, a vertex's edges).
#pragma once

#include <NCollection_DataMap.hxx>
#include <NCollection_IndexedDataMap.hxx>
#include <NCollection_IndexedMap.hxx>
#include <NCollection_List.hxx>
#include <NCollection_Map.hxx>
#include <TopTools_ShapeMapHasher.hxx>
#include <TopoDS_Shape.hxx>

/// A list of shapes, in order.
using QymShapeList = NCollection_List<TopoDS_Shape>;
/// A set of shapes by identity.
using QymShapeSet = NCollection_Map<TopoDS_Shape, TopTools_ShapeMapHasher>;
/// A set of shapes by identity, each with its index from 1.
using QymShapeIndex = NCollection_IndexedMap<TopoDS_Shape, TopTools_ShapeMapHasher>;
/// Each shape of one kind with the shapes of another kind it bounds or lies on, indexed from 1.
using QymShapeAncestors = NCollection_IndexedDataMap<TopoDS_Shape, QymShapeList, TopTools_ShapeMapHasher>;
/// A value for each shape, by identity.
template <class Value>
using QymShapeMap = NCollection_DataMap<TopoDS_Shape, Value, TopTools_ShapeMapHasher>;

/// Whether `shape` is one of the shapes of `list`, by identity.
inline bool qym_listed(const QymShapeList& list, const TopoDS_Shape& shape) {
    for (QymShapeList::Iterator it(list); it.More(); it.Next())
        if (it.Value().IsSame(shape)) return true;
    return false;
}
