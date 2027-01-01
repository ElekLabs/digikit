// The Transfer backend of one app (createTransferBackend): the protocol client and the Transfer logic of packages/workbench-core/src/modules (TypeScript), over the selected target (target.ts).
// What differs between the apps comes from the environment (env.ts): the library of built modules, patchkit.wasm and the transports.
// Nothing is built here and no process is started.
import { errorText } from '@digi/error-text';
import type { Note } from '../library/module-compiler.ts';
import { DkNeeds, type NeedsLike } from '../modules/dkneeds.ts';
import { deviceRuntime } from '../modules/device-runtime.ts';
import { createDeviceReader } from '../modules/device-listing.ts';
import { libraryMarks, type LibraryMark } from '../target-ops/store.ts';
import { setFitReader } from '../modules/fit.ts';
import { DkError, RUNTIME_SERVICE_NAMES, fileHashHex, fmtVersion, storePath } from '@digi/dk-session';
import type { DkInfoFull, DkSession } from '@digi/dk-session';
import { NoRuntimeError, isCancelled, isTimeout } from '../modules/backend.ts';
import {
  nameHash,
  serviceFileOf,
  portFileOf,
  type PortFile,
  type RuntimeIdentity,
  type ServiceFile,
  type ServiceRefusal,
} from '../modules/services.ts';
import type { Migration } from '../card/placement.ts';
import {
  PORT_EXT,
  SERVICE_EXT,
  combineView,
  deleteFiles,
  install,
  libraryModule,
  ensureNeededServices,
  liveModules,
  listModuleFiles,
  moduleFilePath,
  moduleFilesFolder,
  putModuleFile,
  putCardFile,
  readStoreFile,
  removeModuleFile,
  restartDevice,
  type DeviceListing,
  type InstallDeps,
  type LibraryListing,
  type LibraryModule,
  type LiveOp,
  type TransferEvent,
  type TransferView,
  uncompiledModule,
} from '../modules/dktransfer.ts';
import { RPC_SOFTWARE_VERSION, parseSoftwareVersion } from './connection-core.ts';
import type { createModuleInventory } from './module-inventory.ts';
import type { ConnectionApp } from './connection-state.ts';
import type { WasmSource } from '../wasm-source.ts';
import { compileTicked } from './compile-ticked.ts';
import type { LibraryFile, TransferEnv } from './env.ts';
import { createInstalledSinceBoot } from '../modules/installed-since-boot.ts';
import {
  addToBootSelection,
  notLoadedText,
  readBootSelection,
  type BootSelection,
  type BootSelectionResult,
} from './boot-selection.ts';
import { packageOffer, type PackageOffer } from '../firmware/package-offer.ts';
import { updateCardFiles, type BroughtPackage, type CardUpdateResult } from '../card/update.ts';
import { isOwnModule } from '../card/update-plan.ts';
import { isBuilt } from '../modules/library-module.ts';
import { createRestartDue, type RestartDue } from '../card/restart.ts';

/** Wait `ms`, ending at once (with the abort reason) when `signal` aborts. */
function sleepOrAbort(ms: number, signal?: AbortSignal): Promise<void> {
  return new Promise((resolve, reject) => {
    if (signal?.aborted) return reject(signal.reason);
    const done = () => {
      clearTimeout(timer);
      reject(signal!.reason);
    };
    const timer = setTimeout(() => {
      signal?.removeEventListener('abort', done);
      resolve();
    }, ms);
    signal?.addEventListener('abort', done, { once: true });
  });
}
import { targetLabel, type TargetApp } from './target.ts';

/** What an install did: the modules whose bytes were sent, the modules verified already on the card (same hash), and the modules refused by the service check. */
export interface InstallResult {
  uploaded: string[];
  onCard: string[];
  refused: ServiceRefusal[];
  /** The ticked modules that did not compile for the device (their log is in a `compile-failed` event); they were not installed. */
  failed: string[];
  /** The modules whose module path on the card holds another file; they were not installed. */
  conflicts: Migration['conflicts'];
}

