import type { TestRuntime } from '@digi/test-support/device/test-runtime';
import { topChanged } from '../ui.ts';
import { panelKeys } from './panel-keys.ts';

// The stock sampler on DT2 1.17 through the panel: the steps of its machine choice, of its sample slot choice and of SAMPLING's REPLACE, shared by the
// stock slot lifetime proof and the tests that use the stock sampler as their reference. One owner of these key sequences.

type Rt = Pick<TestRuntime, 'session' | 'ui'>;

/** The title row of the frame. Column-major OLED: the top eight pixels are byte 7 of each column. */
export function oledTitle(data: string | undefined): string {
  if (!data) throw new Error('SAMPLES navigation requires decoded OLED bytes');
  const raw = Buffer.from(data, 'base64');
  if (raw.length !== 1024) throw new Error(`an OLED frame has 1024 bytes, got ${raw.length}`);
  return Buffer.from(raw.filter((_, index) => index % 8 === 7)).toString('hex');
}

/** Select track 1, open its machine chooser and put the cursor on the first row, the first stock machine. */
export async function highlightFirstMachine(runtime: Rt): Promise<void> {
  const ui = panelKeys(runtime);
  await ui.tap('NO');
  await ui.chord('TRK', 'TRIG 1');
  await runtime.ui.tap('SRC', { held: 'FUNC', until: { view: 'machine_list' } });
  for (let i = 0; i < 16; i++) await ui.tap('UP');
}

/** YES on the highlighted row until the chooser closes, then the track's SRC page. A row of another machine than the track's takes two: the first YES redraws the
 * chooser, which asks to confirm, and leaves it open. */
export async function takeHighlightedMachine(runtime: Rt): Promise<void> {
  const read = async () => ({
    top: (await runtime.ui.stack())[0]!.view,
    frame: (await runtime.session.client.framebufferGet({ hash: true })).sha256,
  });
  const chooser = await read();
  let now = chooser;
  await runtime.ui.tap('YES', {
    until: { state: async () => (now = await read()), done: (s) => s.top !== chooser.top || s.frame !== chooser.frame },
  });
  if (now.top === chooser.top) await runtime.ui.tap('YES', { until: { stack: topChanged } });
  await panelKeys(runtime).tap('SRC');
}

/** From the SRC page: open the sample popup and take project slot 1 (a knob detent alone can land on another reference to the same file). The waits are fixed: after a
 * REPLACE the knob does not always open the popup (seen once: the view stack stayed the main screen's for 5 s), and nothing tells beforehand that it will. */
export async function pickSlotOne(runtime: Rt, onPopup?: () => Promise<unknown>): Promise<void> {
  const ui = panelKeys(runtime);
  await ui.turn('ENC D', 1);
  for (let i = 0; i < 16; i++) await ui.tap('UP');
  await ui.tap('DOWN');
  await onPopup?.();
  await ui.tap('YES');
  await ui.settle(300);
}

/** NO up the SAMPLING pages until the root menu, known by its title, shows. False when it did not within 6 levels (blind NOs can close the menu). */
export async function returnToSamplesRoot(runtime: Rt, rootTitle: string): Promise<boolean> {
  for (let depth = 0; depth < 6; depth++) {
    const frame = await runtime.session.client.framebufferGet({ hash: true, data: true });
    if (oledTitle(frame.data_b64) === rootTitle) return true;
    await panelKeys(runtime).tap('NO');
  }
  return false;
}

/** From the SAMPLES root: PROJECT RAM, slot A001, its action menu with the cursor on REPLACE. */
export async function highlightReplaceSlotOne(runtime: Rt): Promise<void> {
  const ui = panelKeys(runtime);
  for (let i = 0; i < 4; i++) await ui.tap('UP');
  await ui.tap('DOWN');
  await ui.tap('YES'); // PROJECT RAM
  for (let i = 0; i < 16; i++) await ui.tap('UP');
  await ui.tap('DOWN'); // A001, not A000/OFF
  await ui.tap('RIGHT');
  for (let i = 0; i < 8; i++) await ui.tap('UP');
  for (let i = 0; i < 3; i++) await ui.tap('DOWN'); // REPLACE, not UNLOAD
}
