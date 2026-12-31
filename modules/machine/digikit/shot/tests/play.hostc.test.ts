import path from 'node:path';
import { buildCHarness } from '@digi/test-support/c-harness';
import { test } from 'vitest';

test('an old loop switches to the new one on a turn of PLAY, LOOP or XFD, and every other mode stays', () => {
  const module = path.join(import.meta.dirname, '..');
  buildCHarness({ sources: [path.join(module, 'tests/play-host.c'), path.join(module, 'src/shot_play.c')], includes: [path.join(module, 'src')] }).run({ timeoutMs: 10_000 });
}, 40_000);
