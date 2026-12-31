// The Transfer panes' groups, the service files behind them, and the live change actions (load, unload, reload) over fakes.
import { DkError, poolHash, SEL_CEIL, type DkInfoFull } from '@digi/dk-session';
import { CAP } from '@digi/dk-session/gen_proto';
import { expect, test, vi } from 'vitest';
import { addToBootSelection, mergeSelection } from '../src/transfer/boot-selection.ts';
import { runtimeDeviceIds } from '../src/data/device-profiles.ts';
import {
  liveModules,
  mergeView,
  uncompiledModule,
  type TransferRow,
  type TransferView,
} from '../src/modules/dktransfer.ts';
import { createFakeSessions, createFakeTransferApp } from '../src/transfer/fake-app.ts';
import {
  LIVE_LABEL,
  liveActions,
  liveCode,
  liveReason,
  liveResult,
  missingPlatformText,
  reconcileLiveResults,
  serviceAction,
  type LiveResult,
} from '../src/transfer/live-ops.ts';
import {
  NOT_IN_LIBRARY,
  groupRows,
  portLine,
  unusedServices,
  unusedServicesText,
} from '../src/transfer/pane-groups.ts';
import { setFitReader, type Short } from '../src/modules/fit.ts';
import { storageBar } from '../src/transfer/storage-bar.ts';
import { FakeHeaders } from '../src/modules/fake-headers.ts';

/** The rows of these tests are built from manifests and never decode a file. */
const headers = new FakeHeaders(true);
/** The header bytes of a card file of module `id`. */
/** What a listing read of a module file of `id` that is 0xa0 bytes long. */
const cardHeaderOf = (id: string): { head: Uint8Array } => {
  const b = new Uint8Array(0xa0);
  b.set(new TextEncoder().encode('DKMF'));
  b.set(new TextEncoder().encode(id), 0x40);
  new DataView(b.buffer).setUint32(8, b.length);
  return { head: b };
};
import {
  capacityTag,
  installBytes,
  localTags,
  installModules,
  rowKey,
  spaceError,
  available,
  dependencyBadge,
  dependencyItems,
  platformRequireLine,
  deletePaths,
  deviceGroups,
  deviceTags,
  storageLine,
  applyEvent,
  eventText,
  installOutcome,
  progressFraction,
  startProgress,
} from '../src/transfer/transfer-core.ts';

// neutral device ids from the device data: nothing here depends on which device it is
const [DEV_A, DEV_B] = runtimeDeviceIds as readonly [string, string];

const row = ({ path, ...over }: Partial<TransferRow> & { path: string }): TransferRow => ({
  id: null,
  ...(over.on_card === 'no' ? {} : { card_path: path }),
  target_path: path,
  name: path,
  group: 'Tools',
  test: false,
  version: null,
  file_size: 100,
  on_card: 'yes',
  loaded: false,
  ...over,
});
const svc = (path: string, over: Partial<TransferRow> = {}) => row({ path, name: path, ...over });
const fx = { label: 'fx service', state: 'on device', path: 'services/fx.dks', version: 0x010200, size: 800 } as const;

function view(over: Partial<TransferView> = {}): TransferView {
  return {
    device: DEV_A,
    runtime: '0.31.0',
    free_bytes: 1000,
    loaded: [],
    modules: [
      row({
        id: 'a/pluck',
        path: 'modules/pluck.dkm',
        name: 'pluck',
        group: 'Machines',
        loaded: true,
        card_services: [fx],
      }),
      row({ id: 'a/chorus', path: 'modules/chorus.dkm', name: 'chorus', group: 'Effects', on_card: 'no' }),
    ],
    card_only: [
      row({ path: 'modules/orphan.dkm', name: 'orphan', group: 'Effects', not_in_library: true }),
      svc('services/fx.dks', { needed_by: ['modules/pluck.dkm'] }),
      svc('services/old.dks', { needed_by: [] }),
    ],
    ...over,
  };
}

