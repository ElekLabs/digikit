import { expect, test } from 'vitest';
import type { DspBaselineHost } from '@digi/workbench-core/host/dsp-quality.ts';
import { createBaselineRuns } from '../../src/dsp/baseline-runs';

const result = (version: string) =>
  JSON.stringify({ schema: 'dk.dsp-baseline/1', reports: [{ module: 'a/b', version, digest: 'then', quick: true }] });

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
  const runs = createBaselineRuns(
    port,
    () => ({ theme: 'digikit', palette: 'lavender' }),
    () => [],
  );
  const shown = () => {
    const held = runs.result('a/b');
    return [held?.report.version, held?.file, held?.outdated];
  };
  await runs.load('a/b');
  expect(await runs.openFile()).toBe('a/b');
  await runs.load('a/b');
  expect(shown()).toEqual(['file', 'old.json', false]);
  await runs.closeFile('a/b');
  expect(shown()).toEqual(['stored', undefined, true]);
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
  const runs = createBaselineRuns(
    port,
    () => ({ theme: 'digikit', palette: 'lavender' }),
    () => [],
  );
  await runs.load('a/b');
  expect(runs.result('a/b')?.outdated).toBe(false);
  stamp = 'now';
  await runs.load('a/b');
  expect(runs.result('a/b')?.outdated).toBe(true);
  expect(asked).toEqual([true, true]);
});
