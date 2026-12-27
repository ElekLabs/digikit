# Workbench workspaces

A workspace is a DSP development project for one device model, on the emulator or on hardware.
It keeps the card, firmware choice and a collection of captures or listening files together. A capture is a recording
you can still open on its own, with no firmware, card or MIDI connection.

The **Workspace** menu sits in the title bar, left of the target. It shows for
every target on every page. It has only the items of the workspace. While a device is the
target, or when the workspace has no emulator section, **Revert to Checkpoint** is hidden.

The items of the emulator are in the **Target** menu. One row shows **Start Emulator** when
the emulator is stopped, and **Stop Emulator** when it runs. **Firmware** and **Card** are
below it. While a device is the target, Start Emulator, Firmware and Card are hidden. Stop
Emulator stays while the emulator runs. One exception: after a failed start that still holds
the card, Stop Emulator stays enabled while a device is the target.

The Target button is locked only during a target switch. While an install, upload or flash
runs, the menu opens, and the rows that change the target or the emulator are grey.

## Targets

A workspace is for one device model and has two sides: the emulator and the hardware. The
**Target** menu switches between them. A switch edits the active target of the open document and
keeps both sections, so switching back finds that side's settings. A switch to hardware does
not stop the emulator and does not release its card: the emulator keeps running and the
mounted card stays mounted.

- **Save** always writes the document. When a card is mounted it also saves the card, and the
  running state when the emulator runs. The target does not matter; Save never fails because
  the target is hardware. With no card (a hardware workspace) it only writes the document.
- **Close**, switching workspaces and **quitting** ask when a card is mounted (whatever the
  target) or the document has changes that are not saved. The question names the action and
  offers **Save**, **Don't Save** and **Cancel**. Save leaves only if the save worked. Don't Save
  deletes the unsaved changes (the working folder). The unsaved workspace is written when you
  leave it, with its running state, and asks nothing.
- **Quit.** The window's close button (the frame on Windows and Linux, the red button on macOS) and
  Cmd+Q (macOS) go through the page: the app holds the request back and the page asks the question
  above. If the page does not answer within 3 seconds, the app quits and keeps the last document the
  page sent to its working folder, with the card's overlay. That takes at most 15 seconds; a card that
does not answer in time is left out and the document is kept alone.
- Save, Close and the native menu wait while the target switches.

### New Workspace

**New Workspace…** asks for the kind first.

- **Emulator**: choose firmware and a card, as before.
- **Hardware**: choose a device from the ports. The app selects it and reads its model; the
  workspace is for that model. **Create…** makes a folder; **Use Without Saving** replaces the
  unsaved workspace. The dialog says "No hardware connected." when no port is listed.

### A hardware workspace and the emulator

