import { describe, expect, test } from 'vitest';
import { freeClock, pollUntil, readViewStack, viewStackFacts, waitClock } from '@digi/test-support';
import { emulatorRead, type Session } from '@digi/test-support/device';
import { withSession } from '../device/session-handle.ts';

// dsp 'sharc': the gate reads the peak of the audio the DSP renders; a zero or link responder produces none, so it would never sleep.
// A stock session stands paused at the ready point, so each test decides when the guest runs.

const HOLD_S = 0.2;
const HANG_MS = 120_000;
const FAR = 300_000_000;

type Idle = { enabled: boolean; idle: boolean; hold_s: number; supported: boolean };

const rpc = <T>(session: Session, method: string, params: object = {}) => session.client.call<T>(method, params);
const idle = async (session: Session) => (await rpc<{ idle: Idle }>(session, 'status')).idle;

/**
 * The `idle` event with this value, or the state when it is already so. A host event, not wall time: the abort is only a hang guard. An event that was
 * queued before a change of state is stale, so the state is read again when one arrives.
 */
async function becomes(session: Session, want: boolean): Promise<void> {
  const abort = new AbortController();
  const guard = setTimeout(() => abort.abort(), HANG_MS);
  try {
    if ((await idle(session)).idle === want) return;
    for await (const event of session.client.events(abort.signal)) {
      if (event.kind === 'idle' && event.idle === want && (await idle(session)).idle === want) return;
    }
    throw new Error(`no idle=${want} event`);
  } finally {
    clearTimeout(guard);
  }
}

const icount = async (session: Session) => Number((await session.status()).cf.icount);

async function freeRunWithGate(session: Session): Promise<void> {
  await session.client.eventsSubscribe(['idle']);
  await rpc(session, 'run.idle', { enabled: true, hold_s: HOLD_S });
  await rpc(session, 'run.mode', { mode: 'free' });
}

