//! The one union-find of the program: places `0..size` joined into groups, each group named by its lowest place, so
//! groups taken in the order of their names come out in one order on every run.

/// Places joined into groups (a union-find with the path halved on every walk). Each group is named by its lowest
/// place.
#[derive(Clone, Debug)]
pub struct Groups {
    up: Vec<usize>,
}

/// Two places a [`Groups::join`] puts in one group.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Joined {
    /// One place.
    pub one: usize,
    /// The other.
    pub other: usize,
}

impl Groups {
    /// `size` places, each a group of its own.
    #[must_use]
    pub fn new(size: usize) -> Groups {
        Groups { up: (0..size).collect() }
    }

    /// The name of the group of `place`: its lowest place. A place past the size is a group of its own.
    pub fn group(&mut self, place: usize) -> usize {
        let mut at = place;
        while let Some(&up) = self.up.get(at) {
            if up == at {
                break;
            }
            let grand = self.up.get(up).copied().unwrap_or(up);
            if let Some(slot) = self.up.get_mut(at) {
                *slot = grand;
            }
            at = grand;
        }
        at
    }

    /// The groups of `joined.one` and `joined.other` made one, named by the lower of their two names.
    pub fn join(&mut self, joined: Joined) {
        let one = self.group(joined.one);
        let other = self.group(joined.other);
        if let Some(slot) = self.up.get_mut(one.max(other)) {
            *slot = one.min(other);
        }
    }

    /// The name of the group of every place, in the order of the places.
    pub fn all(&mut self) -> Vec<usize> {
        (0..self.up.len()).map(|place| self.group(place)).collect()
    }
}
