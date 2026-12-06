//! The relay pool at run time (docs/plans/site-relay.md sections 3.3 to 3.5): [`RelayPool`] holds which entries are claimed and owned, [`RelayEntry`](entry::RelayEntry) is one
//! entry's memory layout and its writes. The installer drives the pool; the pool knows nothing of the installer.

mod entry;
mod pool;

pub(crate) use pool::{EntryId, RelayPool};
