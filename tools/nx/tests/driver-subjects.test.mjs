import { describe, expect, it } from 'vitest';
import { driverSubjectsOf, withoutDriver } from '../device-test-keys.mjs';

const BULK = 'packages/dk-session/src/bulk.ts';

describe('driverSubjectsOf', () => {
  it('lists the declared driver files once, across records', () => {
    const recs = [{ driverSubjects: [BULK] }, { driverSubjects: [BULK, 'packages/dk-session/src/bulk-select.ts'] }, {}];
    expect(driverSubjectsOf(recs)).toEqual([BULK, 'packages/dk-session/src/bulk-select.ts']);
  });

  it('keeps a declared file that withoutDriver drops from the closure', () => {
    expect(withoutDriver([`{workspaceRoot}/${BULK}`])).toEqual([]);
    expect(driverSubjectsOf([{ driverSubjects: [BULK] }])).toEqual([BULK]);
  });

  it('declares nothing for a record without driverSubjects', () => {
    expect(driverSubjectsOf([{ files: ['a.device.test.ts'] }])).toEqual([]);
  });

  it('fails on a path outside the driver roots', () => {
    expect(() => driverSubjectsOf([{ files: ['a'], driverSubjects: ['tools/nx/gate.mjs'] }])).toThrow(/driver root/);
  });

  it('fails on a missing file and on a malformed list', () => {
    expect(() => driverSubjectsOf([{ driverSubjects: ['packages/dk-session/src/nope.ts'] }])).toThrow(/does not exist/);
    expect(() => driverSubjectsOf([{ driverSubjects: BULK }])).toThrow(/list of file paths/);
  });
});
