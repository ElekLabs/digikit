import { expect, test } from 'vitest';
import type { DspBaselineHost } from '@digi/workbench-core/host/dsp-quality.ts';
import { createBaseline } from '../../src/dsp-page/baseline/baseline';

const result = (version: string) =>
  JSON.stringify({
    schema: 'dk.dsp-baseline/1',
    reports: [{ module: 'a/b', version, digest: 'then', quick: true }],
  });

test('a file is shown under its name until it is closed, then the stored result returns', async () => {
  const port: DspBaselineHost = {
    load: async () => result('stored'),
    digest: async () => 'now',
    declare: async () => [],
    run: async () => result('run'),
    cancel: async () => {},
    open: async () => ({ name: 'old.json', json: result('file') }),
    export: async () => null,
  };
  const baseline = createBaseline(
    port,
    () => ({ theme: 'digikit', palette: 'lavender' }),
    () => [],
  );
  const shown = () => {
    const held = baseline.results.of('a/b');
    return [held?.report.version, held?.file, held?.freshness.state];
  };
  await baseline.results.load('a/b');
  expect(await baseline.results.openFile()).toBe('a/b');
  await baseline.results.load('a/b');
  expect(shown()).toEqual(['file', 'old.json', 'current']);
  await baseline.results.closeFile('a/b');
  expect(shown()).toEqual(['stored', undefined, 'outdated']);
});

test('a stored result is outdated when the plans of its kind of run give another digest', async () => {
  let stamp = 'then';
  const asked: boolean[] = [];
  const port: DspBaselineHost = {
    load: async () => result('stored'),
    digest: async () => stamp,
    declare: async (_, quick) => (asked.push(quick), []),
    run: async () => result('run'),
    cancel: async () => {},
    open: async () => null,
    export: async () => null,
  };
  const baseline = createBaseline(
    port,
    () => ({ theme: 'digikit', palette: 'lavender' }),
    () => [],
  );
  await baseline.results.load('a/b');
  expect(baseline.results.of('a/b')?.freshness).toEqual({ state: 'current' });
  stamp = 'now';
  await baseline.results.load('a/b');
  expect(baseline.results.of('a/b')?.freshness).toEqual({ state: 'outdated' });
  expect(asked).toEqual([true, true]);
});

test('a cancel while the module is declared ends the job: nothing is run, and the next start runs', async () => {
  let declared!: () => void;
  const calls: string[] = [];
  const port: DspBaselineHost = {
    load: async () => null,
    digest: async () => null,
    declare: () => new Promise((resolve) => (declared = () => resolve([]))),
    run: async () => (calls.push('run'), result('run')),
    cancel: async () => void calls.push('cancel'),
    open: async () => null,
    export: async () => null,
  };
  const baseline = createBaseline(
    port,
    () => ({ theme: 'digikit', palette: 'lavender' }),
    () => [],
  );
  const first = baseline.run.start('a/b', true);
  await baseline.run.cancel();
  declared();
  await first;
  expect([baseline.run.state().phase, calls]).toEqual(['cancelled', ['cancel']]);
  const second = baseline.run.start('a/b', true);
  declared();
  await second;
  expect([baseline.run.state().phase, calls]).toEqual(['done', ['cancel', 'run']]);
});

test('a stored result opens when its module cannot be declared any more, and says that it cannot be compared', async () => {
  const port: DspBaselineHost = {
    load: async () => result('stored'),
    digest: async () => 'then',
    declare: async () => [
      {
        module: 'a/b',
        device: 'dn2',
        kind: 'effect',
        playsSamples: false,
        parameters: [],
        error: 'no build',
      },
    ],
    run: async () => result('run'),
    cancel: async () => {},
    open: async () => null,
    export: async () => null,
  };
  const baseline = createBaseline(
    port,
    () => ({ theme: 'digikit', palette: 'lavender' }),
    () => [],
  );
  await baseline.results.load('a/b');
  const held = baseline.results.of('a/b');
  expect([held?.report.version, held?.freshness]).toEqual(['stored', { state: 'unknown', why: 'no build' }]);
});
