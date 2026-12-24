//! Which region every triangle belongs to, and what each region holds: one type, so the two can never disagree.
//!
//! Every phase of the split moves triangles between regions. Kept as two lists by hand - the owner of each triangle
//! and the triangles of each region - one write without the other left a triangle in two regions or in none. Here
//! the lists are private and every method that moves a triangle writes both.

use std::collections::{BTreeMap, HashSet};

use crate::surface::Surface;

/// The triangles of one region and the surface they lie on; `None` where no surface was found.
#[derive(Clone, Debug, Default)]
struct Region {
    tris: Vec<usize>,
    surface: Option<Surface>,
    /// Whether its borders keep the sides of the mesh: a face no smooth border made.
    plain: bool,
}

/// A region as it is read: its triangles and its surface.
#[derive(Clone, Copy, Debug)]
pub(crate) struct RegionView<'a> {
    pub(crate) tris: &'a [usize],
    pub(crate) surface: Option<&'a Surface>,
}

/// Two regions joined: `into` takes every triangle of `from`.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Merge {
    pub(crate) into: usize,
    pub(crate) from: usize,
}

/// The regions of a prepared mesh, and the owner of every triangle.
#[derive(Clone, Debug)]
pub(crate) struct Partition {
    owner: Vec<Option<usize>>,
    regions: Vec<Region>,
}

impl Partition {
    /// No region yet over `triangles` triangles.
    pub(crate) fn new(triangles: usize) -> Partition {
        Partition { owner: vec![None; triangles], regions: Vec::new() }
    }

    /// The number of region places, emptied ones included.
    pub(crate) fn places(&self) -> usize {
        self.regions.len()
    }

    /// The places of the regions that hold a triangle, in order.
    pub(crate) fn ids(&self) -> impl Iterator<Item = usize> + '_ {
        (0..self.regions.len()).filter(|&r| !self.regions[r].tris.is_empty())
    }

    /// The region of triangle `t`; `None` while it belongs to none.
    pub(crate) fn owner(&self, t: usize) -> Option<usize> {
        self.owner.get(t).copied().flatten()
    }

    /// The triangles of region `r`.
    pub(crate) fn tris(&self, r: usize) -> &[usize] {
        self.regions.get(r).map_or(&[], |region| region.tris.as_slice())
    }

    /// The number of triangles of region `r`.
    pub(crate) fn size(&self, r: usize) -> usize {
        self.tris(r).len()
    }

    /// The surface of region `r`.
    pub(crate) fn surface(&self, r: usize) -> Option<&Surface> {
        self.regions.get(r).and_then(|region| region.surface.as_ref())
    }

    /// Region `r`: its triangles and its surface.
    pub(crate) fn region(&self, r: usize) -> RegionView<'_> {
        RegionView { tris: self.tris(r), surface: self.surface(r) }
    }

    /// Whether region `r` is a wall fitted by a spline.
    pub(crate) fn walled(&self, r: usize) -> bool {
        matches!(self.surface(r), Some(Surface::Spline(_)))
    }

    /// Whether the borders of region `r` keep the sides of the mesh.
    pub(crate) fn plain(&self, r: usize) -> bool {
        self.regions.get(r).is_some_and(|region| region.plain)
    }

    /// The borders of region `r` keep the sides of the mesh from now on.
    pub(crate) fn set_plain(&mut self, r: usize) {
        if let Some(region) = self.regions.get_mut(r) {
            region.plain = true;
        }
    }

    /// Region `r` given surface `surface`.
    pub(crate) fn set_surface(&mut self, r: usize, surface: Option<Surface>) {
        if let Some(region) = self.regions.get_mut(r) {
            region.surface = surface;
        }
    }

    /// A new region of `tris` on `surface`, the triangles taken from whatever regions held them.
    pub(crate) fn add(&mut self, tris: &[usize], surface: Option<Surface>) -> usize {
        self.regions.push(Region::default());
        let r = self.regions.len() - 1;
        self.gather(r, tris);
        self.regions[r].surface = surface;
        r
    }

    /// Region `into` takes `tris`, from whatever regions held them, after its own; its surface stays. A region left
    /// with no triangle loses its surface.
    pub(crate) fn gather(&mut self, into: usize, tris: &[usize]) {
        if into >= self.regions.len() {
            return;
        }
        let mut incoming: Vec<usize> = Vec::with_capacity(tris.len());
        let mut seen: HashSet<usize> = HashSet::with_capacity(tris.len());
        let mut taken_from: BTreeMap<usize, usize> = BTreeMap::new();
        for &t in tris {
            if t >= self.owner.len() || self.owner[t] == Some(into) || !seen.insert(t) {
                continue;
            }
            if let Some(old) = self.owner[t] {
                *taken_from.entry(old).or_default() += 1;
            }
            incoming.push(t);
        }
        for (old, count) in taken_from {
            let region = &mut self.regions[old];
            if count >= region.tris.len() {
                region.tris.clear();
                region.surface = None;
            } else {
                region.tris.retain(|t| !seen.contains(t));
            }
        }
        for t in incoming {
            self.owner[t] = Some(into);
            self.regions[into].tris.push(t);
        }
    }

    /// Region `into` takes every triangle of region `from`, after its own; `from` is left empty.
    pub(crate) fn join(&mut self, merge: Merge) {
        let Merge { into, from } = merge;
        if into == from || into >= self.regions.len() || from >= self.regions.len() {
            return;
        }
        let moved = core::mem::take(&mut self.regions[from].tris);
        self.regions[from].surface = None;
        for &t in &moved {
            self.owner[t] = Some(into);
        }
        self.regions[into].tris.extend(moved);
    }

    /// The same partition with its emptied regions dropped and the rest numbered again in order.
    pub(crate) fn compacted(self) -> Partition {
        let mut out = Partition::new(self.owner.len());
        for region in self.regions.into_iter().filter(|region| !region.tris.is_empty()) {
            let r = out.regions.len();
            for &t in &region.tris {
                out.owner[t] = Some(r);
            }
            out.regions.push(region);
        }
        out
    }
}
