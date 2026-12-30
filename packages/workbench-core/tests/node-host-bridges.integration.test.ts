// The MIDI and bulk bridges against stand-in programs: a real child process across the stdin/stdout seam,
// so it runs at the integration level (a loaded machine starts node slowly).
import assert from 'node:assert/strict';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { afterAll, beforeAll, expect, test } from 'vitest';
import { createNodeHost } from '../src/node/node-host.ts';

let dir: string;
const at = (...p: string[]) => path.join(dir, ...p);

/** A program that stands in for a bridge binary. */
function program(name: string, source: string): string {
  const file = at(name);
  fs.writeFileSync(file, `#!/usr/bin/env node\n${source}`, { mode: 0o755 });
  return file;
}

beforeAll(() => {
  dir = fs.mkdtempSync(path.join(os.tmpdir(), 'digi-node-host-bridge-'));
});

afterAll(() => fs.rmSync(dir, { recursive: true, force: true }));

test('the MIDI bridge: ports, then whole messages out and back', async () => {
  const bin = program(
    'dkmidi',
    `const [cmd] = process.argv.slice(2);
if (cmd === 'ports') console.log('Fake A\\nFake B');
else { process.stdin.on('data', (d) => process.stdout.write(d)); process.stdin.on('end', () => process.exit(0)); }`,
  );
  const { midi } = createNodeHost({ root: dir, dkmidiBin: bin }).ports;
  expect(await midi.ports()).toEqual(['Fake A', 'Fake B']);
  await midi.open('Fake A');
  const msg = Uint8Array.from([0xf0, 0x7d, 1, 2, 3, 0xf7]);
  await midi.send(msg);
  expect(new Uint8Array(await midi.recv(2000))).toEqual(msg);
  // nothing more arrives: the wait ends at its time with an empty buffer, and `cancel` ends it at once
  expect((await midi.recv(50)).byteLength).toBe(0);
  const long = midi.recv(60000);
  await midi.cancel();
  expect((await long).byteLength).toBe(0);
  await midi.close();
  await expect(midi.send(msg)).rejects.toThrow(/no MIDI port is open/);
});

test('the bulk list fails on a line without an id and a name instead of listing an interface with none', async () => {
  const bin = program('dkbulk-bad', "process.stdout.write('1:2\\tPair\\tx\\t\\nnotabs\\n');");
  await expect(createNodeHost({ root: dir, dkbulkBin: bin }).ports.bulk.list()).rejects.toThrow(
    /malformed line "notabs"/,
  );
});

test('the bulk bridge: the list marks the OUT-only interfaces and an OUT-only link writes frames to the bridge', async () => {
  const sink = at('bulk-out.bin');
  const bin = program(
    'dkbulk',
    `const fs = require('node:fs');
const args = process.argv.slice(2);
if (args[0] === 'list') process.stdout.write('1:2\\tPair\\tx\\t\\n3:4\\tAudio\\tx\\tout-only\\n');
else { process.stdin.on('data', (d) => fs.appendFileSync(${JSON.stringify(sink)}, d)); process.stdin.on('end', () => process.exit(0)); }`,
  );
  const { bulk } = createNodeHost({ root: dir, dkbulkBin: bin }).ports;
  expect(await bulk.list()).toEqual([
    { id: '1:2', name: 'Pair', out_only: false },
    { id: '3:4', name: 'Audio', out_only: true },
  ]);
  await bulk.openOutOnly('3:4');
  await bulk.sendOutOnly(Uint8Array.from([1, 2, 3]));
  await bulk.closeOutOnly();
  assert.deepEqual([...fs.readFileSync(sink)], [1, 2, 3]);
  await expect(bulk.sendOutOnly(new Uint8Array(1))).rejects.toThrow(/no OUT-only link/);
});
