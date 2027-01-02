import * as FXR from '@digi/sharc-rig-kit/fx-row';
import { runUntilFramesWithProgress, type Session } from '@digi/test-support/device';
import { expect } from 'vitest';
import { rpc } from './guest-access.ts';
import { planSymbol, type RuntimePlan } from './runtime-plan.ts';

export const FREE_PC = 0xffffffff;
/** The words of an effect row by name (`FXR.MIX`): the one place the tests get them from. */
export { FXR };

export async function dspBytes(session: Session, address: number, length: number): Promise<Buffer> {
  session.requireDspMemory('dspBytes');
  const result = await rpc<{ hex: string; unknown: number }>(session, 'dsp.peek', { addr: address, len: length });
  expect(
    result.unknown,
    `DSP bytes are known (on dsp:'link' only words the ColdFire wrote are; read DSP-written words with dsp:'sharc')`,
  ).toBe(0);
  const bytes = Buffer.from(result.hex, 'hex');
  expect(bytes.length).toBe(length);
  return bytes;
}

export async function dspWords(session: Session, address: number, count: number): Promise<number[]> {
  const bytes = await dspBytes(session, address, count * 4);
  return Array.from({ length: count }, (_, i) => bytes.readUInt32LE(i * 4));
}

/**
 * The words at `address` where `dsp:'link'` answers only what the ColdFire wrote: a word it does not know (never written, or
 * written by the DSP itself) is NaN, which no expectation accepts. The engine decides what is known; nothing here does.
 */
async function knownWords(session: Session, address: number, count: number): Promise<number[]> {
  const result = await rpc<{ hex: string }>(session, 'dsp.peek', { addr: address, len: count * 4 });
  return Array.from({ length: count }, (_, i) => {
    const hex = result.hex.slice(i * 8, i * 8 + 8);
    return hex.includes('?') ? Number.NaN : Buffer.from(hex, 'hex').readUInt32LE(0);
  });
}

/**
 * The first `slots` rows of core/fx's registry, `FXR.ROW_WORDS` each. On `dsp:'link'` the words the DSP writes (the adapter's, which only
 * the SHARC can answer) are NaN; a test that asserts on one stays on `dsp:'sharc'`.
 */
export async function rows(session: Session, plan: RuntimePlan, slots: number): Promise<number[][]> {
  const address = planSymbol(plan, 'fx.rows');
  const words =
    session.dsp === 'link'
      ? await knownWords(session, address, FXR.ROW_WORDS * slots)
      : await dspWords(session, address, FXR.ROW_WORDS * slots);
  return Array.from({ length: slots }, (_, i) => words.slice(i * FXR.ROW_WORDS, (i + 1) * FXR.ROW_WORDS));
}

export async function frames(session: Session): Promise<number> {
  session.requireDsp('frames (the DSP frame count)');
  const frame = (await session.status()).dsp_frames;
  if (typeof frame !== 'number') throw new Error('status lacks DSP frame count');
  return frame;
}

/** Run to absolute DSP frame `target`; fails only when a half emulated second makes no progress (`guardProgress`). */
export async function runToFrame(session: Session, target: number): Promise<void> {
  await runUntilFramesWithProgress(session.client, () => frames(session), target);
}

/** Run `n` more DSP frames with the same progress guard. */
export async function runFrames(session: Session, n: number): Promise<void> {
  await runToFrame(session, (await frames(session)) + n);
}
