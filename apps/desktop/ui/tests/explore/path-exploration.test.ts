// @vitest-environment happy-dom
import { createActiveCalibrations } from '@digi/workbench-core/profile/calibration-active.ts';
import { createFakeExplore } from '@digi/workbench-core/host/fake-firmware-index.ts';
import type { StageReport } from '@digi/workbench-core/profile/stage-table.ts';
import { memoryKeyValue } from '@digi/workbench-core/storage.ts';
import type { TargetBinding } from '@digi/workbench-core/transfer/target.ts';
import { createRoot } from 'solid-js';
import { afterEach, expect, test, vi } from 'vitest';
import { createExploration } from '../../src/explore/exploration';
import { createPathExploration } from '../../src/explore/path/path-exploration';

const [dt2, dn2] = await createFakeExplore().releases();
const fx = { name: 'test/demo-fx', rows: 0, types: [], effects: [{ row: 0, running: 2 }] };
const source = {
  target: { kind: 'emulator' },
  session: async () => ({ modules: async () => [fx] }),
} as unknown as TargetBinding;

let dispose: (() => void) | undefined;
afterEach(() => dispose?.());

/** The path view of a target that runs the DT2 release of the fake databases. */
async function pathView() {
  const exploration = createRoot((end) => {
    dispose = end;
    return createExploration({ host: createFakeExplore(), source, imageFor: async () => dt2!.sha256 });
  });
  exploration.visit();
  exploration.setMode('path');
  await vi.waitFor(() => expect(exploration.path.modulesAt('send')).toEqual(['demo-fx']));
  return exploration;
}

test('the modules of the target show only on the release that it runs', async () => {
  const exploration = await pathView();
  exploration.chooseRelease(dn2!.sha256);
  expect(exploration.path.modulesAt('send')).toEqual([]);
});

test('a selected step ends with its picture: another view, source or release', async () => {
  const exploration = await pathView();
  const select = () => exploration.open({ kind: 'stage', id: 'send.delay' });
  const lineIn = exploration.path.sources().findIndex((entry) => !entry.kind);

  select();
  exploration.path.choose(1);
  expect(exploration.item()).toBeDefined();
  exploration.path.choose(lineIn);
  expect(exploration.item()).toBeUndefined();

  select();
  exploration.setMode('list');
  expect(exploration.item()).toBeUndefined();

  exploration.setMode('path');
  select();
  exploration.chooseRelease(dn2!.sha256);
  expect(exploration.item()).toBeUndefined();
});

test('a newly loaded calibration changes the numbers of the capture on screen', async () => {
  const calibrations = createActiveCalibrations(memoryKeyValue());
  const capture = { takenAt: 0, profile: { run: { target: 'dt2', firmware_sha256: dt2!.sha256 } } };
  const report = (value: number): StageReport => {
    const counts = { self_count: 1, share: value, pct_of_block: value };
    return { rows: [{ stage: 's', part: 'p', nodes: ['send.delay'], ...counts }], unassigned: counts, total: counts };
  };
  const path = createRoot((end) => {
    dispose = end;
    return createPathExploration({
      release: () => ({ device: 'dt2', firmware: dt2!.firmware, sha256: dt2!.sha256 }),
      target: () => source.target,
      targetImage: () => dt2!.sha256,
      captures: { last: () => capture } as never,
      calibrationOf: () => calibrations.get('dt2')?.doc,
      stagesOf: async (_, calibration) => report(calibration?.dsp?.factor.budget ?? 1),
      open: () => undefined,
      findFunction: async () => undefined,
      effects: () => undefined,
    });
  });
  await vi.waitFor(() => expect(path.costs()?.boxes.get('send.delay')).toBe(1));
  const doc = { schema: 'dk.calibration/1', key: { device: 'dt2' }, dsp: { factor: { fit: 1, budget: 2 }, error: {} } };
  expect(calibrations.load('c.json', JSON.stringify(doc), 'dt2')).toBeUndefined();
  await vi.waitFor(() => expect(path.costs()?.boxes.get('send.delay')).toBe(2));
});
