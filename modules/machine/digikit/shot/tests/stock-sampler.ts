import { expect } from 'vitest';
import { memory } from '@digi/regression/runtime/memory.ts';
import { expectPollEmulated } from '@digi/regression/runtime/waits.ts';
import { panelKeys } from '@digi/regression/runtime/flows/panel-keys.ts';
import {
  highlightFirstMachine,
  highlightReplaceSlotOne,
  oledTitle,
  pickSlotOne,
  returnToSamplesRoot,
  takeHighlightedMachine,
} from '@digi/regression/runtime/flows/stock-sampler.ts';
import type { TestRuntime } from '@digi/test-support/device/test-runtime';

// The stock sampler on DT2 1.17 as the reference of our tests: the first stock machine on track 1, and a transferred file put into project slot A001 with
// SAMPLING's REPLACE (the key sequences: tests/regression/runtime/flows/stock-sampler.ts).

const DSP_SLOTS = 0x257810;

type Rt = Pick<TestRuntime, 'session' | 'ui'>;

/** Track 1 plays the first stock machine (SRC page, row 0); `replaceSlotOne` binds the project's slot 1 to it. */
export async function selectStockSampler(runtime: Rt): Promise<void> {
  await highlightFirstMachine(runtime);
  await takeHighlightedMachine(runtime);
}

/** The DSP slot table entry of project slot 1: bytes per channel and the stereo flag, or null while it is unknown. */
export async function slotOne(runtime: Rt) {
  const entry = await memory(runtime.session).dsp(DSP_SLOTS + 0x14, 20);
  if (entry.unknown) return null;
  const b = Buffer.from(entry.hex, 'hex');
  return { bytes: b.readUInt32LE(8), stereo: b.readUInt32LE(16) };
}

/** REPLACE project slot A001 with a file of the transferred folder. `remembered`: the browser already stands in that folder, on the file the slot holds, and the new file
 * is `rows` rows from it (default 1: the next file; negative: above). `rootTitle`: the title of the root of SAMPLES, once a call returned it. Returns when the DSP slot
 * table shows the new file, on the SRC page of track 1 with project slot 1 bound: REPLACE leaves the sample menu open, and the next call starts from the SRC page. */
export async function replaceSlotOne(
  runtime: Rt,
  want: { bytes: number; stereo: number },
  opts: { remembered: boolean; rootTitle?: string; rows?: number },
): Promise<string> {
  const { session } = runtime;
  const ui = panelKeys(runtime);
  await ui.chord('FUNC', 50);
  // The stock UI may reopen where it was left: return to the root seen the first time.
  if (opts.rootTitle) await returnToSamplesRoot(runtime, opts.rootTitle);
  for (let i = 0; i < 4; i++) await ui.tap('UP');
  const rootTitle = opts.rootTitle ?? oledTitle((await session.client.framebufferGet({ hash: true, data: true })).data_b64);
  await highlightReplaceSlotOne(runtime);
  await ui.tap('YES');
  if (opts.remembered) {
    const rows = opts.rows ?? 1;
    for (let i = 0; i < Math.abs(rows); i++) await ui.tap(rows < 0 ? 'UP' : 'DOWN');
  } else {
    for (let i = 0; i < 16; i++) await ui.tap('UP');
    await ui.tap('DOWN');
    await ui.tap('YES'); // the folder
  }
  await ui.tap('YES');
  await expectPollEmulated(
    session,
    async () => {
      const s = await slotOne(runtime);
      return s && s.bytes === want.bytes && s.stereo === want.stereo;
    },
    (v) => expect(v).toBe(true),
    { emulatedMs: 30000, intervalMs: 50 },
  );
  await ui.chord('FUNC', 50);
  await bindSlotOne(runtime);
  return rootTitle;
}

/** After REPLACE: back to track 1, SRC page, and the slot binding of project slot 1. */
async function bindSlotOne(runtime: Rt): Promise<void> {
  const ui = panelKeys(runtime);
  await ui.chord('TRK', 'TRIG 1');
  await ui.tap('SRC');
  await pickSlotOne(runtime);
}
