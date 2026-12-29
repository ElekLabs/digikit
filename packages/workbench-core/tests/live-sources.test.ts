// Which sources a target gets, and how the sampler of its debug module and the emulator's outside view measure together.
import { samplerClient } from '@digi/dk-session/sampler';
import { expect, test } from 'vitest';
import { LiveRefusal } from '../src/live/live-source.ts';
import { liveSources } from '../src/live/live-sources.ts';
import { createFakeEmulator } from './live/fake-emulator.ts';
import { createFakeSampler } from './live/fake-sampler.ts';

function target({ emulator = true, peer = false } = {}) {
  const sampler = createFakeSampler();
  const fake = createFakeEmulator({ peer });
  return {
    sampler,
    emulator: fake,
    sources: () =>
      liveSources({
        sampler: async () => samplerClient(sampler),
        emulator: emulator ? { rpc: fake.rpc } : undefined,
      }),
  };
}

test('the second ColdFire is a source only where the emulator runs one', async () => {
  const processors = async (of: Parameters<typeof target>[0]) => (await target(of).sources()).map((s) => s.processor);
  expect(await processors({ emulator: false })).toEqual(['main']);
  expect(await processors({})).toEqual(['main']);
  expect(await processors({ peer: true })).toEqual(['main', 'peer']);
});

test.each([
  ['missing', 'Debug is not installed', 'install-debug'],
  ['unavailable', 'Not available on this device', undefined],
] as const)('a device whose sampler is %s is refused with what would help', async (build, reason, remedy) => {
  const t = target({ emulator: false });
  t.sampler.build = build;
  const [main] = await t.sources();
  const refused = await main!.open().catch((error: unknown) => error);
  expect(refused).toBeInstanceOf(LiveRefusal);
  expect(refused).toMatchObject({ message: reason, remedy });
});

test('on an emulator the sampler measures the cost and the outside view says what ran', async () => {
  const t = target();
  const [main] = await t.sources();
  const session = await main!.open();
  expect(t.sampler.rate()).toBe(0);
  await session.cost({ interval: 64, perSecond: 4000 });
  expect(t.sampler.rate()).toBe(4000);
  expect(t.emulator.on()).toEqual(['coverage']);
  t.sampler.run({ samples: [[0x4000_0100, 3]], idle: 1 });
  t.emulator.run({ ran: [0x4000_0200] });
  expect(await session.read()).toMatchObject({
    instructions: 4,
    idle: 1,
    samples: [{ addr: 0x4000_0100, weight: 3 }],
    ran: [0x4000_0200],
  });
  expect(session.measures()).toMatchObject({ share: 'sampled', ran: true });
  await session.cost(undefined);
  expect(t.sampler.rate()).toBe(0);
  await session.close();
  expect(t.emulator.on()).toEqual([]);
});

test('an emulator without a sampler measures the cost from outside', async () => {
  const t = target();
  t.sampler.build = 'missing';
  const [main] = await t.sources();
  const session = await main!.open();
  await session.cost({ interval: 64, perSecond: 1000 });
  expect(t.emulator.on()).toEqual(['coverage', 'cf.profile main']);
  expect(session.measures().share).toBe('sampled');
  expect(session.notes()).toEqual([]);
  await session.close();
  expect(t.emulator.on()).toEqual([]);
});

test('a sampler that stops is said, and what ran is still read', async () => {
  const t = target();
  const [main] = await t.sources();
  const session = await main!.open();
  await session.cost({ interval: 64, perSecond: 1000 });
  t.sampler.reload();
  t.emulator.run({ ran: [0x4000_0200] });
  expect(await session.read()).toMatchObject({ ran: [0x4000_0200], samples: [] });
  expect(session.notes()).toEqual(['Cost is not measured: the sampler stopped.']);
  expect(session.measures().share).toBe(false);
  await session.close();
});