test('both panes use one grouping; the device adds "Not in library" for a card-only module', () => {
  const v = view();
  expect(available(v, false).map((g) => g.group)).toEqual(['Machines', 'Effects', 'LFO shapes', 'Tools']);
  const groups = deviceGroups(v, undefined);
  expect(groups.map((g) => [g.group, g.rows.map((r) => r.card_path)])).toEqual([
    ['Machines', ['modules/pluck.dkm']],
    [NOT_IN_LIBRARY, ['modules/orphan.dkm']],
  ]);
  // the group's heading says it: its rows carry no "not in library" tag
  const lost = groups.find((g) => g.group === NOT_IN_LIBRARY)!.rows;
  expect(lost.flatMap((r) => deviceTags(r).map((t) => t.text))).not.toContain('not in library');
  // the same function with no extra group keeps a card-only module under its header group
  expect(groupRows(v.card_only.filter((r) => !r.card_path!.endsWith('.dks')))[1]?.rows.map((r) => r.card_path)).toEqual(
    ['modules/orphan.dkm'],
  );
});

test('a service file is never a row; the unused one is counted and can be deleted', () => {
  const v = view();
  const rows = deviceGroups(v, undefined).flatMap((g) => g.rows);
  expect(rows.some((r) => r.card_path!.endsWith('.dks'))).toBe(false);
  expect(unusedServices(v)).toEqual({ paths: ['services/old.dks'], verified: true });
  expect(unusedServicesText(unusedServices(v))).toBe('1 service file no module needs');
  expect(deletePaths(v, new Set(['services/fx.dks', 'services/old.dks', 'modules/orphan.dkm']))).toEqual([
    'modules/orphan.dkm',
    'services/old.dks',
  ]);
});

test('a port file is no row; the header shows it, warns when it is for another firmware or missing', () => {
  const port = (path: string, over: Partial<TransferRow> = {}) => svc(path, over);
  const ok = view({ card_only: [...view().card_only, port(`ports/${DEV_A}-1.12.dkport`)] });
  expect(
    deviceGroups(ok, undefined)
      .flatMap((g) => g.rows)
      .some((r) => r.card_path!.endsWith('.dkport')),
  ).toBe(false);
  expect(portLine(ok)).toEqual({ state: 'ok', text: `port ${DEV_A}-1.12 ✓`, stale: [] });
  const other = view({ card_only: [port(`ports/${DEV_A}-1.11.dkport`, { for_firmware: 'abcd' })] });
  expect(portLine(other)).toMatchObject({ state: 'other', stale: [`ports/${DEV_A}-1.11.dkport`] });
  expect(deletePaths(other, new Set([`ports/${DEV_A}-1.11.dkport`]))).toEqual([`ports/${DEV_A}-1.11.dkport`]);
  // a matching file is shown next to a stale one; only the stale one is deletable from the header
  const both = view({
    card_only: [port(`ports/${DEV_A}-1.12.dkport`), port(`ports/${DEV_A}-1.11.dkport`, { for_firmware: 'abcd' })],
  });
  expect(portLine(both)).toMatchObject({ state: 'ok', stale: [`ports/${DEV_A}-1.11.dkport`] });
  // missing is a warning only when a module on the card needs a service
  expect(portLine(view())?.state).toBe('missing');
  expect(portLine(view({ modules: [], card_only: [] }))).toBeUndefined();
});

