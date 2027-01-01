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

/// `count` owner numbers from `first`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct OwnerRange {
    first: u8,
    count: u8,
    pick: PickedBy,
}

impl OwnerRange {
    pub const fn new(first: u8, count: u8, pick: PickedBy) -> OwnerRange {
        OwnerRange { first, count, pick }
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

    pub const fn holds(&self, owner: u8) -> bool {
        owner >= self.first && owner - self.first < self.count
    }

    pub const fn overlaps(&self, other: &OwnerRange) -> bool {
        (self.first as u16) < other.first as u16 + other.count as u16
            && (other.first as u16) < self.first as u16 + self.count as u16
    }
}
