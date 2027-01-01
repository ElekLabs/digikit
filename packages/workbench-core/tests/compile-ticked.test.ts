// Compile on install (src/transfer/compile-ticked.ts): only the ticked source modules are compiled, a compile error leaves that module out with its log.
import assert from 'node:assert/strict';
import { test } from 'vitest';
import { CompileError } from '../src/library/module-compiler.ts';
import {
  libraryModule,
  mergeView,
  uncompiledModule,
  type TransferEvent,
  type TransferView,
} from '../src/modules/dktransfer.ts';
import type { LibraryFile } from '../src/transfer/env.ts';
import { storageLine } from '../src/transfer/transfer-core.ts';
import { compileTicked } from '../src/transfer/compile-ticked.ts';
import { dkm, headers } from './library-fixtures.ts';

const source = (id: string) => ({ id, version: '0.1.0', group: 'Machines' as const, needs: [], requires: [] });
const files: LibraryFile[] = [
  { path: 'em/a.dkm', size: 0, uncompiled: source('em/a') },
  { path: 'em/b.dkm', size: 0, uncompiled: source('em/b') },
  { path: 'em/bad.dkm', size: 0, uncompiled: source('em/bad') },
];

async function run(ids: string[]) {
  const listed = [
    uncompiledModule(source('em/a')),
    uncompiledModule(source('em/b')),
    uncompiledModule(source('em/bad')),
    (await libraryModule(headers, dkm('em/built')))!,
  ];
  const read: string[] = [];
  const events: TransferEvent[] = [];
  const out = await compileTicked(
    listed,
    files,
    ids,
    async (path) => {
      read.push(path);
      if (path === 'em/bad.dkm') throw new CompileError('x.c:1: error: bad');
      return dkm(path.replace('.dkm', ''));
    },
    headers,
    () => null,
    (e) => events.push(e),
  );
  return { ...out, read, events };
}

test('only the ticked source modules are compiled; the rest of the library is left as listed', async () => {
  const { library, failed, read, events } = await run(['em/a', 'em/built']);
  assert.deepEqual(read, ['em/a.dkm']);
  assert.deepEqual(events, [
    { event: 'build', id: 'em/a' },
    { event: 'built', id: 'em/a', done: 1, total: 1 },
  ]);
  assert.deepEqual(failed, []);
  const byId = new Map(library.map((m) => [m.id, m]));
  assert.ok(byId.get('em/a')!.bytes?.length, 'the ticked one has its .dkm');
  assert.ok(byId.get('em/b')!.uncompiled, 'the unticked one is still a row');
  assert.equal(library.length, 4);
});

test('a module that does not compile is told with its log and left out, and the others go on', async () => {
  const { library, failed, events } = await run(['em/bad', 'em/b']);
  assert.deepEqual(failed, ['em/bad']);
  assert.deepEqual(events, [
    { event: 'build', id: 'em/b' },
    { event: 'build', id: 'em/bad' },
    // the one that fails ends first: the other one still reads its .dkm header
    { event: 'compile-failed', id: 'em/bad', log: 'x.c:1: error: bad', done: 1, total: 2 },
    { event: 'built', id: 'em/b', done: 2, total: 2 },
  ]);
  assert.ok(library.find((m) => m.id === 'em/b')!.bytes?.length);
  assert.ok(library.find((m) => m.id === 'em/bad')!.uncompiled);
});

test('an error that is not a compile error is thrown', async () => {
  const listed = [uncompiledModule(source('em/a'))];
  await assert.rejects(
    compileTicked(
      listed,
      files,
      ['em/a'],
      async () => Promise.reject(new Error('the worker died')),
      headers,
      () => null,
      () => {},
    ),
    /the worker died/,
  );
});

/** A compile of both modules whose reads the test ends by hand; a read fails when its signal aborts. */
function held(signal?: AbortSignal) {
  const reads = new Map<string, { end(): void; fail(e: Error): void }>();
  const events: TransferEvent[] = [];
  const out = compileTicked(
    [uncompiledModule(source('em/a')), uncompiledModule(source('em/b'))],
    files,
    ['em/a', 'em/b'],
    (path, stop) =>
      new Promise((resolve, reject) => {
        stop.addEventListener('abort', () => reject(stop.reason), { once: true });
        reads.set(path, { end: () => resolve(dkm(path.replace('.dkm', ''))), fail: reject });
      }),
    headers,
    () => null,
    (e) => events.push(e),
    signal,
  );
  return { out, reads, events };
}

test('all compiles are asked at once; the listed order is kept when they end in reverse', async () => {
  const { out, reads, events } = held();
  assert.equal(reads.size, 2);
  reads.get('em/b.dkm')!.end();
  reads.get('em/a.dkm')!.end();
  assert.deepEqual(
    (await out).library.map((m) => m.id),
    ['em/a', 'em/b'],
  );
  assert.deepEqual(
    events.filter((e) => e.event === 'built').map((e) => [e.id, e.done, e.total]),
    [
      ['em/b', 1, 2],
      ['em/a', 2, 2],
    ],
  );
});

test('an abort, and an error of one compile, end the others and are thrown', async () => {
  const stop = new AbortController();
  const stopped = held(stop.signal);
  stop.abort(new Error('stopped'));
  await assert.rejects(stopped.out, /stopped/);

  const broken = held();
  broken.reads.get('em/a.dkm')!.fail(new Error('the worker died'));
  await assert.rejects(broken.out, /the worker died/);
  assert.equal(
    broken.events.some((e) => e.event === 'built'),
    false,
  );
});

test('sizes: a source module has none before a build, and the device row shows the card file size', () => {
  const src = { ...uncompiledModule(source('em/a')), path: 'modules/machines/em-a.dkm' };
  assert.equal(src.file_size, 0);
  assert.equal(uncompiledModule({ ...source('em/a'), size: 1500 }).file_size, 1500);
  const head = dkm('em/a');
  headers.derive(head, head, { size: 2724 });
  const read = { [src.path]: { head } };
  const view = mergeView(headers, [src], [{ path: src.path, size: 2724, hash: 'h' }], [], null, read);
  const row = view.modules[0]!;
  assert.equal(row.file_size, 0);
  assert.equal(row.card_size, 2724);
  assert.match(
    storageLine({ ...(view as unknown as TransferView), usage: undefined, free_bytes: 0 }),
    /^Modules: 1 file, 2\.7 KiB/,
  );
});
