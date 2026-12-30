import { createSignal } from 'solid-js';
import { describe, expect, it } from 'vitest';
import { CHANGES_MS, createDeviceChanges, NO_NUMBER_MS, type DeviceSample } from '../src/modules/device-changes.ts';

/** The watch over a fake device whose block clock runs with the test's time, `advance`d by hand. */
function harness() {
  let now = 0;
  let booted = 0;
  let timers: { at: number; run: () => void }[] = [];
  const device = { modules: 3, asked: 0, lost: false, old: false };
  const [paused, setPaused] = createSignal(false);
  const state = {
    target: 'A',
    visible: true,
    changed: 0,
    booted: false,
    get paused() {
      return paused();
    },
    set paused(on: boolean) {
      setPaused(on);
    },
  };
  const changes = createDeviceChanges({
    async read(): Promise<DeviceSample | null> {
      device.asked++;
      if (device.lost) throw new Error('no reply');
      if (device.old) return null;
      return { modules: device.modules, blocks: Math.floor((now - booted) * 1.5) + 1 };
    },
    target: () => state.target,
    paused: () => state.paused,
    clock: {
      now: () => now,
      after(ms, run) {
        const timer = { at: now + ms, run };
        timers.push(timer);
        return () => void (timers = timers.filter((t) => t !== timer));
      },
    },
    visibility: { visible: () => state.visible, subscribe: () => () => {} },
    changed: (isBoot) => {
      state.changed++;
      state.booted = isBoot;
    },
  });
  const settle = async () => {
    for (let i = 0; i < 10; i++) await Promise.resolve();
  };
  async function advance(ms: number) {
    const end = now + ms;
    for (;;) {
      await settle();
      const due = timers.filter((t) => t.at <= end).toSorted((a, b) => a.at - b.at)[0];
      if (!due) break;
      timers = timers.filter((t) => t !== due);
      now = due.at;
      due.run();
    }
    now = end;
    await settle();
  }
  const reboot = () => void (booted = now);
  return { changes, device, state, advance, reboot, waiting: () => timers.length };
}

describe('the watch on the selected target', () => {
  it('counts a change of the module set once, and nothing while it stays or a request is lost', async () => {
    const h = harness();
    const stop = h.changes.watch();
    await h.advance(1000);
    expect(h.changes.count()).toBe(0);
    h.device.lost = true;
    h.device.modules = 4;
    await h.advance(1000);
    expect(h.changes.count()).toBe(0);
    h.device.lost = false;
    await h.advance(1000);
    expect(h.changes.count()).toBe(1);
    expect(h.state.changed).toBe(1);
    expect(h.state.booted).toBe(false);
    stop();
  });

  it('counts a reboot, also when the number is the same', async () => {
    const h = harness();
    h.changes.watch();
    await h.advance(60_000);
    h.reboot();
    await h.advance(CHANGES_MS);
    expect(h.changes.count()).toBe(1);
    expect(h.state.booted).toBe(true);
  });

  it('asks nothing while paused or hidden, and then sees what changed meanwhile', async () => {
    const h = harness();
    const states: boolean[] = [];
    h.changes.subscribe((state) => states.push(state.paused));
    h.changes.watch();
    await h.advance(1000);
    for (const hold of [(on: boolean) => (h.state.paused = on), (on: boolean) => (h.state.visible = !on)]) {
      hold(true);
      const asked = h.device.asked;
      h.device.modules++;
      await h.advance(1000);
      expect(h.device.asked).toBe(asked);
      const count = h.changes.count();
      hold(false);
      await h.advance(CHANGES_MS);
      expect(h.changes.count()).toBe(count + 1);
    }
    expect(states).toContain(true);
    expect(states.at(-1)).toBe(false);
  });

  it('tells a subscriber of a job at once, also with an older runtime that is rarely asked', async () => {
    const h = harness();
    h.device.old = true;
    const states: boolean[] = [];
    h.changes.subscribe((state) => states.push(state.paused));
    h.changes.watch();
    await h.advance(CHANGES_MS * 2);
    h.state.paused = true;
    expect(states.at(-1)).toBe(true);
    h.state.paused = false;
    expect(states.at(-1)).toBe(false);
  });

  it('compares nothing across targets', async () => {
    const h = harness();
    h.changes.watch();
    await h.advance(1000);
    h.state.target = 'B';
    h.device.modules = 9;
    await h.advance(1000);
    expect(h.changes.count()).toBe(0);
  });

  it('asks a runtime without the number rarely, and nothing once unwatched', async () => {
    const h = harness();
    h.device.old = true;
    const stop = h.changes.watch();
    await h.advance(CHANGES_MS + NO_NUMBER_MS);
    expect(h.device.asked).toBe(2);
    stop();
    await h.advance(NO_NUMBER_MS * 3);
    expect(h.device.asked).toBe(2);
    expect(h.waiting()).toBe(0);
  });
});
