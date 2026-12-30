# Workspace session

Status: Accepted 2026-12-04 (Em). Steps 1–6 in this PR.

This is the layer above [workspace persistence](workspace-persistence.md). The storage contract does not change. That covers the blobs, the atomic `workspace.json` commit, the sweep, capture then persist, the Persister's single flight, the machine-field rules, and the document with pure edits.

Marks: **[D]** read once in the working tree, **[O]** open.

## Why

The lifecycle is spread over six files: `workspace.ts`, `workspace-lifecycle.ts`, `workspace-leave.ts`, `workspace-target.ts`, `emulator/firmware.ts` and `WorkbenchShell.tsx`. Each bug class has a structural cause.

| Class | Cause today [D] |
| --- | --- |
| 1. Effect before the answer | `mayLeave` deletes the working folder (`workspace-leave.ts:102-108`) before `createUnsaved` runs. `createUnsaved` can then fail (`workspace.ts:266-274`, `600-610`), which leaves the old workspace open without its working blobs. Revert and Replace Card have the same shape: they ask first, then `run` can refuse them (`workspace.ts:857-865`, `workspace-card.ts:67-69`, `workspace.ts:334`). |
| 2. Many predicates | `blocked()` (`WorkbenchShell.tsx:602`); `disabled()` and `setUpBlock` (`workspace.ts:132-141`); the native menu's `enabled` (`WorkbenchShell.tsx:618`); `emulatorFree` and the shortcut table (`663-670`); `canReload` and `canColdBoot` (`RunControls.tsx:57-66`). Change Firmware is always enabled (`workspace-menu-items.ts:131`). Handlers return silently (`workspace.ts:812`, `834`, `847`, `874`). |
| 3. Flags | `quitting`/`leaving` (`workspace-leave.ts:56`, `110`); `inside` (`workspace.ts:190`); `booting` (`164`); `moving` (`workspace-target.ts:23`); `coldOnce` (`firmware.ts:166`); `opened()` escaping its step (`workspace-lifecycle.ts:45-50`). |
| 4. Three owners | The emulator session is held in three places: the document; `card`, `baseline` and `booting` (`workspace.ts:112-164`); and the `workspaceBoot` copy in `firmware.ts:144`, patched by four setters (`794-813`). Start boots from the document and a new mount (`workspace.ts:447-470`). Reload boots from the copy, with the `resumePair` of the first mount (`firmware.ts:554`, `626-630`). |
| 5. Timing | An effect on the app's target and device id writes the document's target (`workspace-target.ts:45-59`). |

Quit also bypasses the lifecycle: `leave.quit` takes no step and no job (`workspace-leave.ts:120-141`).

## States

`WorkspaceSession` holds one state value.

| State | Holds | Leaves to |
| --- | --- | --- |
| `starting` | Nothing. A failed Startup keeps its failure here. | `open` (Startup, Open or New worked), `quitting` |
| `open(idle)` | The document (root, current, saved, opened) and the card (`off`, `starting`, or `running(mount, baseline)`). | `open(busy)`, `quitting` |
| `open(busy(run))` | The same, plus one run: its command, `AbortController`, job, whether a boot runs and whether it only asks. One `next` slot may hold a waiting command. | `open(idle)`, `quitting` |
| `quitting` | The document, frozen. Nothing is written. | The host exits. |

- **No `closing` state.** A Close is `busy(close)`. The old document is replaced by the slot's in one `setDocument` step. So "the app always has a workspace open" holds from the first `open` until `quitting`, and `document.close()` is never called.
- **`quitting` replaces the `leaving` flag.** The planner refuses the autosave tick in this state.

## Commands

Every user intent and app event is a `Command` passed to `session.submit(command)`. Nothing else changes the document, the card or the state.

- An **inquiry** asks the user or reads the host. It changes nothing.
- The step in **bold** is the commit.

