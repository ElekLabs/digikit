import path from 'node:path';
import { hasDsp, hasPeerAudio, repoRoot, type Device } from './firmware-inputs.ts';
import { DEFAULT_DSP, DSP_MODE_FACTS, type EmulatorDsp } from './emulator/dsp-mode.ts';
import type { Client } from '@digi/control-client';

// The pure policy of a device session (which DSP mode, how much free space, where the card cache is): what a unit test may import without
// the session that boots firmware (device/session.ts).

/** Content-named card images that the device tests share between runs (tests/regression/runtime/card-cache.ts; `DIGI_CARD_CACHE` moves it for host tests). A baseline card may live here. */
export const cardCacheRoot = (): string =>
  process.env.DIGI_CARD_CACHE || path.join(repoRoot(), 'dist/session-cache/cards');

/** ColdFire instructions per emulated millisecond (the oracle clock). */
export const MS = 132_000;
/** A session refuses to start on a volume with less free space (card images and run dirs add up). */
// Measured need is well under 1 GB per run (run dir 4 KB-107 MB, shared cards 562 MB); the margin covers parallel slots and snapshots, and leaked dirs are cleaned by `mise run clean:runs`.
const DEFAULT_MIN_FREE_GB = 5;

/** The free space a session needs: `DIGI_MIN_FREE_GB` (a non-negative number) or the default. */
export function minFreeGb(env: string | undefined = process.env.DIGI_MIN_FREE_GB): number {
  if (env === undefined) return DEFAULT_MIN_FREE_GB;
  const text = env.trim();
  if (!/^\d+(\.\d+)?$/.test(text))
    throw new Error(`DIGI_MIN_FREE_GB must be a non-negative decimal number, got "${env}"`);
  return Number(text);
}
/**
 * A coupled mode has a ColdFire-side DSP link that acknowledges the code channel: `sharc`, and `link` (no DSP state, no audio). A peer-CPU device has no
 * code channel (its link answers the peer mailbox only), so no mode of it does.
 */
export const acksCodeChannel = (dsp: DspMode, peerAudio: boolean): boolean =>
  !peerAudio && dsp !== 'cold' && DSP_MODE_FACTS[dsp].acksCodeChannel;

/** Whether `dsp` runs the device's real DSP: the SHARC, or (`cold` on a peer-CPU device) the second CPU's program. */
export const runsRealDsp = (dsp: DspMode, peerAudio: boolean): boolean =>
  dsp === 'sharc' || (dsp === 'cold' && peerAudio);

/** What an empty-start baseline shows once loaded: the mode's own status, and audio exactly when the SHARC runs. */
export const emptyBaselineCoupled = (dsp: DspMode, status: { dsp?: string; audio?: unknown }): boolean =>
  status.dsp === dsp && (status.audio != null) === (dsp === 'sharc');

/** The emulator modes of `EmulatorDsp` and `cold`: no DSP and no snapshot (every load boots cold). */
export type DspMode = EmulatorDsp | 'cold';

/** The daemon spawns with no firmware, so it has no emulator (and no write-watch log) until the first load: cold boots and the link responder (its patched load enables it). */
export const spawnsWithoutFirmware = (dsp: DspMode): boolean =>
  dsp === 'cold' || DSP_MODE_FACTS[dsp].spawnsWithoutFirmware;

/**
 * The mode a device runs for the one asked (`undefined`: none asked), the one mapping from the device's capability. A SHARC device runs what was asked. A device
 * whose DSP is a peer CPU (`[capabilities] dsp = "peer"`) has no SHARC and no ready snapshot: `link` and `zero` are its responder with the audio frame clock,
 * and `cold` and `sharc` both mean its real DSP, the peer program (`cold`). A device without a DSP boots cold.
 */
export function dspOnDevice(device: Device, asked: DspMode | undefined): DspMode | undefined {
  if (hasDsp(device)) return asked;
  if (!hasPeerAudio(device)) return 'cold';
  return asked === 'sharc' ? 'cold' : asked;
}

/**
 * The one place that decides the DSP mode of a session (`Session.start`; `rigPlan` uses `dspOnDevice` for the same mapping). An explicit `dsp` wins;
 * otherwise `DEFAULT_DSP` (`link`): the DSP-part services load and the heartbeat runs, with no DSP code, so the cost is that of a ColdFire-only run. A test
 * that needs DSP audio, a word the DSP wrote or a machine/FX module's DSP path passes `dsp: 'sharc'`, and a test of the absence of a DSP passes `dsp: 'zero'`,
 * each with its reason beside it. The session refuses audio and DSP RPCs without the SHARC (`DSP_ONLY_RPC`; `dsp.peek` and `dsp.peek_word` also on `link`),
 * so a wrongly classified test fails loudly. `DIGI_DSP_FORCE` applies on a SHARC device only: a peer-CPU device keeps the mode its test declared.
 */
export function resolveDsp(
  options: { device: Device; dsp?: DspMode },
  forced: string | undefined = process.env.DIGI_DSP_FORCE,
): DspMode {
  const force = hasDsp(options.device) ? forcedDsp(forced) : undefined;
  return dspOnDevice(options.device, force ?? options.dsp) ?? DEFAULT_DSP;
}

/**
 * `DIGI_DSP_FORCE=sharc|link` runs every session on a SHARC device in that mode: the equivalence proof of the link responder's memory
 * (`tools/devtools/link_memory_equiv.mjs`) boots one test in both modes. Not for tests; a test that needs a mode says so.
 */
function forcedDsp(forced: string | undefined): EmulatorDsp | undefined {
  if (forced === undefined || forced === '') return undefined;
  if (forced !== 'sharc' && forced !== 'link') throw new Error(`DIGI_DSP_FORCE is sharc or link, got "${forced}"`);
  return forced;
}

type StepClient = Pick<Client, 'cancelJob'>;
/** `cancel` for a stepped clock: ends the daemon job a stalled step left running. */
export const cancelJob = (client: StepClient) => () => client.cancelJob();

/** RPC methods that read audio, PCM or DSP state: without a DSP they would answer zeros or nothing. */
const DSP_ONLY_RPC = /^(pcm|dsp|audio|sharc)\./;

/** The DSP memory reads the link responder answers: the words the ColdFire wrote through the code channel (`periph::dsp_shadow`); any other byte is unknown and fails the read. */
const LINK_MEMORY_RPC = /^dsp\.peek(_word)?$/;

export const isDspOnlyRpc = (method: string): boolean => DSP_ONLY_RPC.test(method);

/** A SHARC device's `link` answers the words the ColdFire wrote through the code channel; a peer-CPU device has no code channel (its link answers the mailbox only). */
export const isLinkMemoryRpc = (method: string, dsp: DspMode, peerAudio: boolean): boolean =>
  dsp === 'link' && !peerAudio && LINK_MEMORY_RPC.test(method);

/**
 * Whether a session refuses an RPC: the DSP-only ones without the SHARC, so a wrongly classified test fails loudly. A peer-CPU device's `cold` session runs the real peer
 * program and may tap its PCM; its `link` and `zero` read neither PCM nor peer words.
 */
export function dspRpcRefused(method: string, dsp: DspMode, peerAudio: boolean): boolean {
  if (!DSP_ONLY_RPC.test(method) || dsp === 'sharc') return false;
  const peerCapture = dsp === 'cold' && peerAudio && method === 'pcm.tap';
  return !peerCapture && !isLinkMemoryRpc(method, dsp, peerAudio);
}
