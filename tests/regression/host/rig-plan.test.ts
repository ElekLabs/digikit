import { expect, test, vi } from 'vitest';
import type { Device } from '@digi/test-support';

const facts = vi.hoisted(() => ({ ready: new Set<string>(), dsp: new Set<string>(), peer: new Set<string>() }));
vi.mock('../../../packages/test-support/src/firmware-inputs.ts', async (original) => ({
  ...(await original<typeof import('../../../packages/test-support/src/firmware-inputs.ts')>()),
  hasPrebuiltImages: (device: string) => facts.ready.has(device),
  hasDsp: (device: string) => facts.dsp.has(device),
  hasPeerAudio: (device: string) => facts.peer.has(device),
}));

const { rigPlan } = await import('../runtime/devices.ts');
const plan = (device: string, dsp: 'zero' | 'sharc' | 'link' | 'cold' | undefined, patchSet?: 'emulator' | 'device') =>
  rigPlan(device as Device, { dsp, patchSet });

test('a device with prebuilt images and a SHARC copies the listed image and keeps the requested DSP', () => {
  facts.ready.add('fixture-full');
  facts.dsp.add('fixture-full');
  expect(plan('fixture-full', 'sharc')).toEqual({ image: 'listed', dsp: 'sharc', patchSet: 'emulator' });
  expect(plan('fixture-full', undefined)).toEqual({ image: 'listed', dsp: undefined, patchSet: 'emulator' });
});

test('a device without a SHARC cold-boots whatever DSP was requested', () => {
  facts.ready.add('fixture-nodsp');
  expect(plan('fixture-nodsp', 'sharc')).toEqual({ image: 'listed', dsp: 'cold', patchSet: 'emulator' });
});

test('a device without an acceptance ready dir builds its image with the patch runner', () => {
  facts.dsp.add('fixture-noready');
  expect(plan('fixture-noready', 'zero')).toEqual({ image: 'patchExec', dsp: 'zero', patchSet: 'emulator' });
  expect(plan('fixture-noready', 'zero', 'device')).toEqual({ image: 'patchExec', dsp: 'zero', patchSet: 'device' });
});

test('a device whose DSP is a peer CPU answers link and zero with its responder and runs the peer program for cold and sharc', () => {
  facts.ready.add('fixture-peer');
  facts.peer.add('fixture-peer');
  expect(plan('fixture-peer', undefined).dsp).toBeUndefined(); // the default is link, resolved with the other devices'
  expect(plan('fixture-peer', 'link').dsp).toBe('link');
  expect(plan('fixture-peer', 'zero').dsp).toBe('zero');
  expect(plan('fixture-peer', 'cold').dsp).toBe('cold');
  expect(plan('fixture-peer', 'sharc').dsp).toBe('cold');
});

test('link needs a device with a DSP of some kind', () => {
  facts.ready.add('fixture-none');
  expect(() => plan('fixture-none', 'link')).toThrow(/needs a device with a DSP/);
  expect(plan('fixture-none', 'zero').dsp).toBe('cold');
});
