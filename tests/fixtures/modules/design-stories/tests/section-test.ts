import { emulatorSetHas, readGrayPng, readTopMenu, readTopMenuItems, readViewStack, viewClassOf, viewStackFacts } from '@digi/test-support';
import { emulatorRead } from '@digi/test-support/device';
import { oledPixel } from '@digi/workbench-core/oled-frame.ts';
import fs from 'node:fs';
import { expect } from 'vitest';
import { devicesOf } from '@digi/regression/runtime/devices.ts';
import { installModule } from '@digi/regression/runtime/module-install.ts';
import { moduleArtifact } from '@digi/regression/runtime/module-artifact.ts';
import { runtimeTests } from '@digi/regression/runtime/runtime-tests.ts';
import { pollEmulated } from '@digi/regression/runtime/waits.ts';

/**
 * The on-device half of the canvas contract tests (docs/design/design-system.md sections 8 and 12): the fixture `test/design-stories-<section>` draws each contract story of its section of `sdk/stories` (the stories marked as the contract of a public component; only those run on the device) on the real
 * `dk_canvas` of a full-screen view, and this test compares the screen with the host golden of the story (`sdk/stories/golden/<device>/<story>.png`, drawn on the host reference canvas).
 * Only the firmware shows whether the reference canvas lays out as the firmware does, so this is a device test.
 *
 * The comparison, per story, over the page rectangle (the canvas of the machines page: 99 x 53 at (25, 11), where the golden has it):
 * - outside the story's text boxes the device pixels equal the golden exactly: fills, frames, glyphs, blits and the place of every text;
 * - inside a text box the letter shapes differ in a few corner pixels (the device draws the firmware font, the golden ours), so the pixels are not compared one by one; the box must have the same ink rows (rows holding a lit pixel, rows holding a dark one) and the same first and last lit column as the golden.
 *   A text drawn a row too high or low, or a column off, fails; a corner pixel of a letter does not (docs/design/design-system.md section 8).
 * The text boxes are the ones the fixture recorded from the story's own `text` and `text_in` calls (x, y, measured width, 8 rows for the small font and 17 for the large one: the box and the rows the firmware draws its glyphs below it).
 * The strip above the page (rows 0 to 7) holds the fixture's own label and is not compared. A screen story (`DK_STORY_SCREEN`, sdk/stories/story.h) has no label and is compared over the whole screen.
 */
const REPORT = 0x0f;
const PAGE = { x: 25, y: 11, w: 99, h: 53 };

type Report = { index: number; count: number; draws: number; open: number; boxes: number; name: string; screen: boolean; box: { x: number; y: number; w: number; h: number }[] };

