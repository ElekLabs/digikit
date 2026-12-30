import { expect, test } from 'vitest';
import type { DspBaselineHost } from '@digi/workbench-core/host/dsp-quality.ts';
import { createBaselineRuns } from '../../src/dsp/baseline-runs';

const result = (version: string) =>
  JSON.stringify({ schema: 'dk.dsp-baseline/1', reports: [{ module: 'a/b', version }] });

test('a file is shown under its name until it is closed, then the stored result returns', async () => {
  const port: DspBaselineHost = {
    load: async () => ({ json: result('stored'), outdated: true }),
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
