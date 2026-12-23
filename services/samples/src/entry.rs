//! `Entry`: the entry of a client's pool that a call of a module names, as the three words of the call give it.

/// The handle of the client, the index of the entry and the token of the load that the call expects in it.
#[derive(Clone, Copy)]
pub struct Entry {
    handle: u32,
    index: u32,
    token: u32,
}

impl Entry {
    pub const fn new(handle: u32, index: u32, token: u32) -> Self {
        Entry {
            handle,
            index,
            token,
        }
    }

    pub(crate) const fn handle(&self) -> u32 {
        self.handle
    }

    pub(crate) const fn index(&self) -> u32 {
        self.index
    }

    pub(crate) const fn token(&self) -> u32 {
        self.token
    }
}
