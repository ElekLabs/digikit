// The one table of cards: what a card can hold, as a fake device that records every change of it, and the operations that read and write it.
import { DkError, DkSession, fileHashHex } from '@digi/dk-session';
import { CMD } from '@digi/dk-session/gen_proto';
import { BootedDevice } from './booted-device.ts';
import { updateCardFiles } from '@digi/workbench-core/card/update.ts';
import { setupAfterFlash } from '@digi/workbench-core/firmware/flash-setup.ts';
import {
  combineView,
  createDeviceReader,
  deleteFiles,
  ensureNeededServices,
  install,
} from '@digi/workbench-core/modules/dktransfer.ts';
import { outOfDate } from '@digi/workbench-core/modules/stale-modules.ts';
import { libraryMarks } from '@digi/workbench-core/target-ops/store.ts';
import { setFitReader } from '@digi/workbench-core/modules/fit.ts';
import { nameHash, serviceFileOf } from '@digi/workbench-core/modules/services.ts';
import type { InstallDeps, LibraryModule, TransferEvent } from '@digi/workbench-core/modules/transfer-types.ts';
import {
  FW,
  PORT_NEED,
  V1_0,
  everythingFits,
  depsOf,
  dkm,
  headers,
  installableModule,
  needing,
  needsOf,
  portFile,
  service,
  withTable,
} from './dkm.ts';

export const ONE = 'modules/machine/digikit-one.dkm';
export const TWO = 'modules/machine/digikit-two.dkm';
const OTHER = 'modules/machine/em-other.dkm';
const FX = 'services/fx.dks';
const PORT = 'ports/dt-1.dkport';
const OLD = 'services/old.dks';
const RUNTIME = 0x204;
const PACKAGE = new Uint8Array(3000).fill(5);

/** The commands that change the card or the selection, and the restart. */
const CHANGES: number[] = [CMD.END, CMD.DELETE, CMD.RENAME, CMD.SELECT, CMD.RESTART];
const E_BUSY = -12;
const E_READ = -58;
const E_FULL = -52;

const lib = async (id: string, salt = 0, runtime = 0) => {
  const bytes = needing(id, ['fx']);
  bytes[0x70] ^= salt;
  if (salt) headers.derive(needing(id, ['fx']), bytes, { runtime });
  return (await installableModule(headers, bytes, needsOf))!;
};
setFitReader(everythingFits);
const fx = service('fx', PORT_NEED);
/** A service that no module of the table needs. */
const old = service('old');
const port = portFile('dt-1');
const one = await lib('digikit/one');
const two = await lib('digikit/two');
/** Builds of a newer package: a runtime of 0.3 refuses on 0.2. */
const newer = [await lib('digikit/one', 1, 0x300), await lib('digikit/two', 1, 0x300)];
const newerFxBytes = fx.bytes.slice();
newerFxBytes[0x70] ^= 1;
headers.derive(fx.bytes, newerFxBytes, { runtime: 0x300 });
const newerFx = serviceFileOf(headers, 'fx', newerFxBytes, fileHashHex(newerFxBytes))!;

const older = (id: string, salt: number) =>
  withTable(dkm(id, { machine: 1, version: 0x000101, salt }), 0, [[nameHash('fx'), V1_0, true]]);
const olderFx = withTable(dkm('svc/fx', { size: 640 }), 1, PORT_NEED, [nameHash('fx'), V1_0]);
const other = needing('em/other', ['gone']);
const noHeader = new Uint8Array(700).fill(9);
const record = new TextEncoder().encode('{"to":"00","files":{}}');
const completeRecord = new TextEncoder().encode('{"to":"00","files":{},"complete":true}');

/** A name for each content, so that the log says which file went where. */
const LABELS = new Map<string, string>();
const label = (name: string, bytes: Uint8Array): void => {
  const hash = fileHashHex(bytes);
  if (!LABELS.has(hash)) LABELS.set(hash, name);
};
for (const [name, bytes] of [
  ['one', one.bytes],
  ['two', two.bytes],
  ['fx', fx.bytes],
  ['old', old.bytes],
  ['port', port.bytes],
  ['one-newer', newer[0].bytes],
  ['two-newer', newer[1].bytes],
  ['fx-newer', newerFxBytes],
  ['one-older', older('digikit/one', 3)],
  ['two-older', older('digikit/two', 4)],
  ['fx-older', olderFx],
] as const)
  label(name, bytes);