A hardware workspace has no firmware file, card or checkpoint; you flash from the Firmware
page. The emulator items are hidden. In the Target menu the Emulator entry reads **Set Up
Emulator…**: it asks for a firmware (it must be for the workspace's model), builds the card
into the open workspace, installs the default modules, starts the emulator and switches to it.
The hardware side stays.

### What the device showed

When the hardware target connects with a workspace open, the app reads the device's OS,
runtime and image id and keeps them in `hardware.lastSeen`. This is a fact, not an edit: it
does not mark the workspace changed, and it is written with the next save. The Target menu shows the OS and
runtime on that device. If the connected model differs from the workspace's, nothing is
written and the menu says "Workspace is for <model>."

### Captures and Restore Checkpoint

The captures recorded in the workspace carry their target (`emulator` or
`hardware`). A hardware capture names the workspace and the target and has no checkpoint.

**Restore Checkpoint** in the Reload menu is `emulator.restoreCheckpoint` of the open
workspace; the Reload button's label follows it. **Settings › New workspaces › Restore
checkpoint** is the default of a new workspace.
The menu item changes the open workspace only. A workspace with no emulator section has no
such choice, and the item is grey and says why. Both default to on.

## How a workspace is saved

The app works like a document application. The open workspace is one document in memory (one
owner, `workspace-document.ts`) with a copy of what the folder holds. Every change is an edit of
that document: a switch of target, the name, the Runtime, DSP and Restore Checkpoint choices, a
DSP selection, Set Up Emulator. **An edit writes nothing to the disk.**

- **Changed.** The document is changed when its content differs from the saved copy. The header's
  "Edited" marker and the Close, quit and switch questions follow it, together with the mounted
  card. Two kinds of fact never make it changed and are written with the next save: what a device
  showed (`hardware.lastSeen`) and what the machine wrote (the card's `checkpoint`, the saved running
  state `emulator.resume` and the image pin `emulator.firmware.imageSha256`): the machine fields of
  [workspace-persistence.md](design/workspace-persistence.md). A start may drop `resume` when its
  checkpoint cannot be used.
- **Save.** One Persister (`workspace-persister.ts`) runs every write of the open workspace (Save,
  the autosave, the unsaved slot, the quit), one at a time, each as a job. A write requested while
  one runs becomes one follow-up of the latest document, and a failure is in the Log and leaves the
  document changed. Save is one host
  call (`persist`, target `folder`; the command `workspace_persist`): it captures the card (when a card is mounted: the
  overlay, and the running state as a gzip snapshot pair while the emulator runs), writes the blobs
  the document names that the folder lacks, replaces `workspace.json` atomically, and sweeps what
  the document does not name ([workspace-persistence.md](design/workspace-persistence.md)). The
  host refuses a document that `Document::parse` would refuse, one that belongs to another
  workspace, and one that names a file nobody has. A crash leaves the old version or the new one,
  never a mix. The answer is the machine fields as written; the page copies them onto its current
  document, so an edit made during the save stays. A failed save leaves the document changed.
- **Save As** (`saveAs`, the command `workspace_save_as`) waits for the running write and then forks the latest document under a new id, so
  edits that are not saved go with the copy; the copy is the open workspace afterwards.
- **Lifecycle.** Every command goes through the session (`session/session.ts`, `submit`): the planner decides, the queue admits
  (one run, one waiting command; the rules are in [workspace-session](design/workspace-session.md)) and the executor performs the steps.
  A command that cannot run now is refused with the reason or waits; Close waits for the running writes and asks after 30 s. Select Target and the device connect event (`deviceConnected`) are commands too: the document's target changes only with a Select Target, and a connect writes `hardware.lastSeen` alone. A disconnect is no command: it changes the connection the facts read.
- **Files added before a Save.** A DSP report copy and Set Up Emulator write their files into
  the workspace's working folder (`<app>/workspaces/working/<id>`; the unsaved slot for an unsaved
  workspace) at once and answer with data (the report folder name, the
  emulator section) that the app puts into the document as an edit. The saved folder does not
  change; Save copies the files the document names into it. A file added and never saved is swept
  by a later persist of that working folder (not within two minutes of being written).
- **What changes the disk, and when.**

  | Event | Folder of a saved workspace | Folder of the unsaved slot | Working folder (recovery) |
  | --- | --- | --- | --- |
  | An edit | nothing | nothing | document, a few seconds later |
  | Autosave (4 s after an edit, and every 2 min) | nothing | card overlay and document, when changed | card overlay and document, when changed |
  | Save | card, snapshot, blobs, document | not applicable | working folder deleted, unless an edit came meanwhile |
  | Leave or quit | nothing | card, running state and document | nothing |
  | Don't Save | nothing | not applicable | working folder deleted |

  When the page cannot answer at quit, the host persists the document the page last sent
  (`workspace_track`) to the slot or, for a saved workspace, to its working folder. It adds the
  card's overlay (no running state); if the card cannot be read, the document is kept without it.
  A working folder that was just deleted is not written again.

### Recovery copy

A saved workspace's folder changes only at Save, so its unsaved edits are persisted to the
workspace's working folder in the app's own data folder (`workspaces/working/<workspace id>/`).
The folder holds the document and, once the autosave tick found the card changed, the card's
overlay: the same layout a saved folder has, without the card base (a mount finds that in the saved
folder). `workspace_persist` with target `working` writes it. The document is written four seconds
after the last edit, and the card's overlay with it; a two-minute tick covers a card that changed
without an edit. The slot has no copy: it is its own recovery.

An open answers whether the working folder holds a document that differs from the saved one. If so,
the copy is offered in the notice strip: **Restore Unsaved Changes** reads the working folder's
document (`workspace_read_working`) and makes it the current document (the folder is not written; a
mounted card restarts on the recovered checkpoint) and **Discard** deletes the working folder
(`workspace_discard_working`). The open reports a copy only when its document differs from the
folder's; a copy older than the folder is deleted without a question. `recoveryOffer` in
`workspace-decisions.ts` makes that decision. Save and Don't Save delete the working folder.

### The window layout

