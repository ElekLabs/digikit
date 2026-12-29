// What every `LiveSource` adapter does, over a fake of the controller: it reads what the guest did, leaves nothing on, takes nothing that is in
// use and says when the measured firmware is gone. An adapter joins by adding its row.
import { describe, expect, test } from 'vitest';
import { createEmulatorMainSource } from '../src/live/emulator-main-source.ts';
import { createEmulatorPeerSource } from '../src/live/emulator-peer-source.ts';
import type { LiveSession } from '../src/live/live-source.ts';
import { createFakeEmulator } from './live/fake-emulator.ts';

const ADAPTERS = [
  { name: 'emulator main processor', create: createEmulatorMainSource, core: 'main' as const, goesOn: true },
  { name: 'emulator second ColdFire', create: createEmulatorPeerSource, core: 'peer' as const, goesOn: false },
];

const reading = async (session: LiveSession) => {
  const answer = await session.read();
  if ('lost' in answer) throw new Error(answer.lost);
  return answer;
};

describe.each(ADAPTERS)('$name', ({ create, core, goesOn }) => {
  const setup = () => {
    const emulator = createFakeEmulator({ peer: true });
    return { emulator, source: create(emulator.rpc) };
  };

  test('a window holds what was sampled in it and nothing of the window before', async () => {
    const { emulator, source } = setup();
    const session = await source.open();
    await session.cost({ interval: 256 });
    emulator.run({ samples: [[0x4000_0100, 64]], idle: 36 }, core);
    const first = await reading(session);
    expect(first.samples).toEqual([{ addr: 0x4000_0100, weight: 64 }]);
    expect(first.instructions).toBe(100);
    expect(first.idle).toBe(36);
    expect((await reading(session)).samples).toEqual([]);
    expect(session.measures().share).toBe('sampled');
    expect(emulator.interval[core]).toBe(256);
  });

  test('close leaves nothing on, also a second time, with cost and a function watched', async () => {
    const { emulator, source } = setup();
    const session = await source.open();
    await session.cost({ interval: 64 });
    await session.watch(0x4000_0100);
    await session.close();
    await session.close();
    expect(emulator.on()).toEqual([]);
  });

  test('a profile that another switched on stays on and is not read as ours', async () => {
    const { emulator, source } = setup();
    await emulator.rpc.call('cf.profile', { core, enable: true });
    // a source with another instrument goes on with it; one with the profile alone refuses
    const session = await source.open().catch((error: Error) => error);
    if (!(session instanceof Error)) await session.cost({ interval: 64 });
    const got = session instanceof Error ? session.message : [session.measures().share, ...session.notes()].join(' ');
    expect(got).toMatch(/^(false )?Cost is not measured: the emulator’s profiler is in use by another tool/);
    expect(session instanceof Error).toBe(!goesOn);
    if (!(session instanceof Error)) await session.close();
    expect(emulator.on()).toEqual([`cf.profile ${core}`]);
  });

  test('a firmware load loses the measurement', async () => {
    const { emulator, source } = setup();
    const session = await source.open();
    await session.cost({ interval: 64 });
    emulator.reload();
    expect(await session.read()).toEqual({ lost: 'the firmware was reloaded' });
    await session.close();
    expect(emulator.on()).toEqual([]);
  });

  test('a target that is gone closes without an error', async () => {
    const { emulator, source } = setup();
    const session = await source.open();
    emulator.gone = true;
    await expect(session.close()).resolves.toBeUndefined();
  });

  test('an open that can measure nothing fails and leaves nothing on', async () => {
    const { emulator, source } = setup();
    emulator.gone = true;
    await expect(source.open()).rejects.toThrow('the emulator is gone');
    emulator.gone = false;
    expect(emulator.on()).toEqual([]);
  });
});