const labelOf = (bytes: Uint8Array): string => LABELS.get(fileHashHex(bytes)) ?? `${bytes.length} bytes`;

const ID_OF: Record<string, string> = { [ONE]: 'digikit/one', [TWO]: 'digikit/two' };

export class CardDevice extends BootedDevice {
  /** The changes done so far; after `stopAfter` of them nothing is answered. */
  changed: string[] = [];
  stopAfter = Infinity;
  /** Paths with a bad sector: LIST is right, READ and VERIFY fail until the file is written again. */
  bad = new Set<string>();
  /** Paths whose READ and VERIFY are answered busy. */
  busy = new Set<string>();
  /** As `busy`, from the first change of the card on. */
  busyAfterChange = new Set<string>();
  /** No free sector: every upload is refused; a rename or a delete goes on. */
  full = false;

  /** What the runtime loads: the modules of the selection that are on the card. */
  override boot(): void {
    super.boot();
    this.loaded = this.selection.flatMap((p) => (this.files.has(p) ? (ID_OF[p] ?? []) : []));
    this.takeCard();
  }

  override send(msg: Uint8Array): void {
    if (this.changed.length >= this.stopAfter) throw new DkError({ error: 'cable out', kind: 'cancelled' });
    super.send(msg);
  }

  override handle(cmd: number, seq: number, body: Uint8Array): Uint8Array | undefined {
    if (cmd === CMD.READ || cmd === CMD.VERIFY) {
      const [path] = this.pathOf(body);
      if (this.busy.has(path) || (this.changed.length && this.busyAfterChange.has(path)))
        return this.reply(cmd, seq, E_BUSY);
      if (this.bad.has(path)) return this.reply(cmd, seq, E_READ);
    }
    if (cmd === CMD.BEGIN && this.full) return this.reply(cmd, seq, E_FULL);
    const staged = this.staged;
    const change = CHANGES.includes(cmd) ? this.describe(cmd, body) : undefined;
    const reply = super.handle(cmd, seq, body);
    if (change === undefined) return reply;
    if (cmd === CMD.END && staged) this.bad.delete(staged.path);
    this.changed.push(change);
    return reply;
  }

  private describe(cmd: number, body: Uint8Array): string {
    if (cmd === CMD.END) return `put ${this.staged!.path} = ${labelOf(this.staged!.data)}`;
    if (cmd === CMD.DELETE) return `delete ${this.pathOf(body)[0]}`;
    if (cmd === CMD.RENAME) {
      const [from, at] = this.pathOf(body);
      return `rename ${from} ${this.pathOf(body.subarray(at))[0]}`;
    }
    if (cmd === CMD.RESTART) return 'restart';
    let at = 1;
    const paths = Array.from({ length: body[0] }, () => {
      const [path, used] = this.pathOf(body.subarray(at));
      at += used;
      return path;
    });
    return `select ${paths.join(' ')}`;
  }

  /** The end state: every file with its content, and the selection. */
  state(): string[] {
    return [
      ...[...this.files].map(([p, b]) => `${p} = ${labelOf(b)}${this.bad.has(p) ? ' (bad sector)' : ''}`).toSorted(),
      `selection ${this.selection.join(' ')}`,
    ];
  }
}

export interface CardRow {
  name: string;
  files: Record<string, Uint8Array | undefined>;
  selection?: string[];
  bad?: string[];
  busy?: string[];
  busyAfterChange?: string[];
  /** The package on the card: null when none is up. */
  version?: number | null;
  full?: boolean;
  /** The builds of the library; default: the ones that go with the package on the card. */
  library?: LibraryModule[];
}

const GOOD = { [PORT]: port.bytes, [FX]: fx.bytes, [ONE]: one.bytes, [TWO]: two.bytes };

