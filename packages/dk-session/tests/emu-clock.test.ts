import assert from 'node:assert/strict';
import { afterEach, beforeEach, test, vi } from 'vitest';
import {
  bootProgress,
  emulatedClock,
  emulatedProbe,
  framesOf,
  guardProgress,
  poll,
  steppedClock,
  INSNS_PER_MS,
  type EmuStatus,
} from '@digi/dk-session';

beforeEach(() => void vi.useFakeTimers());
afterEach(() => void vi.useRealTimers());

test('now is the emulated ms of elapsed, falls back to DSP frames', async () => {
  let status: EmuStatus = { elapsed: 5 * INSNS_PER_MS };
  const clock = emulatedClock(async () => status);
  assert.equal(await clock.now(), 5);
  status = { audio: { frames: 300 } };
  assert.equal(await clock.now(), 200);
});

test('pause waits ms of wall time and reads nothing: the next now() reads the status', async () => {
  let reads = 0;
  const clock = emulatedClock(async () => ({ elapsed: ++reads }));
  const paused = clock.pause(1000);
  await vi.advanceTimersByTimeAsync(999);
  assert.equal(reads, 0);
  await vi.advanceTimersByTimeAsync(1);
  await paused;
  assert.equal(reads, 0);
  await clock.now();
  assert.equal(reads, 1);
});

test('pauseEmulated returns when emulated time has advanced by ms, whatever the wall time', async () => {
  let elapsed = 0;
  const clock = emulatedClock(async () => ({ elapsed }));
  let done = false;
  const paused = clock.pauseEmulated!(1000).then(() => (done = true));
  for (let i = 0; i < 9; i++) {
    elapsed += 100 * INSNS_PER_MS;
    await vi.advanceTimersByTimeAsync(30);
    assert.equal(done, false);
  }
  elapsed += 100 * INSNS_PER_MS;
  await vi.advanceTimersByTimeAsync(30);
  await paused;
  assert.equal(done, true);
});

test('pauseEmulated counts only forward movement of the clock', async () => {
  let elapsed = 500 * INSNS_PER_MS;
  const clock = emulatedClock(async () => ({ elapsed }));
  let done = false;
  const paused = clock.pauseEmulated!(100).then(() => (done = true));
  await vi.advanceTimersByTimeAsync(30);
  elapsed = 0; // a restore drops the clock
  await vi.advanceTimersByTimeAsync(30);
  elapsed = 60 * INSNS_PER_MS;
  await vi.advanceTimersByTimeAsync(30);
  assert.equal(done, false);
  elapsed = 160 * INSNS_PER_MS;
  await vi.advanceTimersByTimeAsync(30);
  await paused;
});

test('pauseEmulated fails with the emulator state when emulated time stands still', async () => {
  const clock = emulatedClock(async () => ({ mode: 'paused', elapsed: 7 * INSNS_PER_MS }));
  const paused = clock.pauseEmulated!(1000, 10).catch((e: Error) => e);
  await vi.advanceTimersByTimeAsync(10 * 25 + 100);
  const err = await paused;
  assert.match((err as Error).message, /pauseEmulated\(1000 ms\): emulated clock stuck at 7\.0 ms.*mode paused/);
});

test('a poll on emulatedClock trips when the clock stands still and no job runs', async () => {
  let n = 0;
  const clock = emulatedClock(async () => ({ mode: 'paused', elapsed: 5000, cf: { icount: n++ } }));
  const out = poll(clock, async () => 0, Boolean, {
    withinMs: 1000,
    intervalMs: 5,
    stalledPolls: 10,
    message: 'm',
  }).then(
    () => 'ok',
    (e: Error) => e,
  );
  for (let i = 0; i < 20; i++) await vi.advanceTimersByTimeAsync(10);
  const error = await out;
  assert.ok(error instanceof Error && error.message.includes('emulated clock stuck'), String(error));
  assert.ok(error.message.includes('mode paused'), String(error));
});

