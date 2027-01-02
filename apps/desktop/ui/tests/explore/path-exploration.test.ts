// @vitest-environment happy-dom
import { createFakeExplore } from '@digi/workbench-core/host/fake-firmware-index.ts';
import type { TargetBinding } from '@digi/workbench-core/transfer/target.ts';
import { createRoot } from 'solid-js';
import { afterEach, expect, test, vi } from 'vitest';
import { createExploration } from '../../src/explore/exploration';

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

test('a selected step ends with its picture: another view, kind of track or release', async () => {
  const exploration = await pathView();
  const select = () => exploration.open({ kind: 'stage', id: 'send.delay' });
  const fxTrack = exploration.path.tracks().findIndex((track) => track.kind !== 'digital');

  select();
  exploration.path.choose(1);
  expect(exploration.item()).toBeDefined();
  exploration.path.choose(fxTrack);
  expect(exploration.item()).toBeUndefined();

  select();
  exploration.setMode('list');
  expect(exploration.item()).toBeUndefined();

  exploration.setMode('path');
  select();
  exploration.chooseRelease(dn2!.sha256);
  expect(exploration.item()).toBeUndefined();
});
