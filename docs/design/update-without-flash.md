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
| C | The old package and the old files go only when the new package runs and every selected module has loaded (a service is loaded for the modules that need it), or when the user says Remove Old Files. "The new one runs" means that it reports the hash the record names: no report is "not known", never yes. |
| D | The old package is one that has run, not only one that lies on the card. |
| E | In every state a digikit runs, or the way back that is offered is right, or the page says what to do. |

`firmware/update-state.ts` holds these rules and nothing else does: the card's listing, the record, what runs and what has loaded go in; the state, the offer or a list of renames and deletes comes out. `packages/workbench-core/tests/update-model.test.ts` runs every short sequence of updates, the way back, the removal, the user, another Workbench and a full card on a fake card, with a stop and a busy answer at every change of each run. A run that nothing disturbed must succeed, a disturbed one may fail only in a way that explains itself, and the rules are checked after each step.

### On the card

| Card path | What |
| --- | --- |
| `digikit/update` | the record: the package that the update brings (`to`), the package that a restart was last asked for (`tried`), and for each path that it changes the old file (`old`), the files that an update wrote or brought (`ours`) and the file that takes the old one's place (`placed`) |
| `digikit/update-new/system.dksp` | the new package until it takes the live path |
| `digikit/update-old/<path>` | the old package and the replaced files, moved by rename |
| `digikit/saved/<path>` | files that no rule allows to delete (`saved-2/` and so on when the name is taken). Nothing loads them, and nothing removes them |

**The order** (`firmware/package-update.ts`): write the record; upload the new package beside the live one and verify it; rename the old card files away and write the new ones; record what was written; rename the old package away and the new one to its place; RETRY; one restart. The running package reports the hash of its file; when it is `to` and the modules have loaded, the old files and the record are removed, the package first. The boot selection is not written. A stop anywhere is completed by the same step. The card needs room for the old and the new files; a new update asks this before its first write. While an update to another package is open, the step runs for this one too, also when it is the one that runs.

**With nothing to bring** (after a flash, at the emulator's start, and after an update) the same card step (`card/update.ts`) brings the card to the package on it: digikit's modules go to their paths (`card/placement.ts`, as Install does), every service and port file of ours that differs from this Workbench's build is replaced when the build fits that package (`card/providers.ts`, also the rule of Install and live Load), and the services that no module needs are deleted. A second copy of a module with other content is left and named `copy`; the file at the module's own path is brought like any other. A package that cannot say what it is gets nothing; each file is named `needs the update`. On the Transfer page the line "N modules are out of date" counts the same files; Replace selects the modules for Install, and with only service files it runs the step.

**While an update is open** (its record is on the card, `card/open-update.ts`):

- An operation that brings a package (an update's step, a flash, the emulator's start with a new package) writes the card files with it. The record and the kept files are not touched. Only an update's own step records what it writes.
- The card step with no package brought changes nothing and says that the update is not complete.
- Nothing is moved or deleted on its own: no move to a module's path, no delete of a second copy or of a service that no module needs (also in Delete). A kept old module may need such a service, and the way back does not bring it. Install refuses a module that would have to move first.
- Install writes the modules the user chose and the services and port files that are missing; it replaces no other service. Delete removes the files the user chose.
- What the way back does over these: at a path that the record names, the file that Install or a flash wrote moves to `digikit/saved/` and the old file comes back. Any other path stays as it was written; when the old package refuses such a module, the Transfer page shows it.

**A restart is due** (`card/restart.ts`) when the run wrote a file, or when the device runs something else than the card holds: a loaded service by its content hash, a loaded module by its version, and a selected module that the last boot did not load although its file is now this Workbench's build and the reason was the file (missing, unreadable, broken, another runtime or ABI) or a service that is on the card and does not run. Not noticed after a run that stopped before its restart: a loaded module with the same version and other bytes, a port file, and a module that was refused for any other reason (room, a key, a kind, init, its DSP part).

**Active** is what the device runs: the package reports the content hash of the file it was started from (MODULES, bit 3 of the flags). A package on the card that does not run gets its restart.

**RETRY** comes before every restart. It clears the core's crash counter, which an upload of the package clears on its own and a rename does not.

**The way back** (Put Old System Package Back; `wb transfer update --back`) is offered while the old package of an open update is on the card: the old package first, because it starts the device, then each card file, then RETRY and one restart. A file that cannot be put back is named, and the way back can be taken again. The install rule is not asked, because that package ran on this core. Nothing is uploaded.

**A package that did not start** leaves the device core-only. When it hangs, the flashed core leaves it out after four bad boots (`safe_mode.rs`): the user turns the device off and on until the screen says CORE ONLY. The safe-mode key does not help: a safe boot starts the package without modules. The same package is then not started again without a word: the page says that it did not start last time and offers the way back first; the command line needs `--again`.

**Remove Old Files** (`wb transfer update --remove-old`) is offered when a package that reports its hash, not the old one, runs while an update is open: a module did not load, or another Workbench installed a package. The user keeps what runs, and is told that the old package cannot be put back after it.

**Owners.** `firmware/update-state.ts`: the rules, pure, with `firmware/card-moves.ts` for the renames and deletes on a listing. `UpdateRecord` (`firmware/update-record.ts`): the record and the files on the card. `activateSystemPackage`: card files before the package is live, on the flash path as on the update. `updatePackage`, `restorePackage`, `removeOldFiles` and `packageOffer`: the step, the way back, the removal and what the page offers.

### Limits

- **A package too old to report its hash** (every package before this update) is never taken for the new one, so no old file goes while it runs, and Remove Old Files is not offered. For the way back it counts as running the file on the card. When another package was copied over it, the device was not restarted and no old file is kept, that copy is taken for the old one: the way back brings a package that never ran, and the copy is removed after the update. Nothing on the card can tell the two apart.
- When a Workbench installs such an older package over an open update, only Install System Package ends the update.
- **B** is done by the update, the way back and Remove Old Files, not by a module install. It can fill an empty place first; the kept file is then saved, not lost.
- A stop between the card files and the record of what was written leaves new files that the record does not know. The way back saves them instead of deleting them.

**Not covered.** A package that needs a new function of the core still needs a flash.