test("a job's icount counts as movement while the clock stands still", async () => {
  let icount = 0;
  const clock = emulatedClock(async () => ({
    audio: { frames: 1000 },
    job: { kind: 'boot', icount: (icount += 1000) },
  }));
  let reads = 0;
  const out = poll(clock, async () => ++reads > 30, Boolean, {
    withinMs: 1000,
    intervalMs: 5,
    stalledPolls: 40,
    message: 'm',
  });
  for (let i = 0; i < 40; i++) await vi.advanceTimersByTimeAsync(10);
  assert.equal(await out, true);
});

test("a dropping clock restarts the poll's count", async () => {
  let elapsed = 100 * INSNS_PER_MS;
  const clock = emulatedClock(async () => ({ elapsed: (elapsed -= INSNS_PER_MS) }));
  let reads = 0;
  const out = poll(clock, async () => ++reads > 5, Boolean, {
    withinMs: 100_000,
    intervalMs: 3000,
    stalledPolls: 5,
    message: 'm',
  });
  for (let i = 0; i < 8; i++) await vi.advanceTimersByTimeAsync(3000);
  assert.equal(await out, true);
});

test('a halted DSP does not stop the clock', async () => {
  let elapsed = 0;
  const clock = emulatedClock(async () => ({ mode: 'free', audio: { frames: 1000 }, elapsed: (elapsed += 1_320_000) }));
  const out = poll(clock, async () => false, Boolean, {
    withinMs: 50,
    intervalMs: 1,
    stalledPolls: 40,
    message: 'm',
  }).then(
    () => 'ok',
    (e: Error) => e,
  );
  for (let i = 0; i < 20; i++) await vi.advanceTimersByTimeAsync(5);
  const error = await out;
  assert.ok(error instanceof Error && error.message.includes('m: not seen within 50 ms'), String(error));
});

test('emulatedProbe ends a lost probe after its emulated bound, however slow the wall clock', async () => {
  let t = 0;
  let cut = false;
  const probe = emulatedProbe({ now: async () => (t += 10) });
  const out = probe(
    ({ signal }) =>
      new Promise<string>((resolve) =>
        signal.addEventListener(
          'abort',
          () => {
            cut = true;
            resolve('aborted');
          },
          { once: true },
        ),
      ),
    200,
  );
  // a reading every 100 ms of wall time sees 10 emulated ms more; the first one is the start of the count
  await vi.advanceTimersByTimeAsync(100 * 20);
  assert.equal(cut, false, '190 emulated ms do not end it, though 2 s of wall time have passed');
  await vi.advanceTimersByTimeAsync(100);
  assert.equal(cut, true, '200 emulated ms do');
  await vi.advanceTimersByTimeAsync(100); // the reading loop ends at its next tick
  assert.equal(await out, 'aborted');
});

test('a probe whose every clock reading rejects is cut after M readings, not before', async () => {
  // 20 readings without movement end a probe, 30 unanswered ones (`unansweredLimit`); one reading every 100 ms
  const probe = emulatedProbe({ now: () => Promise.reject(new Error('gone')) }, { stalledPolls: 20 });
  let cut = false;
  const out = probe(
    ({ signal }) =>
      new Promise<string>((resolve) =>
        signal.addEventListener(
          'abort',
          () => {
            cut = true;
            resolve('aborted');
          },
          { once: true },
        ),
      ),
    1e9,
  );
  await vi.advanceTimersByTimeAsync(100 * 29);
  assert.equal(cut, false, 'fewer than M rejected readings do not cut it');
  await vi.advanceTimersByTimeAsync(100);
  assert.equal(cut, true, 'the Mth rejected reading cuts it');
  await vi.advanceTimersByTimeAsync(100); // the reading loop ends at its next tick
  assert.equal(await out, 'aborted');
});

test('a probe is cut at once when the connection is closed', async () => {
  vi.useRealTimers();
  const probe = emulatedProbe({ now: async () => 0 }, { closedReason: () => new Error('socket closed') });
  const out = await probe(
    ({ signal }) =>
      new Promise<string>((resolve) => signal.addEventListener('abort', () => resolve('aborted'), { once: true })),
    1e9,
  );
  assert.equal(out, 'aborted');
});

