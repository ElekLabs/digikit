import { beforeEach } from 'vitest';

/** What a test cost the emulator, from counters the daemon's `status` already serves (`audio.dsp_tiers`, `audio.dsp_core`). */
export interface EmuCost {
  /** Emulated audio seconds the DSP worker handled during the test. */
  audioS: number;
  /** SHARC instructions the DSP worker executed during the test (its guest count: deterministic, unlike host time). */
  dspInsns: number;
  /** The same instructions by execution tier: native fast-path code, ahead-of-time blocks, and the interpreter (they sum to `dspInsns`). */
  tiers: { fast: number; aot: number; interp: number };
  /** The DSP image name of the generated core the session runs (`core-a`); a delta never spans two cores. */
  core: string;
}

/** The daemon's cumulative counters at one moment (since the worker started). */
export type EmuSample = EmuCost;

/** The Vitest `task.meta` key the reporter reads. */
export const META_EMU_COST = 'emuCost';

const isNumber = (v: unknown): v is number => typeof v === 'number' && Number.isFinite(v);

/** The counters in a `status` answer (pure); undefined without a SHARC worker or with a field missing. */
export function sampleOf(status: unknown): EmuSample | undefined {
  const audio = (status as { audio?: { dsp_tiers?: Record<string, unknown> | null; dsp_core?: unknown } | null } | null)
    ?.audio;
  const tiers = audio?.dsp_tiers;
  if (!tiers || typeof audio?.dsp_core !== 'string') return undefined;
  const { audio_s: audioS, instructions: dspInsns, fast_tier: fast, block_instructions: block } = tiers;
  if (!isNumber(audioS) || !isNumber(dspInsns) || !isNumber(fast) || !isNumber(block)) return undefined;
  // `block_instructions` counts the fast tier too; what no block ran is the interpreter's.
  return { audioS, dspInsns, tiers: { fast, aot: block - fast, interp: dspInsns - block }, core: audio.dsp_core };
}

/**
 * The cost between two samples (pure). Undefined when the counters cannot be differenced: another core, or a counter that
 * went backwards (the worker restarted, as a baseline reload does), so such a test records nothing instead of a wrong total.
 */
export function costBetween(start: EmuSample, end: EmuSample): EmuCost | undefined {
  if (start.core !== end.core || end.audioS < start.audioS || end.dspInsns < start.dspInsns) return undefined;
  const tiers = {
    fast: end.tiers.fast - start.tiers.fast,
    aot: end.tiers.aot - start.tiers.aot,
    interp: end.tiers.interp - start.tiers.interp,
  };
  return { audioS: end.audioS - start.audioS, dspInsns: end.dspInsns - start.dspInsns, tiers, core: end.core };
}

type StatusSource = () => Promise<unknown>;

// The status read of the file's current session; set by the session when a test first reaches its client.
let source: StatusSource | undefined;
let warned = false;

/** Names the session whose emulator the tests of this file run on: each test is then costed by two `status` reads. */
export function noteEmulator(read: StatusSource): void {
  source = read;
}

async function sample(read: StatusSource): Promise<EmuSample | undefined> {
  try {
    return sampleOf(await read());
  } catch (error) {
    if (!warned) {
      warned = true;
      console.warn(`emulator cost not recorded: ${error instanceof Error ? error.message : String(error)}`);
    }
    return undefined;
  }
}

// One root hook for the file (as dsp-usage.ts): a read before the test and, from the cleanup it returns, one after. A read
// failure is warned once and never fails a test; a test without an emulator or SHARC records nothing.
try {
  beforeEach(async ({ task }) => {
    const read = source;
    const start = read ? await sample(read) : undefined;
    if (!read || !start) return;
    return async () => {
      const end = source === read ? await sample(read) : undefined;
      const cost = end && costBetween(start, end);
      if (cost) (task.meta as Record<string, unknown>)[META_EMU_COST] = cost;
    };
  });
} catch {
  // not running under Vitest
}
