// The Transfer page's state (Modules mode and the mode), kept for the life of the app: closing the page and opening it again shows the last list at once
// (it is refreshed behind it), and an install's verify results stay until the next restart. One `TransferState` per app (createTransferApp).
import { OperationLog } from '../log/operation-log.ts';
import { combineView, type LibraryListing } from '../modules/build-view.ts';
import type { DeviceListing } from '../modules/device-listing.ts';
import type { HeaderReader } from '../modules/header-reader.ts';
import { batch, createSignal } from 'solid-js';
import { isDeviceId, runtimeDeviceIds } from '../data/device-profiles.ts';
import { CancelledError } from '../modules/backend.ts';
import type { JobsApp } from '../jobs/jobs.ts';
import { updateJob, type JobGroup } from '../jobs/jobs-core.ts';
import { remembered, type KeyValue } from '../storage.ts';
import type { TransferEnv } from './env.ts';
import { waitingText, type WaitingJob } from './waiting-core.ts';
import type { LinkState } from './link-core.ts';
import type { LiveResult } from './live-ops.ts';
import type { StoreUsage } from '../target-ops/store.ts';
import {
  parseMode,
  rowKey,
  type Mode,
  type Progress,
  type TransferRow,
  type TransferView,
  type Verified,
} from './transfer-core.ts';

export interface DeviceInfo {
  name: string;
  /** The runtime version; null when the device has no runtime (the stock firmware). */
  runtime: string | null;
  /** Samples mode: the device runs the digikit runtime (the actions that need it are offered). */
  hasRuntime?: boolean;
  free?: number;
  /** Modules mode: the storage line under the device line (storageLine); the free space is in it, not in the device line. */
  storage?: string;
  /** Samples mode only: the backend of the device's samples, and whether it makes folders. */
  samples?: string;
  canMkdir?: boolean;
  /** Samples mode: when the device uses a changed sample (`restart`: at its next start); `live` or absent: at once. */
  apply?: 'live' | 'restart';
}

