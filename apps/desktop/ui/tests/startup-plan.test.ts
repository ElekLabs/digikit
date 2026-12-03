import { registry } from '@digi/workbench-core/data/device-profiles.ts';
import type { SavedWorkspace } from '@digi/workbench-core/host/workspace.ts';
import { expect, test } from 'vitest';
import { startupPlan } from '../src/startup-plan';

const workspace = (target: SavedWorkspace['document']['target']): SavedWorkspace => ({
  root: '/s',
  document: {
    schema: 'dk.workspace/3',
    id: 'x',
    name: 'S',
    device: registry.runtimeIds[0]!,
    target,
    emulator: {
      firmware: { path: '/f.syx', sha256: 'a'.repeat(64), runtime: true, dsp: false, imageSha256: null },
      restoreCheckpoint: true,
      card: { origin: 'built', checkpoint: null },
    },
    hardware: { port: 'Port' },
    attachments: [],
  },
});
const emulator = workspace('emulator');
const device = workspace('hardware');
const none = { syx: null, card: null, runtime: null };

test.each([
  [
    'a command-line firmware wins over everything',
    { ...none, syx: '/a.syx' },
    true,
    device,
    { kind: 'new-unsaved', firmware: '/a.syx' },
  ],
  [
    'and seeds the card and runtime',
    { syx: '/a.syx', card: '/c.img', runtime: false },
    false,
    undefined,
    { kind: 'new-unsaved', firmware: '/a.syx', card: '/c.img', runtime: false },
  ],
  ['Auto-load with a last emulator workspace opens it', none, true, emulator, { kind: 'open', workspace: emulator }],
  [
    'Auto-load with a last device workspace selects the device and starts no emulator',
    none,
    true,
    device,
    { kind: 'select-device', target: { kind: 'midi', port: 'Port' }, workspace: device },
  ],
  ['Auto-load with no last workspace is idle', none, true, undefined, { kind: 'idle' }],
  ['Auto-load off is idle', none, false, emulator, { kind: 'idle' }],
  ['a command-line card alone is idle', { ...none, card: '/c.img' }, false, undefined, { kind: 'idle' }],
] as const)('%s', (_name, launch, loadOnStart, last, plan) => {
  expect(startupPlan(launch, { loadOnStart }, last)).toEqual(plan);
});
