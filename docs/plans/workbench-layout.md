# Desktop workbench layout (2026-12-03)

Status: phases 1 to 5 are built on branch `feat/workbench-layout`.
Mockup: https://claude.ai/artifact/F6TrqxW5L1TyNEVguCJ5Sr (artboards "Workbench: Device page" and "Words and icons").

## Goal

Make the workspace the top of the hierarchy. A workspace is a DSP development project for one device model, run on the emulator or on hardware. Its commands and its target sit in one title bar. The instruments stay visible while the user plays the device or runs DSP checks.

## The layout

- **Title bar:** `[Workspace ▾] ▸ [Target ▾]`, then the run controls (Pause/Run, Reload ▾, Modules ▾), then the panel toggles (sidebar, instruments, inspector). The bar never wraps; labels collapse when it is narrow.
- **Frame:** on macOS, the title bar is drawn in the window's title area (overlay, traffic lights, drag region). On Windows and Linux, the native frame stays, the bar sits below it, and there is no native menu row. The host gives the frame type for each platform.
- **Shortcuts:** one table, stored as Tauri accelerator strings and shown by `formatShortcut` (⇧⌘S on macOS, Ctrl+Shift+S elsewhere). The workspace commands are native menu items on macOS and in-app elsewhere. The run and panel commands are always in-app. The webview's own reload and zoom-reset keys are always blocked.
- **Sidebar:** WORKSPACE (Device, DSP) and HARDWARE (Transfer, Files, Firmware). The instruments and inspector show only on the workspace pages.
- **Instrument dock (phase 4):** Scope, Spectrum, Performance and Log in a bottom dock that can be resized and split into two panes. The inspector (Memory, Profile, Calibration) can be resized. The layout is saved per workspace id in page storage, with an app default.
- **Screen focus:** a click on the device screen fills the stage at the largest whole-pixel scale. A click or Esc restores the faceplate.

## Phases

1. **Screen focus.** Delivered.
2. **Menus and the Workspace menu.**
   - Menu, Popover and MenuButton primitives, with keyboard navigation and key routing as pure functions.
   - The Workspace menu and the native File menu, fed from one command list. The New Workspace dialog.
   - Workspace actions run as jobs. The notice strip shows only a start failure that has an action.
   - Delivered.
3a. **Title bar and run controls.** TitleBar, TargetMenu, RunControls, PanelToggles, the shortcut table and the platform frames. FirmwareToolbar is removed and the sidebar regrouped. Delivered.
3b. **Settings moves and fixes.**
   - The Workspace menu shows for every target; emulator-only items hide on hardware.
   - Open last firmware at start and the default modules are in Settings.
   - Firmware › Show in the file manager.
   - A typed start failure.
   - A Rust test of the workspace sequence (save as, edit, save, open).
   - Delivered.
3c. **Workspace across targets: `dk.workspace/3`.** 3c-1 (the format, the Rust and TypeScript readers with migration, the host commands) and the UI flows (3c-2) are delivered.
   - Save model: one document owner in the UI, edits in memory, one saver and one host write call; Rust is the file and card layer; a saved workspace has a recovery copy in the app data folder (docs/WORKBENCH-WORKSPACES.md, "How a workspace is saved").
   - Top level: `device` (the model) and `target: "emulator" | "hardware"`.
   - `emulator`: firmware, `restoreCheckpoint`, card, resume.
   - `hardware`: port, and `lastSeen` {os, runtime, imageId, at}.
   - Shared: `dsp`, and `attachments` tagged by target.
   - Both readers migrate v2 to v3. Rust writes v3 with a complete struct, and both sides refuse an unknown target kind.
   - The shared fixture `ui/tests/fixtures/workspace-documents.json` is compared on every field.
   - New Workspace asks for the target kind first.
   - The UI flows: a target switch keeps the emulator and its card as they are; Save and Close follow the mounted card, not the target; a hardware-only workspace hides the emulator items and the Target menu offers Set Up Emulator…; the model of a hardware workspace is the identified device's; the Target menu shows what the device showed last and warns on another model; attachments and captures carry their target; Restore Checkpoint is the workspace's, and Settings › New workspaces holds its default.
   - Delivered.