test('the library side carries no capacity tag; a not-loaded device row names the short pool', () => {
  const short: Short = {
    owner: poolHash('core'),
    pool: poolHash('dsp_area'),
    need: 400,
    free: 254,
    text: '',
    brief: '',
    describe: 'DSP memory 400 KiB needed, 254 KiB free',
    describe_by: 'DSP memory 146 KiB short',
  };
  let answer: Short | null = short;
  setFitReader({ fit: () => ({ each: [answer], set: null, line: '' }) });
  const cap = [
    {
      owner: poolHash('core'),
      name: poolHash('dsp_area'),
      limit: 1000,
      used: 746,
      largest: 254,
      limitKind: 2,
    },
  ];
  const r = row({
    id: 'a/big',
    path: 'modules/big.dkm',
    needs: { DSP_AREA: 400 },
    warnings: ['DSP memory 146 KiB short'],
  });
  expect(localTags(r).map((t) => t.text)).toEqual(['on device']);
  expect(localTags(r).some((t) => (t.text + (t.title ?? '')).includes('fit'))).toBe(false);
  expect(deviceTags(r, cap).map((t) => t.text)).toEqual(['DSP memory 146 KiB short']);
  expect(capacityTag(r, cap)?.text).not.toMatch(/fit/);
  expect(capacityTag({ ...r, loaded: true }, cap)).toBeUndefined();
  expect(capacityTag({ ...r, on_card: 'no' }, cap)).toBeUndefined();
  expect(capacityTag(r, null)).toBeUndefined();
  answer = null;
  expect(capacityTag(r, cap)).toBeUndefined();
});

test('the storage bar splits the kind, the others and the free space, and previews what is ticked', () => {
  const usage = {
    total: 1000,
    free: 300,
    overhead: 50,
    used: [
      { key: 'modules' as const, label: 'Modules', bytes: 200, files: 2 },
      { key: 'services' as const, label: 'Services', bytes: 100, files: 1 },
      { key: 'samples' as const, label: 'Samples', bytes: 300, files: 5 },
      { key: 'other' as const, label: 'Other', bytes: 50, files: 1 },
    ],
  };
  const m = storageBar(usage, 'modules');
  expect(m.segments.map((s) => [s.key, s.bytes])).toEqual([
    ['modules', 200],
    ['services', 100],
    ['others', 400],
    ['free', 300],
  ]);
  expect([m.base, m.added, m.overflow]).toEqual([1000, 0, 0]);
  const s = storageBar(usage, 'samples');
  expect(s.segments.map((x) => [x.key, x.bytes])).toEqual([
    ['samples', 300],
    ['others', 350 + 50],
    ['free', 300],
  ]);
  const p = storageBar(usage, 'modules', 120);
  expect(p.segments.map((x) => [x.key, x.bytes]).slice(-2)).toEqual([
    ['preview', 120],
    ['free', 180],
  ]);
  expect(p.overflow).toBe(0);
  const over = storageBar(usage, 'samples', 500);
  expect([over.overflow, over.segments.at(-1)?.bytes]).toEqual([200, 0]);
  expect(over.text).toContain('too much');
});

test('an install that the card cannot hold is refused with the sizes; services not on the card count', () => {
  const v = view({
    modules: [
      row({ id: 'a/x', path: 'modules/x.dkm', on_card: 'no', file_size: 2048 }),
      row({ id: 'a/y', path: 'modules/y.dkm', on_card: 'yes', file_size: 5000 }),
    ],
  });
  expect(installBytes(v, new Set(['a/x', 'a/y']))).toBe(2048);
  expect(spaceError(2048, 1024)).toBe('The card is too full: needs 2 KiB, 1 KiB free.');
  expect(spaceError(1024, 1024)).toBeNull();
});

test('an unreadable card file makes the unused count a hint, not a fact', () => {
  const u = unusedServices(view({ incomplete_card_needs: true }));
  expect(u.verified).toBe(false);
  expect(unusedServicesText(u)).toContain('could not be read');
});

test('a module whose service is not on the card says what it needs; the popover lists each service', () => {
  const missing = { label: 'samples service', state: 'not on device' } as const;
  const r = row({ id: 'a/x', path: 'modules/x.dkm', card_services: [fx, missing] });
  expect(deviceTags(r).map((t) => [t.text, t.tone])).toEqual([['needs samples', 'warn']]);
  expect(dependencyItems(r.card_services)).toEqual([
    { line: 'fx service · on device · 1.2 · 800 B', path: 'services/fx.dks' },
    { line: 'samples service · not on device' },
  ]);
  expect(serviceAction(fx)).toEqual({ op: 'reload', path: 'services/fx.dks' });
  expect(serviceAction(missing)).toBeUndefined();
});

