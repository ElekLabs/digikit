//! Where the firmware keeps the effect views and the layout of their page lists. The service file fills it from the port (`dks/src/views.rs`); a host test from its fake.

/// The address of the `MainScreenView *` variable (0: there are no views), where in it the three views are (`VIEWS` order) with the vptr of each, and where in a view its list is.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ViewFacts {
    pub main: u32,
    pub vptr: [u32; 3],
    pub view_at: [u32; 3],
    pub begin_at: u32,
    pub end_at: u32,
    pub cap_at: u32,
    pub index_at: u32,
}
