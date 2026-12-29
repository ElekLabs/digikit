# Workspace persistence

Status: proposed 2026-12-03, for review before phase 3d. Version 3 only; the machine-owned fields and the host API named 2026-12-04. This document is the contract for how the desktop app stores a workspace. [WORKBENCH-WORKSPACES.md](../WORKBENCH-WORKSPACES.md) describes what the user sees.

## Rules

1. All stored data except the document is **blobs**. A blob is an immutable file named by a hash of its content. Writing a blob that exists does nothing.
2. The **document** (`workspace.json`) names the blobs. It is the only file that is replaced, and it is replaced in one atomic step. That step is the commit.
3. The **page** owns the live document. Rust stores and reads files. It never edits a document and never returns one, except when it reads a location (open). The document means "folder plus user edits": a persist to a working folder (autosave, recovery) never changes the open document. Of the document, the page edits every field except the machine's: only a capture writes those, and the page takes them verbatim from what `persist` answers (rule 6).
4. A saved workspace folder changes only on **Save**, with no exception. The window layout (dock and inspector) is page state per workspace id (`digikit.layout.<id>` in the page's storage), not a file in the folder. A Save As copies it to the new id. A `layout.json` in an old folder is ignored, and the sweep leaves it.
5. Every write is one operation, `persist`. Running it twice with the same input gives the same result. A crash at any point leaves the old version or the new version, both complete.
6. The **machine-owned fields** are exactly `emulator.card.checkpoint`, `emulator.resume`, `emulator.firmware.imageSha256` and `hardware.lastSeen`. Everything else is user-owned. A capture writes the first three and nothing else (`Machine`, `document/machine.rs`; the page writes `lastSeen` from what the device shows). `hardware.lastSeen` is machine-owned: the page writes it, Rust never invents it, and it is never "user edited" and never "newer". The list exists once on each side (`MACHINE_PATHS` in `document/machine.rs`, `MACHINE_FIELDS` in `workspace-machine.ts`) and `ui/tests/fixtures/workspace-documents.json` pins both, with two predicates over it:
   - **User edited**: the user's fields (everything outside the list) differ. It drives the Edited marker (TS `changed()`).
   - **Newer copy**: the user's fields differ, or `emulator.card.checkpoint` differs (`lastSeen`, `imageSha256` and `resume` stay out). It drives the recovery offer (`recovery()`), the quit's `unless_saved` and the page's decision to keep a recovery copy, so card-only work is never dropped.

   A capture of a card that runs another image or base than the document names is refused: it belongs to another workspace. A card that runs other runtime or DSP choices than the document (the user changed them since it started) is still captured: the checkpoint is kept and `resume` is dropped, so the next start is a cold boot from the checkpoint. A capture never rewrites the user's choice.

## Terms

| Term | Meaning |
| --- | --- |
| Location | A folder that holds one workspace: a **workspace folder** (chosen by the user), the **unsaved slot** (`<app>/workspaces/unsaved`), or a **working folder** (`<app>/workspaces/working/<id>`). |
| Working folder | Where a saved workspace keeps work that is not saved yet: new blobs (DSP reports, a new card base) and the recovery copy of the document. An unsaved workspace uses the slot for this. |
| Live state | The document in the page, the mounted working card, and the running emulator. |

## The app always has a workspace open

After its start the app has a workspace open, so the title, the menus and Set Up Emulator work from the first moment.

- **Start:** a firmware on the command line makes a new unsaved workspace. Otherwise the last workspace reopens (an emulator one starts with "Start emulator when the app opens"; a device one only selects its port; an empty one just opens). Otherwise the app opens the **unsaved slot**, as it is or, when there is none yet, as a new empty workspace (`openSlot`). Opening the slot boots nothing.
- **Close:** a saved workspace is closed and the slot opens in its place. Closing the slot resets it to a new empty workspace (`resetSlot`) after the Save / Don't Save / Cancel question, which a slot that holds something asks (an empty one asks nothing). Save on the slot asks where, as Save As does; the slot is then reset.
- **Empty workspace:** a document with no `device` and no `target`. Both are absent until the first target exists: Set Up Emulator sets the firmware's device and `target: emulator` with the emulator section, and the first device that connects sets its model and `target: hardware` with its port, each in one edit (`withFirstTarget`). A `target` without a `device`, or without its section, is refused by both readers. `isEmpty` / `is_empty()` is the one question "no target yet". An empty workspace has no model to warn about, and the menus show no device text.

## Layout of a location

```
workspace.json                 the document
card/base/<sha256>.img         card base image
card/<sha256>.overlay          card overlay
snapshots/<token>.snap.gz      emulator snapshot, ColdFire part (gzip)
snapshots/<token>.dsp.gz       emulator snapshot, DSP part (gzip)
dsp/<sha256>/                  DSP report folder
```

The document names blobs through these fields:

- `emulator.card.baseSha256` names the card base.
- `emulator.card.checkpoint` names the card overlay.
- `emulator.resume` = `{overlay, token, main, core, savedMs}`. The `token` names the snapshot pair. `main` and `core` record the firmware and the DSP core that the snapshot needs. `overlay` must equal `card.checkpoint`: the snapshot is the machine state of that exact card.
- `dsp.reportFolder` names its blob.

**Who keeps them consistent.** One place per side. In Rust it is `Machine::captured` (`document/machine.rs`), the only constructor of a new set of machine fields, which `Capture::apply` calls: a capture that brings a snapshot sets `resume` with `overlay` equal to the new checkpoint; a capture of an overlay alone keeps the earlier `resume` only while the overlay is the one it was saved with, else drops it; a capture whose runtime or DSP differ from the document's keeps no `resume`. `persist` and the mount do not check it again: the invariant is in how the fields are written, not in the readers. On the page, `withNewCard` is the only edit that moves the checkpoint, and it drops `resume` with it; every other change of the three fields is `withMachineFields`, which copies what Rust wrote, and only onto a field the page has not changed since it sent the document.

A snapshot pair is about 72 MB raw and about 3 MB as gzip (measured 2026-12-03). The workspace keeps only the pair its document names.

Only `dk.workspace/3` is read. A folder of any other version (`dk.session/1`, `dk.session/2`, `dk.workspace/2`, or an unknown one) is refused with "This workspace was made by an older digikit and can't be opened. Create a new workspace." No migration remains: there is no `session.json`, no `card/base.img` and no snapshot read from the controller's store.

## Operations

### capture(mount, {snapshot}) → Capture

- Reads the working card's overlay and hashes it.
- If `snapshot` is set and the emulator is running, asks the controller for a checkpoint and reads the pair back.
- Returns values in temporary files: `{overlay: {sha256, file}, snapshot?: {token, main, core, snap, dsp}}`.
- Does not write a location. Does not change the document.

`capture` is the only step whose result depends on time.

### persist(location, document, sources)

`sources` lists where blobs can be found: a capture, the working folder, or another location (Save As, a recovery restore).

1. **Check** the document with the same rules as reading it. Refuse an invalid document and change nothing.
2. **Blobs:** for each blob the document names that the location does not have, copy it from the first source that has it. Write a temp file, fsync it, then rename it. A missing blob refuses the persist, and nothing is committed.
3. **Commit:** replace `workspace.json` (write a temp file, fsync it, rename it, fsync the folder).
4. **Sweep:** delete the blobs the document does not name and any leftover temp files.

`persist` never reads the old document and never merges into it. The document passed in is the complete truth. (The command that persists to a workspace folder first refuses a folder whose document has another id: that is a check of the target, not a merge.)

A new location (a new workspace, or Save As) is built in a staging folder next to the target, then renamed into place. The target must not exist.

Two details of the desktop implementation (`apps/desktop/src-tauri/src/workspace/`):

- **Backing.** A persist into a working folder takes the saved folder as backing: a blob the backing has is not copied (a working folder
  never copies the 4 GB card base), and a mount looks in the working folder first, then in the saved folder.
- **Sweep grace.** The sweep leaves files written within the two minutes before the persist began, and anything written after it began.
  A page that copied a DSP report while a persist of an older document ran does not lose it; a later persist takes the orphan.

**A resume whose pair is missing.** `resume.token` names `snapshots/<token>.*` in the location. An open whose document names a pair that is in neither the location, its working folder nor its backing folder (`settle.rs`) returns the document without `resume` and `checkpointDropped: true` (nothing is written): the next start is cold, and the next persist does not refuse a pair it cannot copy. The page shows "Checkpoint not found. The next start is a cold boot." The drop is machine state: it is not a change the user made, and it is written with the next persist.

`persist` itself never edits the document. What it answers (`Written`) is the folder and the machine fields as committed; the page copies them onto its current document with one pure edit (`withMachineFields`), whatever else the page edited meanwhile.

### restore(location, document, mount)

At start, if `emulator.restoreCheckpoint` is on and `emulator.resume` is set:

- The host sends the snapshot pair to the controller with a new RPC, `checkpoint.import {card, token, main, core, snap, dsp}`.
- The controller checks `main` and `core` against the boot it is about to run. If they match, it puts the pair into its snapshot store under the key it computes for this card, and writes `resume.key`.
- If they do not match, it refuses and the boot is cold. The page shows the reason ("Firmware changed since the checkpoint"). The document is not changed: the next Save replaces the snapshot.

The controller's snapshot store is a cache. The workspace's pair is the source of truth.

## Who calls what

| Action | capture | persist to | sources | Notes |
| --- | --- | --- | --- | --- |
| Save | overlay, plus snapshot if running | workspace folder | capture, working folder | Then delete the recovery document from the working folder. |
| Save As | overlay, plus snapshot if running | new folder (staged) | capture, working folder, old folder | The page gives the document a new id first. |
| New workspace | none | new folder or slot (staged) | the built card | The card is built into a temp folder first. |
| Autosave, unsaved | overlay | unsaved slot | capture, slot | Every 2 minutes when something changed, and 4 s after a document edit. |
| Autosave, saved | overlay | working folder | capture, working folder, workspace folder | Every 2 minutes, plus 4 s after a document edit. This is the recovery copy. |
| Quit, unsaved | overlay and snapshot | unsaved slot | capture, slot | No prompt. |
| Quit or Close, saved, changed | none | none | none | The page asks: Save, Don't Save, Cancel. Save runs Save. Don't Save deletes the working folder. |
| Quit, page not responding | overlay | working folder (saved) or slot (unsaved) | as autosave | Rust uses the last document the page sent (`workspace_track`). No snapshot. |
| DSP report, Set Up Emulator | none | none | none | The blob goes into the working folder or slot. The page edits the document. Save copies the blob into the folder. |
| Open | none | none | none | Reads the document. Offers recovery when the working folder's document differs from the folder's. |
| Restore recovery | none | none | none | The page takes the working folder's document as its live document, marked changed. |

A saved workspace gets a new snapshot only on Save.

## Accepted deviations from the first draft

- `create*` (`workspace_create`, `workspace_create_unsaved`, the hardware ones) answer the opened document, as `open` does, not a `Written`.
- The sweep skips files younger than two minutes (see "Sweep grace" above), so a persist never takes a blob a page is about to name.
- A working folder takes the saved folder as backing for the card base: it never copies the base, and a mount looks in the working folder first.
- The snapshot import writes `resume.key` before it publishes the pair, so a crash between the two costs one cold boot and never a wrong resume.
- The base blob is named by its identity: the builder's identity for a built card, the content hash for an imported one. Both are stable names, and the base file (up to 4 GB) is never re-hashed to find it.
- The quit is held back for the page (`workbench-quit-requested`, `workspace_quit_ack`, `workspace_quit`); a page that does not acknowledge within 3 s lets the quit go on to the fallback, and so does a failed decision or quit (`workspace_quit_fallback`, at once): the user is never trapped, the fallback persists the tracked document and the overlay behind its deadline and exits, and the next open offers recovery. `workspace_quit_cancel` is for the user's Cancel only. Opening it resumes from the state it was saved in.

## The page side

- **WorkspaceDocument:** holds the live document and the last saved one.
  - Edits are pure functions.
  - `changed()` is "user edited" and `newer()` is "newer copy" (`workspace-machine.ts`).
  - After a save, `saved` is the document that was sent with the machine fields as written, and the current document takes the same fields. Edits made during the save stay, and so does the changed state.
- **Persister:** one per location. It runs one `persist` at a time, and requests made during a run collapse into one follow-up with the latest document.
- **Lifecycle:**
  - Starting (before the first workspace) → Opening → Open → Closing → Open (a Close opens the unsaved workspace).
  - Save, Save As and Autosave run while the workspace is Open.
  - Close waits for running persists.
  - The page sends every new document to Rust with `workspace_track` (memory only), for the quit path.

## Host API and commands (desktop)

The page's `WorkspaceHost` and the Rust commands use the same words, one to one.

| Host call | Command | Does |
| --- | --- | --- |
| `open(file)` | `workspace_open(file)` | Reads a location; answers the document and, when the working folder's document differs, `recovery: {recoveredMs, savedMs}`. A resume whose pair is missing is dropped (`checkpointDropped`). Nothing is written. |
| `persist({root, target: folder\|working, document, capture: none\|overlay\|snapshot, card?})` | `workspace_persist` | capture, then `persist`; answers `{root, machine}`: the machine fields as committed. |
| `saveAs({destination, document, capture, card?, from?})` | `workspace_save_as` | `persist` into a staged new folder; sources: the capture, the working folder and the folder of `from`. Answers as `persist`. |
| `create({destination, name, firmware, runtime, dsp, restoreCheckpoint?})` | `workspace_create` | A new workspace, for the new card only (the device's +Drive folder, else an empty card; built beside the new folder so the base is linked in); answers the location as `open` does. |
| `createUnsaved`, `createHardware`, `createUnsavedHardware` | `workspace_create_unsaved`, `workspace_create_hardware`, `workspace_create_unsaved_hardware` | The slot, or a hardware-only workspace; answer the location as `open` does. |
| `openSlot()`, `resetSlot()` | `workspace_open_slot`, `workspace_reset_slot` | The slot as it is, or a new empty workspace when it has none (an unreadable one is an error, never replaced); the slot replaced by a new empty workspace. Answer the location as `open` does. |
| `mount(root, document, firmware?)` | `workspace_mount` | Mounts the card; answers `{card, firmwarePath, resumePair}` (no document): the card image, where the firmware file is, and the expanded pair for `firmware.load` when the document restores its running state. |
| `copyDspReport`, `addEmulator`, `replaceCard` | `workspace_copy_dsp_report`, `workspace_add_emulator`, `workspace_replace_card` | Write a blob into the working folder; answer data. `addEmulator` answers `{device, emulator}`: the firmware's device, which an empty workspace takes (one that has a device refuses another). |
| `restoreRecovery(root, id)`, `discardRecovery(id)` | `workspace_read_working(id)`, `workspace_discard_working(id)` | The working folder's document; delete the working folder. The recovery copy itself is `persist` with target `working`. |
| `track(document, root)` | `workspace_track` | Memory only: the quit fallback. |

## Tests

- **Rust:**
  - `persist` twice gives the same files.
  - A capture writes only the machine fields, and one of a card that runs other runtime or DSP choices is refused.
  - A folder of an older version is refused with the message above.
  - A crash after each step (blob, commit, sweep), simulated with a failing writer, leaves a readable location whose document names only blobs it has.
  - The sweep keeps every named blob.
  - A missing blob refuses the persist.
  - A Save As from a folder to a new folder.
  - Save, move the folder, open: the document, the card and the snapshot pair are all there.
  - `checkpoint.import`: a match publishes the pair; a firmware mismatch refuses.
- **Page:** the persister on a fake host (one at a time, latest wins, a failure keeps `changed()`); the recovery offer; the close prompt; the quit document sent to Rust.
- **Shared fixture:** `ui/tests/fixtures/workspace-documents.json` is the document contract for both readers: what each reads, what both refuse, the older versions and their message, and the `changes` cases (the machine field list, and for each case whether the document is user edited and whether it is a newer copy).
