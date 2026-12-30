import { afterEach, beforeEach, expect, test, vi } from 'vitest';
import { inStep, startNoProgressWatchdog, type WatchedSession } from '../watchdog.ts';

beforeEach(() => vi.useFakeTimers());
afterEach(() => vi.useRealTimers());

type Status = Awaited<ReturnType<WatchedSession['status']>>;

function fake(next: (n: number) => Status) {
  let n = 0;
  const close = vi.fn(async () => {});
  const clientClose = vi.fn();
  const session: WatchedSession = {
    status: async () => next(n++),
    close,
    client: { close: clientClose },
  };
  return { session, close, clientClose };
}

const free = (frames: number, mainloop = 1): Status => ({
  mode: 'free',
  dsp_frames: frames,
  cf: { mainloop_hits: mainloop },
  audio: { frames },
});

const options = { intervalMs: 5000, stalledPolls: 12, log: () => {} };

test('a session that makes progress is not closed', async () => {
  const { session, close } = fake((n) => free(n * 100));
  const dog = startNoProgressWatchdog(session, options);
  await vi.advanceTimersByTimeAsync(300_000);
  dog.stop();
  expect(close).not.toHaveBeenCalled();
  expect(dog.tripped).toBeUndefined();
});

test('a paused session without a job is idle on purpose', async () => {
  const { session, close } = fake(() => ({ mode: 'paused', job: null, dsp_frames: 5, cf: { mainloop_hits: 5 } }));
  const dog = startNoProgressWatchdog(session, options);
  await vi.advanceTimersByTimeAsync(300_000);
  dog.stop();
  expect(close).not.toHaveBeenCalled();
});

test('a free-running session without progress is closed after the limit', async () => {
  const lines: string[] = [];
  const { session, close, clientClose } = fake(() => ({
    ...free(7, 9),
    cf: { mainloop_hits: 9, icount: 5, pc: 0x1234 },
  }));
  const dog = startNoProgressWatchdog(session, { ...options, log: (line) => lines.push(line) });
  await vi.advanceTimersByTimeAsync(50_000);
  expect(close).not.toHaveBeenCalled();
  await vi.advanceTimersByTimeAsync(20_000);
  expect(close).toHaveBeenCalledTimes(1);
  expect(clientClose).toHaveBeenCalledTimes(1);
  expect(lines.join('\n')).toMatch(
    /no emulated progress in 12 answered status polls \(stalled counters: .*frames 7, mainloop 9, icount 5, job undefined, last pc 0x1234\)/,
  );
  expect(dog.tripped).toMatch(/no emulated progress/);
});

test('a daemon that never answers a poll trips after the unanswered limit, not before', async () => {
  const close = vi.fn(async () => {});
  const calls = vi.fn();
  const session: WatchedSession = { status: () => (calls(), new Promise(() => {})), close };
  const dog = startNoProgressWatchdog(session, { ...options, unansweredPolls: 18 });
  await vi.advanceTimersByTimeAsync(80_000);
  expect(close).not.toHaveBeenCalled();
  await vi.advanceTimersByTimeAsync(20_000);
  expect(close).toHaveBeenCalledTimes(1);
  expect(calls).toHaveBeenCalledTimes(1);
  expect(dog.tripped).toMatch(/no reply to 18 status polls in a row/);
});

test('a daemon that never answers but burns CPU is not closed; one whose CPU time stands still is', async () => {
  let cpu = 0;
  let spinning = true;
  const close = vi.fn(async () => {});
  const session: WatchedSession = { status: () => new Promise(() => {}), close, daemonPid: () => 42 };
  const dog = startNoProgressWatchdog(session, {
    ...options,
    cpuTime: async () => String(spinning ? cpu++ : cpu),
  });
  await vi.advanceTimersByTimeAsync(300_000);
  expect(close).not.toHaveBeenCalled();
  spinning = false;
  await vi.advanceTimersByTimeAsync(100_000);
  expect(dog.tripped).toMatch(/no reply to 18 status polls/);
});

