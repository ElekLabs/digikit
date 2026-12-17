import { execFileSync } from 'node:child_process';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { test } from 'vitest';
import { compileHost } from './host-c.ts';

/** The module's own C over fake SDK imports: a track set on makes mantra own it, the pass event publishes the generator's mask, a track set off releases it, a track another module owns is reported, and the preview is what the following passes publish. */
test('mantra owns the tracks whose settings are on, and publishes the generator mask in each pass', () => {
  const directory = fs.mkdtempSync(path.join(os.tmpdir(), 'mantra-'));
  try {
    const binary = path.join(directory, 'lifecycle');
    compileHost(binary, 'lifecycle-driver.c', ['mantra.c', 'driven_track.c', 'generators.c', 'name_hash.c', 'track_value.c', 'track_settings.c']);
    execFileSync(binary, { timeout: 120_000 });
  } finally {
    fs.rmSync(directory, { recursive: true, force: true });
  }
});
