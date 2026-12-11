// The port globs of a device half (forDevice, OTHER_DEVICE_PORTS): its own device's ports stay in, every other device's are negated.
import { mkdirSync, mkdtempSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { expect, it } from 'vitest';
import { otherPortGlobs } from '../device-files.mjs';
import { forDevice, OTHER_DEVICE_PORTS } from '../device-test-keys.mjs';

const workspace = mkdtempSync(join(tmpdir(), 'other-ports-'));
mkdirSync(join(workspace, 'devices'));
for (const short of ['aa1', 'bb2', 'cc3'])
  writeFileSync(join(workspace, 'devices', `${short}.toml`), `[device]\nshort = "${short}"\n`);

it('a device takes the port globs of every other device and none of its own', () => {
  expect(otherPortGlobs('bb2', workspace)).toEqual(['ports/aa1-*/**/*', 'ports/cc3-*/**/*']);
});

it('forDevice expands the marker to negations of the other devices; the parent (null) has none', () => {
  const expanded = forDevice([OTHER_DEVICE_PORTS], 'bb2');
  expect(expanded.length).toBeGreaterThan(0);
  expect(expanded.every((g) => g.startsWith('!{workspaceRoot}/ports/'))).toBe(true);
  expect(expanded.some((g) => g.includes('/bb2-'))).toBe(false);
  expect(forDevice([OTHER_DEVICE_PORTS], null)).toEqual([]);
  expect(forDevice([OTHER_DEVICE_PORTS], undefined)).toEqual([]);
});