export const ROWS: CardRow[] = [
  { name: 'good', files: {} },
  { name: 'module cut short', files: { [ONE]: one.bytes.subarray(0, 0x200) } },
  { name: 'service cut short', files: { [FX]: fx.bytes.subarray(0, 0x200) } },
  { name: 'bad sector in a module', files: {}, bad: [ONE] },
  { name: 'bad sector in a service', files: {}, bad: [FX] },
  { name: 'empty module', files: { [ONE]: new Uint8Array(0) } },
  { name: 'no header at our path', files: { [ONE]: noHeader } },
  { name: 'module of another author', files: { [OTHER]: other } },
  { name: 'cut module of another author', files: { [OTHER]: other.subarray(0, 0x200) } },
  { name: 'second copy', files: { 'modules/tool/one-again.dkm': one.bytes } },
  {
    name: 'old path',
    files: { [TWO]: undefined, 'modules/digikit-two.dkm': two.bytes },
    selection: [ONE, 'modules/digikit-two.dkm'],
  },
  {
    name: 'cut module at an old path',
    files: { [TWO]: undefined, 'modules/digikit-two.dkm': two.bytes.subarray(0, 0x200) },
    selection: [ONE],
  },
  { name: 'missing service', files: { [FX]: undefined } },
  { name: 'stale service', files: { [FX]: olderFx } },
  { name: 'older module', files: { [ONE]: older('digikit/one', 3) } },
  { name: 'newer module', files: { [ONE]: newer[0].bytes } },
  { name: 'busy device', files: {}, busy: [ONE] },
  {
    name: 'service busy during the cleanup',
    files: { [ONE]: one.bytes.subarray(0, 0x200), [OLD]: old.bytes },
    busy: [OLD],
  },
  {
    name: 'module busy during the cleanup',
    files: { [ONE]: one.bytes.subarray(0, 0x200), [OTHER]: needing('em/other', []) },
    busyAfterChange: [OTHER],
  },
  { name: 'delete stopped before its services', files: { [OLD]: old.bytes } },
  { name: 'missing service, another one cut', files: { [FX]: undefined, [OLD]: old.bytes.subarray(0, 0x200) } },
  {
    name: 'old package put back',
    files: {
      [ONE]: older('digikit/one', 3),
      [TWO]: older('digikit/two', 4),
      [FX]: olderFx,
      'digikit/saved/modules/machine/digikit-one.dkm': newer[0].bytes,
    },
    library: newer,
  },
  {
    name: 'older package, never updated',
    files: { [ONE]: older('digikit/one', 3), [TWO]: older('digikit/two', 4), [FX]: olderFx },
    library: newer,
  },
  {
    name: 'second copy, another build',
    files: { 'modules/tool/one-again.dkm': older('digikit/one', 3), [ONE]: older('digikit/one', 5) },
  },
  {
    name: 'a stray copy at the old path, another build',
    files: { [ONE]: older('digikit/one', 3), 'modules/digikit-one.dkm': older('digikit/one', 5) },
  },
  {
    // only the kept old module needs the old service
    name: 'open update, a service that a kept file needs',
    files: {
      [OLD]: old.bytes,
      'digikit/update': record,
      'digikit/update-old/modules/machine/digikit-one.dkm': needing('digikit/one', ['old']),
    },
  },
  {
    name: 'open update, a module at an old path',
    files: { [TWO]: undefined, 'modules/digikit-two.dkm': two.bytes, 'digikit/update': record },
    selection: [ONE, 'modules/digikit-two.dkm'],
  },
  { name: 'package that says nothing', files: { [ONE]: older('digikit/one', 3), [FX]: olderFx }, version: null },
  {
    name: 'a failed start',
    files: { 'digikit/update': record, 'digikit/update-old/modules/machine/digikit-one.dkm': older('digikit/one', 3) },
    version: null,
  },
  {
    // the update did not replace the old service, and no module in place needs it
    name: 'complete update, a service that a kept file needs',
    files: {
      [OLD]: old.bytes,
      'digikit/update': completeRecord,
      'digikit/update-old/modules/machine/digikit-one.dkm': needing('digikit/one', ['old']),
    },
  },
  {
    name: 'complete update, a service that nothing needs',
    files: {
      [OLD]: old.bytes,
      'digikit/update': completeRecord,
      'digikit/update-old/modules/machine/digikit-one.dkm': older('digikit/one', 3),
    },
  },
  {
    name: 'complete update, a module at an old path',
    files: { [TWO]: undefined, 'modules/digikit-two.dkm': two.bytes, 'digikit/update': completeRecord },
    selection: [ONE, 'modules/digikit-two.dkm'],
  },
  {
    name: 'complete update, two modules at old paths',
    files: {
      [ONE]: undefined,
      [TWO]: undefined,
      'modules/digikit-one.dkm': one.bytes,
      'modules/digikit-two.dkm': two.bytes,
      'digikit/update': completeRecord,
    },
    selection: ['modules/digikit-one.dkm', 'modules/digikit-two.dkm'],
  },
  {
    name: 'complete update, a module at an old path, card full',
    files: { [TWO]: undefined, 'modules/digikit-two.dkm': two.bytes, 'digikit/update': completeRecord },
    selection: [ONE, 'modules/digikit-two.dkm'],
    full: true,
  },
  {
    name: 'way back begun',
    files: {
      [OLD]: old.bytes,
      'digikit/update-back': completeRecord,
      'digikit/update-old/modules/machine/digikit-one.dkm': needing('digikit/one', ['old']),
    },
  },
  {
    name: 'kept files before an install',
    files: {
      [TWO]: undefined,
      'digikit/update': record,
      // an old file that needs no service: the delete of the other module takes the service with it
      'digikit/update-old/modules/machine/digikit-two.dkm': dkm('digikit/two', { machine: 1, salt: 4 }),
    },
    selection: [ONE],
  },
];

