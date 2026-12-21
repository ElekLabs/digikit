# core/package-shared

The compiler helpers (`__muldi3`, `__udivdi3`, `__divdi3`, ...) that the parts of the **system package** use, defined once. A part (`core/digikit-menu`, `core/ui-components`) is built with `Role::PackagePart` (`packages/patchkit-build/src/build/cf.rs`): it leaves every helper undefined and names its sections and local symbols after itself. `patchkit build` of this module takes the union of the undefined helper names of the part objects and links exactly those members of the ColdFire libgcc into `build/package-shared.dko.json` (`packages/patchkit-build/src/build/shared.rs`). `patchkit syspkg build` links it next to the parts, with no toolchain; `with_part` refuses a repeated section or symbol, so a helper in two places fails the build.

A new part needs nothing here. Its object is added to `sources` of `[package_shared]`, to `PACKAGE_PARTS` (`packages/patchkit-module/src/syspkg.rs`) and to the `--part` list of `core/runtime:package`.
