import { encoder, word, wordBase } from '@digi/test-support';
import { type Session } from '@digi/test-support/device';
import type { TestRuntime } from '@digi/test-support/device/test-runtime';
import { REDRAW, SETTLE, type Rt } from './panel-waits.ts';
import { rpc } from './guest-access.ts';
import { awaitSilentOutput, captureNote, pausedTrigger } from './note-capture.ts';
import { frames } from './dsp-state.ts';
import type { FxProfile } from './fx-session.ts';

export async function halfword(session: Session, address: number): Promise<number> {
  const value = await word(session, wordBase(address));
  const offset = address % 4;
  if (offset <= 2) return (value >>> (8 * (2 - offset))) & 0xffff;
  return ((value & 0xff) << 8) | ((await word(session, wordBase(address) + 4)) >>> 24);
}

/** Write the halfword at `address` (big endian) through the daemon's ColdFire poke, keeping the neighbouring halfword. A halfword inside one word goes in one poke, so
 * the firmware never sees a half-written value (a byte-wise write showed 0x194F between 0x1D4F and 0x1900 to the parameter observer); only one that straddles two words
 * takes two pokes. */
export async function pokeHalfword(session: Session, address: number, value: number): Promise<void> {
  const offset = address % 4;
  if (offset <= 2) {
    const shift = 8 * (2 - offset);
    const at = wordBase(address);
    const old = await word(session, at);
    await rpc(session, 'mem.cf.poke', {
      addr: at,
      value: ((old & ~(0xffff << shift)) | ((value & 0xffff) << shift)) >>> 0,
    });
    return;
  }
  for (let i = 0; i < 2; i++) {
    const at = address + i;
    const shift = 8 * (3 - (at % 4));
    const old = await word(session, wordBase(at));
    const byte = (value >>> (8 * (1 - i))) & 0xff;
    await rpc(session, 'mem.cf.poke', {
      addr: wordBase(at),
      value: ((old & ~(0xff << shift)) | (byte << shift)) >>> 0,
    });
  }
}

/** The address of Sound word `index` (the mirror index) of `track` (0 based): the array starts 0x14 into the track's Sound object. */
export async function soundWordAddress(
  session: Session,
  profile: FxProfile,
  track: number,
  index: number,
): Promise<number> {
  return (
    (await word(session, profile.fx.kit_ptr)) +
    profile.fx.sound_off +
    profile.fx.sound_stride * track +
    0x14 +
    2 * index
  );
}

export async function soundImage(session: Session, profile: FxProfile, track: number): Promise<number[]> {
  const base = (await word(session, profile.fx.kit_ptr)) + profile.fx.sound_off + profile.fx.sound_stride * track;
  const result: number[] = [];
  for (let index = 0; index < Math.floor(profile.fx.sound_stride / 2); index++)
    result.push(await halfword(session, base + 2 * index));
  return result;
}

export async function amountShown(session: Session, profile: FxProfile, track: number, cell = 0): Promise<number> {
  const base = (await word(session, profile.fx.kit_ptr)) + profile.fx.sound_off + profile.fx.sound_stride * track;
  return (await halfword(session, base + 0x14 + 2 * profile.fx.send_indices[cell]!)) >>> 8;
}

/** Legacy fast-event bursts, then single slow detents; preserve acceleration and settling. */
export async function setAmount(rt: Rt, profile: FxProfile, enc: string, track: number, want: number, cell = 0) {
  const { session } = rt;
  for (let attempt = 0; attempt < 200; attempt++) {
    const got = await amountShown(session, profile, track, cell);
    if (got === want) {
      await rt.ui.wait({ ms: 40, why: SETTLE });
      return;
    }
    const error = want - got;
    const fast = Math.abs(error) > 12;
    for (let event = 0; event < (fast ? 2 : 1); event++) {
      await session.client.inputTurn(encoder(enc), (error > 0 ? 1 : -1) * (fast ? 8 : 1));
      await rt.ui.wait({ ms: fast ? 2 : 40, why: 'spacing of the encoder events' });
    }
    await rt.ui.wait({ ms: 120, why: SETTLE });
  }
  throw new Error(`turning ${enc}: shows ${await amountShown(session, profile, track, cell)}, wanted ${want}`);
}

/** Already-selected input: legacy note boundary offset and 1500-frame hold, without reopening the machine list. */
export async function trackNote(
  runtime: TestRuntime,
  file: string,
  triggerFrame: number,
  longestGapFrames: number,
): Promise<void> {
  await awaitSilentOutput(runtime.session, longestGapFrames); // a second note of the same runtime starts after the first has ended
  // the fixed frame when the setup (boot and UI legs) is done before it; otherwise a trigger a lead past the stopped clock, never a wait for a later fixed frame
  const now = await frames(runtime.session);
  const trigger = now < triggerFrame - 20 ? triggerFrame : (await pausedTrigger(runtime.session)).trigger;
  await captureNote(runtime.session, { file, trigger, tag: 'track send note' });
}

export async function selectTrack(rt: Rt, n: number) {
  await rt.ui.tap(`TRIG ${n}`, { until: { ms: 400, why: REDRAW }, held: 'TRK' });
}

export async function kitMenu(rt: Rt, entry: number) {
  await rt.ui.tap('PRESET', { until: { ms: 500, why: REDRAW } });
  await rt.ui.tap('RIGHT', { until: { ms: 200, why: REDRAW } });
  for (let i = 0; i < 2; i++) await rt.ui.tap('UP', { until: { ms: 100, why: REDRAW } });
  for (let i = 0; i < entry; i++) await rt.ui.tap('DOWN', { until: { ms: 100, why: REDRAW } });
}

export async function kitSlotOne(rt: Rt) {
  for (let i = 0; i < 4; i++) await rt.ui.tap('UP', { until: { ms: 80, why: REDRAW } });
}
