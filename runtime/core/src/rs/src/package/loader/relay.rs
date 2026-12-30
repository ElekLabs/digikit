//! The relay pool at run time (docs/plans/site-relay.md sections 3.3 to 3.5 and 3.12): [`RelayPool`] holds which entries are claimed and the rows of their sites, [`RelayEntry`](entry::RelayEntry)
//! is one entry's memory layout and its writes, [`RowPool`](row_pool::RowPool) the cells the rows are taken from and [`SiteRows`](site_rows::SiteRows) one site's ordered list. The installer
//! drives the pool; the pool knows nothing of the installer.

mod entry;
mod pool;
mod row_pool;
mod site_rows;

pub(crate) use pool::{EntryId, RelayPool, BLOCK_BYTES};