/** The state of the Transfer page of one app. `jobs` is the app's (the busy action is a job of its store). */
export function createTransferState({
  env,
  storage,
  jobs,
  knownDevice,
}: {
  env: Pick<TransferEnv, 'extras' | 'libraryDevices' | 'log'>;
  storage: KeyValue;
  jobs: JobsApp;
  /** The id of the target's device when the connection knows it. */
  knownDevice: () => string | undefined;
}) {
  /** The two sides of the list and the header reader; `lastView` is made from them (`combineView`) each time one of them changes. The library listing
   * is kept across disconnects, including when Transfer is unmounted. */
  let deviceListing: DeviceListing | undefined;
  let libraryListing: LibraryListing | undefined;
  let headerReader: HeaderReader | undefined;
  const [lastView, setLastView] = createSignal<TransferView>();
  const compose = (): void => {
    batch(() => {
      // the library of another device says nothing about this one
      const library =
        libraryListing && (!deviceListing || libraryListing.device === deviceListing.info.port)
          ? libraryListing
          : undefined;
      setBrowsing(!deviceListing);
      setLastView(
        deviceListing || library
          ? combineView(deviceListing ?? null, library ?? null, headerReader ?? null)
          : undefined,
      );
    });
  };
  const setDeviceListing = (listing: DeviceListing): void => {
    deviceListing = listing;
    compose();
  };
  /** The listing the list shows, or none. */
  const shownListing = (): DeviceListing | undefined => deviceListing;
  /** The device is gone or did not answer: the library shows alone. */
  const dropDevice = (): void => {
    batch(() => {
      deviceListing = undefined;
      setDeviceInfo(undefined);
      compose();
    });
  };
  const setLibraryListing = (listing: LibraryListing): void => {
    libraryListing = listing;
    compose();
  };
  const setHeaderReader = (reader: HeaderReader): void => {
    if (headerReader === reader) return;
    headerReader = reader;
    compose();
  };
  /** The device whose library goes with the list: the connected one, else the one chosen to browse. */
  const libraryDevice = (): string => deviceListing?.info.port ?? knownDevice() ?? browseDevice();
  /** The store usage read in the Samples mode (the Modules mode has it in its view). */
  const [sampleUsage, setSampleUsage] = createSignal<StoreUsage | undefined>();
  const forgetDevice = () => {
    dropReplace();
    if (lastView() && !browsing()) setTicks(new Set<string>());
    dropDevice();
    setBrowsing(true);
    setVerified({});
    setLiveResults({});
    setSampleUsage(undefined);
    setDelTicks(new Set<string>());
  };
  /** The library modules ticked for install. */
  const [ticks, writeTicks] = createSignal<Set<string>>(new Set());
  /** The rows Replace ticked, while its "load at boot" holds: until the install ends, the target changes or none of them is ticked. */
  const [replaced, setReplaced] = createSignal<ReadonlySet<string>>(new Set());
  const replaceAtBoot = (): boolean => replaced().size > 0;
  const dropReplace = (): void => {
    setReplaced(new Set<string>());
  };
  const setTicks = (next: Set<string> | ((ticks: Set<string>) => Set<string>)): void => {
    batch(() => {
      const now = writeTicks(next);
      if (![...replaced()].some((k) => now.has(k))) dropReplace();
    });
  };
  /** Replace: tick exactly these library rows, show the test modules among them, and load at boot for this selection. Nothing is installed. */
  const tickForReplace = (rows: readonly TransferRow[]): void => {
    const keys = new Set(rows.map(rowKey));
    batch(() => {
      writeTicks(keys);
      setReplaced(keys);
      if (rows.some((r) => r.test)) setShowTests(true);
    });
  };
  /** The store paths ticked in the On device pane (for Delete). */
  const [delTicks, setDelTicks] = createSignal<Set<string>>(new Set());
  const [verified, setVerified] = createSignal<Verified>({});
  /** The last live change (Load, Unload, Reload) per store path, shown on the row until the next change or target. */
  const [liveResults, setLiveResults] = createSignal<Record<string, LiveResult>>({});
  const [progress, setProgress] = createSignal<Progress>();
  const [showTests, setShowTests] = createSignal(false);
  /** The event lines of the running Modules-mode job: the Log entry of its result takes them as detail (they are written to the Log as they happen). */
  const [log, setLog] = createSignal<string[]>([]);

  /** The mode of the page (Modules or Samples). */
  const [mode, setMode] = remembered(storage, 'digikit.transferMode', parseMode);
  /** The mode in use: Samples only where the app gives it (the desktop app). */
  const activeMode = (): Mode => (mode() === 'samples' && env.extras?.samples ? 'samples' : 'modules');
  /** What the On device column says about the device: its name (the profile's), the runtime, the free space of what the mode shows, and the
   * samples backend; `canMkdir` is known after the samples backend was opened. */
  const [deviceInfo, setDeviceInfo] = createSignal<DeviceInfo>();

  /** The link that carries the samples of the target (Samples mode, desktop app); undefined until the samples backend was opened for it. */
  const [sampleLink, setSampleLink] = createSignal<LinkState>();

  /** The device whose library the list shows while no device answers (the site). */
  const [browseDevice, setBrowseDevice] = remembered<string>(storage, 'digikit.transferBrowseDevice', (v) =>
    v !== null && isDeviceId(v) ? v : ((env.libraryDevices ?? runtimeDeviceIds)[0] ?? ''),
  );
  /** The list shows the library alone, with no device behind it. */
  const [browsing, setBrowsing] = createSignal(false);
  /** Module ids from the page URL to tick once the list is read. */
  const [pendingAdd, setPendingAdd] = createSignal<string[]>([]);

  /** The module whose source the side panel shows (SourcePanel.tsx), or none. */
  const [sourceId, setSourceId] = createSignal<string>();

  /** The smoothed speed of the running transfer in bytes per second (the bottom bar sets it; the rows of the file being sent show it). */
  const [liveRate, setLiveRate] = createSignal<number>();

  /** The page's one busy action ('' when none) and its error line. They live here, not in the page: leaving the page unmounts it while a job
   * goes on, and the page that comes back must see the job (the buttons stay off, no second job, no read) and show its error. */
  const [reading, setReading] = createSignal(false);
  const [readingAfterJob, setReadingAfterJob] = createSignal(false);
  const busy = (): string => jobs.jobs().list.find((j) => j.group === 'target')?.label ?? (reading() ? 'Reading' : '');
  const [error, setError] = createSignal('');
  /** The warnings and errors of the last write run (its Log entries, kept until the next run or a dismissal, whatever the drawer clears). */
  const banner = new OperationLog(env.log, 'transfer');
  /** The banner is cleared: the page's error line and the run it showed. */
  const clearBanner = (): void => {
    setError('');
    banner.dismiss();
  };
  let readAgain = false;
  let stop = new AbortController();

  /** The library side's own busy action ('' when none): a `library`-group job, never held by the target's job or a device read. */
  const libraryBusy = (): string => jobs.jobs().list.find((j) => j.group === 'library')?.label ?? '';
  /** The error of the last library action (shown in the Library pane); every job's lines go to the Log. */
  const [libraryError, setLibraryError] = createSignal<string>();
  /** Jobs asked for while their group is busy: they wait here (shown as lines) and start when the group is free. */
  const [waitingList, setWaitingList] = createSignal<WaitingJob[]>([]);
  const waiting = (): string[] => waitingList().map(waitingText);
  const queueJob = (job: WaitingJob): void => {
    setWaitingList((l) => [...l, job]);
  };
  /** The next job waiting for `group` (removed from the list), or undefined. */
  const takeWaiting = (group: JobGroup): WaitingJob | undefined => {
    const next = waitingList().find((j) => j.group === group);
    if (next) setWaitingList((l) => l.filter((j) => j !== next));
    return next;
  };

  /** The running transfer job in the shared store (a write; a read is not a job). */
  const targetJob = () => jobs.jobs().list.find((j) => j.group === 'target');

  /** Report the progress of the running transfer job to the shared store (no-op with none). A target job that writes a flash is not a
   * transfer: what the Transfer page still holds of an earlier run does not overwrite it. */
  const jobProgress = (fraction?: number, detail?: string): void => {
    const job = targetJob();
    if (job && !job.writesFlash) jobs.setJobs((s) => updateJob(s, job.id, { progress: fraction, detail }));
  };

  /** The user asked to stop the running job (its Cancel button): a job that loops over files checks this before the next one. */
  const askStop = (): void => {
    stop.abort(new CancelledError('Cancelled'));
  };
  const stopWasAsked = (): boolean => stop.signal.aborted;
  /** Aborts when the present run is asked to stop. */
  const stopSignal = (): AbortSignal => stop.signal;
  /** A write job starts: nobody has asked it to stop yet. */
  const beginStopWindow = (): void => {
    stop = new AbortController();
  };

  /** The page's read of the device starts: false when a job or a read runs (the read is asked for again at its end, see `endRead`). */
  function beginRead(): boolean {
    if (busy()) {
      readAgain = true;
      return false;
    }
    setReading(true);
    return true;
  }

  /** The write finished: the page's read lock holds while its inventory refreshes (the job leaves the store when its work settles; the lock
   * is taken inside it, so the page never sees a moment without a busy action). */
  function beginReadback(): void {
    batch(() => {
      setReading(true);
      setReadingAfterJob(true);
    });
  }

  /** End the read; true when another read was asked for during the job or the read. */
  function endRead(): boolean {
    setReadingAfterJob(false);
    setReading(false);
    const again = readAgain;
    readAgain = false;
    return again;
  }

  /** After "no reply" or "no runtime" the page does not read by itself (TransferPage.tsx): Try again, another target, a change of the emulator's
   * runtime or a reconnect lets it read again. */
  const [halted, setHalted] = createSignal(false);
  const [noRuntime, setNoRuntime] = createSignal(false);

  return {
    setDeviceListing,
    deviceListing: shownListing,
    dropDevice,
    setLibraryListing,
    setHeaderReader,
    libraryDevice,
    forgetDevice,
    lastView,
    sampleUsage,
    setSampleUsage,
    ticks,
    setTicks,
    replaceAtBoot,
    dropReplace,
    tickForReplace,
    delTicks,
    setDelTicks,
    verified,
    setVerified,
    liveResults,
    setLiveResults,
    progress,
    setProgress,
    showTests,
    setShowTests,
    log,
    setLog,
    mode,
    setMode,
    activeMode,
    deviceInfo,
    setDeviceInfo,
    sampleLink,
    setSampleLink,
    browseDevice,
    setBrowseDevice,
    browsing,
    setBrowsing,
    pendingAdd,
    setPendingAdd,
    sourceId,
    setSourceId,
    liveRate,
    setLiveRate,
    busy,
    libraryBusy,
    libraryError,
    setLibraryError,
    waiting,
    queueJob,
    takeWaiting,
    error,
    setError,
    banner,
    clearBanner,
    beginStopWindow,
    jobProgress,
    askStop,
    stopWasAsked,
    stopSignal,
    beginRead,
    beginReadback,
    readingAfterJob,
    endRead,
    halted,
    setHalted,
    noRuntime,
    setNoRuntime,
  };
}
export type TransferState = ReturnType<typeof createTransferState>;
