# Workspace persistence

Status: proposed 2026-12-03, for review before phase 3d. This document is the contract for how the desktop app stores a workspace. [WORKBENCH-WORKSPACES.md](../WORKBENCH-WORKSPACES.md) describes what the user sees.

## Rules

1. All stored data except the document is **blobs**. A blob is an immutable file named by a hash of its content. Writing a blob that exists does nothing.
2. The **document** (`workspace.json`) names the blobs. It is the only file that is replaced, and it is replaced in one atomic step. That step is the commit.
3. The **page** owns the live document. Rust stores and reads files. It never edits a document and never returns one, except when it reads a location (open).
4. A saved workspace folder changes only on **Save**.
5. Every write is one operation, `persist`. Running it twice with the same input gives the same result. A crash at any point leaves the old version or the new version, both complete.

## Terms

| Term | Meaning |
| --- | --- |
| Location | A folder that holds one workspace: a **workspace folder** (chosen by the user), the **unsaved slot** (`<app>/workspaces/unsaved`), or a **working folder** (`<app>/workspaces/working/<id>`). |
| Working folder | Where a saved workspace keeps work that is not saved yet: new blobs (attachments, DSP reports, a new card base) and the recovery copy of the document. An unsaved workspace uses the slot for this. |
| Live state | The document in the page, the mounted working card, and the running emulator. |

## Layout of a location

```
workspace.json                 the document
card/base/<sha256>.img         card base image
card/<sha256>.overlay          card overlay
snapshots/<token>.snap.gz      emulator snapshot, ColdFire part (gzip)
snapshots/<token>.dsp.gz       emulator snapshot, DSP part (gzip)
attachments/<sha256>.<ext>     attachment
dsp/<sha256>/                  DSP report folder
```

The document names blobs through these fields:

- `emulator.card.baseSha256` names the card base.
- `emulator.card.checkpoint` names the card overlay.
- `emulator.resume` = `{overlay, token, main, core, savedMs}`. The `token` names the snapshot pair. `main` and `core` record the firmware and the DSP core that the snapshot needs. `overlay` must equal `card.checkpoint`.
- `attachments[].path` and `dsp.reportFolder` name their blobs.

A snapshot pair is about 72 MB raw and about 3 MB as gzip (measured 2026-12-03). The workspace keeps only the pair its document names.

`dk.workspace/3` has not shipped, so it takes this layout without a version change. A `dk.workspace/2` folder with `card/base.img` is still read. The first `persist` writes the base under its hash and removes `base.img`.

## Operations

### capture(mount, {snapshot}) → Capture

- Reads the working card's overlay and hashes it.
- If `snapshot` is set and the emulator is running, asks the controller for a checkpoint and reads the pair back.
- Returns values in temporary files: `{overlay: {sha256, file}, snapshot?: {token, main, core, snap, dsp}}`.
- Does not write a location. Does not change the document.

`capture` is the only step whose result depends on time.

### persist(location, document, sources) → Written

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
  A page that copied an attachment while a persist of an older document ran does not lose it; a later persist takes the orphan.

**Legacy resume (v2 migration).** A `dk.workspace/2` document with a `resume` kept its snapshot pair only in the controller's snapshot store, never in the workspace. Under this contract `resume.token` names `snapshots/<token>.*` in the location, so the open settles a resume whose pair is not there (nothing is written):

- The pair is in the location, its working folder or its backing folder: nothing to do.
- Else the open scans the controller's store (`DIGI_SNAPSHOT_DIR`, else `<run>/patched`) for the entry whose `checkpoint.json` token equals `resume.token`. If found, the next persist, Save As and quit save take that entry as a source: its `digi-audio-m5.snap` and `.snap.dsp` are copied gzip into `snapshots/<token>.*`, and the workspace is self-contained from then on.
- Else the open returns the document without `resume` and `checkpointDropped: true`. The page shows "Checkpoint not found. The next start is a cold boot." The drop is machine state: it is not a change the user made, and it is written with the next persist.

`persist` itself never edits the document.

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
| Attach, DSP report, Set Up Emulator | none | none | none | The blob goes into the working folder or slot. The page edits the document. Save copies the blob into the folder. |
| Open | none | none | none | Reads the document. Offers recovery when the working folder's document differs from the folder's. |
| Restore recovery | none | none | none | The page takes the working folder's document as its live document, marked changed. |

