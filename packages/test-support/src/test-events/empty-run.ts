/**
 * The one rule about a device run that runs nothing: a `*.device.test.ts` file whose tests were all skipped waited for an emulator slot, proved
 * nothing and was green, so the run fails (docs/TESTING.md "A run that skips every test"). The Vitest reporter of the device projects applies it.
 */

/** What the rule reads of a Vitest test module. */
export interface RunModule {
  moduleId: string;
  children: { allTests(): Iterable<{ name: string; result(): { state: string } }> };
}

const NOTHING_HERE = '(nothing to run on this device)';

/** The name of the one skipped test that a file registers when the run's device has nothing to run in it; `reason` says why. A tier skip is not one. */
export const nothingHere = (reason: string): string => `${reason} ${NOTHING_HERE}`;

/** A file with this rule: a device test; a `*.manual.*` test skips itself without its `DIGI_*` request. */
const applies = (file: string) => file.endsWith('.device.test.ts') && !file.endsWith('.manual.device.test.ts');

/** The failure text of each module of a run in which every test was skipped. A module that has only `nothingHere` tests passes. */
export function emptyRuns(modules: readonly RunModule[]): string[] {
  return modules.flatMap(({ moduleId, children }) => {
    const tests = [...children.allTests()];
    const skipped = tests.every((test) => test.result().state === 'skipped');
    if (!applies(moduleId) || !skipped || tests.every((test) => test.name.endsWith(NOTHING_HERE))) return [];
    return [
      `${moduleId}: every test was skipped, so this run proved nothing. A \`full: true\` rig runs only under DIGIKIT_TIER=full: give the file a ` +
        'normal-tier test, or move it to a test-only project tagged tier:full.',
    ];
  });
}
