import assert from 'node:assert/strict';
import fs from 'node:fs';
import net from 'node:net';
import os from 'node:os';
import path from 'node:path';
import { test } from 'vitest';
import { connect, RpcError, spawnDaemon, type EmuEvent } from '../src/index.ts';

type Handler = (method: string, params: any, reply: (msg: object) => void) => void;

/**
 * `serial` models the daemon: a connection's next request line is read only after the previous one was answered. `connections`
 * lists the methods each connection received, in order.
 */
async function fakeServer(handler: Handler, { serial = false }: { serial?: boolean } = {}) {
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), 'digi-ts-'));
  const sock = path.join(dir, 't.sock');
  const connections: string[][] = [];
  const server = net.createServer((conn) => {
    const seen: string[] = [];
    connections.push(seen);
    const lines: string[] = [];
    let buf = '';
    let busy = false;
    const next = () => {
      while (!busy && lines.length > 0) {
        const req = JSON.parse(lines.shift() as string);
        seen.push(req.method);
        busy = serial;
        const reply = (msg: object) => {
          conn.write(`${JSON.stringify({ jsonrpc: '2.0', id: req.id, ...msg })}\n`);
          busy = false;
          next();
        };
        if (req.method === 'hello') reply({ result: { schema_version: 1 } });
        else handler(req.method, req.params, reply);
      }
    };
    conn.setEncoding('utf8');
    conn.on('data', (chunk: string) => {
      buf += chunk;
      let nl: number;
      while ((nl = buf.indexOf('\n')) >= 0) {
        lines.push(buf.slice(0, nl));
        buf = buf.slice(nl + 1);
      }
      next();
    });
  });
  await new Promise<void>((r) => server.listen(sock, r));
  return {
    sock,
    connections,
    close: () => {
      server.close();
      fs.rmSync(dir, { recursive: true, force: true });
    },
  };
}

test('call returns the result and maps errors', async () => {
  const srv = await fakeServer((method, params, reply) => {
    if (method === 'step') reply({ result: { icount: params.instructions } });
    else reply({ error: { code: 6, message: 'guest fault', data: { pc: 1 } } });
  });
  const c = await connect(srv.sock);
  assert.deepEqual(await c.step(5), { icount: 5 });
  await assert.rejects(c.status(), (e: unknown) => {
    assert.ok(e instanceof RpcError);
    assert.equal(e.code, 6);
    assert.deepEqual(e.data, { pc: 1 });
    return true;
  });
  c.close();
  srv.close();
});

test('frameHash asks for hash without data', async () => {
  let seen: unknown;
  const srv = await fakeServer((_m, params, reply) => {
    seen = params;
    reply({ result: { revision: 1, sha256: 'ab' } });
  });
  const c = await connect(srv.sock);
  assert.equal(await c.frameHash(), 'ab');
  assert.deepEqual(seen, { hash: true, data: false });
  c.close();
  srv.close();
});

test('event notifications are buffered, bounded, and iterable', async () => {
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), 'digi-ts-'));
  const sock = path.join(dir, 'e.sock');
  const server = net.createServer((conn) => {
    conn.setEncoding('utf8');
    conn.on('data', (chunk: string) => {
      for (const line of chunk.split('\n').filter(Boolean)) {
        const req = JSON.parse(line);
        const result = req.method === 'hello' ? { schema_version: 1 } : {};
        if (req.method === 'events.subscribe') {
          for (let i = 0; i < 5; i++) {
            conn.write(`${JSON.stringify({ jsonrpc: '2.0', method: 'event', params: { kind: 'mode', i } })}\n`);
          }
          conn.write(`${JSON.stringify({ jsonrpc: '2.0', method: 'event', params: { kind: 'lagged', n: 2 } })}\n`);
        }
        conn.write(`${JSON.stringify({ jsonrpc: '2.0', id: req.id, result })}\n`);
      }
    });
  });
  await new Promise<void>((r) => server.listen(sock, r));
  const c = await connect(sock, { maxBufferedEvents: 3 });
  await c.eventsSubscribe();
  const got: EmuEvent[] = [];
  const abort = new AbortController();
  for await (const ev of c.events(abort.signal)) {
    got.push(ev);
    if (got.length === 3) abort.abort();
  }
  assert.equal(c.dropped, 3);
  assert.deepEqual(
    got.map((e) => e.kind),
    ['mode', 'mode', 'lagged'],
  );
  c.close();
  server.close();
  fs.rmSync(dir, { recursive: true, force: true });
});

test('pending calls reject when the server closes', async () => {
  const srv = await fakeServer(() => {});
  const c = await connect(srv.sock);
  const p = c.status();
  srv.close();
  c.close();
  await assert.rejects(p);
});