test('a module row gets Reload and Unload when loaded, Load when only on the card, nothing when only in the library', () => {
  expect(liveActions({ card_path: 'm.dkm', loaded: true, on_card: 'yes' })).toEqual(['reload', 'unload']);
  expect(liveActions({ card_path: 'm.dkm', loaded: false, on_card: 'other version' })).toEqual(['load']);
  expect(liveActions({ loaded: false, on_card: 'no' })).toEqual([]);
  expect(liveActions({ card_path: 'services/fx.dks', loaded: true, on_card: 'yes' })).toEqual([]);
  expect(liveActions({ card_path: `ports/${DEV_B}-1.17.dkport`, loaded: false, on_card: 'yes' })).toEqual([]);
});

test('a result is done, refused with the runtime reason (nothing changed) or failed (not loaded)', () => {
  const p = 'modules/pluck.dkm';
  const none = { done: [], refused: [], failed: [] };
  expect(liveResult('reload', p, { ...none, done: [p] })).toEqual({ op: 'reload', kind: 'done', text: 'Reloaded.' });
  const refused = liveResult('reload', p, { ...none, refused: [{ path: p, result: -12 }] });
  expect(refused.kind).toBe('refused');
  expect(refused.text).toBe('Busy: a task is still using it. Try again. Nothing changed.');
  expect(refused.detail).toContain('E_BUSY');
  expect(refused.text).not.toContain('E_BUSY');
  expect(liveResult('load', p, { ...none, refused: [{ path: p, result: -45 }] }).needsBoot).toBe(true);
  const failed = liveResult('reload', p, { ...none, failed: [{ path: p, result: -8 }] });
  expect(failed).toMatchObject({ kind: 'failed' });
  expect(failed.text).toContain('not loaded');
  const contract = liveResult('load', p, {
    ...none,
    refused: [{ path: p, result: -48, words: { built: 0x000d05, device: 0x000e01 } }],
  });
  expect(contract.text).toBe(
    'Refused: built for runtime 0.13.5, device runs 0.14.1: repack with runtime 0.14. Nothing changed.',
  );
  expect(liveReason(-87)).toContain('Restart the device');
  expect(liveReason(-999)).toBe('Status -999.');
  // a code with no plain sentence falls back to the runtime's text, never to the bare code
  expect(liveReason(-16)).toBe('The sample pool is full.');
  expect(liveCode(-12)).toBe(
    'E_BUSY: a task is still inside the module, or the store is in use, or a table row is not free (try again)',
  );
  expect(liveCode(-87)).toContain('-87');
  expect(LIVE_LABEL.unload).toBe('Unload');
});

const info = {
  port: 'test',
  protocol: 1,
  runtime: 0x001f00,
  runtime_version: 0x001f00,
  free_bytes: 1,
  max_chunk: 128,
  safe_mode: false,
  upload_open: false,
  caps: (1 << CAP.FOLDERS) | (1 << CAP.MODULES) | (1 << CAP.LOADS),
  card_read_only: false,
  log_sink: false,
  fault_found: false,
  card_sectors: null,
  card_state: null,
  card_guard: null,
  image_id: null,
  svc_abi: null,
  fw_id: null,
} as DkInfoFull;

function liveSession(answers: Record<string, { result: number; unloaded: boolean } | DkError>) {
  const call = (op: string) =>
    vi.fn(async (path: string) => {
      const a = answers[`${op}:${path}`] ?? { result: 0, unloaded: false };
      if (a instanceof DkError) throw a;
      return a;
    });
  return {
    info: vi.fn(async () => info),
    rpc: async () => new Uint8Array(),
    reloadAndWait: call('reload'),
    loadAndWait: call('load'),
    unloadAndWait: call('unload'),
  };
}