3d. **Workspace persistence** (docs/design/workspace-persistence.md). Blobs and one atomic document; Rust persists, the page owns the document. The layer above is [workspace session](../design/workspace-session.md).
   - Page: a Persister per workspace (single flight, latest wins, a job), a lifecycle owner (Starting, Opening, Open, Closing; the app always has a workspace open, and a Close opens the unsaved one), autosave 4 s after an edit and every 2 minutes, Save, Save As with a new id, Save / Don't Save / Cancel on close and quit, the recovery offer and the cold-start line.
   - Quit: the window close and Cmd+Q go through the page; the Rust fallback keeps the tracked document.
   - Delivered.
4. **Dock and inspector.** Delivered.
   - One dock owner (`dock.ts`, pure steps in `dock-layout.ts`) replaces the drawer and the side-panel state. It holds the bottom dock (open, height, one or two panes, the split) and the inspector (open, tab, width) as one plain value, `layout()`, with `apply(layout)`.
   - The bottom dock has one or two panes with an instrument picker (Scope, Spectrum, Performance, Log), a split button and a draggable divider. ⌘J toggles it. An error that needs attention shows the Log in a pane (in the second pane when the dock is split).
   - The inspector has the tabs Memory, Profile and Calibration, a drag handle with a clamped width, and the fold to a rail.
   - The dock and the inspector show on the Device and DSP pages only. The status bar shows on every page. The Log owner is `log.ts`.
   - The status bar has no drawer buttons. The rate (`0.44× real time`), the underruns (per minute) and the CF and DSP load open Performance. The job and new errors open the Log.
   - The layout of a workspace is page storage under its id (`digikit.layout.<id>`), with the app default and the View commands (see Decisions).

5. **Text pass and screenshots.** Delivered.
   - The remaining text is rewritten per the "Words and icons" rules.
   - Preview interaction tests (`apps/desktop/ui/tests/preview/`, level integration, target `@digi/desktop:test-host-integration`): the menus' keys and focus return, one shortcut press doing one thing, screen focus, the dock's split, pickers and resize across a reload, and the close question on the fake host.
   - `tools/devtools/ui_shots.mjs` follows the new layout and has scenes for the title bar menus, the split dock, screen focus, Settings › Layout and the New Workspace dialog. The README images are regenerated.

## Decisions

- **Reset is removed.** With a workspace, it ran the same code as Reload.
- **Restore checkpoint** is on by default. It is `emulator.restoreCheckpoint` of the open workspace (the Reload menu reads and writes it); the app preference in Settings › New workspaces is the default of a new workspace.
- **Open last firmware at start** is in Settings › Startup.
- **Default modules** are in Settings › New workspaces, and on the Firmware page. They apply to a new workspace card only.
- **Hardware workspaces store no firmware file.** The user flashes from the Firmware page; the workspace records what it last saw.
- **Words:** one term per concept (Workspace, Emulator/Hardware, Card, Reload, Cold Boot, Restart for hardware only, Pause/Run, Rebuild Modules, Select, +Drive). Use simplified technical English. A tooltip is one sentence plus the shortcut. An error says what failed, then why, then gives one action. Menu items and buttons use Title Case; other text uses sentence case.
- **Icons:** one icon per meaning (faceplate = Device page, waveform = DSP, arrows = Transfer, folder = Files, document = Firmware, cube = modules, chip = emulator target).
- **Theme:** only palette tokens; no device accent in app chrome.

