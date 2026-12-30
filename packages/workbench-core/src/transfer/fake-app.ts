// A TransferApp over fakes, for tests (the way `createFakeHost` serves the Host): an in-memory KeyValue, a SessionHub whose sessions are objects
// the test gives, and a TransferEnv of stubs that a test overrides in part. `createTransferApp` is the real one; only what it is given is fake.
import type { DkInfoFull, DkSession, DkTransport } from '@digi/dk-session';
import { createAssetStatus, READY_ASSETS } from '../assets/asset-status.ts';
import type { NeedsLike } from '../modules/dkneeds.ts';
import { FakeHeaders } from '../modules/fake-headers.ts';
import { memoryKeyValue, type KeyValue } from '../storage.ts';
import { createTransferApp, type TransferApp } from './app.ts';
import type { TransferEnv } from './env.ts';
import { jobEntry } from '../log/job-entry.ts';
import { LogStore } from '../log/log-store.ts';
import type { SessionHub, SessionHubOptions } from './session-core.ts';

/** A transport that never answers and ignores what is sent. */
export const silentTransport = (): DkTransport => ({ send: () => {}, recv: async () => null });

/** What an empty digikit device answers to INFO: a runtime with no capabilities, an empty card. */
const emptyInfo = (port: string): DkInfoFull => ({
  port,
  protocol: 1,
  runtime: 0x001f00,
  runtime_version: 0x001f00,
  free_bytes: 0,
  max_chunk: 128,
  safe_mode: false,
  upload_open: false,
  caps: 0,
  card_read_only: false,
  log_sink: false,
  fault_found: false,
  card_sectors: null,
  card_state: null,
  card_guard: null,
  image_id: null,
  svc_abi: null,
  fw_id: null,
});

/** The session of an empty device: it answers the reads of a view (INFO, LIST, MODULES, CAPACITY, LOADS) and the OS version with none with nothing on the card. */
export const emptyDeviceSession = (port = 'fake') =>
  ({
    info: async () => emptyInfo(port),
    list: async () => [],
    modules: async () => [],
    capacity: async () => [],
    loadStates: async () => [],
    /** The stock OS version is not told (the page leaves it out). */
    rpc: async () => {
      throw new Error('no reply');
    },
  }) as unknown as DkSession;

export interface FakeSessions extends SessionHub {
  /** The keys of the sessions made, in order. */
  made: string[];
  /** The keys dropped and cancelled, in order. */
  dropped: string[];
  cancelled: string[];
}

/** A hub whose session for a key is `make(key)` (made once per key until it is dropped). */
export function createFakeSessions(
  make: (key: string, transport: DkTransport, opts: SessionHubOptions) => unknown = () => emptyDeviceSession(),
): FakeSessions {
  const table = new Map<string, DkSession>();
  const hub: FakeSessions = {
    made: [],
    dropped: [],
    cancelled: [],
    get(key, transport, opts = {}) {
      let s = table.get(key);
      if (!s) {
        s = make(key, transport, opts) as DkSession;
        table.set(key, s);
        hub.made.push(key);
      }
      return s;
    },
    drop(key) {
      table.delete(key);
      hub.dropped.push(key);
    },
    cancel(key) {
      hub.cancelled.push(key);
    },
  };
  return hub;
}

export interface FakeTransferApp extends TransferApp {
  storage: ReturnType<typeof memoryKeyValue>;
  sessions: FakeSessions;
}

/** Decodes the files of `fakeDkm` (a header and no table of its own): a module of the Tools group. */
const plainHeaders = new FakeHeaders(true);

/** A needs reader for tests that do not read real .dkm files: no file has needs, and every request fits (an empty answer). */
const stubNeeds: NeedsLike = {
  read: () => ({ error: 'stub needs reader' }),
  of: () => null,
  fit: () => ({ each: [], set: null, line: '' }),
  keys: () => ({ repeat: null, shared: null, missing: null }),
  header: (bytes) => plainHeaders.header(bytes),
};

/** `env` replaces parts of the stub environment; `storage` and `sessions` replace the fakes (the app's own are returned). */
export function createFakeTransferApp(
  opts: {
    env?: Partial<TransferEnv>;
    storage?: KeyValue;
    sessions?: FakeSessions;
    /** The needs reader (default: a stub that finds no needs and no fit). */
    needs?: () => Promise<NeedsLike>;
  } = {},
): FakeTransferApp {
  const storage = (opts.storage ?? memoryKeyValue()) as ReturnType<typeof memoryKeyValue>;
  const sessions = opts.sessions ?? createFakeSessions();
  const log = new LogStore();
  const env: TransferEnv = {
    library: { scan: async () => [], read: async () => new Uint8Array() },
    wasm: { bytes: async () => new ArrayBuffer(0) },
    assets: createAssetStatus(async () => READY_ASSETS),
    deviceName: async (device) => device,
    targets: { emulator: true, ports: async () => [], open: async () => silentTransport() },
    logJob: (line) => log.write(jobEntry(line)),
    log,
    ...opts.env,
  };
  return {
    ...createTransferApp(env, { storage, sessions, needs: opts.needs ?? (async () => stubNeeds) }),
    storage,
    sessions,
  };
}
