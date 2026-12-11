use dkrt_abi::package_platform::PackagePlatform;

/// What one installer backend installs for one record and takes down again. The ColdFire backend ([`Installer`](super::Installer)) writes `jmp.l` over hook sites and fills slot words in
/// the image; the DSP backend ([`DspInstaller`](super::DspInstaller)) claims words of core/dsp-link's slot block. Both belong to the one lifecycle of the Loader: a file that fails after its
/// install, a module whose DSP part fails and an unload (hot reload) all end in `restore`.
pub trait Backend {
    /// The items of one install.
    type Items<'a>;
    /// Install `items` for record `rec`, all or nothing.
    unsafe fn install<P: PackagePlatform>(
        &mut self,
        p: &P,
        rec: u8,
        items: &Self::Items<'_>,
    ) -> Result<(), i32>;
    /// Take everything of `rec` down again (hook sites back to stock, slots cleared or released). Nothing of `rec` is left behind.
    unsafe fn restore<P: PackagePlatform>(&mut self, p: &P, rec: u8);
    /// Items installed for all records.
    fn count(&self) -> usize;
}