test('a daemon that burns CPU but never answers is closed after the absolute silent limit', async () => {
  let cpu = 0;
  const close = vi.fn(async () => {});
  const session: WatchedSession = { status: () => new Promise(() => {}), close, daemonPid: () => 42 };
  const dog = startNoProgressWatchdog(session, { ...options, silentMs: 600_000, cpuTime: async () => String(cpu++) });
  await vi.advanceTimersByTimeAsync(590_000);
  expect(close).not.toHaveBeenCalled();
  await vi.advanceTimersByTimeAsync(20_000);
  expect(dog.tripped).toMatch(/whatever the daemon's CPU time did/);
});

test('a slow reply resets the absolute silent count', async () => {
  let n = 0;
  const close = vi.fn(async () => {});
  // each poll is answered after 45 s (nine polls late), under the 100 s silent limit
  const session: WatchedSession = {
    status: () => new Promise((resolve) => setTimeout(() => resolve(free(++n)), 45_000)),
    close,
    daemonPid: () => 42,
  };
  let cpu = 0;
  startNoProgressWatchdog(session, { ...options, silentMs: 100_000, cpuTime: async () => String(cpu++) });
  await vi.advanceTimersByTimeAsync(600_000);
  expect(close).not.toHaveBeenCalled();
});

test('the unanswered limit is larger than the stalled limit by default', async () => {
  const close = vi.fn(async () => {});
  const session: WatchedSession = { status: () => new Promise(() => {}), close };
  const dog = startNoProgressWatchdog(session, options);
  // 12 stalled polls would be 60 s; 18 unanswered ones are 90 s
  await vi.advanceTimersByTimeAsync(85_000);
  expect(close).not.toHaveBeenCalled();
  await vi.advanceTimersByTimeAsync(10_000);
  expect(dog.tripped).toMatch(/no reply to 18 status polls/);
});

test('a closed control socket trips at the next poll, whatever it answered', async () => {
  let reason: Error | null = null;
  const close = vi.fn(async () => {});
  const clientClose = vi.fn();
  const session: WatchedSession = {
    status: async () => free(1),
    close,
    client: { close: clientClose },
    closedReason: () => reason,
  };
  const dog = startNoProgressWatchdog(session, options);
  await vi.advanceTimersByTimeAsync(20_000);
  expect(close).not.toHaveBeenCalled();
  reason = new Error('emulator closed the connection');
  await vi.advanceTimersByTimeAsync(5_000);
  expect(close).toHaveBeenCalledTimes(1);
  expect(dog.tripped).toMatch(/control socket closed: emulator closed the connection/);
});

test('a poll that fails because the socket closed trips', async () => {
  let reason: Error | null = null;
  const close = vi.fn(async () => {});
  const session: WatchedSession = {
    status: async () => {
      reason = new Error('read ECONNRESET');
      throw reason;
    },
    close,
    closedReason: () => reason,
  };
  const dog = startNoProgressWatchdog(session, options);
  await vi.advanceTimersByTimeAsync(6_000);
  expect(dog.tripped).toMatch(/control socket closed: read ECONNRESET/);
});

test('a wait that needs the guest, pending on a paused emulator with no job, trips and names the wait', async () => {
  const { session, close } = fake(() => ({ mode: 'paused', job: null, dsp_frames: 5, cf: { mainloop_hits: 5 } }));
  session.guestWait = () => 'emulated-clock wait';
  const dog = startNoProgressWatchdog(session, options);
  await vi.advanceTimersByTimeAsync(80_000);
  expect(close).toHaveBeenCalledTimes(1);
  expect(dog.tripped).toMatch(/^waiting on a paused emulator: emulated-clock wait; no emulated progress/);
});

test('a paused emulator whose wait is stepped (counters move) is not stalled', async () => {
  const { session, close } = fake((n) => ({ mode: 'paused', job: null, dsp_frames: n, cf: { mainloop_hits: n } }));
  session.guestWait = () => 'emulated-clock wait';
  const dog = startNoProgressWatchdog(session, options);
  await vi.advanceTimersByTimeAsync(300_000);
  dog.stop();
  expect(close).not.toHaveBeenCalled();
});

test('DIGI_NO_PROGRESS_MS fails loudly and names its replacement', () => {
  process.env.DIGI_NO_PROGRESS_MS = '1000';
  try {
    expect(() => startNoProgressWatchdog(fake(() => free(1)).session, options)).toThrow(
      /DIGI_NO_PROGRESS_MS is replaced by DIGI_NO_PROGRESS_POLLS \(N polls of 5000 ms\)/,
    );
  } finally {
    delete process.env.DIGI_NO_PROGRESS_MS;
  }
});

test('a failed status call is unknown too', async () => {
  const close = vi.fn(async () => {});
  const session: WatchedSession = { status: () => Promise.reject(new Error('socket hiccup')), close };
  const dog = startNoProgressWatchdog(session, options);
  await vi.advanceTimersByTimeAsync(600_000);
  dog.stop();
  expect(close).not.toHaveBeenCalled();
});

test('a slow but progressing emulator never trips: replies slower than the poll interval, counters moving', async () => {
  let n = 0;
  const close = vi.fn(async () => {});
  const session: WatchedSession = {
    status: () => new Promise((resolve) => setTimeout(() => resolve(free(n++ * 100)), 12_000)),
    close,
  };
  const dog = startNoProgressWatchdog(session, options);
  await vi.advanceTimersByTimeAsync(3_600_000);
  dog.stop();
  expect(n).toBeGreaterThan(100);
  expect(close).not.toHaveBeenCalled();
});

test('a frozen emulator trips after the stalled polls it answered, however slow each reply is', async () => {
  let calls = 0;
  const close = vi.fn(async () => {});
  const clientClose = vi.fn();
  const session: WatchedSession = {
    status: () =>
      new Promise((resolve) => setTimeout(() => resolve({ ...free(7, 9), cf: { mainloop_hits: 9 } }), 12_000, calls++)),
    close,
    client: { close: clientClose },
  };
  const dog = startNoProgressWatchdog(session, { ...options, stalledPolls: 3 });
  await vi.advanceTimersByTimeAsync(600_000);
  // the first answer sets the baseline, three more are stalled; no poll after the trip
  expect(calls).toBe(4);
  expect(close).toHaveBeenCalledTimes(1);
  expect(dog.tripped).toMatch(/in 3 answered status polls/);
});

test('a trip rejects every pending wait with one error naming the stalled counters', async () => {
  const reject: Array<(reason: Error) => void> = [];
  const waits = [1, 2, 3].map(() => new Promise<number>((_, no) => reject.push(no)));
  const session: WatchedSession = {
    status: async () => ({ ...free(7, 9), cf: { mainloop_hits: 9, pc: 0xbeef } }),
    close: async () => {},
    client: { close: (reason) => reject.forEach((no) => no(reason ?? new Error('client closed'))) },
  };
  startNoProgressWatchdog(session, options);
  const outcomes = Promise.all(waits.map((w) => w.catch((error: Error) => error.message)));
  await vi.advanceTimersByTimeAsync(80_000);
  const messages = await outcomes;
  expect(new Set(messages).size).toBe(1);
  expect(messages[0]).toMatch(/stalled counters: .*dsp_frames=7.*cf\.mainloop_hits=9.*last pc 0xbeef/);
});

test('a cold load moves only the instruction counts: that is progress, also when the count drops', async () => {
  const { session, close } = fake((n) => ({
    mode: 'free',
    job: {
      kind: 'boot',
      phase: 'booting',
      icount: n % 7 === 0 ? 1 : n * 1000,
      progress: 0.5,
      wall_seconds: n,
    },
    dsp_frames: 0,
    cf: { mainloop_hits: 0, icount: 100 },
  }));
  const dog = startNoProgressWatchdog(session, options);
  await vi.advanceTimersByTimeAsync(300_000);
  dog.stop();
  expect(close).not.toHaveBeenCalled();
});

const waiting = (advance: (n: number) => number) =>
  fake((n) => ({
    mode: 'free',
    job: {
      kind: 'boot',
      phase: "waiting for another process's boot",
      icount: 0,
      holder_advance: advance(n),
      wall_seconds: n,
    },
    dsp_frames: 0,
    cf: { mainloop_hits: 0, icount: 0 },
  }));

test("a boot that waits for another process's boot is progress while that boot advances", async () => {
  const { session, close } = waiting((n) => 1_000 + n * 3_000);
  const dog = startNoProgressWatchdog(session, options);
  await vi.advanceTimersByTimeAsync(300_000);
  dog.stop();
  expect(close).not.toHaveBeenCalled();
});

test('a boot that waits on a holder that stopped advancing trips', async () => {
  const { session, close } = waiting(() => 1_000);
  startNoProgressWatchdog(session, options);
  await vi.advanceTimersByTimeAsync(300_000);
  expect(close).toHaveBeenCalledTimes(1);
});

test('a new epoch is progress', async () => {
  const { session, close } = fake((n) => ({ ...free(7, 9), epoch: Math.floor(n / 6) }));
  const dog = startNoProgressWatchdog(session, options);
  await vi.advanceTimersByTimeAsync(300_000);
  dog.stop();
  expect(close).not.toHaveBeenCalled();
});

test('the second connection is used when the session has one', async () => {
  const main = vi.fn(async () => free(1));
  const second = vi.fn(async () => free(1));
  const session: WatchedSession = { status: main, watchStatus: second, close: async () => {} };
  const dog = startNoProgressWatchdog(session, options);
  await vi.advanceTimersByTimeAsync(20_000);
  dog.stop();
  expect(main).not.toHaveBeenCalled();
  expect(second).toHaveBeenCalled();
});

test('a paused session with a firmware.load job is not idle', async () => {
  const { session, close } = fake(() => ({
    mode: 'paused',
    job: { kind: 'firmware.load', wall_seconds: 1 },
    dsp_frames: 5,
    cf: { mainloop_hits: 5, icount: 1 },
  }));
  startNoProgressWatchdog(session, options);
  await vi.advanceTimersByTimeAsync(80_000);
  expect(close).toHaveBeenCalledTimes(1);
});

test('a firmware that spins after its boot (instruction count rises, nothing else, no job) is closed', async () => {
  const { session, close } = fake((n) => ({
    mode: 'free',
    job: null,
    dsp_frames: 7,
    cf: { mainloop_hits: 9, icount: n * 1_000_000 },
    audio: { frames: 7 },
  }));
  const dog = startNoProgressWatchdog(session, options);
  await vi.advanceTimersByTimeAsync(80_000);
  expect(close).toHaveBeenCalledTimes(1);
  expect(dog.tripped).toMatch(/no emulated progress/);
});

test('the same rising instruction count is progress while a job runs', async () => {
  const { session, close } = fake((n) => ({
    mode: 'free',
    job: { kind: 'step', wall_seconds: 1 },
    dsp_frames: 7,
    cf: { mainloop_hits: 9, icount: n * 1_000_000 },
  }));
  const dog = startNoProgressWatchdog(session, options);
  await vi.advanceTimersByTimeAsync(300_000);
  dog.stop();
  expect(close).not.toHaveBeenCalled();
});

test('a step that fails after the watchdog closed the session names the step and the stall', async () => {
  const { session } = fake(() => ({ mode: 'free', job: { icount: 1 }, cf: { mainloop_hits: 0, icount: 1 } }));
  const dog = startNoProgressWatchdog(session, options);
  await vi.advanceTimersByTimeAsync(70_000);
  const failure = await inStep(
    'firmware.load',
    () => dog,
    async () => {
      throw new Error('controller stopped');
    },
  ).catch((error: Error) => error);
  expect(failure.message).toMatch(/rig setup stalled in firmware\.load: no emulated progress/);
  expect((failure.cause as Error).message).toBe('controller stopped');
});

test('a step that fails with the watchdog quiet keeps its own error, and a slow step that advances passes', async () => {
  const { session } = fake((n) => ({
    mode: 'free',
    job: { icount: n * 10 },
    cf: { mainloop_hits: 0, icount: n * 10 },
  }));
  const dog = startNoProgressWatchdog(session, options);
  await expect(
    inStep(
      'baseline.reload',
      () => dog,
      async () => {
        throw new Error('own error');
      },
    ),
  ).rejects.toThrow('own error');
  const slow = inStep(
    'firmware.load',
    () => dog,
    () => new Promise<string>((resolve) => setTimeout(() => resolve('done'), 900_000)),
  );
  await vi.advanceTimersByTimeAsync(900_000);
  expect(await slow).toBe('done');
  expect(dog.tripped).toBeUndefined();
  dog.stop();
});