describe.each([
  { device: 'dt2', firmware: '1.17' },
  { device: 'dn2', firmware: '1.12' },
] as const)('idle gate on $device $firmware', ({ device, firmware }) => {
  // sharc: the subject is the idle gate of the SHARC engine itself (engine semantics, no firmware DSP call)
  const h = withSession({ device, firmware, dsp: 'sharc', restart: false });

  // Firmware only: the two ColdFire words of the port (`cf.project.value.transport_word.first` and `.second`) are what the firmware keeps for "the sequencer
  // plays"; the gate sleeps on them and nothing else shows whether they are the right words.
  test('a playing sequencer keeps the gate awake and a stopped one lets it sleep', async () => {
    const { session } = h;
    await session.restart();
    await freeRunWithGate(session);
    await becomes(session, true);
    expect(await idle(session), 'the gate reports the sleep').toMatchObject({
      enabled: true,
      idle: true,
      supported: true,
    });

    // a key wakes it
    await session.client.inputTap(session.key('PLAY'), 40_000_000);
    await becomes(session, false);
    const clock = freeClock(session);
    await waitClock(clock, 10 * HOLD_S * 1000);
    expect((await idle(session)).idle, 'ten holds of quiet while PLAY runs').toBe(false);

    await session.client.inputTap(session.key('STOP'), 40_000_000);
    await becomes(session, true);
  }, 600_000);

  // Firmware only: whether the firmware acts on a key it was sent while the guest stood, and whether a key it holds down keeps the guest running
  // (a long-press timer counts firmware time), shows only on the booted image.
  test('a key press wakes the guest and the clock then runs; a held key keeps it awake', async () => {
    const { session } = h;
    await session.restart();
    await freeRunWithGate(session);
    await becomes(session, true);
    const slept = await icount(session);

    await session.client.inputTap(session.key('NO'), 4_000_000);
    await becomes(session, true);
    expect(await icount(session), 'emulated time ran on after the key').toBeGreaterThan(slept);

    const asleep = await icount(session);
    await session.client.inputButton(session.key('FUNC'), true);
    expect((await idle(session)).idle, 'the key woke it').toBe(false);
    const clock = freeClock(session);
    await waitClock(clock, 10 * HOLD_S * 1000);
    expect((await idle(session)).idle, 'ten holds of quiet while the key is down').toBe(false);
    expect(await icount(session), 'the guest ran on while the key was down').toBeGreaterThan(asleep);

    await session.client.inputButton(session.key('FUNC'), false);
    await becomes(session, true);
  }, 600_000);

  // Firmware only: the digest compares the whole guest, ColdFire and DSP, which only the booted firmware can fill.
  test('a run that slept and was woken reaches the digest of the run that never slept', async () => {
    const { session } = h;
    const digest = async () => (await rpc<{ digest: string }>(session, 'state.digest', { arch: true })).digest;

    // Both runs restart from the same kind of state (paused, after a run), so the ready point is the same instruction.
    await session.restart();
    await rpc(session, 'run.mode', { mode: 'paused' });
    await session.client.runUntil({ icount: (await icount(session)) + 1_000_000 });
    await session.restart();
    await rpc(session, 'run.mode', { mode: 'paused' });
    const start = await icount(session);
    const target = start + FAR;
    await session.client.runUntil({ icount: target });
    const straight = await digest();
    const reached = await icount(session);

    await session.restart();
    await rpc(session, 'run.mode', { mode: 'paused' });
    expect(await icount(session), 'both runs start at the same ready point').toBe(start);
    await freeRunWithGate(session);
    await becomes(session, true);
    const slept = await icount(session);
    expect(slept, 'it slept before the target').toBeLessThan(target);
    expect(await icount(session), 'emulated time stands still while it sleeps').toBe(slept);

    // a request that writes wakes it; paused, so nothing but the job steps on after it
    await rpc(session, 'run.mode', { mode: 'paused' });
    expect((await idle(session)).idle, 'the request woke it').toBe(false);
    await session.client.runUntil({ icount: target });
    expect(await icount(session), 'the job ends on the same instruction').toBe(reached);
    expect(await digest(), 'the guest state at the same emulated time').toBe(straight);
  }, 600_000);

  // Firmware only: that the ColdFire stays busy through a project save (so the gate, which reads the idle-loop share, does not sleep mid-write) shows only on the
  // firmware; the end of the save is the firmware's own view change (its dialog closes), as no runtime is loaded to log PROJECT_SAVED.
  test('the gate does not sleep while a project save runs, and sleeps after it', async () => {
    const { session } = h;
    const facts = viewStackFacts(device);
    const read = emulatorRead(session);
    const stack = async () =>
      (facts ? await readViewStack(read, facts) : []).map((v) => `${v.view}:${v.vptr}`).join(',');
    await session.restart();
    await freeRunWithGate(session);
    await becomes(session, true);

    // Every key wakes the gate; the menus may let it sleep between keys, as the firmware waits for the next one. Each key is done when the view stack changes.
    const clock = freeClock(session);
    const viewChanges = async (before: string) =>
      pollUntil(clock, stack, (now) => now !== before, {
        intervalMs: 20,
        withinMs: 20_000,
        message: 'the view stack changes',
      });
    const tap = async (key: string, held?: string) => {
      const before = await stack();
      if (held) await session.client.inputButton(session.key(held), true);
      await session.client.inputTap(session.key(key), 4_000_000);
      if (held) await session.client.inputButton(session.key(held), false);
      await viewChanges(before);
    };
    await tap('SETTINGS', 'FUNC');
    await tap('YES'); // the slot list: the name editor
    await becomes(session, true); // quiet in the editor: asleep, as the firmware waits for a key

    // The key that saves. The firmware has no save-done word without the runtime, so the proof is the gate's own timing: it sleeps after `HOLD_S` of idle, so
    // its first sleep minus the hold is when the firmware went quiet. That must be well past the hold after the key, i.e. the write ran longer than the hold
    // and the gate stayed awake through it (a gate that read the write as idle would sleep one hold after the key).
    const depth = (await stack()).split(',').length;
    const keyMs = await clock.now();
    await session.client.eventsSubscribe(['idle']);
    await session.client.inputTap(session.key('YES'), 4_000_000);
    await becomes(session, true);
    const sleptMs = await clock.now();
    const busyMs = sleptMs - HOLD_S * 1000 - keyMs;
    console.log(
      `project save: the firmware worked ${busyMs.toFixed(0)} emulated ms after the key; the hold is ${HOLD_S * 1000} ms`,
    );
    expect((await stack()).split(',').length, 'the name editor closed: the save was taken').toBe(depth - 1);
    expect(busyMs, 'the write ran longer than the hold, with the gate awake').toBeGreaterThan(HOLD_S * 1000);
  }, 600_000);
});