export function deviceOf(row: CardRow): CardDevice {
  const dev = new CardDevice();
  dev.imageId = '1111111111111111';
  dev.svcAbi = 0;
  dev.fwId = FW;
  for (const [path, bytes] of Object.entries<Uint8Array | undefined>({ ...GOOD, ...row.files }))
    if (bytes) dev.files.set(path, bytes);
  dev.selection = [...(row.selection ?? [ONE, TWO])];
  dev.loaded = [];
  for (const p of row.bad ?? []) dev.bad.add(p);
  for (const p of row.busy ?? []) dev.busy.add(p);
  for (const p of row.busyAfterChange ?? []) dev.busyAfterChange.add(p);
  dev.full = row.full ?? false;
  return dev;
}

const libraryOf = (row: CardRow): LibraryModule[] => row.library ?? [one, two];

const depsFor = (row: CardRow): InstallDeps =>
  // the services are of the same build as the modules
  depsOf([row.library ? newerFx : fx], {
    ports: [port],
    needsOf,
    runtimeIdentity: (info) => ({
      version: row.version === undefined ? RUNTIME : row.version,
      fingerprint: null,
      fw: info.fw_id,
    }),
  });

const sessionOf = (dev: CardDevice): DkSession => {
  // a clock that moves only when a wait pauses: retries cost no real time
  let now = 0;
  const clock = { now: async () => now, pause: async (ms: number) => void (now += ms), pollMs: 100 };
  return new DkSession(dev, { timeoutMs: 1, retries: 1, clock });
};

/** An event as a line, without the file bytes; `progress` says nothing about the card. */
const eventLine = (e: TransferEvent): string[] => (e.event === 'progress' ? [] : [`event ${JSON.stringify(e)}`]);

/** One run of an operation: what it reported, in order, and how it ended. */
type Operation = (dev: CardDevice, row: CardRow, out: string[]) => Promise<unknown>;

