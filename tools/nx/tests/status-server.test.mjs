// The dashboard server's routes over a fake sampler on an ephemeral loopback port.
import fs from 'node:fs';
import http from 'node:http';
import os from 'node:os';
import path from 'node:path';
import { afterEach, describe, expect, it, vi } from 'vitest';
import { HOST, createHandler, listen, parseMinutes } from '../status/server.mjs';

const open = [];
afterEach(async () => {
  for (const s of open.splice(0)) {
    s.closeAllConnections?.();
    await new Promise((resolve) => s.close(resolve));
  }
});

const fakeSampler = () => {
  const listeners = new Set();
  return {
    asked: [],
    latest: () => ({ at: 1, why: 'x' }),
    history(minutes) {
      this.asked.push(minutes);
      return { samples: [], minutes };
    },
    subscribe: (fn) => {
      listeners.add(fn);
      return () => listeners.delete(fn);
    },
    emit: (s) => listeners.forEach((fn) => fn(s)),
    listeners,
  };
};

const start = async (sampler, webDir) => {
  const server = http.createServer(createHandler({ sampler, webDir }));
  open.push(server);
  await new Promise((resolve) => server.listen(0, HOST, resolve));
  return `http://${HOST}:${server.address().port}`;
};

describe('status server', () => {
  it('clamps the history window to 1..240 minutes with 30 as the default', () => {
    expect([undefined, 'x', '0', '-3', '5', '60', '240', '600', '2.5'].map(parseMinutes)).toEqual([
      30, 30, 30, 30, 5, 60, 240, 240, 30,
    ]);
  });

  it('serves the snapshot, the history window, static files from the web dir only, and refuses writes', async () => {
    const dir = fs.mkdtempSync(path.join(os.tmpdir(), 'status-web-'));
    fs.writeFileSync(path.join(dir, 'index.html'), '<p>hi</p>');
    fs.writeFileSync(path.join(dir, 'secret.txt'), 'no');
    const sampler = fakeSampler();
    const base = await start(sampler, dir);
    expect(await (await fetch(`${base}/api/snapshot`)).json()).toEqual({ at: 1, why: 'x' });
    expect(await (await fetch(`${base}/api/history?minutes=5`)).json()).toEqual({ samples: [], minutes: 5 });
    expect(sampler.asked).toEqual([5]);
    const page = await fetch(base);
    expect(page.headers.get('content-type')).toContain('text/html');
    expect(await page.text()).toBe('<p>hi</p>');
    expect((await fetch(`${base}/secret.txt`)).status).toBe(404);
    expect((await fetch(`${base}/..%2Fserver.mjs`)).status).toBe(404);
    expect((await fetch(`${base}/api/snapshot`, { method: 'POST' })).status).toBe(405);
    fs.rmSync(dir, { recursive: true });
  });

  it('answers 503 before the first sample', async () => {
    const base = await start({ ...fakeSampler(), latest: () => undefined });
    expect((await fetch(`${base}/api/snapshot`)).status).toBe(503);
  });

  it('streams each new sample as a server-sent event and unsubscribes when the client leaves', async () => {
    const sampler = fakeSampler();
    const base = await start(sampler);
    const controller = new AbortController();
    const res = await fetch(`${base}/api/stream`, { signal: controller.signal });
    expect(res.headers.get('content-type')).toContain('text/event-stream');
    const reader = res.body.getReader();
    await reader.read(); // ": connected"
    sampler.emit({ at: 42 });
    const { value } = await reader.read();
    expect(new TextDecoder().decode(value)).toBe('data: {"at":42}\n\n');
    controller.abort();
    await vi.waitFor(() => expect(sampler.listeners.size).toBe(0));
  });

  it('takes the first free port of the range and fails on a taken explicit port', async () => {
    // two neighbouring ports from the OS: the first held, the second free (another run may hold the neighbour of a port, so look again)
    const busy = http.createServer();
    open.push(busy);
    let taken;
    for (;;) {
      await new Promise((resolve) => busy.listen(0, HOST, resolve));
      taken = busy.address().port;
      const probe = http.createServer();
      const free = await new Promise((resolve) => {
        probe.once('error', () => resolve(false));
        probe.listen(taken + 1, HOST, () => probe.close(() => resolve(true)));
      });
      if (free) break;
      await new Promise((resolve) => busy.close(resolve));
    }
    const found = await listen(() => {}, undefined, { from: taken, to: taken + 1 });
    open.push(found.server);
    expect(found.port).toBe(taken + 1);
    await expect(listen(() => {}, taken)).rejects.toThrow(/EADDRINUSE/);
  });
});
