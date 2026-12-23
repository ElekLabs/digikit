//! `HookRow`: one hook of a service file as data, the row of the generated `HOOKS` table (`patchkit gen` writes it from the `[[hook]]` entries of `dks/module.toml`).

/// Where a hook installs. The runtime does not evaluate it: `patchkit` resolves it at pack time into the device mask of the entry in the header table, and the commit drops
/// the declarations of entries that are not the device's.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Need {
    /// Every device whose port declares the site.
    Always,
    /// Only these devices (short names of `devices/*.toml`).
    Devices(&'static [&'static str]),
    /// Wherever the device's port declares the site; a port that lacks it is no error.
    Optional,
}

/// One hook: the site's name, the entry of the file that handles it and where it installs.
#[derive(Clone, Copy, Debug)]
pub struct HookRow {
    pub name: &'static str,
    pub entry: unsafe extern "C" fn(),
    pub need: Need,
}

/// The declarations of `rows`, as `(name hash, entry)` in the order of the rows: what `init` hands to `declare_provider`. Evaluated at compile time.
pub const fn hook_words<const N: usize>(rows: &[HookRow]) -> [(u32, *const u8); N] {
    assert!(rows.len() == N);
    let mut out = [(0u32, core::ptr::null::<u8>()); N];
    let mut i = 0;
    while i < N {
        out[i] = (
            crate::name_hash(rows[i].name),
            rows[i].entry as *const () as *const u8,
        );
        i += 1;
    }
    out
}

/// The entries of the assembler a service names in its generated `HOOKS`: on the ColdFire each is a label of the assembler (`extern "C"`), on a host build (the assembly test of
/// the runtime runs the declarations of `service!`) an empty function, so that the entry addresses exist.
#[macro_export]
macro_rules! hook_entries {
    ($($name:ident),* $(,)?) => {
        $(
            #[cfg(target_arch = "m68k")]
            extern "C" {
                pub fn $name();
            }
            #[cfg(not(target_arch = "m68k"))]
            pub extern "C" fn $name() {}
        )*
    };
}
