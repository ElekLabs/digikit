use super::session::Handle;
use crate::package::loader::discover::PATH_CAP;
use crate::package::loader::{Images, Registry};
use dkrt_abi::package::PackageId;
use dkrt_abi::package_platform::PackagePlatform;
use dkrt_abi::provider::{Status, Step};
use dkrt_lifecycle::PackageMemory;
use dkrt_sdk::E_NOT_FOUND;

/// Gives a package its memory: the checks of its file, the arena block, the image with the relocations that name the image, and its record
/// (`Loader::package_place`; `Loader::package_free` for a record that was placed and not started). A package whose platform-table rows are stuck is never freed: its block stays placed and counted.
pub struct RtPackageMemory<P: PackagePlatform, M: Images, R: Registry>(Handle<P, M, R>);

impl<P: PackagePlatform, M: Images, R: Registry> RtPackageMemory<P, M, R> {
    pub(super) fn new(h: Handle<P, M, R>) -> Self {
        RtPackageMemory(h)
    }
}

impl<P: PackagePlatform, M: Images, R: Registry> PackageMemory for RtPackageMemory<P, M, R> {
    fn place(&mut self, package: PackageId) -> Result<u32, Status> {
        unsafe {
            let (s, l) = self.0.get();
            let mut buf = [0u8; PATH_CAP + 1];
            let path = s.path_of(package, &mut buf).ok_or(E_NOT_FOUND)?;
            let r = l.package_place(package, path, &mut s.flight);
            s.track(package, r)
        }
    }

    fn free(&mut self, package: PackageId) -> Step {
        let freed = unsafe { self.0.get().1.package_free(package) };
        if freed {
            Step::Done
        } else {
            Step::Pending
        }
    }
}
