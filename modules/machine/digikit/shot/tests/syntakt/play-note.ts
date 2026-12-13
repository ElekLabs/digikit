import fs from 'node:fs';
import path from 'node:path';
import { parseFloatWav } from '@digi/signal';
import { MS, emulatorClock, waitClock } from '@digi/test-support';
import type { PatchedSession } from '@digi/regression/test-runtime.ts';
import { expect } from 'vitest';
import { measure } from '../../../../../../packages/sharc-rig-kit/src/pcmpin.ts';

/**
 * One trig of `track` captured as PCM: waits for the tail of an earlier note, taps TRIG, optionally calls `during` 120 ms into the note (a diagnostic read; its text comes back as
 * `diag`), and returns the pitch, peak level, onset and the mono samples. The clock runs free (a paused run that steps MAIN alone leaves the peer and the converter out of step);
 * a block the converter missed fails the note.
 */
export async function playNote(
  { session }: Pick<PatchedSession, 'session'>,
  name: string,
  track: number,
  { noteMs = 450, during }: { noteMs?: number; during?: () => Promise<string> } = {},
) {
  const { client } = session;
  await waitClock(emulatorClock(session), 800); // the tail of an earlier note ends
  const wav = path.join(session.runDir, `${name}.wav`);
  let diag = '';
  const missingBefore = (await session.status()).audio?.missing_blocks ?? 0;
  await client.call('pcm.tap', { action: 'capture', path: wav });
  try {
    await client.inputTap(session.key(`TRIG ${track}`), 200 * MS);
    await waitClock(emulatorClock(session), 120);
    if (during) diag = await during();
    await waitClock(emulatorClock(session), noteMs - 120);
  } finally {
    await client.call('pcm.tap', { action: 'capture_stop' });
  }
  const { audio } = await session.status();
  const missing = (audio?.missing_blocks ?? 0) - missingBefore;
  expect(missing, `${missing} audio blocks missing during ${name}: ${JSON.stringify(audio?.continuity)}`).toBe(0);
  const { samples, rate, channels } = parseFloatWav(fs.readFileSync(wav));
  const { fp } = measure(samples, { rate, channels, windowFrames: 4096 });
  const mono = Array.from({ length: Math.floor(samples.length / channels) }, (_, i) => samples[i * channels]!);
  return { hz: fp.periodic?.pitch.hz ?? 0, peakDb: fp.peak_db, onset: fp.onset, wav, diag, mono, rate };
}
