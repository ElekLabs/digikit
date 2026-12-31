// What a recording needs of the selected target, a device or the emulator.
import type { Clock } from '@digi/dk-session';
import type { ProvisionPort } from '@digi/workbench-core/audition/provision.ts';
import type { CaptureHost, CaptureSource } from '@digi/workbench-core/audition/capture.ts';
import type { TestProjectJournal } from '@digi/workbench-core/audition/test-project.ts';
import type { FsHost } from '@digi/workbench-core/host/host.ts';
import type { CheckTakes, TargetRunPublisher } from '@digi/workbench-core/host/target-fixture.ts';
import type { TargetBinding } from '@digi/workbench-core/transfer/target.ts';
import type { MonitorState } from '../../remote/audio';

export interface RecordingTarget {
  binding: TargetBinding;
  source: Extract<CaptureSource, { kind: 'emulator' }> | { kind: 'usb'; selected(): MonitorState };
  capture: CaptureHost;
  playbackClock?(signal: AbortSignal): Clock;
  saveWav: FsHost['saveLog'];
  listScenarios?(module: string): Promise<{ name: string; text: string }[]>;
  /** The native checks of a target test's `check` steps; absent where the host has no `dsp-quality`. */
  checkTakes?: CheckTakes;
  /** Saves the takes and report of a USB target test into a reserved `out/runs` folder; absent where the host has no `dsp-fixture`. */
  publishRun?: TargetRunPublisher;
  /** Transfer's view and install of this target, for the modules that a target test needs on it. */
  provision?: ProvisionPort;
  /** Opens a finished run's report folder (by its name) in the file manager. */
  openRunFolder?(run: string): Promise<void>;
  /** Where the target test records the project it will restore. */
  journal: TestProjectJournal;
  /** Keeps others' MIDI off the target until the returned call: it would sound in what is recorded. `failed`: the work did not finish. */
  quiet(): (failed?: boolean) => void;
}

/** What a take records from `target` now; undefined while a device has no USB audio input. */
export function captureSource({ source }: RecordingTarget): CaptureSource | undefined {
  if (source.kind === 'emulator') return source;
  const input = source.selected().input;
  return input && { kind: 'usb', input: input.id };
}

/** Whether two readings are of one target: the same selection and, on the emulator, the same run of it. */
export const sameTarget = (a: RecordingTarget, b: RecordingTarget) =>
  a.binding.target === b.binding.target &&
  (a.source.kind === 'emulator' ? a.source.session : undefined) ===
    (b.source.kind === 'emulator' ? b.source.session : undefined);