- **Metrics moved into Performance.** The inspector's Metrics tab is now the Metrics view of the Performance instrument. A click on the rate or the underruns in the status bar opens it.
- **The View commands are native on macOS and also in Settings › Layout.** "Use Layout as Default" and "Reset Layout" are items of the native View menu on macOS, and buttons in Settings › Layout on every platform. They have no shortcut. Their ids and labels are in `view-commands.ts` and in `workspace_menu.rs`.
- **The pane toggles are check items of the native View menu on macOS, and toggles in Settings › Layout.** Sidebar ⌘0, Instruments ⌘J and Inspector ⌥⌘0 (`paneCommands` in `view-commands.ts`, `PANE_ACTIONS` in `workspace_menu.rs`). On macOS in the app the menu owns the keys (`native: true` in the shortcut table); elsewhere, and in the browser preview, the page handles them. The page sends the check state with `workspace_set_view_checks`. Settings also has a read-only Keyboard Shortcuts list built from the table.
- **The layout is page state per workspace id.** It is `digikit.layout.<id>` in the injected `KeyValue`, so the saved folder changes only on Save (contract rule 4). `bindWorkspaceLayout` applies it when a workspace opens (else the app default) and stores each change; a Save As calls `adopt(oldId, newId)`. A `layout.json` in an old folder is ignored and left by the sweep.
- **The analyzer stream is shared.** Scope and Spectrum are two views over one feed (`analyzer/analyzer-feed.ts`): one capture stream and one worker, started only while a pane shows Scope or Spectrum. A frame holds both the scope and the spectrum traces, so both views read the same frame. Trigger and peak hold are options of the feed.

## Follow-ups

- Live "Edited" tracking: the dot and header follow real card changes, not only a rename.
- Native Open Recent on macOS.
- Only the Tauri host implements `revealFirmware`.
- Scenes that still fail (they also fail on main): `workbench-card-roundtrip` (the installed module is missing from the device listing: the preview has no compiler, so installing a manifest-listed module builds nothing), `modules-device-deps` (the installed shot services are missing from the destination tooltip) and `run-stock-remote` (the stock device never displays its screenshot: the preview emulator boots stock firmware without finishing). The preview now lists the library from manifests made from the pack fixtures and reports the developer edition, so `transfer-live`, `transfer-live-ticked` and the samples scenes pass.
- In the preview's Transfer page the device pane is narrower than its container (the right column stops near 60% of the width).
- The preview has no Emulator row in the Target menu (its workspace has no emulator section); a scene returns to the emulator through `window.__sim.selectTarget`.
- The stock-firmware scene (`run-stock-remote`) never leaves "Identifying the device…": the preview emulator boots stock firmware without finishing.
- The `PREPARE_STEPS` and `RECOVERY_STEPS` text in `packages/workbench-core/src` still needs the words pass.
- Pointer drags of the dock separators are tested by keyboard: a synthetic pointer from the DevTools protocol does not keep its capture on the separator.

## Follow-ups

- **Step 5 of the [workspace session](../design/workspace-session.md): the emulator session**, the next PR (steps 1 to 4 and 6 are in this one: the session owns Quit as its `quitting` state, Select Target and the device events are commands, `workspace.ts` is gone and `dspWorkspace` reads the document). Until then firmware calls `startup`, `newFromFirmware`, `setRuntime`, `setDsp` and `setRestoreCheckpoint` on the session.
- **One owner for the emulator session.** `WorkspaceCard` owns the mount, the baseline, start, restart, release and revert. The boot spec is derived from the document each time. Firmware offers `boot(spec)` with a typed result, and `stop()`, with no callbacks. This replaces the six callbacks in `emulator/firmware.ts:32-57` and the four sync setters around 796-815.
- **One command router** instead of three: `WorkbenchShell`, `workspace-menu-actions.ts` and the hand-copied lists in `workspace_menu.rs`.
- **The sidebar state into the dock.** One owner for what is shown around the workbench.
- **Split `commands.rs`** (745 lines) into Tracked, Mounts, the picker and mount.
