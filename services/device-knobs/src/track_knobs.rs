//! [`TrackKnobs`]: which owners of stock rows a sound track has now: its machine, its filter type and what every sound has.
use dkrt_svc_device_knob_rows::StockRow;

/// The facts of a device's sound knobs (`[knobs]` of `devices/*.toml`, written into the service file).
#[derive(Clone, Copy, Debug)]
pub struct KnobFacts {
    /// The owners below this are the machine types of the device.
    pub machine_owners: u8,
    /// The owner of the knobs of filter type 0; the owner of type `t` is this plus `t` (finding 148). `None`: the device's filter has no owner of its own.
    pub filter_owner_first: Option<u8>,
    /// The filter types that have knobs.
    pub filter_types: u8,
    /// The owners that every sound track has.
    pub common: &'static [u8],
}

impl KnobFacts {
    /// Whether rows of `owner` are knobs of a sound at all.
    pub fn sound(&self, owner: u32) -> bool {
        let Ok(owner) = u8::try_from(owner) else {
            return false;
        };
        owner < self.machine_owners
            || self.filter_type_of(owner).is_some()
            || self.common.contains(&owner)
    }

    fn filter_type_of(&self, owner: u8) -> Option<u8> {
        let kind = owner.checked_sub(self.filter_owner_first?)?;
        (kind < self.filter_types).then_some(kind)
    }
}

/// What one track has now.
#[derive(Clone, Copy, Debug)]
pub struct TrackKnobs {
    /// The machine type; negative: none.
    pub machine: i32,
    /// The filter type; `None` on a device without filter owners.
    pub filter: Option<u8>,
}

impl TrackKnobs {
    /// Whether the knob of `row` is on the track.
    pub fn admits(&self, facts: &KnobFacts, row: &StockRow) -> bool {
        let Ok(owner) = u8::try_from(row[0]) else {
            return false;
        };
        if owner < facts.machine_owners {
            return i32::from(owner) == self.machine;
        }
        match facts.filter_type_of(owner) {
            Some(kind) => self.filter == Some(kind),
            None => facts.common.contains(&owner),
        }
    }
}

#[cfg(test)]
mod tests;
