// A live Load puts the services a module needs on the card first (`ensureNeededServices`), over a fake session and the fake header decoder.
import { fileHashHex, HEADER_BYTES, type DkSession } from '@digi/dk-session';
import { expect, test } from 'vitest';
import { FakeHeaders } from '../src/modules/fake-headers.ts';
import { ensureNeededServices } from '../src/modules/dktransfer.ts';
import { createFakeTransferApp } from '../src/transfer/fake-app.ts';
import { nameHash, serviceFileOf } from '../src/modules/services.ts';
import { CAP } from '@digi/dk-session/gen_proto';

type Deps = Parameters<typeof ensureNeededServices>[3];

const headers = new FakeHeaders();
let made = 0;
function file(role: number, opts: { needs?: string[]; provides?: string }): Uint8Array {
  const f = new Uint8Array(HEADER_BYTES);
  f.set(new TextEncoder().encode(`file-${made++}`), 0x40);
  headers.add(f, {
    role,
    runtime: 0,
    abi: 0,
    table: {
      needs: (opts.needs ?? []).map((n) => [nameHash(n), 0, true] as [number, number, boolean]),
      platformNeeds: [],
      provides: opts.provides ? [[nameHash(opts.provides), 0x100]] : [],
      fw: null,
    },
  });
  return f;
}

function fakeCard(
  files: Record<string, Uint8Array>,
  listed: { path: string; size: number; hash: string }[] = [],
  running: { name: string; hash: string }[] | null = [],
) {
  const puts: string[] = [];
  const verifies: string[] = [];
  const sent = new Map<string, Uint8Array>();
  const s = {
    info: async () => ({ runtime: 0x205, caps: (1 << CAP.VERIFY) | (1 << CAP.MODULES), port: 'dev' }),
    // the module files of `files` are listed too, as whole files
    list: async () => [
      ...listed,
      ...Object.entries(files)
        .filter(([path]) => path.startsWith('modules/') && !listed.some((e) => e.path === path))
        .map(([path, b]) => ({ path, size: b.length, hash: fileHashHex(b) })),
    ],
    header: async (path: string) => files[path]!.subarray(0, HEADER_BYTES),
    loaded: async () => ({
      modules: [],
      services: running?.map((r, index) => ({ kind: 'service', index, version: 0, cf_base: 0, cf_size: 0, ...r })),
    }),
    read: async (path: string, at: number, n: number) => {
      const b = files[path]!;
      return { size: b.length, bytes: b.subarray(at, at + n) };
    },
    put: async (path: string, bytes: Uint8Array) => {
      puts.push(path);
      sent.set(path, bytes);
    },
    verify: async (path: string) => {
      verifies.push(path);
      return fileHashHex(sent.get(path) ?? files[path] ?? new Uint8Array());
    },
  } as unknown as DkSession;
  return { s, puts, verifies };
}

test('a module whose service is not on the card gets it uploaded before the load; a module without needs uploads nothing', async () => {
  const machines = serviceFileOf(headers, 'machines', file(1, { provides: 'machines' }), 'h')!;
  const deps = {
    services: [machines],
    ports: [],
    runtimeIdentity: () => ({ version: 0x205, fingerprint: null, fw: null }),
    runtimeServices: new Set<number>(),
    needsOf: () => null,
  } as unknown as Deps;
  const { s, puts } = fakeCard({
    'modules/a.dkm': file(0, { needs: ['machines'] }),
    'modules/b.dkm': file(0, {}),
  });
  const events: { event: string }[] = [];
  const refused = await ensureNeededServices(s, headers, ['modules/a.dkm'], deps, (e) => events.push(e));
  expect(refused).toEqual([]);
  expect(puts).toEqual(['services/machines.dks']);
  puts.length = 0;
  await ensureNeededServices(s, headers, ['modules/b.dkm'], deps);
  expect(puts).toEqual([]);
});

test('a service file the card already has with the same hash is read back and not uploaded', async () => {
  const bytes = file(1, { provides: 'machines' });
  const machines = serviceFileOf(headers, 'machines', bytes, 'h')!;
  const deps = {
    services: [machines],
    ports: [],
    runtimeIdentity: () => ({ version: 0x205, fingerprint: null, fw: null }),
    runtimeServices: new Set<number>(),
    needsOf: () => null,
  } as unknown as Deps;
  const there = { path: 'services/machines.dks', size: bytes.length, hash: fileHashHex(bytes) };
  const card = { 'modules/a.dkm': file(0, { needs: ['machines'] }), 'services/machines.dks': bytes };
  const { s, puts, verifies } = fakeCard(card, [there]);
  await ensureNeededServices(s, headers, ['modules/a.dkm'], deps);
  expect(puts).toEqual([]);
  expect(verifies).toEqual(['services/machines.dks']);
  // another hash under the same path is sent and verified
  const stale = fakeCard({ 'modules/a.dkm': file(0, { needs: ['machines'] }), 'services/machines.dks': bytes }, [
    { ...there, hash: 'deadbeef' },
  ]);
  await ensureNeededServices(stale.s, headers, ['modules/a.dkm'], deps);
  expect(stale.puts).toEqual(['services/machines.dks']);
  expect(stale.verifies).toEqual(['services/machines.dks']);
});

