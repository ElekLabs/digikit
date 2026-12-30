# Update digikit without a flash

Status: agreed with Em 2026-12-30; the rule was changed 2026-12-31 after review.

**Problem.** digikit is a small flashed core and a system package on the card. The Workbench compared versions with the ones the CORE reports, so each new version number asked for a flash, also when the flashed part did not change.

**Rule.** A core is named by its content, and a package lists the cores it runs on. Is the device's core in the list of the package that is to be installed? Yes: install. No, or not known: flash needed. No version is compared and no counter is kept. Stage 1 still checks the resident table version at boot, as the device's own safety net.

**The name** (`patchkit::core_name`) is a digest over what the release's standard `device` patch set flashes on a stock firmware: each written site with address and bytes, the DSP image and the flashed objects, without the identity record. A place in our own new memory counts as the symbol it names, so that a release, which moves functions, keeps the name; a stock address counts as it is, so that a wrong port gives another name. patchkit writes the 8 bytes into the core's identity record (`DKRT_IDENTITY`), and INFO ends with them (capability `CORE_IDENTITY`). A core of release 0.21.7 has no record: the lists name it `0.21.7` (commit f571a1c591, proven on the emulator).

**The name does not cover** a user's content modules, the Firmware page's options (custom boot screen) or the emulator's patch set: all of them report the release's name. So none of these devices is asked for a flash without need. The other side: a package cannot ask for an option.

**The list** is `[cores.DEVICE]` of `sdk/decl/runtime.toml` and travels in the package's envelope. The build fails when today's core is not in it, until it is declared: `still-runs` (the core is added) or `needs-this-core` (the list starts anew). Two branches that merge build a third core, which must be declared again. An older package does not list a newer core, so a downgrade asks for a flash too. A machine with no stock firmware (CI) cannot name a core: it compares a hash of the flashed part's inputs, which fails the build and decides nothing on a host.

**Parts**

| Owner | What |
| --- | --- |
| install plan (`patchkit-module` syspkg/install_plan.rs) | the one rule; used by the Workbench on the desktop and in the browser and by the command line |
| system package | its version and service ABI at the end of a MODULES reply (bit 2 of the request's flags). An older package ignores the bit: then INFO holds, since both were installed together |
| host: `deviceRuntime()` | the version and ABI that modules and services are judged by: the package's. In safe mode with no package to ask they are not known, and nothing is judged |

**Proof.** The rule over listed and unlisted cores (unit). On the emulator (`packages/patchkit-module/tests/update`): the image of the oldest listed core (`tools/nx/oldest-core-image.mjs`) with today's package and services.

**The limit of that proof.** The gate picks the test by folder, so when the install rule changes. It does NOT pick it for a change of the list alone, which is in `sdk/decl` (open: move the list beside the rule, or give the folder a part in `config/gate.json`); until then run it by name with each declaration. A change of the package alone does not run it either: what protects there is the table check at boot (the minor version and the size of each group, so also a package that uses an entry newer than its stated minimum is refused: `runtime/core` resident tests).

**Releases without the record.** The lists hold 0.21.7 only. The branch feat/fx-smooth may ship 0.21.8 without the record: whoever merges second adds `0.21.8` to the lists.

**Mac and Linux** build the same name (checked 2026-12-31): the objects built in the CI toolchain image (`tools/ci/local-objects.sh`), laid over a Mac checkout, pass `core-list check` with the names that the Mac's own objects gave. A change of the toolchain must be checked again.

**Not built yet.** The Workbench keeps no copy of the old package, does not install services and package as one update with one restart, and does not offer to put the old ones back. A break between the services and the package leaves services that the old package refuses; installing again completes it.

**Not covered.** A package that needs a new function of the core still needs a flash.
