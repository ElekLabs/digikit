import { registry } from '@digi/workbench-core/data/device-profiles.ts';
import type { SavedSession } from '@digi/workbench-core/host/session.ts';
import { expect, test } from 'vitest';
import { startupPlan } from '../src/startup-plan';

const session = (target: SavedSession['document']['target']): SavedSession => ({
  root: '/s',
  document: {
    schema: 'dk.session/2',
    id: 'x',
    name: 'S',
    firmware: { path: '/f.syx', sha256: 'a'.repeat(64), device: 'd', runtime: true, dsp: false, imageSha256: null },
    target,
    checkpoint: null,
    attachments: [],
  },
});
const emulator = session({ kind: 'emulator' });
const device = session({ kind: 'device', device: registry.runtimeIds[0]!, port: 'Port' });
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
  ['Auto-load with a last emulator session opens it', none, true, emulator, { kind: 'open', session: emulator }],
  [
    'Auto-load with a last device session selects the device and starts no emulator',
    none,
    true,
    device,
    { kind: 'select-device', target: { kind: 'midi', port: 'Port' }, session: device },
  ],
  ['Auto-load with no last session is idle', none, true, undefined, { kind: 'idle' }],
  ['Auto-load off is idle', none, false, emulator, { kind: 'idle' }],
  ['a command-line card alone is idle', { ...none, card: '/c.img' }, false, undefined, { kind: 'idle' }],
] as const)('%s', (_name, launch, loadOnStart, last, plan) => {
  expect(startupPlan(launch, { loadOnStart }, last)).toEqual(plan);
});