test('a need no service of the library meets is a refusal, and nothing is uploaded', async () => {
  const deps = {
    services: [],
    ports: [],
    runtimeIdentity: () => ({ version: 0x205, fingerprint: null, fw: null }),
    runtimeServices: new Set<number>(),
    needsOf: () => null,
  } as unknown as Deps;
  const { s, puts } = fakeCard({ 'modules/a.dkm': file(0, { needs: ['machines'] }) });
  const refused = await ensureNeededServices(s, headers, ['modules/a.dkm'], deps);
  expect(refused.map((r) => r.kind)).toEqual(['unknown-hash']);
  expect(puts).toEqual([]);
});

test('the library files of a device list the services and port files by their store paths and hashes', async () => {
  const svc = file(1, { provides: 'machines' });
  const portFile = new Uint8Array(HEADER_BYTES);
  portFile.set(new TextEncoder().encode('port-file'), 0x40);
  headers.add(portFile, {
    role: 2,
    runtime: 0,
    abi: 0,
    table: { needs: [], platformNeeds: [], provides: [[nameHash('port'), 0x100]], fw: '0102030405060708' },
  });
  const files: Record<string, Uint8Array> = { 'machines.dks': svc, 'dev-1.12.dkport': portFile };
  const app = createFakeTransferApp({
    env: {
      library: {
        scan: async () => Object.entries(files).map(([path, b]) => ({ path, size: b.length })),
        read: async (_device, path) => files[path]!,
      },
    },
    needs: async () => ({
      header: (b: Uint8Array) => headers.header(b),
      read: () => ({ error: 'none' }),
      of: () => null,
      fit: () => ({ each: [], set: null, line: '' }),
      keys: () => ({ repeat: null, shared: null, missing: null }),
    }),
  });
  const deps = (await app.installDeps('dev'))!;
  const listed = [...deps.services, ...deps.ports];
  expect(listed.map((f) => f.path)).toEqual(['services/machines.dks', 'ports/dev-1.12.dkport']);
  expect(listed.every((f) => f.hash.length > 0)).toBe(true);
});

test('a service that runs is never uploaded: a different file is told as held, the same file as running; one that does not run is replaced; a runtime that lists none leaves it to the card', async () => {
  const oldBytes = file(1, { provides: 'machines' });
  const newBytes = file(1, { provides: 'machines' });
  const machines = serviceFileOf(headers, 'machines', newBytes, fileHashHex(newBytes))!;
  const deps = {
    services: [machines],
    ports: [],
    runtimeIdentity: () => ({ version: 0x205, fingerprint: null, fw: null }),
    runtimeServices: new Set<number>(),
    needsOf: () => null,
  } as unknown as Deps;
  const there = { path: 'services/machines.dks', size: oldBytes.length, hash: fileHashHex(oldBytes) };
  const files = { 'modules/a.dkm': file(0, { needs: ['machines'] }), 'services/machines.dks': oldBytes };
  const run = async (running: { name: string; hash: string }[] | null) => {
    const card = fakeCard(files, [there], running);
    const events: { event: string }[] = [];
    await ensureNeededServices(card.s, headers, ['modules/a.dkm'], deps, (e) => events.push(e));
    return { puts: card.puts, events };
  };
  // it runs and no module on the card or loaded needs it: the list says so, not a guess from the modules
  const differs = await run([{ name: 'machines', hash: fileHashHex(oldBytes).slice(0, 8) }]);
  expect(differs.puts).toEqual([]);
  expect(differs.events).toContainEqual({
    event: 'held',
    id: 'machines',
    kind: 'service',
    path: 'services/machines.dks',
  });
  const same = await run([{ name: 'machines', hash: fileHashHex(newBytes).slice(0, 8) }]);
  expect(same.puts).toEqual([]);
  expect(same.events.map((e) => e.event)).not.toContain('held');
  // nothing runs under that name: the stale card file is replaced
  expect((await run([{ name: 'lfo', hash: '00000000' }])).puts).toEqual(['services/machines.dks']);
  expect((await run([])).puts).toEqual(['services/machines.dks']);
  // a runtime that does not list services: nothing is known to run
  expect((await run(null)).puts).toEqual(['services/machines.dks']);
});
