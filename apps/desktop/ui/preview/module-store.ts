import { previewSampleIds, previewSettingsSchemas } from './module-schemas';
// The simulated card behind a preview target's DkSession. Its bytes survive a MIDI reopen and are shared by Transfer and Files.
import {
  DkError,
  E_CONTRACT,
  HEADER_BYTES,
  INFO_PROBE_TIMEOUT_MS,
  READ_MAX,
  type DkInfoFull,
  type DkModule,
  type DkSession,
  type ModuleState,
  fileHashHex,
  readRuntimeWord,
  runtimeAccepts,
} from '@digi/dk-session';
import { CAP, MAX_CHUNK, PROTO_VERSION } from '@digi/dk-session/gen_proto';
import { registry, type DeviceProfile } from '@digi/workbench-core/data/device-profiles.ts';
import { headerInfo, portPath, servicePath } from '@digi/workbench-core/modules/dktransfer.ts';
import type { HeaderReader } from '@digi/workbench-core/modules/header-reader.ts';
import { modulePath } from '@digi/workbench-core/modules/module-path.ts';
import { noteActivity } from '@digi/workbench-core/transfer/activity.ts';
import { heapPool, pool } from './heap-capacity';
import { previewModule } from './module-fixture';
import type { PreviewLibrary } from './module-library';
import { MODULE_FILES } from '@digi/workbench-core/transfer/module-files.generated.ts';
import { deviceRevision, sim, uploadGate } from './sim';
import { parseDkmHeader } from '@digi/workbench-core/target-ops/store.ts';
import { packedVersion, previewRuntimeVersion } from './runtime-version';

const KiB = 1024;
const runtime = packedVersion(previewRuntimeVersion);
const caps = [
  CAP.LOG,
  CAP.FOLDERS,
  CAP.FILEHASH,
  CAP.READ,
  CAP.VERIFY,
  CAP.MODULES,
  CAP.MODULE_UI,
  CAP.LOADS,
  CAP.POOLS,
  CAP.RESTART,
  CAP.FW_ID,
].reduce<number>((mask, bit) => mask | (1 << bit), 0);
const leaf = (path: string) => path.slice(path.lastIndexOf('/') + 1).slice(0, 27);
const timeout = () => new DkError({ error: 'No reply from the device.', kind: 'timeout' });

function wait(ms: number, signal: AbortSignal): Promise<void> {
  return new Promise((resolve, reject) => {
    const abort = () => {
      clearTimeout(timer);
      reject(new DkError({ error: 'Cancelled.', kind: 'cancelled' }));
    };
    const timer = setTimeout(() => {
      signal.removeEventListener('abort', abort);
      resolve();
    }, ms);
    if (signal.aborted) abort();
    else signal.addEventListener('abort', abort, { once: true });
  });
}

function bareModule(index: number, name: string): DkModule {
  const cf = { cf_base: 0, cf_size: 0, dsp_off: 0, dsp_len: 0 };
  return {
    index,
    name,
    version: 0,
    needs: 0,
    ...cf,
    sections: {},
    rows: 0,
    types: [],
    faults: 0,
    guard_off: false,
    effects: [],
  };
}

function bootModules(
  headers: HeaderReader,
  files: Map<string, Uint8Array>,
  selected: Map<string, Uint8Array | undefined>,
) {
  const states: ModuleState[] = [];
  const modules: DkModule[] = [];
  for (const [path, failing] of selected) {
    const bytes = files.get(path);
    if (!bytes) continue;
    const header = headerInfo(headers, bytes);
    const built = !runtimeAccepts(runtime, readRuntimeWord(bytes)?.version ?? 0);
    const active = !!header && !built && bytes !== failing;
    states.push({
      index: states.length,
      name: leaf(path),
      state: active ? 'ACTIVE' : built ? 'REFUSED' : 'FAILED',
      result: active ? 0 : built ? E_CONTRACT : -20,
      detail: [0, 0],
    });
    if (active) {
      const view = new DataView(bytes.buffer);
      modules.push({
        index: states.length - 1,
        name: header.name,
        version: view.getUint32(0x34),
        needs: readRuntimeWord(bytes)?.version ?? 0,
        cf_base: 0x47e8b000 + modules.length * 0x8000,
        cf_size: view.getUint32(0x64),
        dsp_off: 0,
        dsp_len: 0,
        sections: {},
        rows: 1,
        types: [1],
        faults: 0,
        guard_off: false,
        effects: [],
      });
    }
  }
  return { states, modules };
}

