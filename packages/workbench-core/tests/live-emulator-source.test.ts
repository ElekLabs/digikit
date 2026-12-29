// What the emulator's main-processor source does with its three instruments beyond the common contract: ran and calls, another user's probe and
// coverage, its own leftovers, and the recording that takes the profiler back.
import { expect, test } from 'vitest';
import { createEmulatorMainSource } from '../src/live/emulator-main-source.ts';
import { emulatorLiveSources } from '../src/live/live-sources.ts';
import { ProfilerLoan } from '../src/live/profiler-loan.ts';
import { createFakeEmulator } from './live/fake-emulator.ts';

const opened = async (emulator = createFakeEmulator(), profiler?: ProfilerLoan) => ({
  emulator,
  session: await createEmulatorMainSource(emulator.rpc, profiler).open(),
});

test('a session turns on coverage alone; cost and calls come when asked and go again', async () => {
  const { emulator, session } = await opened();
  expect(emulator.on()).toEqual(['coverage']);
  await session.cost({ interval: 1024, perSecond: 1000 });
  await session.watch(0x4000_0100);
  expect(emulator.on()).toEqual(['coverage', 'cf.profile main', 'probe live-run']);
  expect(session.measures()).toEqual({ cpus: ['coldfire'], share: 'sampled', ran: true, calls: true });
  await session.cost(undefined);
  await session.watch(undefined);
  expect(emulator.on()).toEqual(['coverage']);
  expect(session.measures()).toEqual({ cpus: ['coldfire'], share: false, ran: true, calls: false });
});

test('a window says what ran and who called the watched function, each window its own', async () => {
  const { emulator, session } = await opened();
  await session.watch(0x4000_0100);
  emulator.run({ ran: [0x4000_0100, 0x4000_0102], calls: [[0x4000_0100, 0x4000_0204]] });
  expect(await session.read()).toMatchObject({
    ran: [0x4000_0100, 0x4000_0102],
    calls: { entry: 0x4000_0100, calls: 1, returns: [0x4000_0204] },
  });
  expect(await session.read()).toMatchObject({ ran: [], calls: { calls: 0, returns: [] } });
});

test('with another tool’s coverage there is nothing to open, and it stays with its hits', async () => {
  const emulator = createFakeEmulator();
  await emulator.rpc.call('coverage.start', { ranges: [[0, 16]] });
  emulator.run({ ran: [4] });
  await expect(createEmulatorMainSource(emulator.rpc).open()).rejects.toThrow('in use by another tool');
  expect(await emulator.rpc.call('coverage.dump')).toMatchObject({ hits: [4] });
});

test('a coverage that another takes over ends the measurement without dropping its hits', async () => {
  const { emulator, session } = await opened();
  await emulator.rpc.call('coverage.start', { ranges: [[0, 16]] });
  emulator.run({ ran: [4] });
  expect(await session.read()).toEqual({ lost: 'another tool took over the coverage recording' });
  await session.close();
  expect(emulator.on()).toEqual(['coverage']);
  expect(await emulator.rpc.call('coverage.dump')).toMatchObject({ hits: [4] });
});

test('a coverage that started but cannot be read is stopped again', async () => {
  const emulator = createFakeEmulator();
  emulator.brokenWhileRecording = 'coverage.dump';
  await expect(createEmulatorMainSource(emulator.rpc).open()).rejects.toThrow('coverage.dump failed');
  emulator.brokenWhileRecording = undefined;
  expect(emulator.on()).toEqual([]);
});

test('another tool’s probe stays, and calls are not counted', async () => {
  const emulator = createFakeEmulator();
  await emulator.rpc.call('pc.probe.set', { probes: [{ pc: 4, label: 'theirs' }] });
  const { session } = await opened(emulator);
  await session.watch(0x4000_0100);
  expect(session.notes()).toEqual(['Calls are not counted: the emulator’s PC probe is in use by another tool.']);
  await session.close();
  expect(emulator.on()).toEqual(['probe theirs']);
});

test('after a measurement that never ended, its instruments are known as ours and taken back', async () => {
  const { emulator, session: abandoned } = await opened();
  await abandoned.cost({ interval: 64, perSecond: 1000 });
  await abandoned.watch(0x4000_0100);
  const { session } = await opened(emulator);
  expect(emulator.on()).toEqual(['coverage']);
  await session.cost({ interval: 64, perSecond: 1000 });
  expect(session.measures().share).toBe('sampled');
  await session.close();
  expect(emulator.on()).toEqual([]);
});

// a profile recording of another client: it records its own way, or says who it is
test.each([
  ['with its own interval', { interval: 64 }],
  ['with our interval', { interval: 1024 }],
  ['under its own name', { interval: 1024, owner: 'bench' }],
])('a profile that another takes over %s is left to it: not read, cleared or switched off', async (_name, theirs) => {
  const { emulator, session } = await opened();
  await session.cost({ interval: 1024, perSecond: 1000 });
  await emulator.rpc.call('cf.profile', { core: 'main', enable: true, ...theirs });
  emulator.run({ samples: [[4, 8]] });
  expect(await session.read()).toMatchObject({ samples: [] });
  expect(session.notes()).toEqual(['Cost is not measured: the emulator’s profiler is in use by another tool.']);
  expect(session.measures().share).toBe(false);
  await session.cost({ interval: 64, perSecond: 1000 });
  await session.cost(undefined);
  await session.close();
  expect(emulator.on()).toEqual(['cf.profile main']);
  expect(await emulator.rpc.call('cf.profile', { core: 'main' })).toMatchObject({ pc_samples: [['0x4', 8]] });
});

test('a profile recording takes the profiler back and the rest goes on; cost can be asked for again', async () => {
  const profiler = new ProfilerLoan();
  const { emulator, session } = await opened(createFakeEmulator(), profiler);
  await session.cost({ interval: 64, perSecond: 1000 });
  await profiler.reclaim();
  await emulator.rpc.call('cf.profile', { enable: true });
  emulator.run({ samples: [[4, 1]], ran: [0x4000_0100] });
  expect(await session.read()).toMatchObject({ samples: [], ran: [0x4000_0100] });
  expect(session.measures().share).toBe(false);
  await emulator.rpc.call('cf.profile', { enable: false });
  await session.cost({ interval: 64, perSecond: 1000 });
  expect(session.measures().share).toBe('sampled');
  await session.close();
  expect(emulator.on()).toEqual([]);
});

test('the second ColdFire is a source only where the emulator runs one', async () => {
  const processors = async (peer: boolean) =>
    (await emulatorLiveSources(createFakeEmulator({ peer }).rpc)).map((s) => s.processor);
  expect(await processors(false)).toEqual(['main']);
  expect(await processors(true)).toEqual(['main', 'peer']);
});