A saved workspace gets a new snapshot only on Save.

## Accepted deviations from the first draft

- `create*` (`workspace_create`, `workspace_create_unsaved`, the hardware ones) answer the opened document, as `open` does, not a `Written`.
- The sweep skips files younger than two minutes (see "Sweep grace" above), so a persist never takes a blob a page is about to name.
- A working folder takes the saved folder as backing for the card base: it never copies the base, and a mount looks in the working folder first.
- The snapshot import writes `resume.key` before it publishes the pair, so a crash between the two costs one cold boot and never a wrong resume.
- The base blob is named by its identity: the builder's identity for a built card, the content hash for an imported one. Both are stable names, and the base file (up to 4 GB) is never re-hashed to find it. A base from before the hash names (`card/base.img`) is the base its own location's document names (a document with no base at all, from before any base hash, is matched by the file's content hash: the one case that reads the file). The first persist links it in as `card/base/<name>.img` (no copy) and sweeps `card/base.img`. A folder whose document names one base never serves `card/base.img` as another.
- The quit is held back for the page (`workbench-quit-requested`, `workspace_quit_ack`, `workspace_quit`); a page that does not acknowledge within 3 s lets the quit go on to the fallback, and so does a failed decision or quit (`workspace_quit_fallback`, at once): the user is never trapped, the fallback persists the tracked document and the overlay behind its deadline and exits, and the next open offers recovery. `workspace_quit_cancel` is for the user's Cancel only. Opening it resumes from the state it was saved in.

## The page side

- **WorkspaceDocument:** holds the live document and the last saved one.
  - Edits are pure functions.
  - `changed()` compares content and ignores `hardware.lastSeen`.
  - After a save, `saved` is the document that was written. Edits made during the save stay.
- **Persister:** one per location. It runs one `persist` at a time, and requests made during a run collapse into one follow-up with the latest document.
- **Lifecycle:**
  - Closed → Opening → Open → Closing → Closed.
  - Save, Save As and Autosave run while the workspace is Open.
  - Close waits for running persists.
  - The page sends every new document to Rust with `workspace_track` (memory only), for the quit path.

## Commands (desktop)

| Command | Does |
| --- | --- |
| `workspace_open(file)` | Reads a location; answers the document and, when the working folder's document differs, `recovery: {recoveredMs, savedMs}`. A document from before the base hash gets it, hashed once; nothing is written. |
| `workspace_persist({root, target: folder\|working, document, capture: none\|overlay\|snapshot, card})` | capture, then `persist`; answers `{root, emulator}`, the section as committed. |
| `workspace_save_as({destination, document, capture, card, from})` | `persist` into a staged new folder; sources: the capture, the working folder and the folder of `from`. |
| `workspace_create`, `workspace_create_unsaved`, `workspace_create_hardware`, `workspace_create_unsaved_hardware` | Build a new location (the card is built beside it first, so the base is linked in); answer it as `open` does. |
| `workspace_attach`, `workspace_copy_dsp_report`, `workspace_add_emulator` | Write a blob into the working folder; answer data. |
| `workspace_mount(root, document, firmware)` | Mounts the card; answers the workspace, the card and, when the document restores its running state, the expanded `resume_pair` for `firmware.load`. |
| `workspace_read_working(id)`, `workspace_discard_working(id)` | The working folder's document; delete the working folder. |
| `workspace_track(document, root)` | Memory only: the quit fallback. |

## Tests

- **Rust:**
  - `persist` twice gives the same files.
  - A crash after each step (blob, commit, sweep), simulated with a failing writer, leaves a readable location whose document names only blobs it has.
  - The sweep keeps every named blob.
  - A missing blob refuses the persist.
  - A Save As from a folder to a new folder.
  - Save, move the folder, open: the document, the card and the snapshot pair are all there.
  - `checkpoint.import`: a match publishes the pair; a firmware mismatch refuses.
- **Page:** the persister on a fake host (one at a time, latest wins, a failure keeps `changed()`); the recovery offer; the close prompt; the quit document sent to Rust.
- **Shared fixture:** `ui/tests/fixtures/workspace-documents.json` stays the document contract for both readers.
