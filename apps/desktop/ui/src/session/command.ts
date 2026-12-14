// Every user intent and app event of the workspace session, as plain data. `session.submit(command)` takes one; the planner decides what it
// does (`planner.ts`). Nothing else changes the document, the card or the session's state.
import type { EmuLaunch } from '@digi/workbench-core/host/host.ts';
import type { DspReportSource } from '@digi/workbench-core/host/workspace.ts';
import type { Target } from '@digi/workbench-core/transfer/target.ts';

/** What a replacement card is made from: a card image file, or a folder of WAV files. */
export type CardSource = 'image' | 'folder';

/** What the New Workspace dialog hands back: the kind, the name, and where the workspace lives (a folder of its own, or the unsaved slot). */
export type Draft = { name: string; saveTo: 'folder' | 'slot' } & (
  { kind: 'emulator'; firmware: string } | { kind: 'hardware'; port: string }
);

export type Command =
  /** `launch.loaded`: the launcher loaded the emulator already. */
  | { kind: 'startup'; launch: Pick<EmuLaunch, 'loaded' | 'syx' | 'card' | 'runtime'>; loadOnStart: boolean }
  /** Open and Open Recent: `root` is the recent entry, or absent to pick a folder. */
  | { kind: 'open'; root?: string }
  | { kind: 'new' }
  /** A firmware from the command line or Choose File: a new unsaved workspace. */
  | { kind: 'newFromFirmware'; path: string; card?: string; runtime?: boolean; name?: string }
  | { kind: 'save' }
  | { kind: 'saveAs' }
  | { kind: 'close' }
  | { kind: 'quit' }
  | { kind: 'revert' }
  | { kind: 'restoreRecovery' }
  | { kind: 'discardRecovery' }
  | { kind: 'rename'; name: string }
  | { kind: 'setRestoreCheckpoint'; restore: boolean }
  | { kind: 'dspModule'; module: string }
  | { kind: 'dspReport'; module: string; source: DspReportSource }
  | { kind: 'selectTarget'; target: Target }
  | { kind: 'setUpEmulator' }
  | { kind: 'start' }
  /** Stop the emulator and let go of its card (the Target menu): a boot that runs is cancelled. */
  | { kind: 'stopEmulator' }
  | { kind: 'locateFirmware' }
  | { kind: 'useCurrentFirmware' }
  | { kind: 'changeFirmware' }
  /** Reload, and Cold Boot (`cold`); `why` words the status area's line (a reset says "Reset at"). */
  | { kind: 'reload'; cold: boolean; why?: string }
  | { kind: 'rebuildModules' }
  /** Rebuild the card's modules the runtime refused as built for another runtime or ABI, install them from the library and restart once. */
  | { kind: 'updateCardModules' }
  /** The firmware file changed (the file watcher): a workspace that follows it reloads. */
  | { kind: 'sourceChanged' }
  | { kind: 'setRuntime'; on: boolean }
  | { kind: 'setDsp'; on: boolean }
  /** Replace with Card Image and Load Sample Folder. */
  | { kind: 'replaceCard'; source: CardSource }
  | { kind: 'exportCard' }
  /** Show the firmware file, or the card image, in the system's file manager. */
  | { kind: 'revealFirmware' }
  | { kind: 'revealCard' }
  /** The autosave timers: an edit a few seconds ago, or the slow tick. */
  | { kind: 'autosave'; why: 'edit' | 'tick' }
  /** A cold boot of the card finished (the target raises it): the running state is written like the autosave writes, with no user action. */
  | { kind: 'checkpoint' }
  /** A device answered on the selected port: `device` is its model, `at` the time of the event (ISO), so the planner reads no clock. */
  | { kind: 'deviceConnected'; device: string; at: string };

export type CommandKind = Command['kind'];