test('the page action runs the function the command line runs: same session calls, same outcome and events', async () => {
  const answers = { 'reload:services/fx.dks': { result: -12, unloaded: false } };
  const session = liveSession(answers);
  const app = createFakeTransferApp({ sessions: createFakeSessions(() => session) });
  const pageEvents: unknown[] = [];
  const pageOut = await app.backend.live('reload', ['modules/pluck.dkm', 'services/fx.dks'], (e) => pageEvents.push(e));
  const cliEvents: unknown[] = [];
  const cliOut = await liveModules(session as never, 'reload', ['modules/pluck.dkm', 'services/fx.dks'], (e) =>
    cliEvents.push(e),
  );
  expect(pageOut).toEqual(cliOut);
  expect(pageEvents).toEqual(cliEvents);
  expect(pageOut.refused).toEqual([{ path: 'services/fx.dks', result: -12 }]);
  expect(session.reloadAndWait).toHaveBeenCalledTimes(4);
  expect(session.loadAndWait).not.toHaveBeenCalled();
});

test('a refreshed card drops the results it contradicts and keeps the ones it agrees with', () => {
  const r = (op: LiveResult['op'], kind: LiveResult['kind']): LiveResult => ({ op, kind, text: kind });
  const v = view(); // pluck is loaded, orphan is on the card and not loaded, chorus is not on the card
  const results = {
    'modules/pluck.dkm': r('load', 'refused'), // loaded now: the refused load is stale
    'modules/orphan.dkm': r('load', 'failed'), // still not loaded: a failure still holds
    'modules/chorus.dkm': r('load', 'done'), // the file is not on the card any more
    'modules/gone.dkm': r('unload', 'done'), // no such file
    'services/fx.dks': r('reload', 'done'), // a service file on the card: nothing to contradict it
  };
  expect(Object.keys(reconcileLiveResults(results, v)).toSorted()).toEqual(['modules/orphan.dkm', 'services/fx.dks']);
  expect(reconcileLiveResults({ 'modules/pluck.dkm': r('reload', 'done') }, v)).toHaveProperty('modules/pluck.dkm');
  expect(reconcileLiveResults({ 'modules/pluck.dkm': r('unload', 'done') }, v)).toEqual({});
  expect(reconcileLiveResults({ 'modules/pluck.dkm': r('reload', 'failed') }, v)).toEqual({});
  expect(reconcileLiveResults({ 'modules/orphan.dkm': r('reload', 'done') }, v)).toEqual({});
});

test('the right-pane header leaves the free space to the storage bar when the view has the usage', () => {
  const v = view();
  expect(storageLine(v)).toMatch(/ · .+ free$/);
  const usage = { total: null, free: 1000, used: [], overhead: null };
  expect(storageLine({ ...v, usage })).toMatch(/^Modules: \d+ files?, [^·]+$/);
});

test('a source module that is not compiled yet is a row from its manifest: ticked, on the card by its header id, no bytes counted', () => {
  const m = uncompiledModule({ id: 'em/draw', version: '0.2.0', group: 'Effects', needs: [], requires: [] });
  const read = { [m.path]: cardHeaderOf(m.id) };
  const { modules } = mergeView(headers, [m], [{ path: m.path, size: 0xa0, hash: 'h' }], [], null, read);
  expect(modules[0]).toMatchObject({
    id: 'em/draw',
    group: 'Effects',
    version: '0.2.0',
    file_size: 0,
    on_card: 'yes',
  });
  expect(m.path).toBe('modules/fx/em-draw.dkm');
  const v = view({ modules });
  const key = rowKey(modules[0]!);
  expect(installModules(v, new Set([key]))).toEqual(['em/draw']);
  expect(installBytes(v, new Set([key]))).toBe(0);
  expect(mergeView(headers, [m], [], [], null, {}).modules[0]!.on_card).toBe('no');
});

test('a module the runtime holds until a restart is marked though it is still listed as loaded', () => {
  const m = uncompiledModule({ id: 'em/draw', version: '0.2.0', group: 'Effects', needs: [], requires: [] });
  const held = {
    index: 0,
    name: 'em-draw.dkm',
    state: 'FAILED' as const,
    result: -87,
    detail: [0, 0] as [number, number],
  };
  const card = [{ path: m.path, size: 0xa0, hash: 'h' }];
  const [listed] = mergeView(headers, [m], card, [m.name], null, { [m.path]: cardHeaderOf(m.id) }, [held]).modules;
  expect(listed).toMatchObject({ loaded: true, load_state: 'FAILED' });
  expect(deviceTags(listed!).map((t) => t.text)).toContain('restart needed');
});

