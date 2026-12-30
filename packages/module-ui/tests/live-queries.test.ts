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

  it('asks a finished loading reply again as soon as an upload or a flash is over', async () => {
    const h = harness();
    h.device.reply = { ok: true, value: { n: 0, loading: true } };
    await h.time.advance(10);
    h.device.reply = { ok: true, value: { n: 1 } };
    await h.time.advance(300);
    h.host(true);
    await h.time.advance(1000);
    h.device.reply = { ok: true, value: { n: 2 } };
    h.host(false);
    await h.time.advance(0);
    expect(h.values()).toEqual([0, 1, 2]);
  });

  it('asks nothing while the page runs a long read of its own, one after another, and reads again after', async () => {
    const h = harness();
    await h.time.advance(10);
    const ran: string[] = [];
    const ends: (() => void)[] = [];
    const long = (name: string) => h.live.during(() => (ran.push(name), new Promise<void>((end) => ends.push(end))));
    const done = [long('a'), long('b')];
    const asked = h.device.asked;
    await h.time.advance(1000);
    expect(ran).toEqual(['a']);
    ends[0]!();
    await h.time.advance(1000);
    expect(ran).toEqual(['a', 'b']);
    expect(h.device.asked).toBe(asked);
    ends[1]!();
    await Promise.all(done);
    await h.time.advance(0);
    expect(h.device.asked).toBeGreaterThan(asked);
  });
});

/** A read the test answers by hand, so that something can happen while it is out. */
function held(options: { paused?: () => boolean } = {}) {
  const time = clock();
  const live = new LiveQueries({ clock: time, visibility: { visible: () => true, subscribe: () => () => {} } });
  const out: ((value: number) => void)[] = [];
  const seen: number[] = [];
  live.add(() => new Promise<number>((answer) => out.push(answer)), { value: (n) => seen.push(n) }, options);
  const answer = async (value: number) => {
    out.shift()!(value);
    await time.advance(0);
  };
  return { time, live, seen, answer };
}

describe('a reply that is out when something happens', () => {
  it('is dropped after a write of the page, and the read is asked again', async () => {
    const h = held();
    await h.time.advance(0);
    h.live.wrote();
    await h.answer(1);
    expect(h.seen).toEqual([]);
    await h.answer(2);
    expect(h.seen).toEqual([2]);
  });

  it('is dropped when the user began to edit, and the value comes after the edit', async () => {
    let editing = false;
    const h = held({ paused: () => editing });
    await h.time.advance(0);
    editing = true;
    await h.answer(1);
    expect(h.seen).toEqual([]);
    editing = false;
    await h.time.advance(250);
    await h.answer(2);
    expect(h.seen).toEqual([2]);
  });
});