test('a probe that answers is not cut', async () => {
  vi.useRealTimers();
  let t = 0;
  const probe = emulatedProbe({ now: async () => (t += 10) });
  const out = await probe(async ({ signal }) => (signal.aborted ? 'aborted' : 'answer'), 200);
  assert.equal(out, 'answer');
});

test('steppedClock: a wait bounded by N emulated ms polls until the stepped clock reaches N, not for a read count', async () => {
  let instructions = 0;
  let reads = 0;
  const clock = steppedClock(
    async () => ({ elapsed: instructions }),
    async (n) => void (instructions += n),
  );
  const seen = poll(
    clock,
    async () => ++reads,
    () => false,
    { withinMs: 6600, intervalMs: 100, message: 'never' },
  );
  await assert.rejects(seen, /within 6600 ms of emulated time/);
  assert.ok(reads > 60, `${reads} reads: past the 65-read wall bound`);
  assert.equal(instructions / INSNS_PER_MS, 6600);
});

test('steppedClock: pause steps the target by that many emulated ms and waits no wall time', async () => {
  const steps: number[] = [];
  const clock = steppedClock(
    async () => ({ elapsed: 0 }),
    async (n) => void steps.push(n),
  );
  await clock.pause(250);
  await clock.pauseEmulated!(10);
  await clock.pause(0);
  assert.equal(
    steps.reduce((a, b) => a + b, 0),
    260 * INSNS_PER_MS,
  );
});

test('steppedClock: a long pause is several bounded steps that sum to the exact total', async () => {
  const steps: number[] = [];
  const clock = steppedClock(
    async () => ({ elapsed: 0 }),
    async (n) => void steps.push(n),
  );
  await clock.pauseEmulated!(10_000);
  await clock.pause(1234);
  assert.ok(steps.length > 40);
  assert.equal(
    steps.reduce((a, b) => a + b, 0),
    11_234 * INSNS_PER_MS,
  );
  assert.equal(Math.max(...steps) < 2_000 * INSNS_PER_MS, true);
});

/** Pause 100 ms on a stepped clock whose step rpc never returns; `statusAt(wall ms)` is what status shows then. */
async function frozenStep(statusAt: (wall: number) => Promise<EmuStatus>, wallMs: number) {
  vi.useFakeTimers();
  try {
    const start = Date.now();
    const clock = steppedClock(
      () => statusAt(Date.now() - start),
      () => new Promise<never>(() => {}),
      { stalledPolls: 3 },
    );
    const out = clock.pause(100).then(
      () => 'ok',
      (e: Error) => e,
    );
    await vi.advanceTimersByTimeAsync(wallMs);
    return await Promise.race([out, Promise.resolve('pending')]);
  } finally {
    vi.useRealTimers();
  }
}

test('steppedClock: a step whose count stays frozen fails after the stalled readings with the last count', async () => {
  const error = await frozenStep(async () => ({ elapsed: 7 * INSNS_PER_MS, cf: { icount: 99 } }), 10_000);
  assert.ok(error instanceof Error && error.message.includes('no progress in 3 status readings'), String(error));
  assert.match(error.message, /99/);
});

test('steppedClock: a status that never answers fails the step after M unanswered readings', async () => {
  const error = await frozenStep(() => new Promise<never>(() => {}), 60_000);
  assert.ok(error instanceof Error && error.message.includes('no reply to 5 status readings'), String(error)); // unansweredLimit(3)
});

test('steppedClock: a slow step that keeps advancing never fails, however long it takes', async () => {
  const error = await frozenStep(async (wall) => ({ elapsed: wall * 10, cf: { icount: wall } }), 600_000);
  assert.equal(error, 'pending');
});

test('bootProgress is true while a job runs and the clock or the job count moved, and for the look where the job ended', async () => {
  let status: EmuStatus = { elapsed: 0 };
  const look = bootProgress(async () => status);
  assert.equal(await look(), false); // the baseline
  status = { elapsed: 0, job: { kind: 'boot', icount: 10 } }; // a cold boot holds the main clock at 0 and moves the job count
  assert.equal(await look(), true);
  status = { elapsed: 0, job: { kind: 'boot', icount: 20 } };
  assert.equal(await look(), true);
  status = { elapsed: 0, job: { kind: 'boot', icount: 20 } }; // nothing moved
  assert.equal(await look(), false);
  status = { elapsed: 0, job: { kind: 'boot', icount: 30 } };
  assert.equal(await look(), true);
  status = { elapsed: 5 * INSNS_PER_MS }; // the job ended: the clock jumped by the boot, a finished boot
  assert.equal(await look(), true);
  status = { elapsed: 6 * INSNS_PER_MS }; // the clock runs on but nothing boots
  assert.equal(await look(), false);
});

