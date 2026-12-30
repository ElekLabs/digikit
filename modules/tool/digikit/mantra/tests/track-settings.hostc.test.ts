import { execFileSync } from 'node:child_process';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { test } from 'vitest';
import { compileHost } from './host-c.ts';

test('the stored settings of each track: the format, unreadable values, ranges, and the rules of a set', () => {
  const directory = fs.mkdtempSync(path.join(os.tmpdir(), 'mantra-'));
  try {
    const binary = path.join(directory, 'track-settings');
    compileHost(binary, 'track-settings-driver.c', ['generators.c', 'name_hash.c', 'track_value.c', 'track_settings.c']);
    execFileSync(binary, { timeout: 120_000 });
  } finally {
    fs.rmSync(directory, { recursive: true, force: true });
  }
});