test('a boot selection keeps the old entries, adds without duplicates and refuses more than the ceiling of a saved selection', async () => {
  expect(mergeSelection(['modules/a.dkm', 'modules/b.dkm'], ['modules/b.dkm', 'modules/c.dkm'])).toEqual([
    'modules/a.dkm',
    'modules/b.dkm',
    'modules/c.dkm',
  ]);
  // eight paths are the head record's; more go on, to the ceiling
  const eight = Array.from({ length: 8 }, (_, i) => `modules/m${i}.dkm`);
  expect(mergeSelection(eight, ['modules/x.dkm'])).toHaveLength(9);
  const full = Array.from({ length: SEL_CEIL }, (_, i) => `modules/m${i}.dkm`);
  expect(() => mergeSelection(full, ['modules/x.dkm'])).toThrow(new RegExp(`at most ${SEL_CEIL}`));
  const selected: string[][] = [];
  const state = (name: string, result: number) => ({ index: 0, name, state: 'ACTIVE', result, detail: [0, 0] });
  const s = {
    loadStates: async () => [state('debug.dkm', 0), state('ascend.dkm', -73)],
    list: async () => [{ path: 'modules/debug.dkm' }, { path: 'modules/ascend.dkm' }],
    select: async (p: string[]) => void selected.push(p),
    info: async () => ({ runtime: '0.0.0', protocol: 1 }),
    restart: async () => {},
    waitForRestart: async () => [{ name: 'debug.dkm' }],
  };
  // ascend is selected and refused: it stays as it is, nothing is written
  const r = await addToBootSelection(s as never, ['modules/ascend.dkm'], {});
  expect(selected).toEqual([]);
  expect(r.failed).toEqual([
    { path: 'modules/ascend.dkm', reason: expect.stringContaining('Something the module needs is missing') },
  ]);
  await addToBootSelection(s as never, ['modules/x.dkm'], {});
  expect(selected).toEqual([['modules/debug.dkm', 'modules/ascend.dkm', 'modules/x.dkm']]);
  const lost = { ...s, list: async () => [{ path: 'modules/ascend.dkm' }] };
  await expect(addToBootSelection(lost as never, ['modules/y.dkm'], {})).rejects.toThrow(
    /debug\.dkm is not on the card/,
  );
  expect(selected).toHaveLength(1);
});

test('a module that did not compile is told with its log, leaves the steps, and an install of only such modules is an error', () => {
  const start = startProgress(['em/a', 'em/bad'], false, { 'em/a': 10, 'em/bad': 10 }, []);
  const event = { event: 'compile-failed', id: 'em/bad', log: 'x.c:1: error: bad' };
  expect(eventText({ event: 'build', id: 'em/a' })).toBe('Compiling em/a');
  expect(eventText(event)).toBe('em/bad did not compile and was not installed:\nx.c:1: error: bad');
  expect(applyEvent(start, event).modules.map((m) => m.id)).toEqual(['em/a']);
  const one = applyEvent(startProgress(['em/a'], false), { event: 'build', id: 'em/a' });
  expect(one.message).toBe('Compiling a');
  let p = applyEvent(start, { event: 'build', id: 'em/a' });
  p = applyEvent(p, { event: 'build', id: 'em/bad' });
  expect(p.message).toBe('Compiling 1 of 2: a');
  p = applyEvent(p, { ...event, done: 1, total: 2 });
  expect(p.message).toBe('Compiling 2 of 2: a');
  const before = progressFraction(p);
  p = applyEvent(p, { event: 'built', id: 'em/a', done: 2, total: 2 });
  expect(p.modules.map((m) => m.state)).toEqual(['built']);
  expect(progressFraction(p)).toBeGreaterThan(before);
  expect(applyEvent(p, { event: 'error', message: 'x' }).modules[0]?.state).toBe('failed');
  expect(installOutcome({ uploaded: [], onCard: [], refused: [], failed: ['em/bad'] }, 'done')).toEqual({
    nothing: ['em/bad'],
  });
  expect(installOutcome({ uploaded: ['em/a'], onCard: [], refused: [], failed: ['em/bad'] }, 'done.')).toEqual({
    message: 'done. Not installed: em/bad.',
  });
});

