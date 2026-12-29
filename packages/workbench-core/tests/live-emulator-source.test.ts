// What the emulator's main-processor source does with its three instruments beyond the common contract: ran and calls, another user's probe and
// coverage, its own leftovers, and the recording that takes the profiler back.
import { expect, test } from 'vitest';
import { createEmulatorMainSource } from '../src/live/emulator-main-source.ts';
import { emulatorLiveSources } from '../src/live/live-sources.ts';
import { ProfilerLoan } from '../src/live/profiler-loan.ts';
import { createFakeEmulator } from './live/fake-emulator.ts';

test('a window says what ran and who called the watched function, each window its own', async () => {
  const emulator = createFakeEmulator();
  const session = await createEmulatorMainSource(emulator.rpc).open();
  await session.watch(0x4000_0100);
  emulator.run({ ran: [0x4000_0100, 0x4000_0102], calls: [[0x4000_0100, 0x4000_0204]] });
  expect(await session.read()).toMatchObject({
    ran: [0x4000_0100, 0x4000_0102],
    calls: { entry: 0x4000_0100, calls: 1, returns: [0x4000_0204] },
  });
  expect(await session.read()).toMatchObject({ ran: [], calls: { calls: 0, returns: [] } });
});

test('another client’s coverage and probe stay as they are, and what is left is measured', async () => {
  const emulator = createFakeEmulator();
  await emulator.rpc.call('coverage.start', { ranges: [[0, 16]] });
  await emulator.rpc.call('pc.probe.set', { probes: [{ pc: 4, label: 'theirs' }] });
  const session = await createEmulatorMainSource(emulator.rpc).open();
  await session.watch(0x4000_0100);
  expect(session.measures()).toMatchObject({ share: 'sampled', ran: false });
  expect(session.notes()).toEqual([
    'Whether a function ran is not measured: another client records coverage.',
    'Calls are not counted: another PC probe is set.',
  ]);
  await session.close();
  expect(emulator.on()).toEqual(['coverage', 'probe theirs']);
});

test('a measurement that never ended is taken back and switched off', async () => {
  const emulator = createFakeEmulator();
  const abandoned = await createEmulatorMainSource(emulator.rpc).open();
  await abandoned.watch(0x4000_0100);
  const session = await createEmulatorMainSource(emulator.rpc).open();
  expect(session.measures()).toMatchObject({ share: 'sampled', ran: true });
  expect(session.notes()).toEqual([]);
  await session.close();
  expect(emulator.on()).toEqual([]);
});

test('a profile recording takes the profiler back and the rest goes on', async () => {
  const emulator = createFakeEmulator();
  const profiler = new ProfilerLoan();
  const session = await createEmulatorMainSource(emulator.rpc, profiler).open();
  await profiler.reclaim();
  await emulator.rpc.call('cf.profile', { enable: true });
  emulator.run({ samples: [[4, 1]], ran: [0x4000_0100] });
  expect(await session.read()).toMatchObject({ samples: [], ran: [0x4000_0100] });
  expect(session.measures().share).toBe(false);
  await session.close();
  expect(emulator.on()).toEqual(['cf.profile main']);
});

test('the second ColdFire is a source only where the emulator runs one', async () => {
  const processors = async (peer: boolean) =>
    (await emulatorLiveSources(createFakeEmulator({ peer }).rpc)).map((s) => s.processor);
  expect(await processors(false)).toEqual(['main']);
  expect(await processors(true)).toEqual(['main', 'peer']);
});
