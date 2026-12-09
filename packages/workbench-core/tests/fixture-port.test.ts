// The fixture port of the NodeHost (src/node/fixture-port.ts) against a stand-in for the `dsp-fixture` binary.
import { mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { afterAll, afterEach, beforeAll, describe, expect, it, vi } from 'vitest';
import { lazyFixturePort, spawnFixtureBridge } from '../src/node/fixture-port.ts';
import { createNodeHost } from '../src/node/node-host.ts';

// A stand-in for `dsp-fixture`: JSON lines in, JSON lines out.
const FAKE = `
const rl = require('node:readline').createInterface({ input: process.stdin });
let held;
rl.on('line', (line) => {
  const request = JSON.parse(line);
  const { id, params } = request;
  const method = request.method === 'rpc' ? params.method : request.method;
  const send = (r) => process.stdout.write(JSON.stringify({ id, ...r }) + '\\n');
  if (method === 'slow') held = send.bind(null, { ok: 'slow' });
  else if (method === 'fast') { send({ ok: 'fast' }); held?.(); }
  else if (method === 'publish_screen') send({ ok: params.run + '/failure.oled' });
  else if (method === 'prepare') send({ ok: { run: 'r', folder: '/f', kind: 'fx', os: '1', samplePool: false } });
  else if (method === 'bad') send({ error: 'no such run' });
  else if (method === 'capture_finish') send({ ok: { pcm_b64: Buffer.from([1, 2, 3, 4]).toString('base64') } });
  else if (method === 'publish_take') send({ ok: null, echo: params });
  else if (method === 'die') { console.error('boom detail'); process.exit(3); }
  else if (method === 'hang') {}
});
rl.on('close', () => { process.stderr.write('eof\\n'); process.exit(0); });
`;

let dir: string;
let script: string;
beforeAll(() => {
  dir = mkdtempSync(path.join(tmpdir(), 'fixture-port-'));
  script = path.join(dir, 'fake.cjs');
  writeFileSync(script, FAKE);
});
afterAll(() => rmSync(dir, { recursive: true, force: true }));

afterEach(() => vi.useRealTimers());

const start = () => spawnFixtureBridge({ command: [process.execPath, script], closeWaitMs: 2000 });
const call = (bridge: ReturnType<typeof start>, method: string) =>
  (bridge as unknown as { rpc(run: string, m: string): Promise<unknown> }).rpc('r', method);

describe('fixture port', () => {
  it('matches replies that arrive out of order', async () => {
    const bridge = start();
    const slow = call(bridge, 'slow');
    const fast = call(bridge, 'fast');
    expect(await fast).toBe('fast');
    expect(await slow).toBe('slow');
    await bridge.shutdown();
  });

  it('rejects with the error text and decodes capture PCM', async () => {
    const bridge = start();
    await expect(call(bridge, 'bad')).rejects.toThrow('no such run');
    expect(new Uint8Array(await bridge.captureFinish('r', 1, false))).toEqual(new Uint8Array([1, 2, 3, 4]));
    await bridge.shutdown();
  });

  it('rejects pending and later calls when the child exits, with its log tail', async () => {
    const bridge = start();
    const pending = call(bridge, 'hang');
    const dying = call(bridge, 'die');
    await expect(dying).rejects.toThrow(/code 3.*boom detail/s);
    await expect(pending).rejects.toThrow(/exited/);
    await expect(call(bridge, 'fast')).rejects.toThrow(/exited/);
    await bridge.shutdown();
  });

  it('ends stdin on shutdown so the child exits by itself', async () => {
    const bridge = start();
    await call(bridge, 'fast');
    // fake timers never advance, so the kill timer cannot fire: shutdown ends only if the child exits on EOF
    vi.useFakeTimers({ toFake: ['setTimeout', 'clearTimeout'] });
    await bridge.shutdown();
  });

  it('kills a child that ignores EOF after the bounded wait', async () => {
    const stubborn = path.join(dir, 'stubborn.cjs');
    writeFileSync(stubborn, 'process.stdin.resume(); process.stdin.on("end", () => setInterval(() => {}, 1000));');
    // the bounded wait runs on fake timers: it fires when the test says so, not after wall time
    vi.useFakeTimers({ toFake: ['setTimeout', 'clearTimeout'] });
    const bridge = spawnFixtureBridge({ command: [process.execPath, stubborn], closeWaitMs: 300 });
    const closed = bridge.shutdown();
    await vi.advanceTimersByTimeAsync(300);
    await closed;
  });

  it('publishes the failure screen and returns its path', async () => {
    const bridge = start();
    expect(await bridge.publishScreen('r')).toBe('r/failure.oled');
    await bridge.shutdown();
  });
});

// Real calls wait for the child's answer; only the fake-timer hang case reaches this limit.
const CALL_TIMEOUT_MS = 60_000;

describe('lazy fixture port', () => {
  it('respawns after the child died, and times out calls the binary never answers', async () => {
    let starts = 0;
    const send = (method: string) => port.rpc('r', method as never);
    const port = lazyFixturePort(() => {
      starts++;
      return { command: [process.execPath, script], closeWaitMs: 2000, callTimeoutMs: CALL_TIMEOUT_MS };
    });
    await port.prepare('acme/gain', 'dev-a');
    vi.useFakeTimers({ toFake: ['setTimeout', 'clearTimeout'] });
    const hung = expect(send('hang')).rejects.toThrow(/did not answer/);
    await vi.advanceTimersByTimeAsync(CALL_TIMEOUT_MS);
    await hung;
    vi.useRealTimers();
    await expect(send('die')).rejects.toThrow(/code 3/);
    await expect(send('fast')).rejects.toThrow(/exited/);
    expect(port.exited()).toBe(true);
    expect((await port.prepare('acme/gain', 'dev-a')).run).toBe('r');
    expect(starts).toBe(2);
    expect(await send('fast')).toBe('fast');
    await port.shutdown();
  });
});

describe('NodeHost target fixture', () => {
  it('has no port without a launcher', () => {
    expect(createNodeHost({ root: dir }).dspQuality).toBeUndefined();
  });

  it('starts the binary at the first prepare, for the device, and ends it on close', async () => {
    const devices: string[] = [];
    const host = createNodeHost({
      root: dir,
      dspFixture: (device) => {
        devices.push(device!);
        return { command: [process.execPath, script], closeWaitMs: 2000 };
      },
    });
    const port = host.dspQuality!.targetFixture!;
    expect(devices).toEqual([]);
    await expect(port.open('r', 'selected')).rejects.toThrow(/prepare/);
    expect((await port.prepare('acme/gain', 'dev-a')).run).toBe('r');
    expect(devices).toEqual(['dev-a']);
    await host.close();
  });
});
