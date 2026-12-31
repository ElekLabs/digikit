# Update digikit without a flash

Status: agreed with Em 2026-12-30; the rule was changed 2026-12-31 after review.

**Problem.** digikit is a small flashed core and a system package on the card. The Workbench compared versions with the ones the CORE reports, so each new version number asked for a flash, also when the flashed part did not change.

**Rule.** A host asks one question of the package that is to be installed: was the device's core built from the same source as the package, or does the package list it? Yes: install. No, or not known: flash needed. No version is compared and no counter is kept. A package that is installed, verified and running is not asked about at all. Stage 1 still checks the resident table version at boot, as the device's own safety net.

**Built from** (`patchkit::built_from`) is a hash of the inputs of a device's flashed part: the objects without the identity record, what the manifests say about placing and patching them, and the port anchors they name. It needs no stock firmware. **The name** (`patchkit::core_name`) is a digest over what the release's standard `device` patch set flashes on a stock firmware: each written site with address and bytes, the DSP image and the flashed objects. A place in our own new memory counts as the symbol it names, so that a release, which moves functions, keeps the name; a stock address counts as it is, so that a wrong port gives another name. patchkit writes both (8 bytes each) into the core's identity record (`DKRT_IDENTITY`) and refuses an image whose name it cannot compute; INFO ends with them (capability `CORE_IDENTITY`). A core without the record reports a version that many builds share, so it is listed by the id of its flashed image, `image:ID` (the oldest core images of commit f571a1c591, which the emulator tests boot; the header of the list says how a line is added). Any other image is asked for a flash, and the refusal comes with its id.

**Neither covers** a user's content modules, the Firmware page's options (custom boot screen) or the emulator's patch set: all of them report the release's values. So none of these devices is asked for a flash without need. The other side: a package cannot ask for an option.

**The list** is `packages/patchkit-module/src/syspkg/cores.toml`, beside the install rule, and travels in the package's envelope with what the package was built from. It is for older cores: a core that was flashed with this very package fits without it. A changed flashed part is declared: `still-runs` (the core is added) or `needs-this-core` (the list starts anew). Two branches that merge build a third core, which must be declared again. An older package does not list a newer core, so a downgrade asks for a flash.

**The two alarms.** CI has no stock firmware: it compares what the flashed part is built from with the record and fails on a difference. On a computer with the stock files, `mise run cores:check` fails when today's name is not in the list; a plain build does not run it. When both are missed: a core flashed with the package still installs it, and owners of older cores are asked for a flash, which is the safe side. One case is not safe: a change of patchkit's own site writers keeps what the part is built from, so only the check with stock files sees it, and it changes the name, not the list.

**Parts**

| Owner | What |
| --- | --- |
| install plan (`patchkit-module` syspkg/install_plan.rs) | the one rule; used by the Workbench on the desktop and in the browser and by the command line |
| system package | its version and service ABI at the end of a MODULES reply (bit 2 of the request's flags). An older package ignores the bit |
| host: `deviceRuntime()` | the version and ABI that modules and services are judged by: the package's. INFO's own hold only for a core without the record and a package without the identity; else, with no identity from the package, they are not known and nothing is judged |

**Proof.** The rule over built together, listed, neither, no record and no list (unit). On the emulator (`packages/patchkit-module/tests/update`): the image of the oldest listed core (`tools/nx/oldest-core-image.mjs`) with today's package and services.

**The limit of that proof.** The gate picks the test by folder: when the install rule or the list changes. It does not run for a change of the package alone; what protects there is the table check at boot (the minor version and the size of each group, so that a package that uses an entry newer than its stated minimum is refused too: `runtime/core` resident tests). A module with a DSP part is not tested on an old core.

**Mac and Linux** build the same name (checked 2026-12-31): the objects built in the CI toolchain image (`tools/ci/local-objects.sh`), laid over a Mac checkout, pass `core-list check` with the names that the Mac's own objects gave. A change of the toolchain must be checked again.

## The update step and the way back

Everything that an update needs to go on, or to go back, is on the card. So any Workbench and the command line can do either, and a second unit of the same model has nothing to do with the first. It uses only what a flashed core does without a system package: LIST, READ, writes, DELETE and RENAME.

| Card path | What |
| --- | --- |
| `digikit/update` | the record: the hash of the old package (`from`), of the new one (`to`), and the card files that are replaced |
| `digikit/update-new/system.dksp` | the new package until it takes the live path |
| `digikit/update-old/<path>` | the old package and the replaced files, moved by rename |

**The order** (`firmware/package-update.ts`): upload the new package beside the live one and verify it; write the record; rename the old files away; write the new card files; rename the old package away and the new one to its place; RETRY; one restart; the running package reports the hash of its file, and only then are the old files and the record removed. The boot selection is not written. A stop anywhere is completed by the same step: a file that was kept and not replaced goes back before the card files are planned again. The card needs room for the old and the new files; this is asked before the first write.

**Active** is what the device runs: the package reports the content hash of the file it was started from (MODULES, bit 3 of the flags). A package on the card that does not run gets its restart.

**RETRY** comes before every restart. It clears the core's crash counter, which an upload of the package clears on its own and a rename does not.

**The way back** (Put Old System Package Back; `wb transfer update --back`) is offered while an update is not complete: the old package first, because it starts the device, then each card file, then RETRY and one restart. A file that cannot be put back is named, and the way back can be taken again. The install rule is not asked, because that package ran on this core. Nothing is uploaded, and no file of the user is deleted.

**Owners.** `UpdateRecord` (`firmware/update-record.ts`): the record and the files on the card. `firmware/update-state.ts`: the state of the card and the moves that follow, pure. `activateSystemPackage`: card files before the package is live, on the flash path as on the update. `updatePackage`, `restorePackage` and `packageOffer`: the step, the way back and what the page offers.

A package older than the hash does not report it, so it never counts as running the file on the card: it gets one restart.

**Not covered.** A package that needs a new function of the core still needs a flash.