test('status carries the typed CPU load', async () => {
  const load = {
    window_s: 1.2,
    cf: { model_pct: 62.1, real_pct: 40.2, real_high_pct: 57.0 },
    dsp: { busy_per_block: 334529, model_pct: 50.2, real_pct: 57.1, real_high_pct: 66.5 },
  };
  const srv = await fakeServer((_m, _p, reply) => reply({ result: { cf: {}, heartbeat: {}, load } }));
  const c = await connect(srv.sock);
  const status = await c.status();
  assert.equal(status.load?.cf.real_pct, 40.2);
  assert.equal(status.load?.dsp?.real_high_pct, 66.5);
  c.close();
  srv.close();
});

test('abort closes a connection whose hello handshake never replies', { timeout: 1000 }, async () => {
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), 'digi-abort-'));
  const sock = path.join(dir, 'hello.sock');
  let accepted!: () => void;
  const connected = new Promise<void>((resolve) => {
    accepted = resolve;
  });
  const server = net.createServer((conn) => {
    conn.on('data', () => accepted());
  });
  await new Promise<void>((resolve) => server.listen(sock, resolve));
  const controller = new AbortController();
  try {
    const pending = connect(sock, { signal: controller.signal });
    const rejected = assert.rejects(pending, { name: 'AbortError' });
    await connected;
    controller.abort();
    await rejected;
    await new Promise<void>((resolve) => server.close(() => resolve()));
  } finally {
    server.close();
    fs.rmSync(dir, { recursive: true, force: true });
  }
});

test('spawnDaemon gives up on a daemon that never opens its socket and stops the child', async () => {
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), 'digi-ts-'));
  const binary = path.join(dir, 'silent-daemon');
  fs.writeFileSync(binary, '#!/bin/sh\nexec sleep 30\n', { mode: 0o755 });
  try {
    await assert.rejects(
      spawnDaemon({ binary, runDir: path.join(dir, 'run'), timeoutMs: 300 }),
      /did not open its socket .* within 300 ms/,
    );
  } finally {
    fs.rmSync(dir, { recursive: true, force: true });
  }
});

test('spawnDaemon ties the daemon to its parent unless told not to', async () => {
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), 'digi-ts-'));
  const binary = path.join(dir, 'echo-daemon');
  // records its arguments and whether stdin is a pipe (not /dev/null), publishes the record by rename, then never opens a socket
  fs.writeFileSync(
    binary,
    `#!/bin/sh\necho "$@" > "$0.tmp"\n[ -c /dev/stdin ] || echo pipe >> "$0.tmp"\nmv "$0.tmp" "$0.args"\nexec sleep 30\n`,
    { mode: 0o755 },
  );
  try {
    for (const exitWithParent of [undefined, false]) {
      fs.rmSync(`${binary}.args`, { force: true });
      // no timeout of its own: the spawn is aborted once the daemon has recorded its arguments
      const controller = new AbortController();
      const spawned = assert.rejects(
        spawnDaemon({ binary, runDir: path.join(dir, 'run'), timeoutMs: 0, exitWithParent, signal: controller.signal }),
      );
      while (!fs.existsSync(`${binary}.args`)) await new Promise((resolve) => setTimeout(resolve, 5));
      controller.abort();
      await spawned;
      const args = fs.readFileSync(`${binary}.args`, 'utf8');
      assert.equal(args.includes('--exit-with-stdin'), exitWithParent !== false);
      assert.equal(args.includes('pipe'), exitWithParent !== false);
    }
  } finally {
    fs.rmSync(dir, { recursive: true, force: true });
  }
});

test('watchStatus and cancelJob are answered on a second connection while a step is pending', async () => {
  // A step holds every request behind it on its own connection, as in the daemon.
  const held: Array<(msg: object) => void> = [];
  const srv = await fakeServer(
    (method, _params, reply) => {
      if (method === 'step') held.push(reply);
      else if (method === 'job.cancel') {
        for (const release of held) release({ error: { code: 7, message: 'cancelled' } });
        reply({ result: {} });
      } else reply({ result: { epoch: 1, elapsed: 5 } });
    },
    { serial: true },
  );
  const c = await connect(srv.sock);
  const stepped = assert.rejects(c.step(1_000_000), (e: unknown) => e instanceof RpcError && e.code === 7);
  assert.deepEqual(await c.watchStatus(), { epoch: 1, elapsed: 5 });
  await c.cancelJob();
  await stepped;
  assert.deepEqual(srv.connections, [
    ['hello', 'step'],
    ['hello', 'status', 'job.cancel'],
  ]);
  c.close();
  srv.close();
});

test('after close, watchStatus and cancelJob reject without opening a connection', async () => {
  const srv = await fakeServer((_m, _p, reply) => reply({ result: { epoch: 1 } }));
  const c = await connect(srv.sock);
  c.close();
  await assert.rejects(c.watchStatus());
  await assert.rejects(c.cancelJob());
  assert.equal(srv.connections.length, 1);
  srv.close();
});