export interface BackendDeps {
  env: TransferEnv;
  target: Pick<TargetApp, 'target' | 'checkRuntime' | 'session' | 'emulatorSession' | 'bindSession'>;
  inventory: ReturnType<typeof createModuleInventory>;
  connection: Pick<ConnectionApp, 'asked' | 'noteConnection'>;
  /** Runs before the modules of the device are read (the watch takes its number first). */
  beforeRead?: () => Promise<void>;
  /** Makes the needs reader from the app's wasm (default: patchkit.wasm in `DkNeeds`); a test gives a stub. */
  needs?: (wasm: WasmSource) => Promise<NeedsLike>;
  /**
   * Service seams (R12-7). The services and the port files come from the library: `env.library.scan` also lists `.dks` and `.dkport` files, which the
   * backend splits off by their extension. Install and the view are service-aware when the library has `.dks` files; a service goes on the card as
   * built, with the port file whose FW item equals the device's `fw_id`.
   */
  /** The runtime of the device as the service check sees it (default: `deviceRuntime`; a runtime that reports no ABI or firmware id is not checked, and has no port file). */
  runtimeIdentity?: (info: DkInfoFull) => RuntimeIdentity;
  /** The name hashes of the services the runtime provides itself (default: the generated `RUNTIME_SERVICE_NAMES`). */
  runtimeServices?: Set<number>;
}

