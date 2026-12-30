// The NodeHost (src/node/node-host.ts) over temp folders, small stand-in bridge programs and a stand-in control socket: the file rules
// of the Host (local.rs, library.rs), the MIDI and bulk bridges and the emulator RPC.
import assert from 'node:assert/strict';
import fs from 'node:fs';
import net from 'node:net';
import os from 'node:os';
import path from 'node:path';
import { afterAll, beforeAll, expect, test } from 'vitest';
import { createNodeHost, NodeHostUnsupported } from '../src/node/node-host.ts';

let dir: string;
const at = (...p: string[]) => path.join(dir, ...p);
const text = (b: ArrayBuffer) => Buffer.from(b).toString('utf8');

beforeAll(() => {
  dir = fs.mkdtempSync(path.join(os.tmpdir(), 'digi-node-host-'));
  fs.mkdirSync(at('samples/drums'), { recursive: true });
  fs.writeFileSync(at('samples/kick.wav'), 'KICK');
  fs.writeFileSync(at('samples/drums/snare.wav'), 'SNARE!');
  fs.writeFileSync(at('samples/.DS_Store'), 'x');
  fs.writeFileSync(at('secret.txt'), 'outside');
  fs.symlinkSync(at('secret.txt'), at('samples/escape.txt'));
  fs.mkdirSync(at('out/modules/dt2/acme'), { recursive: true });
  fs.writeFileSync(at('out/modules/dt2/acme/synth.dkm'), 'SYNTH');
  fs.writeFileSync(at('out/modules/dt2/notes.txt'), 'not a module');
  fs.mkdirSync(at('apps/web/public'), { recursive: true });
  fs.writeFileSync(at('apps/web/public/patchkit.wasm'), 'WASM');
});

afterAll(() => fs.rmSync(dir, { recursive: true, force: true }));

test('fs lists one level, folders first, without dot files and links that leave the folder', async () => {
  const host = createNodeHost({ root: dir });
  expect(await host.fs.list(at('samples'), '')).toEqual([
    { name: 'drums', kind: 'folder', size: 0 },
    { name: 'kick.wav', kind: 'file', size: 4 },
  ]);
  expect(await host.fs.list(at('samples'), 'drums')).toEqual([{ name: 'snare.wav', kind: 'file', size: 6 }]);
});

test('fs reads a file or its head and refuses paths outside the folder', async () => {
  const host = createNodeHost({ root: dir });
  assert.equal(text(await host.fs.read(at('samples'), 'drums/snare.wav', null)), 'SNARE!');
  assert.equal(text(await host.fs.read(at('samples'), 'drums/snare.wav', 3)), 'SNA');
  await expect(host.fs.read(at('samples'), '../secret.txt', null)).rejects.toThrow(/not a path inside/);
  await expect(host.fs.read(at('samples'), 'escape.txt', null)).rejects.toThrow(/not a path inside/);
  await expect(host.fs.read(at('samples'), '', null)).rejects.toThrow(/no file named/);
  await expect(host.fs.list(at('samples'), 'a//b')).rejects.toThrow(/not a path inside/);
});

test('dialogs and the app commands are unsupported; saves go to the output folder only when one is given', async () => {
  const host = createNodeHost({ root: dir });
  await expect(host.fs.pickFolder({ start: null })).rejects.toBeInstanceOf(NodeHostUnsupported);
  await expect(host.emu.launch()).rejects.toBeInstanceOf(NodeHostUnsupported);
  expect(host.emu.inApp()).toBe(false);
  await expect(host.fs.saveLog(new Uint8Array([1]), 'x.txt')).rejects.toBeInstanceOf(NodeHostUnsupported);
  const out = createNodeHost({ root: dir, outDir: at('saved') });
  const file = await out.fs.saveLog(new Uint8Array([65, 66]), 'log.txt');
  assert.ok(file);
  assert.equal(fs.readFileSync(file, 'utf8'), 'AB');
  await expect(out.fs.saveLog(new Uint8Array(), '../x')).rejects.toThrow(/not a file name/);
});

test('the library lists .dkm files by path, reads them and checks the names', async () => {
  const lib = createNodeHost({ root: dir }).library;
  expect(await lib.scan('dt2')).toEqual([{ path: 'acme/synth.dkm', size: 5 }]);
  expect(await lib.scan('dn2')).toEqual([]);
  await expect(lib.scan('../x')).rejects.toThrow(/not a device id/);
  assert.equal(text(await lib.read('dt2', 'acme/synth.dkm')), 'SYNTH');
  await expect(lib.read('dt2', 'acme/../../x.dkm')).rejects.toThrow(/not a library file/);
  await expect(lib.read('dt2', 'notes.txt')).rejects.toThrow(/not a library file/);
});

test('the wasm files come from the checkout, and a missing one names the build', async () => {
  const fw = createNodeHost({ root: dir }).firmware;
  assert.equal(text(await fw.patchkitWasm()), 'WASM');
  await expect(fw.sampleWasm()).rejects.toThrow(/mise run wasm:patchkit/);
});

test('a missing bridge binary says which one', async () => {
  const host = createNodeHost({ root: dir, dkmidiBin: at('nope') });
  await expect(host.ports.midi.ports()).rejects.toThrow(/no dkmidi binary at/);
  await expect(createNodeHost({ root: dir }).ports.bulk.list()).rejects.toThrow(/no dkbulk binary given/);
});

test('the emulator RPC goes over the control socket, and without one it says so', async () => {
  const sock = at('c.sock');
  const server = net.createServer((conn) => {
    let buf = '';
    conn.setEncoding('utf8');
    conn.on('data', (chunk: string) => {
      buf += chunk;
      for (let nl = buf.indexOf('\n'); nl >= 0; nl = buf.indexOf('\n')) {
        const req = JSON.parse(buf.slice(0, nl));
        buf = buf.slice(nl + 1);
        const result = req.method === 'hello' ? { schema_version: 1 } : { method: req.method, params: req.params };
        conn.write(`${JSON.stringify({ jsonrpc: '2.0', id: req.id, result })}\n`);
      }
    });
  });
  await new Promise<void>((r) => server.listen(sock, r));
  const host = createNodeHost({ root: dir, socket: sock });
  try {
    expect(await host.rpc.call('status', { a: 1 }, 7)).toEqual({ method: 'status', params: { a: 1 } });
  } finally {
    await host.close();
    server.close();
  }
  await expect(createNodeHost({ root: dir }).rpc.call('status')).rejects.toThrow(/no control socket/);
});