async function serviceAbi(library: PreviewLibrary, device: string) {
  for (const { path } of await library.library.scan(device)) {
    if (!path.endsWith('.dks')) continue;
    const bytes = new Uint8Array(await library.library.read(device, path));
    const abi = parseDkmHeader(bytes)?.svcAbi;
    if (abi) return abi;
  }
  return null;
}

/** A file of a tool module that only the preview card has: a header and an empty table, so that the runtime does not refuse it as older. */
const cardTool = (id: string, size = 4 * KiB) =>
  previewModule({ id, version: '0.0.0' }, { group: 'tool', keys: [], extraServices: [], uses: {} }, size);

/** Sets the runtime word of a module file to the minor version before the preview's runtime: the runtime refuses it (`?card=old`). */
function builtForOlderRuntime(bytes: Uint8Array): void {
  new DataView(bytes.buffer, bytes.byteOffset).setUint32(0x30, runtime - 0x100); // the header's runtime word
}

async function seedStore(library: PreviewLibrary, headers: HeaderReader, profile: DeviceProfile) {
  const device = profile.short;
  const files = new Map<string, Uint8Array>();
  const selected = new Map<string, Uint8Array | undefined>();
  if (sim.dev !== 'empty') {
    const [outdated, installed] = library.modules(device);
    const withFiles = library.modules(device).filter(({ id }) => Object.hasOwn(MODULE_FILES, id));
    for (const { id, pack } of [installed, outdated, ...withFiles].filter((m) => m !== undefined)) {
      const bytes = new Uint8Array(await library.library.read(device, pack.file));
      const header = headerInfo(headers, bytes);
      if (!header?.group) continue;
      const path = modulePath(id, header.group);
      const old = id === outdated?.id;
      if (old) {
        // The card has an older preview build of the same module that failed to load.
        const view = new DataView(bytes.buffer);
        view.setUint32(0x34, Math.max(0, view.getUint32(0x34) - 1));
      }
      if (sim.card === 'old') builtForOlderRuntime(bytes);
      files.set(path, bytes);
      selected.set(path, old ? bytes : undefined);
      if (sim.card === 'damaged' && id === installed?.id) cutShort(files, path);
    }
    // Seed the real providers alongside the two demo modules, so Transfer and Files see the same card.
    if (outdated || installed) {
      const providers = [servicePath('machines')];
      if (installed && sim.card !== 'incomplete') providers.push(servicePath('samples'));
      if (sim.card === 'orphan') {
        // a service file of the library that no module on the card needs
        const spare = (await library.library.scan(device)).find((f) => /\/(lfo|fx|project)\.dks$/.test(f.path));
        if (spare) providers.push(servicePath(spare.path.slice(spare.path.lastIndexOf('/') + 1, -'.dks'.length)));
      }
      const firmware = profile.firmware.at(-1);
      if (firmware) providers.push(portPath(`${device}-${firmware.version}`));
      for (const path of providers) {
        const filename = path.slice(path.lastIndexOf('/') + 1);
        files.set(path, new Uint8Array(await library.library.read(device, `${device}/${filename}`)));
      }
      if (sim.card === 'damaged') cutShort(files, servicePath('samples'));
    }
    const experiment = cardTool('old/experiment', 5 * KiB);
    if (sim.card === 'old') builtForOlderRuntime(experiment);
    files.set('modules/tool/old-experiment.dkm', experiment);
    if (outdated) files.set(`data/${outdated.id}/settings.bin`, Uint8Array.of(0, 1, 0, 8));
    files.set('samples/new/', new Uint8Array());
    // The sample modules are installed and selected, so they load at boot like the others.
    for (const id of previewSampleIds) {
      const path = modulePath(id, 'Tools');
      const bytes = cardTool(id);
      if (sim.card === 'old') builtForOlderRuntime(bytes);
      files.set(path, bytes);
      selected.set(path, undefined);
    }
  }
  const abi = await serviceAbi(library, device);
  // what `changes()` answers: the change number of the module set, and when the card booted
  return {
    files,
    selected,
    abi,
    boot: bootModules(headers, files, selected),
    changes: 0,
    bootedAt: Date.now(),
  };
}

/** Cuts the end of a card file off: its header still says what it is (`?card=damaged`). */
function cutShort(files: Map<string, Uint8Array>, path: string): void {
  const bytes = files.get(path);
  if (bytes) files.set(path, bytes.subarray(0, bytes.length - 64));
}