/** The device test of one section of the viewer: the module `test/design-stories-<section>` (the contract stories of `sdk/stories/<section>`). Each section's test file is `<section>.device.test.ts` and calls this. */
export function designStoriesTest(section: string): void {
  runtimeTests(
  `design stories on the real canvas: ${section}`,
  async (rt) => {
    const { session, dk } = rt;
    const module = `test/design-stories-${section}`;
    const device = session.options.device;
    await installModule(dk, module, moduleArtifact(device, module), { device, session });
    const report = async (): Promise<Report> => {
      const reply = await dk.request(REPORT);
      expect(reply.status, 'the module registered its command in init').toBe(0);
      const b = Buffer.from(reply.body);
      const boxes = b.readUInt32BE(16);
      const n = boxes === 0xffffffff ? 0 : boxes;
      return {
        index: b.readUInt32BE(0),
        count: b.readUInt32BE(4),
        draws: b.readUInt32BE(8),
        open: b.readUInt32BE(12),
        boxes,
        name: b.subarray(20, 52).toString('latin1').replace(/\0+$/, ''),
        screen: b.readUInt32BE(52) === 1,
        box: Array.from({ length: n }, (_, i) => ({
          x: b.readInt32BE(56 + i * 16),
          y: b.readInt32BE(60 + i * 16),
          w: b.readInt32BE(64 + i * 16),
          h: b.readInt32BE(68 + i * 16),
        })),
      };
    };

    // SETTINGS: the module's row STORIES is the last; YES opens the view
    const facts = viewStackFacts(device);
    if (!facts) throw new Error(`${device} has no [ui] facts`);
    const readMem = emulatorRead(session);
    // the firmware builds its view stack at start and pushes the help bubble last: only then is it at rest and takes a key (a key sent while the stack is still building is lost)
    const idle = viewClassOf(device, 'help_bubble');
    await pollEmulated(session, async () => (await readViewStack(readMem, facts, 32))[0]?.vptr, (top) => top === idle, { emulatedMs: 60_000, message: 'the stack is not at rest (the help bubble on top)', retry: true });
    await rt.ui.tap('SETTINGS', { until: { view: 'settings' } });
    // the menu keeps its cursor and stops at its ends: UP to the first row, then DOWN to the last; each key waits for the cursor to land on its row
    const selected = async () => (await readTopMenu(readMem, facts)).selected;
    const step = async (key: 'UP' | 'DOWN', to: number) =>
      rt.ui.tap(key, { until: { state: selected, done: (n: number) => n === to, what: `the menu cursor on row ${to}` } });
    const rows = await readTopMenuItems(readMem, facts);
    for (let at = await selected(); at > 0; at--) await step('UP', at - 1);
    for (let at = 0; at < rows - 1; at++) await step('DOWN', at + 1);
    await rt.ui.tap('YES', { until: { state: report, done: (r: Report) => r.open === 1 && r.boxes !== 0xffffffff, what: 'the stories view open' } });
    const opened = await report();
    expect(opened.count, 'the fixture lists the contract stories of sdk/stories').toBeGreaterThan(0);

    const goldenDir = new URL(`../../../../../sdk/stories/golden/${device}/`, import.meta.url);
    const mismatches: string[] = [];
    for (let n = 0; n < opened.count; n++) {
      // select the story, then wait for a frame of it with its boxes recorded: the draw counter moves and the story shown is the one asked for
      const before = (await report()).draws;
      await dk.request(REPORT, new Uint8Array([n]));
      const r = await pollEmulated(session, report, (x) => x.index === n && x.boxes !== 0xffffffff && x.draws > before + 1, { emulatedMs: 20_000, message: `story ${n} was not drawn` });
      const golden = readGrayPng(fs.readFileSync(new URL(`${r.name}.png`, goldenDir)));
      const screen = await session.frameBytes();
      let different = 0;
      const shape = () => ({ lit: new Set<number>(), dark: new Set<number>(), first: Infinity, last: -Infinity });
      const inBox = r.box.map(() => ({ golden: shape(), device: shape() }));
      // a screen story (side panel, search bar) is compared over the whole screen, any other over the page rectangle
      const area = r.screen ? { x: 0, y: 0, w: golden.width, h: golden.height } : PAGE;
      for (let y = 0; y < area.h; y++)
        for (let x = 0; x < area.w; x++) {
          const g = golden.pixels[(area.y + y) * golden.width + area.x + x]! > 127;
          const d = oledPixel(screen, area.x + x, area.y + y);
          const i = r.box.findIndex((b) => x >= b.x && x < b.x + b.w && y >= b.y && y < b.y + b.h);
          if (i >= 0) {
            for (const [on, s] of [[g, inBox[i]!.golden], [d, inBox[i]!.device]] as const) {
              (on ? s.lit : s.dark).add(y);
              if (on) {
                s.first = Math.min(s.first, x);
                s.last = Math.max(s.last, x);
              }
            }
          } else if (g !== d) different++;
        }
      if (different) mismatches.push(`${r.name}: ${different} pixels differ outside the text boxes`);
      inBox.forEach((b, i) => {
        const ink = (s: ReturnType<typeof shape>) => `lit ${[...s.lit].toSorted((a, c) => a - c).join(',')} dark ${[...s.dark].toSorted((a, c) => a - c).join(',')} columns ${s.first}..${s.last}`;
        if (ink(b.golden) !== ink(b.device)) mismatches.push(`${r.name}: text box ${i} (${JSON.stringify(r.box[i])}) golden ${ink(b.golden)}, device ${ink(b.device)}`);
      });
    }
    expect(mismatches, 'the stories whose screen differs from the host golden').toEqual([]);
    // keys step through the stories, and NO closes the view
    const at = (await report()).index;
    await rt.ui.tap('RIGHT', { until: { state: report, done: (r: Report) => r.index === (at + 1) % opened.count, what: 'RIGHT showing the next story' } });
    await rt.ui.tap('NO', { until: { state: report, done: (r: Report) => r.open === 0, what: 'NO closing the view' } });
    await session.expectNoFault('the stories on the real canvas');
  },
  { dsp: 'zero', devices: devicesOf((device) => emulatorSetHas(device, 'core/ui')) },
  );
}
