import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { afterEach, beforeEach, describe, expect, it } from 'vitest';
import { planFiles, stale } from '../coverage/line-tables.ts';

let root: string;
beforeEach(() => {
  root = fs.mkdtempSync(path.join(os.tmpdir(), 'cov-lines-'));
});
afterEach(() => fs.rmSync(root, { recursive: true, force: true }));

const put = (rel: string, content: unknown) => {
  const file = path.join(root, rel);
  fs.mkdirSync(path.dirname(file), { recursive: true });
  fs.writeFileSync(file, JSON.stringify(content));
  return file;
};
const plan = (sha: string) => ({ output: { syx_sha256: sha } });

describe('plans of the images a test ran on', () => {
  it('finds the image of a test with its own module set in the session cache, not only the listed images', () => {
    const listed = put('dist/bytes/images/dn2/rt.plan.json', plan('aaaaaaaa11'));
    const session = put('dist/session-cache/3c0f32b3bd28/dn2-0/runtime-dn2.plan.json', plan('c8ba27b553'));
    const found = planFiles(root);
    expect(found.get('aaaaaaaa')).toBe(listed);
    expect(found.get('c8ba27b5')).toBe(session);
  });

  it('finds the plan of a session without a key (dist/session-cache/<device>-<n>)', () => {
    const plain = put('dist/session-cache/st-2/runtime-st.plan.json', plan('0bace7fc99'));
    expect(planFiles(root).get('0bace7fc')).toBe(plain);
  });

  it('takes the plan the recorder copied beside the raw files before any in the run directories', () => {
    put('dist/session-cache/dt2-0/runtime-dt2.plan.json', plan('6f943c42aa'));
    const copy = put('dist/coverage/x/dt2/ship-6f943c42.plan.json', plan('6f943c42aa'));
    expect(planFiles(root, [path.dirname(copy)]).get('6f943c42')).toBe(copy);
  });

  it('is empty when nothing was built', () => {
    expect(planFiles(root).size).toBe(0);
  });
});

describe('module line tables', () => {
  const maps = () => path.join(root, 'dist/modules');
  const table = () => path.join(root, 'lines/core-services-fx.lines.json');

  it('is stale when it is missing', () => {
    expect(stale(table(), 'core/services/fx', maps())).toBe(true);
  });

  it('is stale when the module was packed after the table was made, and fresh otherwise', () => {
    put('lines/core-services-fx.lines.json', {});
    const map = put('dist/modules/dn2/fx.addrmap.json', {});
    const t = fs.statSync(table()).mtimeMs / 1000;
    fs.utimesSync(map, t - 10, t - 10);
    expect(stale(table(), 'core/services/fx', maps())).toBe(false);
    fs.utimesSync(map, t + 10, t + 10);
    expect(stale(table(), 'core/services/fx', maps())).toBe(true);
  });
});

describe('line table of a module with objects per device', () => {
  it('reads the table of the device when the module has one, else the one table', async () => {
    const { linesFileOf } = await import('../coverage/device-lines.ts');
    const dir = path.join(root, 'lines');
    put('lines/core-services-machines.lines.json', {});
    expect(linesFileOf(dir, 'core/services/machines', 'dn2')).toBe(path.join(dir, 'core-services-machines.lines.json'));
    const st = put('lines/core-services-machines.st.lines.json', {});
    expect(linesFileOf(dir, 'core/services/machines', 'st')).toBe(st);
    expect(linesFileOf(dir, 'core/services/machines', 'dn2')).toBe(path.join(dir, 'core-services-machines.lines.json'));
  });
});