/** `headers` is the decoder of patchkit.wasm (the preview loads it once, in the background). */
export function createPreviewStores(library: PreviewLibrary, headersReady: Promise<HeaderReader>) {
  const stores = new Map<string, { revision: number; store: ReturnType<typeof seedStore> }>();
  const schemas = previewSettingsSchemas();
  let generation = 0;
  function publishBoot(key: string, modules: DkModule[]) {
    for (const module of modules) {
      if (schemas.has(module.name)) module.uiInstance = ++generation;
    }
  }

  function cardOf(key: string, profile: DeviceProfile) {
    const current = stores.get(key);
    if (current?.revision === deviceRevision) return current.store;
    const next = headersReady
      .then((headers) => seedStore(library, headers, profile))
      .then((card) => {
        if (stores.get(key)?.store === next) publishBoot(key, card.boot.modules);
        return card;
      });
    stores.set(key, { revision: deviceRevision, store: next });
    void next.catch(() => {
      if (stores.get(key)?.store === next) stores.delete(key);
    });
    return next;
  }

  /** The names of the modules loaded on the simulated card of a target (`emulator` or `midi:PORT`). */
  async function loadedModules(key: string, profile: DeviceProfile): Promise<string[]> {
    return (await cardOf(key, profile)).boot.modules.map((m) => m.name);
  }

  async function restart(key: string) {
    const entry = stores.get(key);
    if (!entry) return; // Its first access will boot the card.
    const card = await entry.store;
    if (stores.get(key) !== entry) return;
    for (const path of card.selected.keys()) {
      if (!card.files.has(path)) card.selected.delete(path);
    }
    card.boot = bootModules(await headersReady, card.files, card.selected);
    card.bootedAt = Date.now();
    publishBoot(key, card.boot.modules);
  }

  function storeSession(session: DkSession, profile: DeviceProfile, key: string, noRuntime: boolean) {
    let pending = new AbortController();
    const cancel = session.cancelPending.bind(session);
    const limit = 82 * 1024;
    const store = () => cardOf(key, profile);
    const getFile = async (path: string) => {
      const bytes = (await store()).files.get(path);
      if (!bytes || path.endsWith('/'))
        throw new DkError({
          error: `No such file: ${path}`,
          kind: 'device',
          status: 'E_NOT_FOUND',
        });
      return bytes;
    };
    const used = async () =>
      Math.ceil([...(await store()).files.values()].reduce((sum, file) => sum + file.length, 0) / KiB);
    const read = async (path: string, offset: number, length: number) => {
      const bytes = await getFile(path);
      return {
        size: bytes.length,
        bytes: bytes.slice(offset, offset + Math.min(length, READ_MAX)),
      };
    };

    /** A live change of the preview card: the runtime's answer is set by `sim.live`; a change that works moves the module in or out of the loaded list. */
    const live = async (op: 'load' | 'unload' | 'reload', path: string) => {
      await wait(150, pending.signal);
      if (sim.live === 'refuse') return { result: -12, unloaded: false };
      if (sim.live === 'fail') return { result: -8, unloaded: op === 'reload' };
      const card = await store();
      const headers = await headersReady;
      const name = headerInfo(headers, card.files.get(path) ?? new Uint8Array())?.name;
      if (name && op === 'unload') card.boot.modules = card.boot.modules.filter((m) => m.name !== name);
      if (name && op === 'load' && !card.boot.modules.some((m) => m.name === name))
        card.boot.modules.push(...bootModules(headers, card.files, new Map([[path, undefined]])).modules);
      card.changes++;
      return { result: 0, unloaded: false };
    };

    return {
      cancelPending() {
        pending.abort();
        pending = new AbortController();
        cancel();
      },
      async info(quick): Promise<DkInfoFull> {
        const signal = pending.signal;
        if (sim.dev === 'noreply') {
          await wait(quick ? INFO_PROBE_TIMEOUT_MS : 6000, signal);
          throw timeout();
        }
        if (noRuntime) throw timeout();
        if (sim.dev === 'error') throw new Error('The card is not mounted (preview: dev=error).');
        const steps = sim.dev === 'slow' ? 12 : 1;
        for (let i = 0; i < steps; i++) {
          await wait(steps === 1 ? 90 : 200, signal);
          noteActivity();
        }
        const { abi } = await store();
        return {
          protocol: PROTO_VERSION,
          runtime_version: runtime & 0xffff,
          runtime,
          caps: caps | (abi === null ? 0 : 1 << CAP.SVC_ABI),
          port: profile.short,
          free_bytes: (limit - (await used())) * KiB,
          max_chunk: MAX_CHUNK,
          safe_mode: false,
          upload_open: false,
          card_read_only: false,
          log_sink: false,
          fault_found: false,
          card_sectors: null,
          card_state: 1,
          card_guard: null,
          image_id: '0123456789abcdef',
          svc_abi: abi,
          fw_id: profile.firmware.at(-1)?.sha256.slice(0, 16) ?? null,
        };
      },
      async list(prefix = '') {
        return [...(await store()).files]
          .filter(([path]) => path.startsWith(prefix))
          .map(([path, bytes]) => ({
            path,
            size: bytes.length,
            hash: path.endsWith('/') ? '0'.repeat(64) : fileHashHex(bytes),
          }))
          .toSorted((a, b) => a.path.localeCompare(b.path));
      },
      read,
      async header(path) {
        if (sim.card === 'incomplete' && path === 'modules/tool/old-experiment.dkm')
          throw new DkError({ error: 'The card could not read this header.', kind: 'device' });
        return (await read(path, 0, HEADER_BYTES)).bytes;
      },
      reloadAndWait: (path) => live('reload', path),
      loadAndWait: (path) => live('load', path),
      unloadAndWait: (path) => live('unload', path),
      async verify(path) {
        await wait(100, pending.signal);
        return fileHashHex(await getFile(path));
      },
      async put(path, bytes, progress) {
        const signal = pending.signal;
        const { files } = await store();
        const step = Math.max(1, Math.round(sim.speed * 1024 * KiB * 0.1));
        let sent = 0;
        await uploadGate();
        do {
          await wait(100, signal);
          sent = Math.min(bytes.length, sent + step);
          noteActivity();
          progress?.(sent, bytes.length);
        } while (sent < bytes.length);
        files.set(path, bytes.slice());
      },
      async delete(path) {
        const signal = pending.signal;
        const { files } = await store();
        await wait(100, signal);
        files.delete(path);
      },
      async changes() {
        if (sim.dev === 'noreply') throw timeout();
        const card = await store();
        // 1500 audio blocks a second since the boot, as the runtime counts them
        return { modules: card.changes, blocks: Math.round((Date.now() - card.bootedAt) * 1.5) };
      },
      async modules() {
        const { modules } = (await store()).boot;
        return modules.concat(
          sim.effects.map(({ name, route }, row) => {
            const running = route === 'master' ? 1 : 2;
            const effects = [{ row, running, saved: running, allowed: 3, dflt: running }];
            return { ...bareModule(modules.length + row, name), effects };
          }),
        );
      },
      async loaded() {
        const { modules } = (await store()).boot;
        return {
          modules,
          services: null,
          total: modules.length,
          space: { arenaFree: 0, arenaLargest: 0, dspFree: 0, dspLargest: 0 },
        };
      },
      async loadStates() {
        return (await store()).boot.states;
      },
      async capacity() {
        const {
          boot: { modules },
          selected,
        } = await store();
        const cap = (id: string, limit: number, used = 0, kind = 2) => pool(id, limit, used, limit - used, kind);
        return [
          cap('core.store', limit, await used()),
          cap('core.modules', 8, modules.length, 0),
          cap('core.selection', 8, selected.size, 0),
          cap(
            'core.arena',
            registry.get(profile.short).limits.arena_bytes ?? 0,
            modules.reduce((total, module) => total + module.cf_size, 0),
          ),
          cap('core.stage', 256 * KiB),
          cap('core.dsp_area', 512 * KiB),
          cap('machines.types', 8, modules.length, 1),
          cap('machines.voice_rows', 8, modules.length),
          cap('machines.param_rows', 16),
          cap('machines.page_rows', 8),
          cap('fx.slots', 3, 0, 0),
          cap('core.dsp_cost', 92_796, 0, 1),
          heapPool(),
        ];
      },
      async select(paths) {
        const card = await store();
        card.selected = new Map(paths.map((path) => [path, card.selected.get(path)]));
      },
      async restart() {
        const signal = pending.signal;
        await store();
        await wait(1200, signal);
        await restart(key);
      },
      async waitForRestart() {
        return (await store()).boot.modules;
      },
    } satisfies Partial<DkSession>;
  }
  return { storeSession, restart, loadedModules };
}
