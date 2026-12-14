import assert from 'node:assert/strict';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { test } from 'vitest';
import { spawnDaemon } from '../src/daemon/daemon.ts';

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
      // the spawn is aborted once the daemon has recorded its arguments
      const controller = new AbortController();
      const spawned = assert.rejects(
        spawnDaemon({ binary, runDir: path.join(dir, 'run'), exitWithParent, signal: controller.signal }),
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
