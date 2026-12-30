// The Transfer app: everything the Transfer pane (TransferPage.tsx and the files beside it), the target selector and the Firmware page keep for
// the life of the window, built once from the app's environment and passed down (app-context.ts). There is no module-level state: a test builds
// an app over fakes (`memoryKeyValue`, a SessionHub that makes fake sessions, a TransferEnv of stubs); the desktop (main.tsx) and the site
// (web-env.ts, `createWebTransferApp`) each build one at startup.
import { holdsTarget } from '../jobs/jobs-core.ts';
import { createJobs, type JobsApp } from '../jobs/jobs.ts';
import { createLibraryReader, type LibraryReader } from '../library/library-reader.ts';
import type { KeyValue } from '../storage.ts';
import { createConnection, type ConnectionApp } from './connection-state.ts';
import type { TransferEnv } from './env.ts';
import { createModuleInventory } from './module-inventory.ts';
import { browserLiveEnv, type LiveEnv } from '@digi/module-ui';
import { createDeviceChanges, type DeviceChanges } from '../modules/device-changes.ts';
import { applyPendingAdd } from './pending-add.ts';
import type { SessionHub } from './session-core.ts';
import { createTarget, type TargetApp } from './target.ts';
import { createTransferBackend, type BackendDeps, type TransferBackendApp } from './transfer-backend.ts';
import { createTransferState, type TransferState } from './transfer-state.ts';

export interface TransferApp {
  /** What the app gives the pane (the library, the targets, patchkit.wasm, the log). */
  env: TransferEnv;
  /** The app's small stored choices (the target, the mode, the folders). */
  storage: KeyValue;
  connection: ConnectionApp;
  inventory: ReturnType<typeof createModuleInventory>;
  jobs: JobsApp;
  target: TargetApp;
  /** Whether the selected target is still as it was read; module pages and Transfer read again when it is not. */
  changes: DeviceChanges;
  /** The Transfer page's state. */
  state: TransferState;
  /** The library read of the Transfer page. */
  libraryReader: LibraryReader;
  /** The Transfer logic over the selected target (`transferBackend`) and the built modules (`loadLibrary`). */
  backend: TransferBackendApp['transferBackend'];
  loadLibrary: TransferBackendApp['loadLibrary'];
  /** The library with the given modules compiled for the device (`transferBackend.install`'s own step). */
  loadCompiled: TransferBackendApp['loadCompiled'];
  /** The service-aware install inputs for a device, or none when the library has no service (`transferBackend.installDeps`). */
  installDeps: TransferBackendApp['installDeps'];
  /** The decoder of the header of a `.dkm`, `.dks` or port file (patchkit.wasm, loaded at the first use). */
  headers: TransferBackendApp['transferBackend']['headers'];
}

export function createTransferApp(
  env: TransferEnv,
  deps: {
    storage: KeyValue;
    sessions: SessionHub;
    needs?: BackendDeps['needs'];
    runtimeIdentity?: BackendDeps['runtimeIdentity'];
    runtimeServices?: BackendDeps['runtimeServices'];
    /** The time and the window of the device watch (default: the browser's). */
    live?: LiveEnv;
  },
): TransferApp {
  const { storage, sessions } = deps;
  const inventory = createModuleInventory();
  const jobs = createJobs(
    (line) => env.logJob(line),
    // after a flash, and after work that did not finish, the target may still wait for firmware blocks: it owes an answer before it is trusted
    ({ group, writesFlash, done }) => {
      if ((writesFlash || !done) && holdsTarget(group, target.target().kind === 'emulator'))
        connection.doubt(writesFlash ? 'update' : 'failed');
    },
  );
  const state = createTransferState({
    env,
    storage,
    jobs,
    knownDevice: () => {
      const c = connection.connection();
      return c.state === 'connected' ? c.device.id : undefined;
    },
  });
  let rereading = false;
  // set once the backend is made
  let dropRead: () => void = () => {};
  const connection = createConnection(
    env,
    () => {
      dropRead();
      inventory.clear();
      state.forgetDevice();
    },
    {
      // A lost request keeps the list and re-reads it: a failed read (the device is gone) empties it, a good one confirms it.
      // The re-read asks through the session, and its own failure is a lost request again: one re-read at a time, or it would repeat without end.
      lost: () => {
        if (rereading) return;
        rereading = true;
        void transferBackend.refreshInventory().finally(() => (rereading = false));
      },
      expired: () => inventory.empty(),
    },
  );
  const target = createTarget({ env, storage, sessions, connection });
  const { transferBackend, loadLibrary, loadCompiled, installDeps } = createTransferBackend({
    env,
    target,
    inventory,
    connection,
    needs: deps.needs,
    runtimeIdentity: deps.runtimeIdentity,
    runtimeServices: deps.runtimeServices,
    // set below: the watch needs the backend
    beforeRead: () => changes.mark(),
  });
  dropRead = transferBackend.dropRead;
  const browser = browserLiveEnv();
  const changes = createDeviceChanges({
    clock: deps.live?.clock ?? browser.clock,
    visibility: deps.live?.visibility ?? browser.visibility,
    target: () => target.target(),
    paused: () =>
      target.target().kind === 'none' ||
      target.switching() ||
      target.libraryOnly() ||
      connection.connection().state !== 'connected' ||
      jobs.busy('target') ||
      jobs.busy('emulator'),
    read: async () => {
      const binding = target.bindSession();
      const session = await binding.session();
      const sample = await session.changes();
      binding.check();
      return sample;
    },
    changed: (booted) => transferBackend.deviceChanged(booted),
  });
  /** The header decoder, given to the page's state: the one place that sets it. */
  const headers = async () => {
    const reader = await transferBackend.headers();
    state.setHeaderReader(reader);
    return reader;
  };
  const libraryReader = createLibraryReader({
    enabled: () => state.activeMode() === 'modules',
    scan: async (device) => {
      const listing = await transferBackend.listLibrary(device);
      await headers();
      return listing;
    },
    publish: (listing) => {
      state.setLibraryListing(listing);
      const view = state.lastView();
      if (view && state.activeMode() === 'modules') applyPendingAdd(app, view);
    },
  });
  const app: TransferApp = {
    env,
    storage,
    inventory,
    connection,
    jobs,
    target,
    changes,
    state,
    libraryReader,
    backend: transferBackend,
    loadLibrary,
    loadCompiled,
    installDeps,
    headers,
  };
  // the library could not be read while its files were being built; the device is not asked again
  env.assets.onReady('app', () => void libraryReader.invalidate());
  return app;
}
