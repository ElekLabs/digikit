import { execFileSync } from 'node:child_process';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { test } from 'vitest';
import { compileHost } from './host-c.ts';

/** The handlers of the Workbench queries over the module's own C and the fake byte store and sequencer: paging, set, a repeat, a stale revision, an index out of range, a short value list. */
test('the query handlers map the settings and the state to the generated messages', () => {
  const directory = fs.mkdtempSync(path.join(os.tmpdir(), 'mantra-'));
  try {
    const binary = path.join(directory, 'queries');
    compileHost(binary, 'queries-driver.c', ['mantra.c', 'driven_track.c', 'mantra_queries.c', 'generators.c', 'name_hash.c', 'track_value.c', 'track_settings.c']);
    execFileSync(binary, { timeout: 120_000 });
  } finally {
    fs.rmSync(directory, { recursive: true, force: true });
  }
});
