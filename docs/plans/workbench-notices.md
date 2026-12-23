# Plan: workbench notices and the status-bar message

Status: follow-up to the overlay-notices and run-state change. Approved in outline; not built. Only the last rule, "one cause, one notice", is done (core-only start, `session/setup-notice.ts`).
Code: `apps/desktop/ui/src` (paths below are relative to it).

## 1. Rules

1. **A banner is for attention only.** It shows a state that lasts (the emulator runs core only, card modules are stale) or an action that failed. It never shows progress or a confirmation.
2. **One row.** The banner area shows one row: the most severe notice, and of those the newest. A "+N" control on the row opens the rest. Opening the list pushes the page down; the size of the device view does not change.
3. **The status-bar message is for progress and confirmations only.** A confirmation ("Workspace saved.") clears after a few seconds. Progress ("Reloading modules…") stays until the next message replaces it.
4. **A failure never goes only to the status bar.** A failure is a notice, so it stays until the user acts or the cause is gone.
5. **Everything still goes to the Log.** A notice and a status-bar message are both recorded there.
6. **No toasts.** The status-bar message is the one transient channel.
7. **One cause, one notice.** One fault posts under one key from one owner. Done for the core-only start: `setup-notice.ts` owns it, and the boot monitor no longer posts its own notice.

## 2. What posts today

Notices (banner), by class:

| Class | Poster | Notice |
| --- | --- | --- |
| Failed action | `WorkbenchShell.tsx` `reportError` | Any error from a command or job. |
| Failed action | `WorkbenchShell.tsx` | `Diagnostics failed.`, `Repository open failed.` |
| Failed action | `session/view.ts` `fail` (`workspace.failure`) | A start or a save failed; has actions. |
| Persistent state | `WorkbenchShell.tsx` `editionFailure` | The edition could not be read. |
| Persistent state | `WorkbenchShell.tsx` `setFirmwareError` (key `firmware`) | The emulator's own error line. |
| Persistent state | `WorkbenchShell.tsx` (key `outside-app`) | The page runs outside the desktop app. |
| Persistent state | `session/setup-notice.ts` | Core-only start: the setup failure or the runtime's report. Emulator only. |
| Persistent state | `session/stale-modules-notice.ts` | Card modules built for an older runtime; has an action. |
| Information | `session/view.ts` `offerRecovery` (`recovery`) | Unsaved work found; has actions. |
| Information | `session/view.ts` `coldNotice` (`cold`) | Why a start was cold, or what the open dropped. |
| Dialog-owned | `session/session.ts` `chooseFirmware` | A failed picker is the dialog's own error line and a Log record, not a notice (the dialog is modal). |

Status-bar message (`setReloadNote` into `shell/StatusBar.tsx`, and the `announce` callback of the session):

| Class | Poster | Message |
| --- | --- | --- |
| Progress | `emulator/firmware.ts` | `Reloading modules…`, the reload report line. |
| Confirmation | `session/writer.ts` | `Workspace saved.`, `Checkpoint saved.` |
| Confirmation | `WorkbenchShell.tsx` | `Diagnostics saved to PATH.` |
| Confirmation | `emulator/firmware/provision.ts` | `Default modules ready.` |
| Refusal reason | `commands/command-router.ts`, `session/guard.ts`, `session/session.ts` | Why a command did not run (`announce`). |
| Failure (move to a notice) | `emulator/firmware/load.ts` | `loadFailure(...)`; `Load of NAME cancelled.` is a confirmation. |
| Failure (move to a notice) | `emulator/firmware/provision.ts` | `System package install failed.`, `Default modules failed.`, `WHAT failed`. |
| Failure (move to a notice) | `emulator/firmware.ts` | The reload failure status. |

Steps: (a) move the three "failure" rows to notices under their own keys; (b) give the status-bar message a class (progress or confirmation) and clear confirmations after a few seconds; (c) the one-row banner with "+N"; (d) a unit test of the order (severity, then newest) and of the clearing.

## 3. Follow-up outside this plan

`workspace:layercheck` in a fresh lane falls back to stale `out/cache` objects when `runtime/apps/digikit-menu/build` is missing. Make it fail loudly or build the objects.