test('guardProgress: a run that resolves returns its value and leaves no timer', async () => {
  vi.useFakeTimers();
  try {
    const value = await guardProgress(
      async () => ({ elapsed: 0 }),
      async () => 42,
      { stalledPolls: 3 },
    );
    assert.equal(value, 42);
    assert.equal(vi.getTimerCount(), 0);
  } finally {
    vi.useRealTimers();
  }
});

test('guardProgress: a run that fails with its own error keeps that error', async () => {
  await assert.rejects(
    guardProgress(
      async () => ({ elapsed: 0 }),
      async () => {
        throw new Error('rpc refused');
      },
    ),
    /rpc refused/,
  );
});

test('guardProgress: a status that never answers while the run resolves leaves no timer', async () => {
  vi.useFakeTimers();
  try {
    let resolve!: (v: number) => void;
    const run = new Promise<number>((r) => (resolve = r));
    const guarded = guardProgress(
      () => new Promise<never>(() => {}),
      () => run,
      { stalledPolls: 3 },
    );
    await vi.advanceTimersByTimeAsync(2500); // the watch has asked for a status that never comes
    resolve(7);
    assert.equal(await guarded, 7);
    assert.equal(vi.getTimerCount(), 0);
  } finally {
    vi.useRealTimers();
  }
});

test('guardProgress: a stall cancels the job; the DSP frame measure sees a halted DSP behind a running ColdFire', async () => {
  vi.useFakeTimers();
  try {
    let icount = 0;
    let cancelled = 0;
    const guarded = guardProgress(
      async () => ({ cf: { icount: (icount += 1000) }, dsp_frames: 5 }),
      () => new Promise<never>(() => {}),
      { stalledPolls: 3, measure: framesOf, cancel: async () => void (cancelled += 1) },
    );
    const failed = assert.rejects(guarded, /no progress/);
    await vi.advanceTimersByTimeAsync(10_000);
    await failed;
    assert.equal(cancelled, 1);
  } finally {
    vi.useRealTimers();
  }
});

test('guardProgress: a status that never answers fails the run after the unanswered limit; a slow one that answers never does', async () => {
  vi.useFakeTimers();
  try {
    const dead = guardProgress(
      () => new Promise<never>(() => {}),
      () => new Promise<never>(() => {}),
      { stalledPolls: 2 },
    );
    const failed = assert.rejects(dead, /no reply to 3 status readings/); // unansweredLimit(2)
    await vi.advanceTimersByTimeAsync(20_000);
    await failed;

    // each reply takes longer than the pacing and shows movement: slow, never stalled or unanswered
    let n = 0;
    let finish!: (v: string) => void;
    const run = new Promise<string>((r) => (finish = r));
    const slow = guardProgress(
      () => new Promise((r) => setTimeout(() => r({ elapsed: (n += 1) * INSNS_PER_MS }), 3000)),
      () => run,
      { stalledPolls: 2 },
    );
    await vi.advanceTimersByTimeAsync(60_000);
    finish('done');
    assert.equal(await slow, 'done');
  } finally {
    vi.useRealTimers();
  }
});

test('guardProgress: a closed status connection fails the run at the next reading', async () => {
  vi.useFakeTimers();
  try {
    const guarded = guardProgress(
      async () => ({ elapsed: 0 }),
      () => new Promise<never>(() => {}),
      { stalledPolls: 50, closedReason: () => new Error('socket closed') },
    );
    const failed = assert.rejects(guarded, /socket closed/);
    await vi.advanceTimersByTimeAsync(2500);
    await failed;
  } finally {
    vi.useRealTimers();
  }
});
