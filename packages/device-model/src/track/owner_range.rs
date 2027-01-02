//! [`OwnerRange`]: the owner numbers of the stock parameter rows that a part's knobs have.

/// What picks the owner that a track has now.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PickedBy {
    /// Every track of the kind has every one of the owners.
    Always,
    /// The owner is `first` plus the track's machine type.
    Machine,
    /// The owner is `first` plus the track's filter type.
    Filter,
}

impl PickedBy {
    pub fn from_name(name: &str) -> Option<PickedBy> {
        match name {
            "machine" => Some(PickedBy::Machine),
            "filter" => Some(PickedBy::Filter),
            _ => None,
        }
    }
}

/// `count` owner numbers from `first`: one or more, all of them 0 to 255.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct OwnerRange {
    first: u8,
    count: u8,
    pick: PickedBy,
}

impl OwnerRange {
    /// `None`: no number, or a number above 255.
    pub const fn new(first: u8, count: u8, pick: PickedBy) -> Option<OwnerRange> {
        if count == 0 || first.checked_add(count - 1).is_none() {
            return None;
        }
        Some(OwnerRange { first, count, pick })
    }

    pub const fn first(&self) -> u8 {
        self.first
    }

    pub const fn count(&self) -> u8 {
        self.count
    }

    pub const fn pick(&self) -> PickedBy {
        self.pick
    }

    /// The highest owner number of the range.
    pub const fn last(&self) -> u8 {
        self.first + (self.count - 1)
    }

    /// Every owner number of the range.
    pub fn numbers(&self) -> impl Iterator<Item = u8> {
        self.first..=self.last()
    }

    pub const fn overlaps(&self, other: &OwnerRange) -> bool {
        self.first <= other.last() && other.first <= self.last()
    }
}

#[cfg(test)]
mod tests;
