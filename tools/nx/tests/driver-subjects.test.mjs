import { describe, expect, it } from 'vitest';
import { deviceInputs, driverSubjectsOf } from '../device-test-keys.mjs';

const BULK = 'packages/dk-session/src/bulk.ts';

describe('driverSubjectsOf', () => {
  it('lists the declared driver files once, across records', () => {
    const recs = [{ driverSubjects: [BULK] }, { driverSubjects: [BULK, 'packages/dk-session/src/bulk-select.ts'] }, {}];
    expect(driverSubjectsOf(recs)).toEqual([BULK, 'packages/dk-session/src/bulk-select.ts']);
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

describe('deviceInputs', () => {
  const BULK_INPUT = `{workspaceRoot}/${BULK}`;
  const recs = [{ files: ['usb.device.test.ts'], driverSubjects: [BULK] }];
  // the closure reaches the file itself, as a barrel import does
  const inputsOf = (opts) =>
    deviceInputs(
      'tests/usb',
      ['usb.device.test.ts'],
      recs,
      null,
      () => [BULK_INPUT],
      () => [],
      false,
      {
        own: [],
        ...opts,
      },
    ).inputs.filter((i) => i === BULK_INPUT);

  it('holds a declared file exactly once in narrow and full keys', () => {
    expect(inputsOf({ narrow: true })).toHaveLength(1);
    expect(inputsOf({})).toHaveLength(1);
  });

  it('holds an undeclared driver file the closure imports in a narrow key', () => {
    const none = deviceInputs(
      'tests/usb',
      ['a.device.test.ts'],
      [{}],
      null,
      () => [BULK_INPUT],
      () => [],
      false,
      {
        own: [],
        narrow: true,
      },
    );
    expect(none.inputs).toContain(BULK_INPUT);
  });
});