Where the dock and the inspector are (open or closed, sizes, the tabs and the active instrument of each dock side, the inspector tab) is saved in `layout.json` in the workspace's location: its saved folder, or the unsaved slot. The file is outside the document. A change of the layout never marks the workspace changed and needs no Save. The page writes it by itself one second after the last change (`workspace_layout_write`: a temp file whose name does not start with `.tmp`, then a rename; the JSON is checked and capped at 64 KiB). `persist` never writes it, and its sweep always keeps it. Save As copies the file to the new folder.

When a workspace opens, the page applies its `layout.json`; a workspace without one takes the app default (**View → Use Layout as Default**, kept in the profile storage), else the built-in layout. **View → Reset Layout** goes back to that default. Both commands are in the native View menu on macOS and in **Settings → Layout** on every platform.

### Cold start notice

When a workspace that saved its running state starts cold, the notice strip says why in one line,
for example "Started cold: firmware changed since the checkpoint." (the firmware, the DSP core, the
card or the checkpoint itself). A start that never had a checkpoint says nothing.

When the workspace has Restore checkpoint off and a saved checkpoint exists, the notice says so and
offers **Turn on**, which sets it for this workspace, for later starts. A Cold Boot shows none.

## Start with the card you already have

1. Run `mise run wb`. Open firmware if it does not auto-load.
2. Wait until the emulator is ready and has mounted its card. Save the
   pattern or project **on the emulated instrument** if you changed it.
3. Choose **Workspace → Save As…**. The initial name is **Untitled Workspace**.
   The picker suggests a new folder under `~/Music/Digikit Workspaces/` when
   available. You can put the folder elsewhere.
4. Choose **Start Emulator** in the Target menu when you want to switch
   from the normal card to the private copy. Saving the copy does not stop
   playback or change the original card. **Not mounted** means the workspace is
   open for inspection, and the currently running emulator, if any, is separate.

If there is no mounted card, choose **New…**, then **Use card image…** or
**Build from +Drive folder…**. A folder is imported once, not watched or
mirrored. An imported `.img` is read on its own. Save the live card if you
also want the guest writes that might sit beside that image.

## Reopen, save and fork

- **Open…** selects the folder's `workspace.json`. It is safe to open it
  without the emulator or firmware. **Recent workspaces** is only a local list
  of folder paths.
- **Start emulator** boots a separate working card. For moved firmware,
  choose **Locate firmware…** and select the same file. Its SHA-256 must
  match. Once a working card has been saved, the loaded image hash is pinned
  too. A changed checkout build is refused instead of silently substituted.
- **Save** writes the working card's overlay as a checkpoint and then
  replaces the document (see "How a workspace is saved"). If a save fails before the document is published,
  the previous checkpoint remains the one that opens. Save does not capture
  firmware RAM. If a pattern was edited, save it on the instrument first.
- **Reload firmware** and the emulator's **Reset** keep the working card.
  **Revert to last save** deliberately replaces it with the saved one.
  **Close** discards uncheckpointed working changes after confirmation.
  Workspace cards do not export or mirror into the normal +Drive folder.
- **Save As…** creates a new workspace with an independent card base and
  checkpoint. If already working on a workspace card, later saves go to the
  copy. The DSP module selection comes along. Older captures, WAVs and
  saved DSP reports stay with the original workspace.

The File menu provides New, Open, Save and Save As shortcuts while the
Emulator pane is active. Workbench keeps the workspace itself in its folder,
not in app preferences.

## Save a DSP quality report

1. Open a workspace in the Emulator pane, then go to **DSP**.
2. Choose a module such as **Pluck** (`digikit/pluck`). You can save the selection now,
   choose **Run rig report**, or open an existing folder containing
   `quality.json` using **Open report folder**.
3. Choose **Save to workspace**. If the open report matches the selected
   module, Workbench copies its original `quality.json` and referenced
   portable listening files into the workspace's `dsp/` folder. A report for
   another module stays open for inspection while only the new selection is
   saved.

Reopening or switching workspaces restores the selected module and its saved
report without running the checks again. To carry listening media from a CLI
run, export with `mise run wb:cli -- module quality AUTHOR/NAME --emit json,html --out FOLDER`.
A report with links to media outside its folder can still show its checks.
Workbench displays unavailable media beside the comparison. Choosing a module is an edit and
the report copy goes into the workspace folder at once; both reach the document with the next
Save, like every other edit.

## Captures and the CLI