export const OPERATIONS: Record<string, Operation> = {
  install: (dev, row, out) => {
    const session = sessionOf(dev);
    const deps = depsFor(row);
    return install(
      session,
      headers,
      ['digikit/one', 'digikit/two'],
      libraryOf(row),
      (e) => out.push(...eventLine(e)),
      deps,
    );
  },
  'live load': (dev, row, out) => {
    const session = sessionOf(dev);
    const deps = depsFor(row);
    return ensureNeededServices(session, headers, [ONE, TWO], deps, (e) => out.push(...eventLine(e)));
  },
  // the card step where no package is brought: after a flash, at the emulator's start, from Transfer
  'current package': (dev, row, out) => {
    const session = sessionOf(dev);
    return updateCardFiles({
      session,
      reader: headers,
      load: async () => ({ library: libraryOf(row), failed: [], deps: depsFor(row) }),
      emit: (e) => out.push(...eventLine(e)),
    });
  },
  // the whole setup after a flash: the card step, then the default modules in one install, with one restart
  flash: async (dev, row, out) => {
    // the device is up since the flash, with what the card had then
    if (!dev.changed.length) {
      dev.boot();
      dev.bootReports = true;
    }
    const result = await setupAfterFlash({
      session: sessionOf(dev),
      device: 'dt2',
      ids: ['digikit/one', 'digikit/two'],
      modules: libraryOf(row),
      deps: depsFor(row),
      reader: headers,
      emit: (e) => out.push(...eventLine(e)),
    });
    return result.ok ? { written: result.written, lines: result.lines } : result;
  },
  delete: (dev, _row, out) => deleteFiles(sessionOf(dev), headers, [ONE], (e) => out.push(...eventLine(e))),
  // the update's own step
  update: (dev, row, out) =>
    updateCardFiles({
      session: sessionOf(dev),
      reader: headers,
      load: async () => ({ library: libraryOf(row), failed: [], deps: depsFor(row) }),
      brought: { runtime: row.library ? 0x300 : RUNTIME, bytes: PACKAGE },
      replacing: async (paths) => void out.push(`replacing ${paths.join(' ')}`),
      emit: (e) => out.push(...eventLine(e)),
    }),
};

/** What an operation did: its events, its changes of the card and its answer. */
export async function run(dev: CardDevice, row: CardRow, operation: string): Promise<string[]> {
  const out: string[] = [];
  const from = dev.changed.length;
  let answer: string;
  try {
    answer = `result ${JSON.stringify(await OPERATIONS[operation](dev, row, out))}`;
  } catch (e) {
    answer = `error ${(e as Error).message}`;
  }
  return [...out, ...dev.changed.slice(from).map((c) => `change ${c}`), answer];
}

/** The card as the Transfer page reads it. */
async function viewOf(dev: CardDevice, row: CardRow) {
  const device = await createDeviceReader().read(sessionOf(dev));
  const library = { device: 'dt2', modules: libraryOf(row), deps: depsFor(row) };
  return { device: device!, view: combineView(device!, library, headers) };
}

/** What the out-of-date line says that Replace writes. */
export async function counted(dev: CardDevice, row: CardRow): Promise<number> {
  const { replace, services } = outOfDate((await viewOf(dev, row)).view);
  return replace.length + services.length;
}

/** The rows of the card listing, as the Transfer page shows them. */
export async function listing(dev: CardDevice, row: CardRow): Promise<string[]> {
  try {
    const { device, view } = await viewOf(dev, row);
    const rows = [...view.modules.filter((m) => m.on_card !== 'no'), ...view.card_only].map((r) => {
      const { needs: _needs, arena: _arena, dsp: _dsp, warnings: _warnings, fits: _fits, services: _s, ...shown } = r;
      return `row ${JSON.stringify(shown)}`;
    });
    // what the pane asks to replace, and the marks of the Files page
    const outdated = outOfDate(view);
    const { replace, kept, notInLibrary, services } = outdated;
    const asks = { replace, kept, notInLibrary, ...(services.length && { services }) };
    const marks = libraryMarks(headers, device.card, device.headers, {
      modules: libraryOf(row),
      deps: depsFor(row),
    });
    if (replace.length || kept || notInLibrary || services.length) rows.push(`replace ${JSON.stringify(asks)}`);
    if (marks.size) rows.push(`marks ${JSON.stringify(Object.fromEntries(marks))}`);
    const facts = { incomplete: view.incomplete_card_needs, error: view.read_error, pending: view.facts_pending };
    return [...rows, `facts ${JSON.stringify(facts)}`];
  } catch (e) {
    return [`error ${(e as Error).message}`];
  }
}