| Command | Inquiries | Steps | Cleanup |
| --- | --- | --- | --- |
| Startup | read the last workspace | as `startupPlan`: `openSlot` or the last one, **setDocument**, select its target, boot if asked | |
| Open, Open Recent | pick, read the folder, leave question | leave steps, **setDocument**, select its target | discard working |
| New | draft dialog, destination, identify the device, leave question | **create**, leave steps, setDocument, mount, boot | discard working |
| New from firmware (command line, Choose File) | card digest, replace question | **create**, stop, setDocument, mount, boot | |
| Save | (the slot: as Save As) | **persist(folder, capture by scope)** | discard working when nothing is newer |
| Save As | pick destination | **saveAs**, adopt layout, setDocument | discard working of the original |
| Close | leave question | leave steps, `openSlot` or `resetSlot`, setDocument | discard working |
| Quit | leave question (saved, with changes or a card) | slot: **persist(slot, snapshot)**; Save: **persist**; then state `quitting`, `hostQuit` (`hostKeeps` when a mounted card could not be read) | discard working |
| Revert | confirm | **stop**, mount, boot | |
| Restore / Discard recovery | read the working document | **edit**, then stop, mount and boot when a card runs | discard working |
| Rename, Restore Checkpoint, DSP module | | **edit** | |
| DSP report | | copy report, **edit** | |
| Select Target (a target job) | identify (a device) | select the app's target, **edit** (`withTarget`, or `withFirstTarget` in an empty workspace) | |
| Stop Emulator | card change, confirm (a mounted card) | **stop** (the emulator stops, its card is released) | |
| Set Up Emulator | pick firmware | build card, **edit**, mount, boot, edit target | |
| Start, Locate Firmware, Use Current Firmware | pick (Locate) | mount, boot | |
| Reload, Cold Boot, Rebuild Modules | | preserve, reboot or rebuild (the planner answers `available` or why not through `explain`) | |
| Update Card Modules | | installModules: build the refused modules from the library, install, restart once | |
| Runtime tick, DSP tick | | **edit**, restart | |
| Change Firmware | pick | no card: mount with the new path, boot. Otherwise as New from firmware. | |
| Replace Card, Load Sample Folder | confirm, pick | build card, **edit** (`withNewCard`), restart when running | |
| Export Card | pick destination | persist(working, overlay), export | |
| Autosave tick | card digest | **persist** (slot: folder; saved: working) | |
| Checkpoint (the target's event after a cold boot) | | **persist** (the same destination, with the running state) | |
| Device connected | identify | edit `hardware.lastSeen` only | |
| Device disconnected | | none: the facts change, the document does not | |

- **Leave steps:** with Save, the save's persist. The slot, when left for another workspace, is persisted with its snapshot. Then the card stops. The commit is the first of a persist, a stop or a `setDocument`.
- **Boot finished or failed is not a command.** It is the typed result of the boot step. A boot the controller starts itself (`external`, `jobs-core.ts:24`) is a hold.

## The queue

Processing is serial: one run, and one `next` slot. The workspace is a document and the emulator is a resource it uses: a boot is a background process, not a workspace operation.

**Admission is by resources.** Every command belongs to an admission class, and the class declares what the command needs (`planner/admission.ts`). The resources are in `session/resources.ts`:

| Resource | What it is | Held by |
| --- | --- | --- |
| `document` | which workspace is open | a leave that has not committed (read by every other command) |
| `card` | the workspace's card and its mount | user, emulator, save, release and leave commands |
| `selection` | the app's selected target and the document's target field | a target pick, a save, Stop Emulator, a leave, a job on a target |
| `library` | what an import or a module build changes | a library job, a recording, user, save, release and leave commands |
| `target:emulator`, `target:device` | a target's own life: the emulator session, the device connection | a boot, a reload, a stop (emulator); a device event (device) |

A device event holds `target:device` and reads the document and the selection, so it waits for a pick in progress and is planned on the pick's result.

A claim is held (nobody else may hold or read it) or read (nobody else may hold it). Every run in flight holds its claims until it ends: the main run, and every run beside it. The queue keeps them (`RunFacts.claims`, `SessionState.sides`), and another owner's job holds the claims of its group (`holds.ts`). While a run's boot step runs it holds only the emulator's life, so a Save, a pick or a device event is admitted beside the boot.

A command is admitted beside the runs whose claims do not clash with its own. Where they clash, the class says what happens (`how`):

- `wait`: refused with the reason, or behind the autosave in the one slot.
- `join` (Save, Save As): like `wait`, except behind a run that holds the same claims and is no background write: it runs beside it, and its persist joins the write in flight (the Persister merges what is asked meanwhile into one follow-up that writes the latest document). A second Save is never refused by the first.
- `stop` (leave, Stop Emulator): stops a boot and cancels a job of the library or the emulator that can be cancelled (an import, a reload), and waits for the runs beside it; a holder that cannot be cancelled (a write, a job on a target) is waited for. The leave's gate aborts the boot, waits for it to end, then stops the cancellable jobs of other owners (a module build beside the boot), then waits for the runs beside it. The jobs are stopped after the boot because their idle check includes the session's own emulator job.
- `interrupt` (Quit, firmware commands): like `stop`, and takes the slot behind a run that cannot stop.
- `order` (Select Target): runs after the runs that hold the selection, in the order it arrived, and is refused behind another owner's job. The target already selected is decided when the pick runs, not when it arrives, so a pick back to the target selected before the pick in progress still applies.
- `latest` (a device event, the checkpoint, the file watcher): kept until the runs it clashes with end; a newer command that needs the same resources replaces it.
- `drop` (the autosave): dropped; the timer asks again. The autosave class is also `idle`: it is dropped whenever a run, a run beside it or a job of another owner is in flight, a boot included, because it writes only when nothing else runs.

A class whose claims hold nothing (a pure edit) never takes the main slot. A class that ignores other owners' jobs (`foreign: false`) is held by session runs only.

| A command arrives while… | Idle | A user command runs | A boot runs (the session's boot step, or the controller's own job) | A background command (autosave) runs |
| --- | --- | --- | --- | --- |
| User command (Start, Revert, Replace Card…) | runs | refused: "Wait for LABEL to finish" | refused | waits in `next`; after 30 s, the slow-write question (`WRITES_WAIT_MS`) |
| Emulator command (Reload, Cold Boot, Rebuild Modules) | runs | refused | refused | refused |
| Leave (New, Open, Open Recent, Close) | runs | refused | interrupts the boot and runs: its plan stops the card, and the boot step ends `cancelled` (a run that only asks is pre-empted the same way) | waits in `next` |
| Stop Emulator | runs | refused | interrupts the boot, stops the emulator and releases the card | waits in `next` |
| Save, Save As | runs | refused; a Save beside a Save joins it | runs beside the boot, in the boot run's job: the document and the card are written, and the capture asks for no running state | waits in `next` |
| Pure edit (Rename, toggles) | runs | runs, unless the running command leaves and has not committed yet | runs: the leave has committed, the workspace is the new one | runs |
| Select Target | runs | runs beside it; after a leave that has not committed, a save or another pick | runs beside the boot; the boot goes on | runs after it (it holds the selection) |
| Device event | runs | runs beside it, unless the run leaves and has not committed, or holds the device or the selection (a pick in progress): then the event is kept as the latest | runs beside the boot | runs beside it |
| Change Firmware, New from firmware | runs | asks its inquiries, then interrupts a boot; otherwise waits in `next` | interrupts | waits |
| Quit | runs | pre-empts a run that can be cancelled at once (a boot, or a run that only asks a question the app can withdraw: not a native pick); otherwise waits in `next` (Quit takes the slot from any other command) | pre-empts | waits |
| Autosave tick | runs | dropped (the timer asks again) | dropped | dropped |
| Checkpoint event | runs | kept as the latest; runs when idle | the same | the same |

"Refused" means the command ends with the reason and does nothing; the status bar says it, and a menu row that would be refused is grey with the reason.

- The classes are `user`, `emulator`, `leave`, `release`, `save`, `edit`, `interrupt`, `quit`, `autosave`, `checkpoint`, `event`, `target` and `device` (`planner/rule.ts`); a rule names its class and admission has no case for a command. What a class needs and what it does on a clash are in the table above and `planner/admission.ts`.
- **A job of another owner declares what it holds** (`Hold.claims`, made in `holds.ts`): an emulator-group job (the firmware load or boot, a reload, a rebuild) holds `target:emulator`; a library job and a span recording hold `library`; a job on the selected target holds `library`, `selection` and that target; a target switch holds everything. A leave stops a job of the library or the emulator that can be cancelled (the boot is) and waits for any other; Save, the edits, the autosave and Quit ignore a job that holds none of what they need.
- The session's own run job is the run's state, not a hold: `facts.holds` leaves it out (`RunFacts.job` against `Hold.job`).
- **The capture asks for what the emulator can give** (`planner/capture.ts`): the card when one is mounted, and its running state only while `capturable` (the emulator is loaded, and no emulator hold, boot run or switch is under way). A booting card is not mounted yet, so a Save writes the document alone; a reloading card gives its overlay. The last good checkpoint stays. (The Rust capture declines a snapshot the controller cannot give and saves the overlay, after waiting for its deadline; asking for none avoids that wait.)
- A command that interrupts takes the place of what waits in `next`; nothing can wait behind a boot, so no Save queues behind one.
- A command that waited is planned again on the state as it is when it runs.
- **A running job may warn before a Quit.** A job says it itself (`Job.closeWarning`: the text of its present phase, the label of staying, `stop`); `jobs/close-guard.ts` of workbench-core joins that with the unsaved-changes question into one, and the site's `beforeunload` asks the same owner. The planner asks again when the warning changed while the user decided, and starts a Quit with `stopWork` (cancel and wait, at most 3 s) when the job is to be stopped. The flash's phases are in `firmware/close-warning.ts`.
- A second Quit while one runs or waits is acknowledged and dropped: the `quit` class declares `once` with that reason, and admission reads no command name.
- The Persister stays below the queue and does not change.
- **Menus:** a disabled row carries the planner's reason as a tooltip only; one line over the rows names the hold that greys any of them (`Loading X.syx…`, `Refusal.holder`).

## The planner

```ts
plan(facts: SessionFacts, command: Command, answers: Answers): Plan | Inquiry | Refusal
```

- **Pure.** `SessionFacts` is plain data:
  - the state and the running command (its kind, whether a boot runs, whether it only asks and has had no effect);
  - document facts: empty, slot, has emulator, user edited, newer, opened-edited, follows or pins;
  - the card: `off`, `starting` or `running`;
  - `holds`: what others hold, each with a label (the target is switching, a target job, another emulator job, a span recording, another library job). This list replaces `blocked()`.
- **`Refusal`** is one of:
  - `hidden`: the command does not apply to this workspace, such as Start with a card running, or Set Up Emulator with an emulator section;
  - `wait`, with the reason text;
  - `cancelled`: the user's Cancel.
- **`explain(command)`** is `plan(facts(), command, {})`, returned as `{visible, enabled, reason}`.
  - Menus, shortcuts and buttons read only this.
  - `submit` calls the same function, so a handler cannot act where the menu is grey.
- **The plan loop.**
  - The executor calls `plan`. On an `Inquiry` it asks or reads, adds the answer, and calls `plan` again on fresh facts.
  - Steps exist only when every answer is in.
  - So a refusal can come before the first question or after the last answer, but never after an effect.

## The executor

The executor runs the steps of one `Plan` in order, as one job, with the label and step texts used today.

- **Typed steps:** `persist`, `saveAs`, `create`, `openSlot`, `resetSlot`, `setDocument`, `edit`, `mount`, `boot`, `reboot`, `rebuild`, `adopt`, `stop`, `selectTarget`, `buildCard`, `exportCard`, `autosave`, `discardWorking`, `hostQuit`.
- Each step is a verb of an owner: the host, the document, the emulator target or firmware.
- The executor holds no rule: no `if` on workspace state.
- Rules inside a boot belong to the emulator target (`session/target/emulator.ts`): retry without the image pin on the slot (the load is told, `retriesUnpinned`, so that the refusal is an info line and no error), the setup record, the cold notice, the modules' verdict, the `booted` event of a cold boot, and dropping a stale `resume`.

## Cancellation

- Each run has an `AbortController`.
- **The commit is named by the plan:** the step after which the document transition has happened (`setDocument` for every leave, `hostQuit` for a quit, the write for a Save). The executor infers nothing; a plan with no transition names none and has no cleanup.
- **Before the commit step:** an abort ends the run, and no cleanup runs.
- **The commit step** is never interrupted.
- **After the commit:** only a `boot` step can be interrupted. Its result `cancelled` is a normal end: the workspace is open, and the card is `off` or runs its earlier image. This is how Change Firmware and Quit stop a boot.
- **A failure after the commit** ends in `open(idle)` with the start-failure notice, as today.
- **Cleanup** (`discardWorking` after the commit) runs only once the commit step has completed, however the run ends after it. A failure before the commit (a rejected `openSlot` of a Close) runs none, so the workspace that stays open keeps its recovery copy. It is idempotent. A failure is a Log line and never fails the command.
- **A run that only asks** (the New Workspace dialog, the Save and Don't Save question, a confirm, a read) has had no effect: Quit cancels the question through the same path as its Cancel and goes on, instead of waiting behind it.
- **A native pick** (a file or folder dialog, the firmware picker) cannot be closed by the signal. An inquiry declares whether it can be withdrawn (`withdrawable`), and the run's `asking` fact is false while a native pick is open, so Quit and the other pre-empting commands wait in `next` for the pick instead of discarding it.

## The emulator session

The `adopt` step (planned at startup when the launcher loaded an emulator) records that emulator as the workspace's, with no card and no boot. The emulator target (`session/target/emulator.ts`) owns the emulator session's verbs over the card, and `WorkspaceCard` (`session/target/workspace-card.ts`) owns the card's state, private to it: the mount, the card being started, the running choices and the baseline digest. The target changes them only through its methods (`build`, `begin`, `hold`, `forget`, `changed`...). The verbs are `mountCard`, `boot`, `adopt`, `reboot`, `rebuild`, `detach` and `change()`. `adopt` takes an emulator the launcher already loaded: it runs with no card, and its reload loads the app's file and choices (`appSpec`); a card-holding target loads from the document (`cardSpec`) and throws when none is open.

- **The load spec** is read from the document at every load, so Start, Reload and Cold Boot are the same call with other choices. The saved running state is read per load by `workspace_resume_pair`. A load that must boot cold says why in the spec (`cold`): `asked` (a Cold Boot, this once) or `restore-off` (the workspace's setting). The first wins when both hold.
- **Firmware offers** `load(spec, why, {job, signal}): Promise<LoadResult>`, where `LoadResult` is `running {outcome, installed}`, `cancelled {started}` or `refused {reason}`, and `stop()`. It lives in `emulator/firmware/` (`load.ts`, `provision.ts`, `defaults.ts`, `source.ts`, `build-info.ts`) and `emulator/controls.ts`.
- **Cancel:** the run's signal is checked in `load.ts` and `provision.ts`. `cancelled {started: true}` means the emulator runs the image already: the target stops it and releases the card. A target that cannot be selected after the mount releases the card too.
- **Removed from the old `firmware.ts`:**
  - `WorkspaceBoot` and its six callbacks;
  - `WorkspaceDriver` and the late `workspaces` option;
  - the `workspaceBoot` signal and the four setters;
  - `coldOnce`;
  - the guard "Close the workspace to open other firmware".

| Callback today | Becomes |
| --- | --- |
| `preserve` | a step of `restart` |
| `follow` | `refollow` in the emulator target, before the spec is derived |
| `checkpoint` | `installed` in the load's result (the target records the setup), and the `checkpoint` command after a cold boot |
| `dropResume`, `coldNotice` | the load's `outcome`: the target drops the stale record and sets the notice |
| `resume()` | `workspace.resume` in the spec, read with the pair |
| `modulesReported` | the target reads the runtime's load codes itself (see "Modules the runtime refused as stale") |

- `needsSetUp` is derived from the document: a built card with no `setUp` record (see "Card lifecycle").
- Firmware keeps what it reports (`status`, `info`, `booting`, `source`) and the defaults of a new workspace.
- The file watcher sets `source`, and the session submits Reload. Until then Reload, Cold Boot, Rebuild Modules and the file follow stay on firmware's own path, and the planner rules for them only say whether they are available (`explain`).

## Step 5: the targets, the job model and the boot

One emulator boot was modelled three times (the session's run, firmware's own "Loading" job, and the writer's `inside` flag). Step 5 leaves one: the boot is a step of the session's run, and the run's jobs are the only job state.

**Targets.** A workspace has the targets it declares, each behind one interface (`session/target/target.ts`):

| | `EmulatorTarget` (`target/emulator.ts`) | `DeviceTarget` (`target/device.ts`) |
| --- | --- | --- |
| `facts()` | the planner's data: has the section, is the app's target, `active` (a card runs or starts), `booting` (a load runs) | the same shape: has a device, is the app's target |
| `attach` | select the emulator (a failure lets a pending card go) | select the MIDI port |
| `detach` | on `EmulatorTarget` only: stop the emulator, release the card (the `stop` step) | none: switching away closes the port through the app's `select` |
| commands | `mountCard`, `boot`, `adopt`, `reboot(kind, signal)` (`reload`, `cold`), `rebuild`, `preserve`, `refollow` | none |
| `capture` | the card overlay, and the running state when `capturable` | none |

The planner reads only `facts.target` (no `hasEmulator`/`shown`/`hardware` scattered over the rules); `explain` is unchanged.

**Clean stop.** The runtime counts a boot that ends before its stable period toward safe mode, and the workbench's own stops (`reboot`, `detach`, so a Reload, a Cold Boot, a firmware change, a close and a quit alike) end boots early. `EmulatorTarget` watches each boot it starts (`target/clean-stop.ts`): once the runtime reports FW_READY the boot is healthy. `markCleanStop()` runs first in `reboot` and `detach`; for a healthy boot with no fault on record it sends RETRY, which clears the counter, bounded to 1 s. A boot that has not reached FW_READY, hung or faulted sends nothing, so safe mode still catches a module that hangs the boot. A RETRY that fails (E_STATE, E_INUSE, a timeout, no session) never blocks the stop. Hardware targets are unchanged.

**Boot ownership.** `EmulatorTarget.boot` checks `signal.aborted` at its entry and between its phases, and its abort listener asks the controller to cancel directly (no search for a job, so an early cancel is not lost). Firmware keeps only `load(spec, job, signal)` (the controller load, then the Provisioner in the same job), the source file (its path, the watcher, the build info) and what it reports. Its boot, reload and cold jobs, `workspaceBoot`, its four setters and `coldOnce` are gone. Reload, Cold Boot, Rebuild Modules and the file follow (`sourceChanged`) are session commands: `preserve`, then `refollow` for the watcher only, then the boot. A failure is the run's result, logged once by the executor.

**Jobs.** The jobs core keeps one job per group, and the groups are the scopes: `library` is the workspace, `emulator` is the emulator, `target` is the app's target selection and what runs on it. A plan's steps have a scope (`boot`, `reboot`, `rebuild`, `preserve`, `refollow` are `emulator`; the rest are `workspace`; edits, notes, cleanup and the `selectTarget` step take the scope of their neighbour). A plan whose steps all have none names its scope (`Plan.scope`: a target pick runs in a `target` job, so it never meets the job of a save or a boot). The executor runs each stretch of one scope as one job of that scope, and gives it to the step through `StepContext.job`. So a Save beside a boot is its own `workspace` job beside the `emulator` boot job, and nothing is shared state. The persister takes the job explicitly. The session opens every job through `SessionJobs`, which knows its ids: `facts.holds` is the jobs the session does not own, by construction (the question phase included).

**Side runs.** A command admitted beside a run (a Save beside a boot, an edit) is a tracked side run with its own `AbortController`. A leave, an interrupt and a quit wait for the side runs before their steps. Each side run holds its claims until it ends, and admission reads them (`facts.state.sides`), so a command that needs what a side run holds waits for it: a second pick for a pick, a Save for a pick's edit.

**The checkpoint rule.** A capture asks the card for what it can give (the `booting` fact says whether a load runs). A card that is booting or has no running emulator is not read: the document alone is written, so the last good checkpoint and its resume pair stay. The Rust `Machine::captured` does not change: a resume pair belongs to one overlay, and an overlay that moved on drops it (pinned by `a_capture_of_the_same_overlay_leaves_the_running_state_belonging_to_the_card`).

**Save As** records the workspace id it was asked for in its `saveAs` plan; when the facts changed identity before the answer, the re-plan refuses ("The workspace changed. Save As again.") and writes nothing.

**Leave and holds.** A leave is refused while an emulator hold that cannot stop is held, even when the run is preemptible.

## Card lifecycle

The card follows the workspace through these stages. Each is a step or an event of the session, planned and not decided inside a target.

1. **Open.** The document is read (Startup, Open, New). The card is `off`.
2. **Mount.** `mount` builds the working card from the document: its base image, its checkpoint and its pin. The card is held while it starts and is the workspace's card once it runs.
3. **Boot.** `boot` loads the card. The saved running state is read for that load (`workspace_resume_pair`): with Restore checkpoint on and a matching pair the card resumes; otherwise it boots cold. The load answers its `outcome` (resumed, boot cache, or cold and why).
4. **Setup, once per card, before the first boot.** A card the app builds for a new workspace is prepared on the host: the page works out the install plan (`planCard`: the system package, the services, the port file, the ticked default modules and the selection that enables them) and sends it with the create request (`prepared`); the host writes those files into the card it builds (`workspace_create`, `workspace_create_unsaved`) and records `emulator.card.setUp` in the new document. A fresh workspace then boots **once**: the runtime loads the package and the modules at that boot, so no install or restart follows it. This replaces the earlier decision to provision after the boot, which cost a second boot (the package restart, then the restart that enables the modules). `needsSetUp` (`workspace-edits.ts`) stays the one rule for a card that was not prepared: a built card whose document does not record `setUp` (an older card, or one whose plan could not be made) gets the ticked default modules after its first boot, as before, and the load reports `installed` so the target records `setUp`. The choice is made from the card's own document, not from a flag. A module the page compiled has no file in the host's library, so the page keeps its `.dkm` there first (`library.storeModule`, beside the module's address map); the plan names the library file for every module. The plan's firmware id is the stock image's (`firmware_identity`); a patched file has none, so such a card is not prepared. A plan that fails (a module that does not build, a service with no match) is logged and leaves the card to the after-boot install, which fails with the same text. The ABI check stays the runtime's own load-time refusal. A card the user gave is their own and gets none. The system package is still verified after every boot of an unpinned patched image (a hash comparison: it writes and restarts only when the card's package differs). The record is machine-owned (`setUp` is written by the page after an install and by `create` for a card it prepared, never an edit, never newer), so `dk.workspace/3` has not changed. A document from before the record has no field: not set up. A card that changes (New Workspace, Change Firmware, Replace Card) is a new card in a new document and starts not set up unless it is prepared again.
5. **The automatic checkpoint.** When a cold boot (no resume) finishes, the target raises `booted`, and the session plans a `checkpoint` command (an `event`, kept as the latest while a run goes on). The checkpoint is machine state, not the user's work: like `lastSeen` it never marks the document edited or newer. Its plan is one rule from two facts: where the saved folder has all of the document and the card but the running state (the document is not `newer` than the folder and the `cardChange` answer finds the card as the last write left it; the slot always), the running state is written **to the folder**, and a plain open resumes from it. Where the folder lacks work (the user's fields differ, or the card moved on), it goes to the recovery copy as the autosave does, and the next Save writes one to the folder anyway. The folder write is the Save's own persist with a snapshot capture: the document is as saved (no user field differs), so only the snapshot pair and the machine fields (`resume`, `checkpoint`) change, and a recovery copy that holds work is kept (`whenClean` belongs to Save). It follows the capture rule (`planner/capture.ts`): while the card boots or reloads nothing is captured and the command is dropped. A Cold Boot or a Reload that does not resume plans another one.
6. **Save and autosave.** Save (⌘S) writes the document, the card and the running state to the saved folder (the slot, as Save As). The autosave writes the document and the card to the slot folder or, for a saved workspace, the working copy. Each write is named by what it writes (`persistLabel`): "Saving workspace" (no card), "Saving workspace and card" (the overlay), "Saving checkpoint" (the running state). The write is a step with a text, so the executor's step timer logs its end as it does for every step ("Saving checkpoint: 1.2 s"), quiet autosaves too, at the level the start is logged. A failure logs "... failed".

**A page that restarts while the native side runs.** A dev-server or webview reload leaves the controller, the card mount and the boot of the old page running. Startup reads that first (`EmulatorTarget.observe`, from the controller's `status` and the host's `workspace_card_owner`) into `facts.targets.emulator.native`: `booting`, and the card that boot loads or the emulator runs, with whose it is (the workspace id and the base image hash, which `mount` wrote into the card's key). A boot under way makes Startup ask `native`, a cancellable job that waits for it (`EmulatorTarget.settle`); a stop of the run cancels the native boot. The plan is then made again on what the boot left: a card that is this workspace's (same id, same base) is taken over by the `adopt` step, which reattaches that mount (`mount()`, the running choices, the baseline digest) so the next Reload loads it with `cardSpec`; any other result, a failed boot included, is a normal boot. `loadCard` picks `cardSpec` or `appSpec` by whether the target holds a card, as before. The unsaved slot opens without a boot, so it does not take a card over. The page's runtime joins the controller's session in `adopt` (`EmulatorRuntime.join`).

**Modules the runtime refused as stale.** A used card keeps the modules it has, so one built for another runtime (`E_CONTRACT`) or ABI (`E_SVC_ABI`) stays refused after an upgrade. After each boot that ran a used card, a cold boot, a resume and an adopted one alike, the emulator target reads the runtime's load codes itself, without holding the boot. After a cold boot, it reads the codes when the boot report says that the loads are done (`modulesLoaded`). This needs no debug module. After a resume, it reads them at once (`loadStates`). The clean stop is different: it waits for the firmware-ready event (`firmwareReady`). The emulator target keeps the verdict as the fact `facts.targets.emulator.staleModules` (`target/stale-modules.ts`): `update`, the library ids of the refused files that a library module built, and `noSource`, the card paths with no library entry. It is judged after the boot, and by the runtime: `staleModules` (workbench-core) reads only the codes the runtime reported, never the module headers, so the workbench keeps no copy of the runtime's acceptance rules. A load clears the fact; a clean boot leaves it empty. While it lists modules the session posts one notice (`stale-modules-notice.ts`) with the action Update Card Modules, which submits `updateCardModules`. While it lists `update` modules, the card is not booting and the module compiler is built, the same owner also compiles them without installing (`loadCompiled`), so the update only uploads and restarts. A new fact (a new boot, a closed card) or a boot that starts ends that compile; a click while it runs joins it, per module, in the library (`library/shared-work.ts`). A compile that fails is one Log line, and the update compiles again. Its rule (`planner/card-modules.ts`) is an emulator command: it waits while the card boots, while an emulator job holds it, and when `update` is empty; otherwise it plans one `installModules` step. The step is the transfer backend's install (it builds each module from its source, uploads it with the services and port file it needs, skips the same hash and verifies) followed by `addToBootSelection`, so the whole batch ends in one restart. The runtime's verdict after that restart replaces the fact, and each module's outcome is a line of the job. A `noSource` file is logged as needing an updated pack and left alone. The card counts as changed through the usual digest rule, so Save writes it with a fresh checkpoint.

**After a runtime change: two boots.** The first boot of a new runtime has the old system package, and the Provisioner writes the new one and restarts. When that restart is due, everything outdated goes on the card before it, so that the boot it starts is the last one. This is the emulator only, and only with a restart due: with none, stale modules wait for the click as above, and the flash routes keep "package, then services".

- The order of writes is modules (with the services they need), then the services refresh, then the package (`activateSystemPackage`'s `beforeWrite`). The package's hash is what makes a restart due, so it is written last: a cancel, a workspace switch or a failure before it leaves the package out of date, and the next boot does the whole update again (a file that is already there is skipped). The clean-up of unused services sees the new modules.
- There is no load verdict yet: with an incompatible package the runtime runs core-only and loads no module, and an older package's verdict is that of the old loader. The file headers are judged by the loader's own rule on the new package's runtime version (`checkCardFile`, `staleOnCard` in `transfer/stale-update.ts`), the rule the compatibility rows already use. LIST, READ, PUT, VERIFY and LOADS are commands of the resident core.
- Only a file at its library module's own path is replaced (`replaceInPlace`): nothing is added, moved or deleted by it, and the selection is not written.
- Only a module of the boot selection is rebuilt: an unselected one is not loaded, so it keeps its file. The selection is read through LOADS, which also names it in a core-only boot (`currentSelection`). It names at most the paths of the record's head (`SEL_V1_PATHS`); a selection that cannot be read exactly updates nothing, with one Log line, and the notice after the boot names what was refused.
- A module that does not compile keeps its file, and the notice after the boot names it. With the compiler still building, no module is waited for: the restart takes the package and the services. The log says how long the restart waited for compiles.
- The services used to be refreshed only after the restart, so a replaced service was not loaded until another one. Their commands need no package, so they now go before it.

`updateCardModules` is on `EmulatorTarget` only; `DeviceTarget` gets it in a later step.

**Boot lines.** The desktop logs one line for each boot of the guest, from the controller's `cpu.reset` and `firmware.loaded` events (`src-tauri/src/boot_log.rs`): a load or a restart the firmware asked for, the seconds, and the DSP start.

## Quit

`quit.rs` owns the quit: `Idle`, `Asked {id, acked}`, `Approved` (by the page's decision, or for the fallback: no acknowledgement, a failed decision, an event that did not reach the page) and the 3 s acknowledgement.

- `bindQuit` acknowledges at once, then sets `decide = () => session.quit()`, which submits `{kind: 'quit'}` and answers `'stay'`, `'quit'` or `'keep'`.
- The window close button (Windows, Linux), the red button, and the Quit item and ⌘Q of the macOS menu all arrive as one event. The Quit item is the host's own (`native_menu`), in place of the standard one: that one sends `terminate:`, and tao has no `applicationShouldTerminate`, so it ends the app without asking (only `RunEvent::Exit`, never `ExitRequested`). It asks `Quit` itself, so it works with no page. The page's menu specs do not touch it.
- The answer goes back to the host:
  - `'quit'` is `workspace_quit`;
  - `'keep'` is `workspace_quit_fallback`: the page quits, and the host is to keep the workspace (below);
  - the user's Cancel is `workspace_quit_cancel`;
  - a throw is `workspace_quit_fallback`.

**A card the page cannot read.** Quit waits for no other owner's hold on the emulator, and a boot it interrupts was running when it was planned, so a mounted card may be unreadable then (`capture: 'none'`). The steps still write the document, and the plan marks `hostQuit` with `hostKeeps` (not after Don't Save). The page answers `'keep'`, and first sends the tracked document again: the quit's cleanup (`discardWorking`) made the host drop it. A mounted card with no running emulator is read as its overlay, so there is no case where a running state is wanted and only the overlay is taken.

**Quit before the first workspace** (`starting`) goes beside whatever the start runs and waits for nothing: nothing is open, so nothing is unsaved. It answers `'quit'`, so the exit fallback writes nothing, whatever the start reaches before the process ends.

**The exit fallback** (`Tracked::checkpoint`) runs at every exit. It writes nothing after the page's approval: the page has saved (the tracked document may be older than what it wrote), or the user discarded. Otherwise (Quit in the Dock, logout, shutdown, a page that does not answer, fails or could not read the card) it keeps the tracked document, the card's overlay and the running state, in the working folder or the slot.

- It has one 15 s budget (`QUIT_PATIENCE`): the question for the card, the read of the card and the checkpoint end after 10 s, the stop of a late checkpoint is waited for 2 s more, and the rest is left for compressing and writing. A checkpoint that is late or fails leaves the card alone. A write that fails with the running state is tried with the overlay alone, then with the document alone, within the same budget, and the live card then names no checkpoint. A card that cannot be read leaves the document alone.
- A saved workspace whose document and card are as saved writes nothing, so the running state is not kept there: the fallback never writes the saved folder.
- On logout or shutdown, macOS sends `terminate:` and may kill the process before the 15 s are over. The fallback runs on the main thread inside `applicationWillTerminate`. Every blob and the document are written to a temporary file, synced and renamed, and the document is committed after its blobs, so a kill leaves the previous document and checkpoint complete and usable.

## Hardware targets

- Device connected and disconnected are events. They never change a user-owned field.
- A connect may write `hardware.lastSeen`, a machine-owned field (persistence rule 6), and only when the document's target is that model's device.
- Only Select Target writes `target`, `device` and `hardware.port`. It identifies the device inside the command.
- **Select Target holds the selection and nothing else.** It never waits for an emulator boot or a library job. A switch away from a booting emulator leaves the boot running, and a switch back shows where it has got to. A pick that finds the selection held (a pick in progress, a leave that has not committed, a save, Stop Emulator) runs after it, in the order of arrival, so the user's last pick wins, a pick back to the earlier target included. The target already selected is read when the pick runs: its plan is empty and opens no job. It is refused behind a job on the target (an upload).
- **The Target menu shows each target's own state** (`Starting…`, `Running`, `Stopped`, from `EmulatorFacts.lifecycle`) next to the Emulator row. The emulator's state is its own and does not depend on the card: starting while a boot runs, running when the firmware reports a loaded emulator (the launcher's included), stopped otherwise (a card whose boot failed reads Stopped). A pick that must be refused is a grey row with the planner's reason (`explain`), and a refused command says it in the status bar.
- **Stop Emulator** is the Target menu's command for the emulator target: enabled while the emulator boots or is loaded, or a card is held. It is admitted as a leave is and plans the `stop` step (`EmulatorTarget.detach`, which also stops an emulator the launcher loaded). A boot is cancelled, a mounted card whose changes would be lost is asked about first. Starting again is Start or Reload.
- **Start Emulator** shares one row of the Target menu with Stop Emulator: Start when the emulator is stopped and selected, Stop when it runs. The **Firmware** and **Card** submenus are below that row. The Workspace menu has only the items of the workspace.
- The effect at `workspace-target.ts:45-59` and the `moving` counter are deleted.

## The empty slot

An empty workspace (`isEmpty`) is `open(idle)` with the card `off`.

- **Enabled:**
  - Open, New, Rename, Save (as Save As);
  - Set Up Emulator, Select Target (the first target);
  - Close, which asks only after a user edit and then resets the slot;
  - Quit, with no question.
- **Hidden:** every command that needs an emulator section.

## Files

New folder: `apps/desktop/ui/src/session/`.

There is no module-level state. The app object builds `createWorkspaceSession(deps)` with these dependencies:
- the host and the Log;
- firmware `{boot, stop, reloadModules}`;
- jobs and `holds()`;
- the document owner, the layout's `adopt`, `workspaces` and the target;
- `hardware.read`, the question UI and `pickFirmware`.

| File | Owns |
| --- | --- |
| `session.ts` | `WorkspaceSession`: the state signal, `submit`, `explain`, and the read side (`name`, `edited`, `card`, `error`, `recovered`, `coldNote`, `draft`) |
| `session-state.ts` | `SessionState`, `SessionFacts`, `facts()` |
| `command.ts` | `Command` |
| `plan.ts` | `Plan`, `Step`, `Inquiry`, `Refusal`, `Answers` |
| `planner.ts`, `planner/leave.ts`, `planner/save.ts`, `planner/emulator.ts`, `planner/card.ts`, `planner/target.ts` | `plan` and `explain`, split by behaviour |
| `executor.ts` | the executor |
| `queue.ts` | the queue, admission, pre-emption and the 30 s wait |
| `effects.ts` | the steps, bound to their owners |
| `boot-spec.ts` | `bootSpec` |

The `workspace-*.ts` files below now sit in `apps/desktop/ui/src/workspace/` and `startup-plan.ts` in `apps/desktop/ui/src/startup/`.

| Existing file | Change |
| --- | --- |
| `workspace.ts` | Deleted. `open`, `closeWorkspace`, `saveAs`, `newFromFirmware`, `setUpEmulator`, `locate`, `revert` and `startup` become planner rows. `start` and `bootCard` go to `workspace-card.ts`, and `write` goes to `effects.ts`. `run`, `attempt`, `stopRunning`, `disabled`, `setUp*` and `leaveBlock` go away. |
| `workspace-lifecycle.ts`, `workspace-leave.ts` | Deleted. `settleWrites` moves to `queue.ts`; ask, discard and quit move to `planner/leave.ts`. |
| `workspace-decisions.ts` | The leave, save-scope and target rules move to the planner files. The last-seen and warning rules stay. |
| `workspace-target.ts` | Shrinks to the device events and `warning`. |
| `workspace-card.ts` | Becomes `session/target/emulator.ts`, the emulator-session owner. Replace and Export become plans. |
| `workspace-autosaver.ts` | The timer submits the tick, and `ready` goes. |
| `emulator/firmware.ts` | Split into `emulator/firmware/*` and `controls.ts`, as described in "The emulator session". |
| `commands/` (the router), `*-menu-items.ts`, `RunControls.tsx`, `WorkbenchShell.tsx` | Call `submit` and `explain`. `blocked()` becomes `holds()`. |
| `workspace-quit.ts`, `workspace-persister.ts`, `workspace-document.ts`, `workspace-edits.ts`, `workspace-machine.ts`, `startup-plan.ts`, `workspace-failure.ts`, `quit.rs` | Unchanged. |

## Tests

- **Planner table** (`session-planner.test.ts`): facts × command × answers → steps, inquiry or refusal. The facts cover these cases:
  - starting;
  - an empty slot, a slot with a running card, a slot with an edit;
  - a saved workspace: clean, edited, running, or held by another job;
  - hardware only;
  - busy with a boot, and busy after the commit;
  - quitting.
- **Executor on fakes:**
  - inquiries come before any effect;
  - an abort before the commit changes nothing;
  - a failure after the commit ends open;
  - a failed cleanup is a Log line.
- **Queue:** refuse, wait, drop, pre-empt, and the 30 s question.
- **The emulator target** on a fake host and a fake `load`: the spec is read from the document at each load.

Where the cases in `workspace.test.ts` go:

| Goes to | Cases |
| --- | --- |
| Planner table | Save and Save As before the first workspace; the discard choice on Close and Revert; the replace question by card digest; every quit and close question; Set Up Emulator enabled and disabled with its reason; "Don't Save while a job holds the emulator"; Close of the slot (empty, edited, Cancel); Save of the slot through Save As; the five start cases; Start and Revert on a hardware workspace; the capture a Save asks for; the first target only from the user; the target edits; last seen and the model warning |
| Queue and executor | the delete after the running autosave write; the two slow-write cases; the new workspace that cannot be built; the firmware picked during a boot; the step order of Choose File |
| Emulator target | fresh, used and imported cards; follow and pin; the stale image pin (both cases); the setup record and the `booted` event; the resume facts; the dropped resume; Locate Firmware; the Runtime and DSP ticks; Replace Card |
| Wiring (`session.test.ts`, about ten cases) | open, start, save; Save As (the new id, the layout, later saves); the recovery offer, restore and discard; the autosave timers; the DSP selection; `captureContext`; the tracked document; an open selects its target; the New Workspace kinds |

## Migration

Each step keeps the tests green.

| Step | Work | Days | Removes |
| --- | --- | --- | --- |
| 1 (done) | `command.ts`, `plan.ts`, `session-state.ts`, the planner and its table. Nothing calls them yet. | 1 | |
| 2 (done) | `explain` behind `disabled`, `setUpBlock`, the menu states, `RunControls` and the shell shortcuts. `blocked()` becomes `holds()`. | 0.5 | class 2 |
| 3 (done) | The executor, the queue and the effects. Route Close, Open, New and Quit; then Save, Save As, autosave, the edits, the card commands and recovery. Delete `workspace-leave.ts` and `workspace-lifecycle.ts`. | 1.5 | classes 1 and 3 |
| 4 (done) | Select Target and the device events as commands. Delete the target effect. | 0.5 | class 5 |
| 5 (done) | `load(spec)` and `stop()`. The emulator target owns the emulator session. Reload, Cold Boot, Rebuild, the ticks and Change Firmware become commands. | 2 | class 4 |
| 6 (done) | Delete `workspace.ts`, split the test file, make `dspWorkspace` read the document, update the docs. | 1 | |

- **Deviations at steps 3, 4 and 6** (the code differs from the plan above in these ways):
  - **`quitting` is entered by `hostQuit`.** The Quit plan has no `quitting` step: `hostQuit` is its last step and enters the state. A Quit whose save fails or is cancelled never reaches it, so the session stays `open`.
  - **The plan names its commit** (`Plan.commit`, the kind of the step after which the document transition has happened), and the cleanup runs only after it. `RunFacts` has no `committed`: the queue needs only whether a boot runs and whether the run only asks (`asking`).
  - **A run that only asks is pre-empted** by Quit and by the interrupting commands, with the boot interrupt (`admission.ts`, `preemptible`). The question UI takes the run's signal and answers Cancel when it aborts (`WorkspaceConfirm`, the draft dialog).
  - **The recovery offer is two steps of the plan.** `offerRecovery` offers the copy and `discardWorking` deletes a stale one. The planner decides which from `slotRoot` and the opened workspace. A failed delete of a stale copy is now a Log line instead of silent.
  - **The New Workspace dialog is the answer of the `draft` inquiry.** It is open while the inquiry is pending (`draft-dialog.ts`), and an abort of the run cancels it.
  - **A job's first step is `clearNotice`,** emitted by the planner for every job but the autosave's. `Refusal` has a fourth kind, `invalid`, for a command whose own input is not acceptable (a DSP module ID).
  - **An inquiry may name a job.** The card-change read of a replacing New runs in the command's job, so the line "Checking the current workspace…" comes back. It shows only when a read is made (the unsaved slot with a card).
  - **`deviceConnected` carries the model** (`device`): the planner compares it with the document's before it asks the device. A disconnect is no command: the facts read the connection.
  - **Reload, Cold Boot and Rebuild Modules are explain-only.** The planner answers `available` or why not (menus, `RunControls` and shortcuts read it through `explain`/`act`), and firmware runs them as at HEAD. Their steps (`reboot`, `refollow`, `reloadModules`), the `sourceChanged` command and the `watching` and `fileChanged` facts come with step 5.
  - **What the session keeps for firmware until step 5:** `startup`, `newFromFirmware`, `setRuntime`, `setDsp` and `setRestoreCheckpoint`. `start` and the boot stay in `workspace-card.ts` as they were.
  - **The read side is in `session.ts`**, as the Files table says. The menus, the notice strip and the Target menu submit commands instead of calling a verb; only `saveDsp` stays, to turn a refusal or a failure into the DSP page's error.
- **Total:** 6.5 days.
- **Confidence:** high for steps 1 to 4, which are pure code tested on fakes. Medium for step 5: it changes what a device run shows (provisioning, the resume lines), so it needs the device proof.

## Decisions and rejected alternatives

| Decision | Rejected alternative, and why | What would change the decision |
| --- | --- | --- |
| No `closing` state | A state per lifecycle step. The queue already excludes it, and the document swap is one step. | A Close that must rest with no workspace open |
| `plan` with answers, called again after each inquiry | Questions inside the planner, which would not be pure. Questions as plain steps, which would allow a refusal after the answer. | |
| A user command that arrives during another user command is refused | Queuing it: a Close that runs 20 s later surprises the user. | Em wants type-ahead |
| A boot can be interrupted after the commit | "Cancel only before the commit", taken literally: Change Firmware could not stop the boot of a New. | |
| A boot is a background process: an emulator hold blocks the emulator's commands only, and Save runs beside it | The workspace waits for the emulator to load (the previous round: Save queued behind the boot, and every workspace command waited on the firmware job). A document that cannot be saved while its card starts couples two owners. | A Save that must carry a running state of a booting emulator |
| Keep the `library` job group | A `workspace` group: more change in `jobs-core.ts` for little gain. | Imports that block Save annoy users |
| `WorkspaceCard` owns the emulator session | A new `workspace-emulator.ts`; the plan already names `WorkspaceCard`. | |

## Decisions

1. **New Workspace:** dialog first, with no effect until Create.
2. **Select Target on a port with no answer:** (a) the app's target changes, the document does not, and the Log says so.
3. **Change Firmware on a running workspace:** keep it. It makes a new unsaved workspace; swapping is decided separately.
4. **A user command that arrives while another runs:** refuse, with the reason.
5. **Scope before merge:** split. Steps 1 to 4 and 6 in this PR, step 5 as the next PR.
6. **The workspace is not coupled to emulator loading (Em):** an emulator hold blocks the emulator's commands only; Save and Save As run beside a boot and write the document and the card without a running state; a leave stops the boot.

## Risks and open questions

Risks:

- **[C] Reload re-sent an old `resumePair`.** Corrected in step 5: the pair is read per load via `workspace_resume_pair`, so a Save's newer pair is the one offered.
- **`lastSeen` is the one write a device event makes.** If "never change the document" must be strict, `lastSeen` has to move out of the document, which changes the storage contract.
- **The native File menu takes the planner's answer per item** (the page sends the whole menu with `workbench_menu_set`, built from the command router's state in `commands/native-menu.ts`); it cannot hide an item, so a hidden command is a disabled one. A command a shortcut reaches while refused says why in the status bar.
