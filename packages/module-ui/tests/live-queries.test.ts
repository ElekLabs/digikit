import { describe, expect, it } from 'vitest';
import { LiveQueries, LOADED_MS, type ModuleChannel, type ModuleChannelEvent } from '../src/index.ts';

/** Time moved by hand; the promises of each step settle before the next. */
function clock() {
  let now = 0;
  let timers: { at: number; run: () => void }[] = [];
  const settle = async () => {
    for (let i = 0; i < 30; i++) await Promise.resolve();
  };
  return {
    now: () => now,
    after(ms: number, run: () => void) {
      const timer = { at: now + ms, run };
      timers.push(timer);
      return () => void (timers = timers.filter((t) => t !== timer));
    },
    async advance(ms: number) {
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
    },
    get waiting() {
      return timers.length;
    },
  };
}

type Reply = { ok: true; value: { n: number; loading?: boolean } } | { ok: false; error: { kind: string } };

/** A page's live queries over a fake window and host, and one read whose answer the test sets. */
function harness(options: { paused?: () => boolean } = {}) {
  const time = clock();
  let shown = true;
  let windowChanged = () => {};
  let host: (event: ModuleChannelEvent) => void = () => {};
  const channel: Pick<ModuleChannel, 'subscribe'> = { subscribe: (listener) => ((host = listener), () => {}) };
  const live = new LiveQueries(
    {
      clock: time,
      visibility: { visible: () => shown, subscribe: (changed) => ((windowChanged = changed), () => {}) },
    },
    channel,
  );
  const device = { reply: { ok: true, value: { n: 1 } } as Reply, asked: 0 };
  const seen: Reply[] = [];
  const lost: boolean[] = [];
  const handle = live.add(
    async () => (device.asked++, structuredClone(device.reply)),
    { value: (reply) => seen.push(reply), lost: (now) => lost.push(now) },
    options,
  );
  return {
    time,
    live,
    device,
    seen,
    lost,
    handle,
    show(next: boolean) {
      shown = next;
      windowChanged();
    },
    host: (paused: boolean, changes = 0) => host({ kind: 'live', paused, changes }),
    values: () => seen.map((reply) => (reply.ok ? reply.value.n : reply.error.kind)),
  };
}

describe('the live queries of an open page', () => {
  it('reads at once, asks again, and hands on only an answer that differs', async () => {
    const h = harness();
    await h.time.advance(1000);
    expect(h.device.asked).toBe(5);
    expect(h.values()).toEqual([1]);
    h.device.reply = { ok: true, value: { n: 2 } };
    await h.time.advance(250);
    expect(h.values()).toEqual([1, 2]);
  });

  it('asks again at once after the page wrote', async () => {
    const h = harness();
    await h.time.advance(10);
    h.device.reply = { ok: true, value: { n: 2 } };
    h.live.wrote();
    await h.time.advance(0);
    expect(h.values()).toEqual([1, 2]);
  });

  it('asks a loading reply again until it is finished, then slowly, and keeps the finished value', async () => {
    const h = harness();
    h.device.reply = { ok: true, value: { n: 0, loading: true } };
    await h.time.advance(450);
    expect(h.device.asked).toBe(3);
    h.device.reply = { ok: true, value: { n: 5 } };
    await h.time.advance(200);
    const finished = h.device.asked;
    await h.time.advance(LOADED_MS - 300);
    expect(h.device.asked).toBe(finished);
    h.device.reply = { ok: true, value: { n: 0, loading: true } };
    await h.time.advance(400);
    expect(h.device.asked).toBeGreaterThan(finished);
    expect(h.values()).toEqual([0, 5]);
    // the window's focus asks at once
    h.device.reply = { ok: true, value: { n: 6 } };
    h.show(true);
    await h.time.advance(0);
    expect(h.values()).toEqual([0, 5, 6]);
  });

  it('changes nothing for a lost request and says the device is silent', async () => {
    const h = harness();
    await h.time.advance(10);
    h.device.reply = { ok: false, error: { kind: 'timeout' } };
    await h.time.advance(250);
    expect(h.values()).toEqual([1]);
    expect(h.lost.at(-1)).toBe(true);
    h.device.reply = { ok: true, value: { n: 1 } };
    await h.time.advance(250);
    expect(h.lost.at(-1)).toBe(false);
    expect(h.values()).toEqual([1]);
  });

  it('asks nothing while the window is hidden or the host has the device, and reads again after', async () => {
    const h = harness();
    await h.time.advance(10);
    for (const [stop, go] of [
      [() => h.show(false), () => h.show(true)],
      [() => h.host(true), () => h.host(false)],
    ] as const) {
      stop();
      const asked = h.device.asked;
      await h.time.advance(2000);
      expect(h.device.asked).toBe(asked);
      go();
      await h.time.advance(250);
      expect(h.device.asked).toBeGreaterThan(asked);
    }
  });

  it('asks every read at once when the host says the device changed', async () => {
    const h = harness();
    h.device.reply = { ok: true, value: { n: 0, loading: true } };
    await h.time.advance(10);
    h.device.reply = { ok: true, value: { n: 1 } };
    h.host(false, 0);
    await h.time.advance(300);
    const asked = h.device.asked;
    h.host(false, 1);
    await h.time.advance(0);
    expect(h.device.asked).toBe(asked + 1);
  });

  it('does not replace a value being edited, and takes the device one when the edit ends', async () => {
    let editing = false;
    const h = harness({ paused: () => editing });
    await h.time.advance(10);
    editing = true;
    h.device.reply = { ok: true, value: { n: 2 } };
    await h.time.advance(1000);
    expect(h.values()).toEqual([1]);
    editing = false;
    await h.time.advance(250);
    expect(h.values()).toEqual([1, 2]);
  });

  it('asks nothing once the page is closed', async () => {
    const h = harness();
    await h.time.advance(10);
    h.handle.stop();
    await h.time.advance(1000);
    expect(h.device.asked).toBe(1);
    expect(h.time.waiting).toBe(0);
  });
});
