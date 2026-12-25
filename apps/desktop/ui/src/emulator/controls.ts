// What the run controls and the app's start do with the open workspace: the Runtime, DSP and Restore ticks (the workspace's document holds them while
// its card runs, the next workspace's defaults otherwise), Reset and Reload with runtime (a reload of the running card), a firmware chosen or on the
// command line (a new workspace), the file watcher's change (a reload of the workspace that follows it) and the app's start (`startupPlan`).
// It reads the workspace's emulator target and submits the session's commands; firmware knows nothing of the workspace.
import { hasFirmwareRuntime } from '@digi/workbench-core/firmware/firmware-image.ts';
import type { EmuLaunch } from '@digi/workbench-core/host/host.ts';
import type { WorkspaceSession } from '../session/session';
import { dspPending, startupDsp } from '../dsp/dsp-core';
import type { EmulatorFirmware } from './firmware';

/** What the controls need of the workspace: the session's emulator facts and the commands the ticks and the start submit. */
export type ControlsWorkspace = Pick<
  WorkspaceSession,
  | 'card'
  | 'choices'
  | 'restoreCheckpoint'
  | 'setRuntime'
  | 'setDsp'
  | 'setRestoreCheckpoint'
  | 'reload'
  | 'startup'
  | 'newFromFirmware'
  | 'sourceChanged'
>;

export function createEmulatorControls(options: {
  firmware: Pick<
    EmulatorFirmware,
    | 'defaultRuntime'
    | 'defaultDsp'
    | 'defaultRestore'
    | 'chooseDefaultRuntime'
    | 'chooseDefaultDsp'
    | 'chooseDefaultRestore'
    | 'loadOnStart'
    | 'useDsp'
    | 'info'
    | 'startupPrepatched'
    | 'refreshInfo'
    | 'runtimeHere'
    | 'dspHere'
    | 'pollSource'
    | 'pickFirmware'
    | 'restart'
  >;
  /** The open workspace; a host with no workspaces has none (the ticks are then the defaults of nothing). */
  workspace: ControlsWorkspace | undefined;
  signal: AbortSignal;
  busy(group: 'emulator'): boolean;
  /** A failure of a choice, for the user. */
  report(error: unknown): void;
}) {
  const { firmware, workspace, signal } = options;
  const fail = options.report;
  /** The workspace's card runs: its document holds the choices. */
  const cardRuns = () => !!workspace?.choices();

  const bootRuntime = () => workspace?.choices()?.runtime ?? firmware.defaultRuntime();
  const bootDsp = () => workspace?.choices()?.dsp ?? firmware.defaultDsp();
  /** The open workspace's choice, or the default of the next one. */
  const resumeOn = () => workspace?.restoreCheckpoint() ?? firmware.defaultRestore();
  /** Reload always uses the startup file, not the firmware installed by a guest flash. */
  const runtimePending = () => {
    const info = firmware.info();
    return (
      !!info &&
      firmware.runtimeHere() &&
      !cardRuns() &&
      firmware.startupPrepatched() === false &&
      bootRuntime() !== hasFirmwareRuntime(info)
    );
  };
  /** The tick differs from the running image: it applies at the next Reload or Open. */
  const dspIsPending = () => firmware.dspHere() && dspPending(bootDsp(), firmware.info()?.dsp);

  const chooseRuntime = (on: boolean) => {
    if (signal.aborted) return;
    if (workspace && cardRuns()) void workspace.setRuntime(on).catch(fail);
    else firmware.chooseDefaultRuntime(on);
  };
  const chooseDsp = (on: boolean) => {
    if (signal.aborted) return;
    if (workspace && cardRuns()) void workspace.setDsp(on).catch(fail);
    else firmware.chooseDefaultDsp(on);
  };
  const chooseResume = (on: boolean) => {
    if (signal.aborted) return;
    if (workspace?.restoreCheckpoint() !== undefined) void workspace.setRestoreCheckpoint(on).catch(fail);
    else firmware.chooseDefaultRestore(on);
  };

  return {
    bootRuntime,
    bootDsp,
    resumeOn,
    runtimePending,
    dspIsPending,
    chooseRuntime,
    chooseDsp,
    chooseResume,
    /** The emulator's own reset: with the workspace's card running it is a reload of that card, otherwise the controller's own reset. */
    async reset() {
      if (signal.aborted || options.busy('emulator')) return;
      if (workspace && cardRuns()) await workspace.reload('Reset at');
      else await firmware.restart();
    },
    /** Apply the runtime choice from the action offered on other pages: a workspace restarts on its new runtime, the emulator no card runs reloads. */
    reloadWithRuntime() {
      chooseRuntime(true);
      if (!cardRuns()) void workspace?.reload('Reloaded with the runtime at');
    },
    /** The native picker; the picked file is a new unsaved workspace. */
    async openFirmware() {
      const path = await firmware.pickFirmware();
      if (path) await workspace?.newFromFirmware({ path });
    },
    /** The watcher reads the source file; a change goes to the workspace, which decides whether to reload (it follows the file, the watcher is on). */
    async pollSource() {
      if (await firmware.pollSource()) await workspace?.sourceChanged();
    },
    async applyLaunch(launch: EmuLaunch) {
      if (launch.loaded) await firmware.pollSource();
      // The launcher's `--no-dsp` / `--dsp-on` wins over the saved choice for this session, also for the first load below; only a click on the tick
      // saves a choice. The controller reports the flag before any firmware is loaded.
      await firmware.refreshInfo(launch.loaded);
      if (signal.aborted) return;
      const dsp = startupDsp(bootDsp(), firmware.info()?.dsp);
      if (dsp !== bootDsp()) firmware.useDsp(dsp);
      // What starts is `startupPlan`: a command-line file is a new unsaved workspace, else the last workspace reopens ("Start emulator when the app opens" boots it). An emulator
      // the launcher loaded is no boot: the last workspace opens, takes the emulator and boots nothing.
      await workspace?.startup(launch, firmware.loadOnStart());
      // an emulator the launcher loaded runs no workspace's card: it reloads on a DSP choice that differs from its own
      if (launch.loaded && dspIsPending()) await workspace?.reload(`Started with DSP ${dsp ? 'on' : 'off'} at`);
    },
  };
}

export type EmulatorControls = ReturnType<typeof createEmulatorControls>;
