// What every `LiveSource` adapter does, over a fake of what it measures: it reads what the guest did, leaves nothing on, takes nothing that is in
// use and says when the measured firmware is gone. An adapter joins by adding its rig.
import { samplerClient } from '@digi/dk-session/sampler';
import { describe, expect, test } from 'vitest';
import { createEmulatorMainSource } from '../src/live/emulator-main-source.ts';
import { createEmulatorPeerSource } from '../src/live/emulator-peer-source.ts';
import { COST_SETTINGS, type CostSetting, type LiveSession, type LiveSource } from '../src/live/live-source.ts';
import { createSamplerSource } from '../src/live/sampler-source.ts';
import { createFakeEmulator } from './live/fake-emulator.ts';
import { createFakeSampler } from './live/fake-sampler.ts';

/** One adapter over its fake. */
interface Rig {
  source: LiveSource;
  run(address: number, count: number, idle: number): void;
  /** Another tool takes the instrument that measures cost. */
  takeOver(): Promise<unknown>;
  /** What the fake was asked to sample at, and what a setting asks of it. */
  sampling(): number | undefined;
  of(setting: CostSetting): number;
  reload(): void;
  setGone(gone: boolean): void;
  /** What is left on. */
  on(): string[];
  /** A source with another instrument goes on when cost is taken; one with that alone refuses. */
  goesOn: boolean;
  inUse: RegExp;
  lost: string;
  gone: string;
}

function emulatorRig(create: typeof createEmulatorMainSource, core: 'main' | 'peer', goesOn: boolean): () => Rig {
  return () => {
    const emulator = createFakeEmulator({ peer: true });
    return {
      source: create(emulator.rpc),
      run: (address, count, idle) => emulator.run({ samples: [[address, count]], idle }, core),
      takeOver: () => emulator.rpc.call('cf.profile', { core, enable: true }),
      sampling: () => emulator.interval[core],
      of: (setting) => setting.interval,
      reload: () => emulator.reload(),
      setGone: (gone) => void (emulator.gone = gone),
      on: () => emulator.on(),
      goesOn,
      inUse: /^(false )?Cost is not measured: the emulator’s profiler is in use by another tool/,
      lost: 'the firmware was reloaded',
      gone: 'the emulator is gone',
    };
  };
}

function samplerRig(): Rig {
  const sampler = createFakeSampler();
  return {
    source: createSamplerSource(samplerClient(sampler.command)),
    run: (address, count, idle) => sampler.run({ samples: [[address, count]], idle }),
    takeOver: async () => sampler.start(1000),
    sampling: () => sampler.rate(),
    of: (setting) => setting.perSecond,
    reload: () => sampler.reload(),
    setGone: (gone) => void (sampler.gone = gone),
    on: () => (sampler.rate() ? ['sampler'] : []),
    goesOn: false,
    inUse: /^Cost is not measured: the sampler is in use by another tool/,
    lost: 'the sampler is off on the target',
    gone: 'the target is gone',
  };
}

const ADAPTERS = [
  { name: 'emulator main processor', rig: emulatorRig(createEmulatorMainSource, 'main', true) },
  { name: 'emulator second ColdFire', rig: emulatorRig(createEmulatorPeerSource, 'peer', false) },
  { name: 'sampler service', rig: samplerRig },
];

const reading = async (session: LiveSession) => {
  const answer = await session.read();
  if ('lost' in answer) throw new Error(answer.lost);
  return answer;
};

describe.each(ADAPTERS)('$name', ({ rig }) => {
  test('a window holds what was sampled in it and nothing of the window before', async () => {
    const r = rig();
    const session = await r.source.open();
    await session.cost(COST_SETTINGS.fine);
    r.run(0x4000_0100, 64, 36);
    const first = await reading(session);
    expect(first.samples).toEqual([{ addr: 0x4000_0100, weight: 64 }]);
    expect(first.instructions).toBe(100);
    expect(first.idle).toBe(36);
    expect((await reading(session)).samples).toEqual([]);
    expect(session.measures().share).toBe('sampled');
    expect(r.sampling()).toBe(r.of(COST_SETTINGS.fine));
  });

  test('close leaves nothing on, also a second time, with cost and a function watched', async () => {
    const r = rig();
    const session = await r.source.open();
    await session.cost(COST_SETTINGS.fine);
    await session.watch(0x4000_0100);
    await session.close();
    await session.close();
    expect(r.on()).toEqual([]);
  });

  test('a profile that another switched on stays on and is not read as ours', async () => {
    const r = rig();
    await r.takeOver();
    const theirs = r.on();
    const session = await r.source.open().catch((error: Error) => error);
    if (!(session instanceof Error)) await session.cost(COST_SETTINGS.fine);
    const got = session instanceof Error ? session.message : [session.measures().share, ...session.notes()].join(' ');
    expect(got).toMatch(r.inUse);
    expect(session instanceof Error).toBe(!r.goesOn);
    if (!(session instanceof Error)) await session.close();
    expect(r.on()).toEqual(theirs);
  });

  test('a firmware load loses the measurement', async () => {
    const r = rig();
    const session = await r.source.open();
    await session.cost(COST_SETTINGS.fine);
    r.reload();
    expect(await session.read()).toEqual({ lost: r.lost });
    await session.close();
    expect(r.on()).toEqual([]);
  });

  test('a target that is gone closes without an error', async () => {
    const r = rig();
    const session = await r.source.open();
    r.setGone(true);
    await expect(session.close()).resolves.toBeUndefined();
  });

  test('an open that can measure nothing fails and leaves nothing on', async () => {
    const r = rig();
    r.setGone(true);
    await expect(r.source.open()).rejects.toThrow(r.gone);
    r.setGone(false);
    expect(r.on()).toEqual([]);
  });
});
