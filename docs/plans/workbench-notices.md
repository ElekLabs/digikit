# Plan: workbench notices and the status-bar message

Status: built. The two channels, the one-row banner with "+N", one cause one notice (the refused start, the core-only report on the emulator and on a device) and the clearing of confirmations are done. Open: section 3.
Code: `apps/desktop/ui/src` (paths below are relative to it).

## 1. Rules

1. **A banner is for attention only.** It shows a state that lasts (the emulator runs core only, card modules are stale) or an action that failed. It never shows progress or a confirmation.
2. **One row.** The banner area shows one row: the most severe notice, and of those the newest. A "+N" control on the row opens the rest. Opening the list pushes the page down; the size of the device view does not change.
3. **The status-bar message is for progress and confirmations only.** A confirmation ("Workspace saved.") clears after a few seconds. Progress ("Reloading modules…") stays until the next message replaces it.
4. **A failure never goes only to the status bar.** A failure is a notice, so it stays until the user acts or the cause is gone.
5. **Everything still goes to the Log.** A notice and a status-bar message are both recorded there.
6. **No toasts.** The status-bar message is the one transient channel.
7. **One cause, one notice.** One fault posts under one key from one owner. Done: `session/setup-notice.ts` owns the core-only notice for the emulator and for a hardware device (the runtime's report; the emulator adds its own setup failure to the same notice), and the boot monitor does not post. A refused start is the session's `workspace.failure` notice alone: the load no longer sets the emulator's error line or a status text for it. The provisioning failures feed the setup notice, not the status bar.

## 2. What posts today

Owners: `notices/notices.ts` (`Notices`: order, "+N", dismiss) and `shell/status-message.ts` (`StatusMessage`: `progress`, `confirm`, `clear`, with the clock passed in; it has no verb for a failure).

Notices (banner), by class:

| Class | Poster | Notice |
| --- | --- | --- |
| Failed action | `WorkbenchShell.tsx` `reportError` | Any error from a command or job. |
| Failed action | `WorkbenchShell.tsx` | `Diagnostics failed.`, `Repository open failed.` |
| Failed action | `session/view.ts` `fail` (`workspace.failure`) | A start or a save failed (a refused or timed-out start is this one notice); has actions. |
| Failed action | `emulator/firmware.ts` (`module-reload`) | A module reload failed. |
| Failed action | `WorkbenchShell.tsx` `refuse` (`refusal`) | Why a command did not run (router, guard, queue). |
| Persistent state | `WorkbenchShell.tsx` `editionFailure` | The edition could not be read. |
| Persistent state | `WorkbenchShell.tsx` `setFirmwareError` (key `firmware`) | The emulator's own error line (a runtime error event or the running image's status error). |
| Persistent state | `WorkbenchShell.tsx` (key `outside-app`) | The page runs outside the desktop app. |
| Persistent state | `session/setup-notice.ts` (`core-only`) | Core-only: the setup failure or the runtime's report, on the emulator and on a device. |
| Persistent state | `session/stale-modules-notice.ts` | Card modules built for an older runtime; has an action. |
| Warning | `session/view.ts` `warn` (`workspace.warning`) | A step that did not happen as asked (no device answered on the port). |
| Information | `session/view.ts` `offerRecovery` (`recovery`) | Unsaved work found; has actions. |
| Information | `session/view.ts` `coldNotice` (`cold`) | Why a start was cold, or what the open dropped. |
| Dialog-owned | `session/session.ts` `chooseFirmware` | A failed picker is the dialog's own error line and a Log record, not a notice (the dialog is modal). |

Status-bar message (`StatusMessage` into `shell/StatusBar.tsx`; the `announce` callback of the session is `confirm`):

| Class | Poster | Message |
| --- | --- | --- |
| Progress | `emulator/firmware.ts` | `Reloading modules...` |
| Confirmation | `emulator/firmware.ts` | The reload report line; `Module rebuild cancelled.` |
| Confirmation | `emulator/firmware/load.ts` | `Load of NAME cancelled.`; the `Loaded at TIME` line after a boot. |
| Confirmation | `session/writer.ts`, `session/effects.ts` notes | `Workspace saved.`, `Checkpoint saved.` and the planner's notes. |
| Confirmation | `WorkbenchShell.tsx` | `Diagnostics saved to PATH.` |
| Confirmation | `emulator/firmware/provision.ts` | `Default modules ready.` |

Every message and every notice is also a line in the Log.

Done: (a) the failure rows are notices; (b) the status message has a class and confirmations clear; (c) the one-row banner with "+N"; (d) unit tests of the order and of the clearing.

## 3. Follow-up outside this plan

`workspace:layercheck` in a fresh lane falls back to stale `out/cache` objects when `runtime/apps/digikit-menu/build` is missing. Make it fail loudly or build the objects.

Card preparation (`prepareCard`) reports to the Log only; it has no status message or notice yet.
