//! `dkrt_holder`: the loaded module that holds most of a service's pool, for the menu's text of a full resource.

use super::pool_figures::service_pool;
use super::rt::{get, Rt};
use crate::package::loader::{Images, Registry};
use dkrt_abi::package_platform::PackagePlatform;

/// The id (`author/name`, NUL padded) of the module that holds most of the pool `name` of the service `service` (name hashes) over the lifecycle `rt`, its units and how many
/// other modules hold some. `None`: the pool is not a service's that is up, or no module holds it.
pub(crate) unsafe fn holder_of<P: PackagePlatform, M: Images, R: Registry>(
    rt: &mut Rt<P, M, R>,
    service: u32,
    name: u32,
) -> Option<(&'static [u8], u32, u32)> {
    let manager = rt.manager()?;
    let key = service_pool(manager, service, name)?;
    let (holder, units, more) = manager.ledger().largest_holder(key)?;
    let module = crate::package::records::module(holder.0 as usize);
    Some((&module.name, units, more))
}

/// [`holder_of`] for the menu: the id, or null with `units` and `more` unwritten. UI task.
///
/// # Safety
/// `units` and `more` are valid for a write.
pub(crate) unsafe extern "C" fn dkrt_holder(
    service: u32,
    name: u32,
    units: *mut u32,
    more: *mut u32,
) -> *const u8 {
    match get().and_then(|rt| holder_of(rt, service, name)) {
        Some((file, held, others)) => {
            *units = held;
            *more = others;
            file.as_ptr()
        }
        None => core::ptr::null(),
    }
}