export function createTransferBackend({
  env,
  target: targetApp,
  inventory,
  connection,
  needs: makeNeeds = async (wasm) => DkNeeds.create(await wasm.bytes('patchkit.wasm')),
  runtimeIdentity = deviceRuntime,
  beforeRead,
  runtimeServices = new Set(RUNTIME_SERVICE_NAMES.map(nameHash)),
}: BackendDeps) {
  const { target, checkRuntime, session: running, emulatorSession, bindSession } = targetApp;
  const { asked, noteConnection } = connection;
  let needsReader: Promise<NeedsLike> | undefined;
  /** What a .dkm takes of the device and whether it fits: patchkit.wasm's `pk_needs` and `pk_fit`, loaded once (a failed load is tried again at the next use). */
  function needs(): Promise<NeedsLike> {
    needsReader ??= makeNeeds(env.wasm)
      .then((r) => {
        setFitReader(r); // the fit rule of the rows comes from the same wasm
        return r;
      })
      .catch((e) => {
        needsReader = undefined;
        throw e;
      });
    return needsReader;
  }

  /** The built modules of the device's folder, read again each time (a rebuild in a terminal shows up at the next read). `files` is a scan the caller made and also gives to `installDeps` (one scan serves both). */
  async function loadLibrary(device: string, files?: LibraryFile[]): Promise<LibraryModule[]> {
    const reader = await needs();
    const { library } = env;
    const out: LibraryModule[] = [];
    files ??= await library.scan(device);
    for (const f of files) {
      if (f.path.endsWith(SERVICE_EXT) || f.path.endsWith(PORT_EXT)) continue;
      if (f.uncompiled) {
        out.push({ ...uncompiledModule({ ...f.uncompiled, size: f.size }), entry: f.path }); // read only when installed: `read` compiles it
        continue;
      }
      const m = await libraryModule(reader, await library.read(device, f.path), (b) => reader.of(b));
      if (m) out.push({ ...m, entry: f.path });
    }
    return out;
  }

  /**
   * The library with the ticked source modules compiled for the device (the cached build or a compile; a module that does not build is told in the Log and
   * listed in `failed`, the others go on). The one path of every install: Transfer's and the default modules'.
   */
  async function loadCompiled(
    device: string,
    ids: string[],
    onEvent: (e: TransferEvent) => void,
    note?: Note,
    signal?: AbortSignal,
  ): Promise<{ library: LibraryModule[]; failed: string[]; files: LibraryFile[] }> {
    const files = await env.library.scan(device);
    const listed = await loadLibrary(device, files);
    const reader = await needs();
    const { library, failed } = await compileTicked(
      listed,
      files,
      ids,
      (path, stop) => env.library.read(device, path, note, stop),
      reader,
      (b) => reader.of(b),
      onEvent,
      signal,
    );
    return { library, failed, files };
  }

  /** The `.dks` and `.dkport` files of the library for the device, from one scan (a file that is no service or port file is left out). */
  async function loadProviders(
    device: string,
    scan?: LibraryFile[],
  ): Promise<{ services: ServiceFile[]; ports: PortFile[] }> {
    const { library } = env;
    const reader = await needs();
    const services: ServiceFile[] = [];
    const ports: PortFile[] = [];
    const files = scan ?? (await library.scan(device));
    for (const f of files) {
      const isService = f.path.endsWith(SERVICE_EXT);
      if (!isService && !f.path.endsWith(PORT_EXT)) continue;
      const bytes = await library.read(device, f.path);
      const ext = isService ? SERVICE_EXT : PORT_EXT;
      const stem = (f.path.split('/').pop() ?? f.path).slice(0, -ext.length);
      if (isService) {
        const file = serviceFileOf(reader, stem, bytes, fileHashHex(bytes));
        if (file) services.push(file);
      } else {
        const file = portFileOf(reader, stem, bytes, fileHashHex(bytes));
        if (file) ports.push(file);
      }
    }
    return { services, ports };
  }

  /** The service-aware install and view inputs for the device, or none when the library has no service. */
  async function installDeps(device: string, scan?: LibraryFile[]): Promise<InstallDeps | undefined> {
    const { services, ports } = await loadProviders(device, scan);
    if (services.length === 0 && ports.length === 0) return undefined;
    const reader = await needs();
    return {
      services,
      ports,
      runtimeIdentity,
      runtimeServices,
      needsOf: (b) => reader.of(b),
    };
  }

  /** The OS version per target, asked once per page (also when it fails: the stock firmware answers SoftwareVersion, a device that does not leaves it out). */
  const osVersions = new Map<string, Promise<string | undefined>>();
  function osVersion(s: {
    rpc(type: number, payload?: Uint8Array, timeoutMs?: number): Promise<Uint8Array>;
  }): Promise<string | undefined> {
    const key = targetLabel(target());
    let known = osVersions.get(key);
    if (!known) {
      known = s.rpc(RPC_SOFTWARE_VERSION, undefined, 1500).then(parseSoftwareVersion, () => undefined);
      osVersions.set(key, known);
    }
    return known;
  }

  /** INFO, telling "no runtime" from "no reply". Only a timeout counts as no answer (E_BUSY or a protocol error prove the runtime answered,
   * so they are thrown). After a quick INFO times out, the stock SoftwareVersion (every firmware answers it, with or without the runtime)
   * says whether the device is there at all. When it is, a runtime may still be starting or busy: two more quick INFOs, 1 s apart, before
   * "no runtime". With no answer to SoftwareVersion either, the full INFO with its retries decides. */
  async function probeInfo(s: DkSession): Promise<DkInfoFull> {
    const quick = async (): Promise<DkInfoFull | undefined> => {
      try {
        return await s.info(true);
      } catch (e) {
        if (isTimeout(e)) return undefined;
        throw e;
      }
    };
    const first = await quick();
    if (first) return first;
    const os = await s.rpc(RPC_SOFTWARE_VERSION, undefined, 1500).then(parseSoftwareVersion, (e: unknown) => {
      if (isCancelled(e)) throw e;
      return undefined;
    });
    if (!os) return s.info();
    for (let i = 0; i < 2; i++) {
      await new Promise((r) => setTimeout(r, 1000));
      const again = await quick();
      if (again) return again;
    }
    throw new NoRuntimeError(
      `${targetLabel(target())} answers (OS ${os}) but runs no digikit runtime. Flash it on the Firmware page.`,
    );
  }

  /** The session, and its INFO: the answer is what the connection indicator shows. */
  async function opened() {
    const selected = target();
    await asked(async () => checkRuntime(selected));
    const s = await asked(running);
    const info = await asked(() => probeInfo(s));
    const os = await osVersion(s);
    const name = await env.deviceName(info.port);
    if (target() !== selected) throw new Error('The selected target changed.');
    noteConnection({
      type: 'answered',
      device: {
        id: info.port,
        name,
        ...(os ? { os } : {}),
        runtime: fmtVersion(info.runtime),
      },
    });
    return { s, info };
  }

  const installed = createInstalledSinceBoot();
  const deviceReader = createDeviceReader(installed.paths);
  /** An operation that writes the card: header reads pause for it, and a read in progress lists the device again after it. */
  const writing =
    <A extends unknown[], R>(operation: (...args: A) => Promise<R>) =>
    (...args: A): Promise<R> =>
      deviceReader.write(() => operation(...args));

  const transferBackend = {
    /** The needs reader (patchkit.wasm), loaded at the first use. */
    headers: needs,
    /** What the selected device holds (INFO, LIST, MODULES, CAPACITY, READ): nothing of the library or patchkit.wasm is needed. `show` gets the
     * listing as it grows. A read in progress is shared. Nothing when the read was dropped with its connection. */
    async readDevice(show?: (listing: DeviceListing) => void): Promise<DeviceListing | undefined> {
      const selected = target();
      const current = () => target() === selected;
      const { s, info } = await opened();
      if (!current()) throw new Error('The selected target changed.');
      const readLoaded = inventory.reader();
      const listing = await asked(() =>
        deviceReader.read(s, { target: selected, current, info, readLoaded, show }),
      ).catch((e) => {
        // a target switch also drops the read: say what happened
        throw current() ? e : new Error('The selected target changed.');
      });
      if (listing && !current()) throw new Error('The selected target changed.');
      return listing;
    },
    /**
     * Read the loaded modules alone, for the pages built from them while Transfer is closed, through the owner of the device reads: a
     * read in progress publishes them itself. A failure leaves the list empty.
     */
    async refreshInventory(): Promise<void> {
      if (deviceReader.reading(target())) return;
      const binding = bindSession();
      await inventory.refresh(async () => {
        await beforeRead?.();
        const session = await binding.session();
        const info = await session.info(true);
        binding.check();
        return { session, info };
      });
    },
    /** The device is not as it was read (its module set changed, or it booted again): a read in progress lists it again. */
    deviceChanged(booted = false): void {
      if (booted) installed.clear();
      deviceReader.changed();
    },
    /** End the header reads of a device read that only the page follows, so that a queued action does not wait for them. */
    stopRead(): void {
      deviceReader.stop();
    },
    /** The device is gone: a read in progress is not resumed. */
    dropRead(): void {
      installed.clear();
      deviceReader.drop();
    },
    /** The library alone, for a device id: nothing is read from a device. */
    async listLibrary(device: string): Promise<LibraryListing> {
      const files = await env.library.scan(device);
      const modules = await loadLibrary(device, files);
      return { device, modules, deps: await installDeps(device, files) };
    },
    /** The library marks of the card's files (the Files page), for the device's library. `show` gets them again as headers are read. */
    async cardMarks(device: string, show: (marks: Map<string, LibraryMark>) => void): Promise<void> {
      const library = await transferBackend.listLibrary(device);
      const reader = await needs();
      const give = (l: DeviceListing) => show(libraryMarks(reader, l.card, l.headers, library));
      const listing = await transferBackend.readDevice(give);
      if (listing) give(listing);
    },
    /** The merged list of the connected device and its library; it fails when either side does. */
    async list(): Promise<TransferView> {
      const selected = target();
      const listing = await (deviceReader.join(selected) ?? transferBackend.readDevice());
      if (target() !== selected) throw new Error('The selected target changed.');
      // a caller of the merged list asked for it: without a device there is none to give
      if (!listing) throw new Error('The device read was dropped: the device is gone.');
      // nor may it act on partial facts (the page's read keeps the rows with the error)
      if (listing.error) throw listing.error;
      const library = await transferBackend.listLibrary(listing.info.port);
      return combineView(listing, library, await needs());
    },
    /** Upload and VERIFY the modules (the same file hash is not sent again), with the services they need when the library has them. The device's selection is not touched. */
    async install(
      modules: string[],
      onEvent: (e: TransferEvent) => void,
      note?: Note,
      signal?: AbortSignal,
    ): Promise<InstallResult> {
      const selected = target();
      const { info } = await opened();
      // compiled and prepared before the card is held: a compiler that is still building holds no device read back
      const building = new Set<string>();
      const watched = (e: TransferEvent) => {
        if (e.event === 'build') building.add(String(e.id));
        onEvent(e);
      };
      const { library, failed, files } = await loadCompiled(info.port, modules, watched, note, signal);
      const ids = modules.filter((id) => !failed.includes(id));
      const deps = ids.length ? await installDeps(info.port, files) : undefined;
      const reader = await needs();
      signal?.throwIfAborted();
      if ([...building].some((id) => !failed.includes(id))) onEvent({ event: 'compiled' });
      return deviceReader.write(async () => {
        signal?.throwIfAborted();
        if (ids.length === 0) return { uploaded: [], onCard: [], refused: [], failed, conflicts: [] };
        if (target() !== selected) throw new Error('The selected target changed.');
        const now = await opened();
        if (now.info.port !== info.port) throw new Error('The connected device changed.');
        const out = await asked(() => install(now.s, reader, ids, library, onEvent, deps));
        const { uploaded, onCard, refused = [], conflicts = [] } = out;
        // the card holds the build of each of these (sent now, or the same file there already)
        const done = new Set([...uploaded, ...onCard]);
        for (const m of library) if (done.has(m.id) && m.path) installed.add(m.path);
        return { uploaded, onCard, refused, failed, conflicts };
      });
    },
    /**
     * The card files to the wanted state (`updateCardFiles`): to the package `brought`, before it is written, else to the package on the card.
     * The modules are compiled where the card needs them. `where` picks the selected target or the emulator. With nothing brought the runtime may
     * still be booting, so a run that the device fails is tried again for about a minute; without services in the library nothing happens then.
     */
    async updateCardFiles(
      brought: BroughtPackage | undefined,
      onEvent: (e: TransferEvent) => void,
      where: 'device' | 'emulator' = 'device',
      note?: Note,
      signal?: AbortSignal,
      /**
       * `replacing` and `restart` of `updateCardFiles`. One `restart` serves all tries: a file that an earlier one wrote still asks for its
       * restart.
       */
      {
        replacing,
        restart = createRestartDue(),
      }: { replacing?: (paths: string[]) => Promise<void>; restart?: RestartDue } = {},
    ): Promise<CardUpdateResult> {
      // the emulator's card is not the one read while another target is selected
      const elsewhere = () => where === 'emulator' && target().kind !== 'emulator';
      const attempt = async (hold: <T>(run: () => Promise<T>) => Promise<T>): Promise<CardUpdateResult> => {
        const s = where === 'emulator' ? await emulatorSession() : await asked(running);
        const { port } = await asked(() => s.info());
        const providers = await installDeps(port);
        if (!providers && brought) throw new Error('the library has no services for this device');
        if (!providers) return { written: [], updated: [], notUpdated: [], restartDue: restart.due() };
        const reader = await needs();
        let modules: LibraryModule[] = [];
        const load = async (wanted: (deps: InstallDeps) => string[]) => {
          const { library, failed } = await loadCompiled(port, wanted(providers), onEvent, note, signal);
          modules = library;
          return { library, failed, deps: providers };
        };
        const step = () =>
          updateCardFiles({
            session: s,
            reader,
            load,
            brought,
            replacing,
            restart,
            check: () => signal?.throwIfAborted(),
            emit: onEvent,
          });
        if (elsewhere()) return step();
        return hold(async () => {
          const done = await step();
          // as after an Install: the card holds the build of these, so what the last boot said of their files is about the files before
          const left = new Set(done.notUpdated.map((n) => n.name));
          for (const m of modules)
            if (isBuilt(m) && m.path && !left.has(m.id) && (isOwnModule(m.id) || done.updated.includes(m.id)))
              installed.add(m.path);
          return done;
        });
      };
      if (brought) return attempt(deviceReader.write);
      let last: unknown;
      /** The device that is read was held: it is listed again once, at the end. */
      const read = { held: false };
      const hold = <T>(run: () => Promise<T>): Promise<T> => {
        read.held = true;
        return deviceReader.hold(run);
      };
      try {
        for (let i = 0; i < 30; i++) {
          signal?.throwIfAborted();
          try {
            return await attempt(hold);
          } catch (e) {
            // only the device may answer otherwise on the next try; a cancel, or a library that cannot be read, is thrown
            if (isCancelled(e) || !(e instanceof DkError)) throw e;
            last = e;
            signal?.throwIfAborted();
            await sleepOrAbort(2000, signal);
          }
        }
        throw last;
      } finally {
        if (read.held) deviceReader.changed();
      }
    },
    /** The reader of module, service and port headers, for a caller that writes card files. */
    headerReader: needs,
    /** What the page offers for the system package (`packageOffer`). */
    async packageOffer(pkg: BroughtPackage): Promise<PackageOffer> {
      const { s } = await opened();
      return asked(() => packageOffer(s, pkg));
    },
    /** The line that names what the last boot did not load (`notLoadedText`). Never fails: no report is no line. */
    async notLoaded(where: 'device' | 'emulator' = 'device'): Promise<string | undefined> {
      try {
        const s = where === 'emulator' ? await emulatorSession() : await running();
        return notLoadedText(await s.loadStates());
      } catch {
        return undefined;
      }
    },
    /** What the target says of its boot selection, for a compare after a flash. Never fails: no runtime to ask is unknown. */
    async bootSelection(where: 'device' | 'emulator' = 'device'): Promise<BootSelection> {
      try {
        const s = where === 'emulator' ? await emulatorSession() : await running();
        await s.probe((q) => s.info(q), true);
        return await readBootSelection(s);
      } catch (e) {
        return { kind: 'unknown', why: errorText(e) };
      }
    },
    /** DELETE the files from the card (one request each, confirmed with LIST). The device's selection is not touched. */
    remove: writing(async (paths: string[], onEvent: (e: TransferEvent) => void): Promise<void> => {
      const selected = target();
      await asked(async () => checkRuntime(selected));
      const s = await asked(running);
      const reader = await needs();
      await asked(() => deleteFiles(s, reader, paths, onEvent));
    }),
    /** The files of a module under `data/<module id>/` on the card: name and size. */
    async listModuleFiles(moduleId: string): Promise<{ name: string; size: number }[]> {
      const { s } = await opened();
      const folder = moduleFilesFolder(moduleId);
      const entries = await asked(() => listModuleFiles(s, moduleId));
      return entries.map((e) => ({ name: e.path.slice(folder.length), size: e.size }));
    },
    /** Upload one file of a module and VERIFY it on the card. */
    putModuleFile: writing(
      async (
        moduleId: string,
        name: string,
        bytes: Uint8Array,
        progress: (sent: number, total: number) => void,
      ): Promise<void> => {
        const s = await asked(running);
        await asked(() => putModuleFile(s, moduleId, name, bytes, progress));
      },
    ),
    /** The bytes of one file of a module on the card (READ). */
    async readModuleFile(moduleId: string, name: string): Promise<Uint8Array> {
      const s = await asked(running);
      const path = moduleFilePath(moduleId, name);
      return asked(() => readStoreFile(s, path));
    },
    /** DELETE one file of a module from the card. */
    removeModuleFile: writing(async (moduleId: string, name: string): Promise<void> => {
      const s = await asked(running);
      await asked(() => removeModuleFile(s, moduleId, name));
    }),
    /** LOAD, UNLOAD or RELOAD the module (or service) files at `paths` without a boot: `liveModules`, the function `wb transfer load|unload|reload` calls. A refusal or a failure is in the result, not thrown. */
    live: writing(async (op: LiveOp, paths: string[], onEvent: (e: TransferEvent) => void = () => {}) => {
      const selected = target();
      await asked(async () => checkRuntime(selected));
      const s = await asked(running);
      if (op !== 'unload') installed.forget(paths);
      return asked(async () => {
        // a Load first puts the services the module needs on the card when it lacks them (the library's); the runtime then refuses for its own reasons
        if (op === 'load') {
          const deps = await installDeps((await s.info()).port);
          if (deps) await ensureNeededServices(s, await needs(), paths, deps, onEvent);
        }
        return liveModules(s, op, paths, onEvent);
      });
    }),
    /** RESTART the emulated device, wait for the boot and report what loaded. */
    restart: writing(async (onEvent: (e: TransferEvent) => void): Promise<void> => {
      const s = await asked(running);
      installed.clear();
      await asked(() => restartDevice(s, onEvent));
    }),
    /** Add the card paths to the device's boot selection (the old entries stay), restart, wait for the boot and report what loaded (`addToBootSelection`). */
    addToBootSelection: writing(
      async (paths: string[], onEvent: (e: TransferEvent) => void): Promise<BootSelectionResult> => {
        const s = await asked(running);
        installed.clear();
        return asked(() => addToBootSelection(s, paths, { emit: onEvent }));
      },
    ),
    /** Put .dkm files from outside the library on the card (the same file hash is not sent again); returns what was done, one line each. */
    add: writing(async (files: { name: string; data: Uint8Array }[]): Promise<string[]> => {
      const s = await asked(running);
      const reader = await needs();
      return asked(async () => {
        const onCard = new Map((await s.list()).map((e) => [e.path, e.hash]));
        const lines: string[] = [];
        for (const f of files) {
          const path = storePath(f.name);
          if (onCard.get(path) === fileHashHex(f.data)) {
            lines.push(`${path}: already on the card`);
            continue;
          }
          await putCardFile(s, reader, path, f.data);
          installed.add(path);
          lines.push(`Added ${path}`);
        }
        return lines;
      });
    }),
  };

  return { transferBackend, loadLibrary, loadCompiled, installDeps };
}
export type TransferBackendApp = ReturnType<typeof createTransferBackend>;
