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

### What always holds

| | Rule |
| --- | --- |
| A | A file is deleted only when the record names it and the file that takes its place is on the card, read back. Any other file is never deleted: where it is in the way, it moves to `digikit/saved/` and the user is told its name. |
| B | A kept file whose place is empty goes back there before anything else: before an update, the way back and the removal of old files. |
| C | The old package and the old files go only when the new package runs and every selected module has loaded (a service is loaded for the modules that need it), or when the user says Remove Old Files. |
| D | The old package is one that has run, not only one that lies on the card. |
| E | In every state a digikit runs, or the way back that is offered is right, or the page says what to do. |

`firmware/update-state.ts` holds these rules and nothing else does: the card's listing, the record, what runs and what has loaded go in; the state, the offer or a list of renames and deletes comes out. `packages/workbench-core/tests/update-model.test.ts` runs every short sequence of updates, the way back, the user, another Workbench, stops, a busy device and a full card on a fake card, and checks the rules after each step.

### On the card

| Card path | What |
| --- | --- |
| `digikit/update` | the record: the package that the update brings (`to`), and for each path that it changes the old file (`old`), the files that an update wrote or brought (`ours`) and the file that takes the old one's place (`placed`) |
| `digikit/update-new/system.dksp` | the new package until it takes the live path |
| `digikit/update-old/<path>` | the old package and the replaced files, moved by rename |
| `digikit/saved/<path>` | files that no rule allows to delete (`saved-2/` and so on when the name is taken). Nothing loads them, and nothing removes them |

**The order** (`firmware/package-update.ts`): write the record; upload the new package beside the live one and verify it; rename the old card files away and write the new ones; record what was written; rename the old package away and the new one to its place; RETRY; one restart. The running package reports the hash of its file; when it is `to` and the modules have loaded, the old files and the record are removed, the package first. The boot selection is not written. A stop anywhere is completed by the same step. The card needs room for the old and the new files; a new update asks this before its first write.

**Active** is what the device runs: the package reports the content hash of the file it was started from (MODULES, bit 3 of the flags). A package on the card that does not run gets its restart.

**RETRY** comes before every restart. It clears the core's crash counter, which an upload of the package clears on its own and a rename does not.

**The way back** (Put Old System Package Back; `wb transfer update --back`) is offered while the old package of an open update is on the card: the old package first, because it starts the device, then each card file, then RETRY and one restart. A file that cannot be put back is named, and the way back can be taken again. The install rule is not asked, because that package ran on this core. Nothing is uploaded.

**Remove Old Files** (`wb transfer update --remove-old`) is offered when another package than the old one runs and an update is still open: a module did not load, or another Workbench installed a package. The user keeps what runs.

**Owners.** `firmware/update-state.ts`: the rules, pure, with `firmware/card-moves.ts` for the renames and deletes on a listing. `UpdateRecord` (`firmware/update-record.ts`): the record and the files on the card. `activateSystemPackage`: card files before the package is live, on the flash path as on the update. `updatePackage`, `restorePackage`, `removeOldFiles` and `packageOffer`: the step, the way back, the removal and what the page offers.

### Limits

- **A package too old to report its hash** counts as running the file on the card. When another package was copied over it and the device was not restarted, that copy is taken for the old one: the way back brings a package that never ran, and the copy is removed after the update. Nothing on the card can tell the two apart. A package with a hash never counts as running the file on the card when it was started from another, so it gets one restart.
- **B** is done by the update, the way back and Remove Old Files, not by a module install or a flash. Those can fill an empty place first; the kept file is then saved, not lost.
- A stop between the card files and the record of what was written leaves new files that the record does not know. The way back saves them instead of deleting them.
- A package that hangs does not answer. The message says to restart the device and then take the way back.

**Not covered.** A package that needs a new function of the core still needs a flash.
