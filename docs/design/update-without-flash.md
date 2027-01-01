# Update digikit without a flash

Status: agreed with Em 2026-12-30; the rule was changed 2026-12-31 after review, and on 2027-01-01 a complete update keeps the old files.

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
| B | In an open update, a kept file whose place is empty goes back there before anything else: before an update, the way back and the removal of old files. In a complete update an empty place was emptied after it and stays empty. |
| C | An update is complete when the new package runs and every selected module has loaded (a service is loaded for the modules that need it). "The new one runs" means that it reports the hash the record names: no report is "not known", never yes. A complete update keeps the old package and the old files. They go when the next update has its new files on the card, read back, or when the user says Remove Old Files. |
| D | The old package is one that has run, not only one that lies on the card. |
| E | In every state a digikit runs, or the way back that is offered is right, or the page says what to do. |

`firmware/update-state.ts` holds these rules and nothing else does: the card's listing, the record, what runs and what has loaded go in; the state, the offer or a list of renames and deletes comes out. `packages/workbench-core/tests/update-model.test.ts` runs every short sequence of updates, the way back, the removal, the user, another Workbench and a full card on a fake card, with a stop and a busy answer at every change of each run. A run that nothing disturbed must succeed, a disturbed one may fail only in a way that explains itself, and the rules are checked after each step.

### The states

| State | The record | What is offered |
| --- | --- | --- |
| no update | none | Install System Package, when the card or the device has another package |
| open | an update has begun | Install System Package (to go on), the way back, Remove Old Files |
| complete | `complete` | the way back and Remove Old Files, also days later; nothing is wrong, so the page says it in one quiet line |

An open update is **complete** as in rule C. When its old package is not one to go back to (the Workbench brought the old package again, or it is gone from the card), nothing is kept and the record is removed at once.

**The next update** over a complete one leaves it as it was while it uploads its package: a refusal, a full card or a failed upload changes nothing of the way back. At its first change of the card files it writes a record of its own, keeps the complete one as `digikit/update-before`, and keeps its own old files in the other of the two folders, so the two never meet. While it has neither kept a file nor brought its package, it has changed nothing: the complete one is what is offered, and the next step takes the newer record away again. The files of `before` are removed once the new card files are written and the new package is in its place, both read back: after the swap, or when the new update is complete. Until then the way back of the new update returns the device to the complete update, which offers its own way back again.

**A way back has begun only when the record says so.** Before its first step the way back of a complete update renames the record to `digikit/update-back`; nothing is concluded from the files that lie on the card, so a package that another Workbench installed changes nothing of a complete update. The way back writes no file, so it runs on a full card: only renames, deletes, RETRY and one restart. Its first step on the card moves the package. A way back that was cut before that has taken no step: while the new package is in its place and was never moved aside, the update is complete again, and the next step renames the record back.

On a card too full to mark an update complete, it stays open and a later step marks it.

When the running package cannot be kept (no package runs, as after a flash, or the running one is not the file on the card), or it is the package that the update brings, the complete record is opened again and its old package stays the old one.

**What happened in between** is read from the card and from INFO. The record keeps the modules, services and port files as the card step left them, so each one that was added, replaced or deleted since, by the user or by anyone else, is named:

| | On the way back |
| --- | --- |
| added, or replaced where no old file is kept | stays; it may not load on the old version, and the result names what did not load |
| replaced where an old file is kept | the old file is put back and the file there moves to `digikit/saved/` |
| a module moved by digikit after a complete update | the old file is put back at the new path |
| a module no longer at its place after a complete update (deleted) | stays away; the old copy moves to `digikit/saved/` |
| a service or port file deleted | the old one is put back, because the old version needs it |
| a project file above 16 KB | an older digikit does not read it and writes over it ([digikit-project](digikit-project.md)) |
| a flash (the core has another name than when the old package ran) | the old package may not start on it |
| another Workbench or computer | nothing differs: all is on the card |

These lines are shown before the way back writes anything, and the user can stop (the page: a second click, Put Back Anyway; `wb transfer update --back --yes`). A card step that never ended says nothing of the files: who wrote them is not known. The files as a card step left them belong to one update and end with it; an empty folder is no file.

### On the card

| Card path | What |
| --- | --- |
| `digikit/update` | the record: the package that the update brings (`to`), the package that a restart was last asked for (`tried`), and for each path that it changes the old file (`old`), the files that an update wrote or brought (`ours`) and the file that takes the old one's place (`placed`); the moves since (`moves`) |
| `digikit/update-before` | the record of the complete update, while a newer one still has its old files on the card |
| `digikit/update-back` | the record of a complete update once its way back has begun |
| `digikit/update-new/system.dksp` | the new package until it takes the live path |
| `digikit/update-old/<path>`, `digikit/update-old-2/<path>` | the old package and the replaced files, moved by rename; an update after a complete one uses the other folder |
| `digikit/saved/<path>` | files that no rule allows to delete (`saved-2/` and so on when the name is taken). Nothing loads them, and nothing removes them |

**The order** (`firmware/package-update.ts`): write the record; upload the new package beside the live one and verify it; rename the old card files away and write the new ones; record what was written; rename the old package away and the new one to its place; remove the files of `before`; RETRY; one restart. The running package reports the hash of its file; when it is `to` and the modules have loaded, the update is complete. The boot selection is not written. A stop anywhere is completed by the same step. The card needs room for the old and the new files, and for the files of a complete update until the new ones are on the card; a new update asks this before its first write, and names Remove Old Files when that would make room. While an update to another package is open, the step runs for this one too, also when it is the one that runs.