Workbench's **Save capture…** now suggests
`*.capture.json` for its existing `dk.profile/1` format. **Open capture…**
still reads older `*.profile.json` and `*.dkprof.json` files and calibration
capture sets. Workbench recordings made on a mounted workspace include the
workspace ID and the saved checkpoint at the start of recording. This
identifies the baseline, and does not imply the live card contained no
unsaved changes.

Copy or move the entire folder to keep its relative card
paths intact. Firmware stays outside it. The card base is sparse, so use a
sparse-aware copy when moving it between volumes. Do not commit the bundle
because it may contain samples, built modules and exported data.

```sh
mise run wb:cli -- --format json workspace inspect "$HOME/Music/Digikit Workspaces/Untitled Workspace"
mise run wb:cli -- --format json profile report /path/to/recording.capture.json
```

The first command returns the workspace document and resolved asset paths,
including the checkpoint. The second accepts a capture
from that list or a standalone recording. Neither command starts the
emulator or connects to the device.

For the Underpass fixture, import `underpass-138.img` and start the workspace on matching firmware. After boot,
load saved Project 001, pattern A01. A workspace restores the card, not the
device's last screen or working RAM.

The [DT2 stock Delay reference](INSTRUMENTATION.md#replay-the-dt2-stock-delay-reference)
can generate a new workspace and private probe card directly from the CLI.

## Unsaved workspace, older names

Every run is a workspace. A firmware from the command line or **Choose file** makes a new
unsaved workspace that replaces the one unsaved slot. The new slot is built beside the old one
and swapped in, so a failure keeps the old slot running. The app asks first when the live
card differs from the last checkpoint (before the first one: from the card as it started).
Its card is a command-line card (imported), else the device's folder as the emulator would
choose it (`plus_drive/<device>/`, the folder chosen in the Card panel), else an empty card.

The slot follows its firmware file: the file watch and **Reload modules** work and keep the
card. A saved workspace pins its firmware image and refuses both. The slot writes its card and
document every two minutes when either changed (not while a job holds the emulator), when the
app quits and before you switch workspaces; a saved workspace's folder is written only by Save.

The default modules are installed once on a fresh card, then the card is checkpointed. Fresh
means the app built the card (`origin` `built` in `workspace.json`) and no checkpoint exists:
an imported image, folder or command-line card, a used card, and a document from before the
field get none. The Runtime, DSP and Target choices made while a workspace is open are
edits of its document; the global preferences are the defaults of a new workspace. The app
opens the last workspace again at start (or only selects its device when the workspace's target
is a device); with "Start emulator when the app opens" on, it also starts its emulator.

## The document, `dk.workspace/3`

`workspace.json` holds the model, the active target and one section for each target:

```jsonc
{
  "schema": "dk.workspace/3",
  "id": "…", "name": "…",
  "device": "<device profile id>",        // the model
  "target": "emulator" | "hardware",      // the active target
  "emulator": {                           // absent in a hardware-only workspace
    "firmware": { "path", "sha256", "imageSha256", "runtime", "dsp" },
    "restoreCheckpoint": true,            // an open restores the saved checkpoint
    "card": { "origin": "built" | "imported", "baseSha256"?, "checkpoint" },
    "resume"?: { "overlay", "token", "main", "core", "savedMs" }
  },
  "hardware"?: { "port", "lastSeen"?: { "os", "runtime"?, "imageId"?, "at" } },
  "dsp"?: { "module", "reportFolder"? }
}
```

Switching the target keeps both sections: the card and the checkpoint stay while a device is
the target. A hardware-only workspace has no `emulator` section, no card and no checkpoint;
the menus hide the operations that need the emulator, and the host refuses them with a
typed error. **Set Up Emulator…** builds the card (`workspace_add_emulator`) and the app adds the returned section to
the document. The firmware path is a hint; the hashes pin the build.

The host reads only the fields above: a field it does not name is not kept when the document
is saved. An unknown schema, or a target other than `emulator` or `hardware`, is refused.

The older name was "session". Only `dk.workspace/3` is read: a folder of an older version (`dk.session/1`, `dk.session/2`, `dk.workspace/2`) is refused
with "This workspace was made by an older digikit and can't be opened. Create a new workspace."

The local list keys `digikit.sessions.*` move to `digikit.workspaces.*`
once. `~/Music/Digikit Sessions` stays the start folder of the pickers until
`Digikit Workspaces` exists. The emulator controller keeps its own names (its private card
marker is `.workbench-session`).