test('E_IMPORT names the platform modules the manifest requires, and blames a service only without them', () => {
  const p = 'modules/tool/digikit-usb-fast.dkm';
  const none = { done: [], refused: [], failed: [] };
  const refused = { ...none, refused: [{ path: p, result: -7 }] };
  expect(liveResult('load', p, refused).text).toBe(
    'A service the module needs is missing. Upload the module again to add it. Nothing changed.',
  );
  expect(liveResult('load', p, refused, ['core/usb-bulk']).text).toBe(
    'Needs core/usb-bulk in the firmware image. Flash a firmware that includes it. Nothing changed.',
  );
  const reported = { ...none, refused: [{ path: p, result: -7, needs: 'usb-bulk' }] };
  expect(liveResult('load', p, reported).text).toBe(
    'Needs core/usb-bulk in the firmware image. Flash a firmware that includes it. Nothing changed.',
  );
  expect(liveResult('load', p, reported, ['core/other']).text).toContain('Needs core/usb-bulk ');
  expect(missingPlatformText(['core/a', 'core/b'])).toBe(
    'Needs core/a, core/b in the firmware image. Flash a firmware that includes it.',
  );
  // other codes ignore the requires
  expect(liveReason(-12, undefined, ['core/usb-bulk'])).toBe('Busy: a task is still using it. Try again.');
});

test('a platform require is a dependency line of kind firmware module, next to the services', () => {
  expect(dependencyBadge(undefined)).toBeUndefined();
  expect(dependencyBadge([], ['core/usb-bulk'])).toEqual({
    text: '1 dep',
    lines: [platformRequireLine('core/usb-bulk')],
  });
  expect(platformRequireLine('core/usb-bulk')).toBe('core/usb-bulk · firmware module');
  const svc = { label: 'Pluck service', state: 'not on device' as const };
  expect(dependencyItems([svc], ['core/usb-bulk']).map((i) => i.line)).toEqual([
    'Pluck service · not on device',
    'core/usb-bulk · firmware module',
  ]);
});

test('a source module carries the platform modules its manifest requires onto its row', () => {
  const m = uncompiledModule({
    id: 'digikit/usb-fast',
    version: '0.1.0',
    group: 'Tools',
    needs: [],
    requires: ['core/usb-bulk'],
  });
  const view = mergeView(headers, [m], [], [], null, {});
  expect(view.modules[0]?.platform_requires).toEqual(['core/usb-bulk']);
  const bare = mergeView(
    headers,
    [uncompiledModule({ id: 'a/b', version: '1.0.0', group: 'Tools', needs: [], requires: [] })],
    [],
    [],
    null,
    {},
  );
  expect(bare.modules[0]?.platform_requires).toBeUndefined();
});

test('a module card-service refs leave out its firmware-module needs', () => {
  const m = uncompiledModule({ id: 'digikit/usb-fast', version: '0.1.0', group: 'Tools', needs: [], requires: [] });
  const need = (hash32: number, kind: 'service' | 'firmware module') => ({ kind, hash32, minVersion: 1, hard: true });
  const sv = {
    services: [],
    card: [{ path: m.path, needs: [need(0xf9d7754e, 'firmware module'), need(0x12345678, 'service')] }],
    provides: {},
  };
  const read = { [m.path]: cardHeaderOf(m.id) };
  const view = mergeView(headers, [m], [{ path: m.path, size: 0xa0, hash: 'h' }], [], null, read, [], sv);
  expect(view.modules[0]?.card_services).toEqual([{ label: 'Service 0x12345678', state: 'not on device' }]);
});
