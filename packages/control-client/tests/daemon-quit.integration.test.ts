// Integration: a real node process stands in for the daemon (start-up of a process costs seconds under load, so this is not a unit case).
import assert from 'node:assert/strict';
import { chmodSync, mkdtempSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { test } from 'vitest';
import { supervisor } from '../src/index.ts';
import { spawnDaemon } from '../src/daemon/index.ts';

test('quit through the supervisor: closing a spawned daemon sends quit and waits for its exit', async () => {
  const dir = mkdtempSync(path.join(tmpdir(), 'digi-fake-bin-'));
  const script = (name: string, onQuit: string) => {
    const file = path.join(dir, name);
    writeFileSync(
      file,
      `#!${process.execPath}
const net = require('node:net'), fs = require('node:fs'), path = require('node:path');
const runDir = process.argv[process.argv.indexOf('--run-dir') + 1];
const socket = path.join(runDir, 'd.sock');
process.on('SIGTERM', () => {});
net.createServer((c) => {
  c.setEncoding('utf8');
  c.on('data', (t) => { for (const l of t.split('\\n').filter(Boolean)) {
    const r = JSON.parse(l);
    c.write(JSON.stringify({ jsonrpc: '2.0', id: r.id, result: r.method === 'hello' ? { schema_version: 1 } : {} }) + '\\n');
    if (r.method === 'quit') { ${onQuit} }
  } });
}).listen(socket, () => fs.writeFileSync(path.join(runDir, 'current.json'), JSON.stringify({ socket })));
`,
    );
    chmodSync(file, 0o755);
    return file;
  };
  const polite = await spawnDaemon({
    binary: script('polite', 'setTimeout(() => process.exit(0), 20);'),
    runDir: path.join(dir, 'a'),
  });
  await polite.close();
  assert.equal(supervisor.running(polite.process), false);
  assert.equal(polite.process.exitCode, 0, 'it left on its own after the quit');
});
