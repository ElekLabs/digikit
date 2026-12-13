import { execFileSync } from 'node:child_process';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { test } from 'vitest';

/** The module's own C over fake SDK imports (a UI timer callback runs as the UI module, which the service refuses): a lane in the settings makes mantra own its track, the pass event publishes the generator's mask, a lane taken away releases the track. */
test('mantra owns the tracks its lanes name from its own lifecycle, and publishes the generator mask in each pass', () => {
  const directory = fs.mkdtempSync(path.join(os.tmpdir(), 'mantra-'));
  try {
    const binary = path.join(directory, 'lifecycle');
    const here = import.meta.dirname;
    const root = path.join(here, '../../../../..');
    const c = (name: string) => path.join(here, '../src/c', name);
    execFileSync('cc', [
      '-std=c11', '-Wall', '-Wextra', '-Werror',
      `-I${path.join(here, 'host')}`, `-I${path.join(here, '../build/gen')}`, `-I${path.join(root, 'sdk/include')}`,
      path.join(here, 'lifecycle-driver.c'),
      c('mantra_module.c'), c('mantra.c'), c('lanes.c'),
      c('generators/generators.c'), c('generators/spiral.c'), c('generators/gravity.c'),
      '-o', binary,
    ]);
    execFileSync(binary, { timeout: 120_000 });
  } finally {
    fs.rmSync(directory, { recursive: true, force: true });
  }
});