**With nothing to bring** (after a flash, at the emulator's start, and after an update) the same card step (`card/update.ts`) brings the card to the package on it: digikit's modules go to their paths (`card/placement.ts`, as Install does), every service and port file of ours that differs from this Workbench's build is replaced when the build fits that package (`card/providers.ts`, also the rule of Install and live Load), and the services that no module needs are deleted (none while old files of an update are kept). A second copy of a module with other content is left and named `copy`; the file at the module's own path is brought like any other. A package that cannot say what it is gets nothing; each file is named `needs the update`. The Transfer page's line "N modules are out of date. M service files are out of date." takes its count from the same plan (`planCardUpdate`), and Replace runs this step at once. A module is tagged out of date when the runtime refuses it, or when it is digikit's and differs from the build; one of another author that loads is tagged differs, and is not counted or written. A module that is out of date and the step cannot write stays counted; its row says why. A module in source is not compiled to count it: one with the same version and other bytes is not counted, and is written when the step runs.

**Three states** (`card/kept-update.ts` reads the record for every operation, and `firmware/update-state.ts` uses the same reading): no update, an open one, a complete one. A way back that has begun counts as open. A newer update that has changed nothing yet leaves the complete one standing.

**While an update is open**:

- An operation that brings a package (an update's step, a flash, the emulator's start with a new package) writes the card files with it. The record and the kept files are not touched. Only an update's own step records what it writes.
- The card step with no package brought changes nothing and says that the update is not complete. It names every way out (Install System Package, Put Old System Package Back, Remove Old Files; `wb` adds its commands): with a module that never loads, updating again does not close the update.
- Nothing is moved or deleted on its own: no move to a module's path, no delete of a second copy. Install refuses a module that would have to move first.
- Install writes the modules the user chose and the services and port files that are missing; it replaces no other service. Delete removes the files the user chose.
- What the way back does over these: at a path that the record names, the file that Install or a flash wrote moves to `digikit/saved/` and the old file comes back. Any other path stays as it was written; when the old package refuses such a module, the Transfer page shows it.

**While old files are kept** (an open or a complete update) no service that no module needs is deleted, by the card step, Install or Delete: the way back may put back a module that needs it. A service that stays does no harm.

**After a complete update** Install, Delete and the card step work otherwise as with no update, and leave `digikit/update*` and `digikit/saved/` alone. The update runs the card step once more after its own (`settleCardFiles`), for what its own step does not do (moves).

**A move is written down** (a module's path changed with the release). `applyMigration` (`card/placement.ts`), the one place that moves a module file, writes (from, to, hash) into the record on the card before each rename; with no record it writes nothing. The way back follows an entry when a file is at the new path and none at the old one (`firmware/followed-moves.ts`): the old file goes to the new path, where the selection names it. An entry whose rename did not happen says nothing, and the next run does the move. The hash is recorded and not compared: Install writes a new build at the new path right after the move. A record from before has no entries, and such a module is named as no longer at its place. A move writes the record first, so a full card refuses it.

**A restart is due** (`card/restart.ts`) when the run wrote a file, or when a loaded service (by its content hash) or a loaded module (by its version) is not the card's file. Not noticed after a run that stopped before its restart: a loaded module with the same version and other bytes, a port file, and a module that the last boot refused and that was rewritten.

**Active** is what the device runs: the package reports the content hash of the file it was started from (MODULES, bit 3 of the flags). A package on the card that does not run gets its restart.

**RETRY** comes before every restart. It clears the core's crash counter, which an upload of the package clears on its own and a rename does not.

**The way back** (Put Old System Package Back; `wb transfer update --back`) is offered while the old package of an open or complete update is on the card: the old package first, because it starts the device, then each card file, then RETRY and one restart. A file that cannot be put back is named, and the way back can be taken again. The install rule is not asked, because that package ran on this core. Nothing is uploaded.

**A package that did not start** leaves the device core-only. When it hangs, the flashed core leaves it out after four bad boots (`safe_mode.rs`): the user turns the device off and on until the screen says CORE ONLY. The safe-mode key does not help: a safe boot starts the package without modules. The same package is then not started again without a word: the page says that it did not start last time and offers the way back first; the command line needs `--again`.

**Remove Old Files** (`wb transfer update --remove-old`) is offered when a package that reports its hash, not the old one, runs while there is a record: the update is complete, a module did not load, or another Workbench installed a package. The user keeps what runs, and is told that the old package cannot be put back after it.

**Owners.** `firmware/update-state.ts`: the rules, pure, with `firmware/card-moves.ts` for the renames and deletes on a listing and `firmware/followed-moves.ts` for the moves that digikit made since. `UpdateRecord` (`firmware/update-record.ts`): the record and the files on the card. `activateSystemPackage`: card files before the package is live, on the flash path as on the update. `updatePackage`, `restorePackage`, `removeOldFiles` and `packageOffer`: the step, the way back, the removal and what the page offers. `firmware/way-back-warnings.ts`: what the user reads before going back, pure.

**CORE ONLY.** No module can load without the package, so a plain restart (`wb transfer restart`, the Restart button) is refused there with that reason: it would wait for modules that cannot come.

### Limits

- **A package too old to report its hash** (every package before this update) is never taken for the new one, so no old file goes while it runs, and Remove Old Files is not offered. For the way back it counts as running the file on the card. When another package was copied over it, the device was not restarted and no old file is kept, that copy is taken for the old one: the way back brings a package that never ran, and the copy is removed after the update. Nothing on the card can tell the two apart.
- When a Workbench installs such an older package over an open update, only Install System Package ends the update.
- **B** is done by the update, the way back and Remove Old Files, not by a module install. It can fill an empty place first; the kept file is then saved, not lost.
- A stop between the card files and the record of what was written leaves new files that the record does not know. The way back saves them instead of deleting them.

**Not covered.** A package that needs a new function of the core still needs a flash.
