import { expect, test } from 'vitest';
import { emptyRuns, type RunModule } from '../src/test-events/empty-run.ts';

const run = (moduleId: string, ...tests: [string, string][]): RunModule => ({
  moduleId,
  children: { allTests: () => tests.map(([name, state]) => ({ name, result: () => ({ state }) })) },
});

test('a device file whose tests were all skipped fails, with the file and the tier marker', () => {
  const failures = emptyRuns([
    run('/x/a.device.test.ts', ['one', 'skipped'], ['not selected by DIGI_DEVICE', 'skipped']),
    run('/x/b.device.test.ts', ['one', 'skipped'], ['two', 'passed']),
  ]);
  expect(failures).toHaveLength(1);
  expect(failures[0]).toMatch(/\/x\/a\.device\.test\.ts: .*tier:full/);
});

test('the placeholder of a device with no test, a manual test and a file outside the device tests pass', () => {
  expect(
    emptyRuns([
      run('/x/a.device.test.ts', ['memaudit: no device of this file is selected by DIGI_DEVICE=dn2', 'skipped']),
      run('/x/b.manual.device.test.ts', ['set DIGI_AUDIT_MODULE', 'skipped']),
      run('/x/c.test.ts', ['one', 'skipped']),
    ]),
  ).toEqual([]);
});
