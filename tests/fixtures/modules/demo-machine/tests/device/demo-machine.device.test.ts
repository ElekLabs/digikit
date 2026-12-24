import { trackSetup, withViewObserver } from '@digi/dk-session';
import { pollUntil, readGrayPng, scheduledTurns } from '@digi/test-support';
import { oledPixel } from '@digi/workbench-core/oled-frame.ts';
import { expect } from 'vitest';
import fs from 'node:fs';
import { DEBUG_MODULE } from '@digi/regression/runtime/debug-module.ts';
import { deviceProfile } from '@digi/regression/runtime/device-data.ts';
import { halfword } from '@digi/regression/runtime/fx-track-ui.ts';
import { sendCc } from '@digi/regression/runtime/midi.ts';
import { knobIndex, soundWord, viewChanged, viewWatch } from '@digi/regression/runtime/machine-list.ts';
import { pollEmulated } from '@digi/regression/runtime/waits.ts';
import { installModules } from '@digi/regression/runtime/module-install.ts';
import { moduleArtifact } from '@digi/regression/runtime/module-artifact.ts';
import { machineHash } from '@digi/regression/runtime/machine-hash.ts';
import { dynamicRange } from '@digi/regression/runtime/synth.ts';
import { expectRuntimeReady } from '@digi/regression/runtime/ready.ts';
import { runtimeTests } from '@digi/regression/runtime/runtime-tests.ts';

/**
 * The key script of the demo machine (docs/design/design-system.md, scenarios) on the real screen: the fixture `test/demo-machine` draws its pages with the same code the host stories
 * draw (src/page.c), so the page rectangle of the device is compared with the host goldens of the pages (`sdk/stories/golden/<device>/demo-machine-*.png`, sdk/stories/scenarios/demo_machine.c).
 * Only the firmware shows that the page canvas, the stock title bar around it and the encoder turns reach the module's draw as the host assumes: a device test.
 *
 * The comparison is the one of the design-stories viewer (tests/fixtures/modules/design-stories): over the page rectangle (99 x 53 at (25, 11)) the pixels outside the text boxes are equal,
 * inside a text box the device draws the firmware font and the golden ours, so only "ink where the golden has ink" is asserted. The text boxes are the ones the module recorded from the text
 * calls of its own draw (REPORT, src/module.c; sdk/include/dk/platform/canvas_record.h): no layout is computed here.
 *
 * A turn of an encoder goes through the stock encoder filter (findings 201 and 202: a dead zone after rest, steps by the parameter's role), whose result this test does not compute: it turns
 * event by event (scheduledTurns.turnUntilMoved) until the module reports that the value moved, and asserts the end state (the cell selected, the value up, no other value moved). The frames after the turns are
 * therefore not compared with the host's scenario frames (those assume one step a count); the frame of page 2, which no turn changes, is. Each step ends when the module reports the
 * draw or the value it waits for, never on the input being taken or on a frame holding still.
 */
const MODULE = 'test/demo-machine';
const REPORT = 0x0f;
const PAGE = { x: 25, y: 11, w: 99, h: 53 };
/**
 * The sample slot cell centres its icon and its number together, by the measured width of the number (sdk/include/dk/ui/widgets/slot.h), so the icon sits where the font's width puts it: the
 * device font is not ours and the icon moves by a pixel. The icon is 9 pixels wide with a gap of 2 before the number, so the strip to the left of a text call's box (the icon, a little taller than the text) is not compared either.
 */
const ICON_BESIDE_TEXT = 11;

type Box = { x: number; y: number; w: number; h: number };
type Report = { page: number; draws: number; boxes: Box[] | null; selected: number; value: number[] };

/** The key script: the golden of the frame after each step and the page it shows. The turns come between the first and the second page frames. */
const SOURCE_KEY = 'SRC'; // the logical key of the source page, the same on both devices
const FRAMES = [
  { golden: 'demo-machine-scenario-1-start', page: 0 },
  { golden: 'demo-machine-scenario-4-src', page: 1 },
];

runtimeTests(
  'the demo machine plays its key script on the host goldens',
  async (runtime) => {
    const { session, dk } = runtime;
    await expectRuntimeReady(session);
    const device = session.options.device;
    await installModules(
      dk,
      [DEBUG_MODULE, MODULE].map((id) => ({ id, artifact: moduleArtifact(device, id) })),
      { device, session },
    );
    const goldenDir = new URL(`../../../../../../sdk/stories/golden/${device}/`, import.meta.url);
    const report = async (): Promise<Report> => {
      const reply = await dk.request(REPORT);
      expect(reply.status, 'the module registered its command in init').toBe(0);
      const b = Buffer.from(reply.body);
      const count = b.readUInt32BE(8);
      // the report says its own counts (src/module.c): the parameters at word 16, their values from 20, then the boxes
      const params = b.readUInt32BE(16);
      const head = 20 + params * 4;
      return {
        page: b.readUInt32BE(0),
        draws: b.readUInt32BE(4),
        boxes:
          count === 0xffffffff
            ? null
            : Array.from({ length: count }, (_, i) => ({
                x: b.readInt32BE(head + i * 16),
                y: b.readInt32BE(head + i * 16 + 4),
                w: b.readInt32BE(head + i * 16 + 8),
                h: b.readInt32BE(head + i * 16 + 12),
              })),
        selected: b.readInt32BE(12),
        value: Array.from({ length: params }, (_, i) => b.readInt32BE(20 + i * 4)),
      };
    };
    const compare = async (name: string, page: number): Promise<string[]> => {
      const golden = readGrayPng(fs.readFileSync(new URL(`${name}.png`, goldenDir)));
      const screen = await session.frameBytes();
      const shown = await report();
      if (shown.page !== page || !shown.boxes) return [`${name}: the page drawn last is ${shown.page}, not ${page}`];
      const boxes = shown.boxes;
      const lit = boxes.map(() => ({ golden: 0, device: 0 }));
      let different = 0;
      const spot = { x0: PAGE.w, y0: PAGE.h, x1: -1, y1: -1 };
      for (let y = 0; y < PAGE.h; y++)
        for (let x = 0; x < PAGE.w; x++) {
          const g = golden.pixels[(PAGE.y + y) * golden.width + PAGE.x + x]! > 127;
          const d = oledPixel(screen, PAGE.x + x, PAGE.y + y);
          const i = boxes.findIndex(
            (b) =>
              (x >= b.x && x < b.x + b.w && y >= b.y && y < b.y + b.h) ||
              (x >= b.x - ICON_BESIDE_TEXT && x < b.x && y >= b.y - 2 && y < b.y + b.h + 2),
          );
          if (i >= 0) {
            if (g) lit[i]!.golden++;
            if (d) lit[i]!.device++;
          } else if (g !== d) {
            different++;
            spot.x0 = Math.min(spot.x0, x);
            spot.y0 = Math.min(spot.y0, y);
            spot.x1 = Math.max(spot.x1, x);
            spot.y1 = Math.max(spot.y1, y);
          }
        }
      const problems = different ? [`${name}: ${different} pixels differ outside the text boxes, within (${spot.x0}, ${spot.y0}) to (${spot.x1}, ${spot.y1}) of the page`] : [];
      lit.forEach((b, i) => {
        if (b.golden > 0 && b.device === 0) problems.push(`${name}: text box ${i} is empty on the device`);
      });
      return problems;
    };

    // The module reports the page when it has drawn it, but the frame of the OLED is read apart from that report: the first compare can see the frame a draw earlier (the knob cells still
    // held). So a frame is waited on by its own exact readback: it is read again until it equals the golden (outside the text boxes), within a budget of emulated time.
    const FRAME_WITHIN_MS = 2000;
    const shows = async (name: string, page: number): Promise<string[]> => {
      let last: string[] = [];
      return pollUntil(
        runtime.clock,
        async () => (last = await compare(name, page)),
        (problems) => problems.length === 0,
        { withinMs: FRAME_WITHIN_MS, intervalMs: 50, message: () => `the frame ${name} never equals its golden: ${last.join('; ')}` },
      );
    };

    const events = await runtime.listen({ fromBoot: true });
    const type = (
      await events.until('MACHINE_TYPE_ASSIGNED', (e) => ((e.args[0]! >>> 0) & 0xffffff) === machineHash(MODULE, 'demo'), { withinMs: 1000 })
    ).args[1]!;
    const setup = trackSetup(dk, events, {
      ready: { clock: runtime.clock, withinMs: 30_000 },
      runTime: { first: dynamicRange(device)[0], modules: () => dk.modules() },
    });
    await setup.setMachine(0, type);
    const problems: string[] = [];
    const turns = scheduledTurns(session, runtime.clock);
    // a press of the source key ends when the module has drawn the next page: its report counts the draws and names the page of the last one
    const pressSource = async (done: (r: Report) => boolean, what: string): Promise<void> => {
      const drawn = (await report()).draws;
      await runtime.ui.tap(SOURCE_KEY, {
        until: { state: report, done: (r: Report) => r.draws > drawn && r.boxes !== null && done(r), withinMs: 10_000, what },
      });
    };
    await withViewObserver(dk, events, async (base, generation) => {
      // the machine list of setMachine is closed with its cancel key; the end is the main screen's view (VIEW_CHANGED)
      const watch = viewWatch(dk, generation);
      if ((await watch.current()).object !== base.object)
        await runtime.ui.tap('NO', { until: viewChanged(watch, (c) => c.view === base.object) });
    });
    // the machine's pages cycle with the source key: the knob page, then the two canvas pages. Press it until the first canvas page is drawn
    // (the page the menu restores varies): at most one cycle of pages is tried
    let at = 0;
    for (; at < 3 && (await report()).page !== FRAMES[0]!.page; at++) {
      // the page shown redraws on its own, so the draw count alone does not say that the key took effect: wait for another page
      const from = (await report()).page;
      await pressSource((r) => r.page !== from, 'the source key drawing another page');
    }
    expect(at, 'the first canvas page of the demo machine is reached with the source key').toBeLessThan(3);
    expect(await shows(FRAMES[0]!.golden, FRAMES[0]!.page), 'the first golden frame is shown').toEqual([]);

    // a turn per cell of the first page, event by event until the module reports that the value of the cell moved, then the end state
    for (const turn of [{ encoder: 'ENC A', param: 0 }, { encoder: 'ENC B', param: 1 }]) {
      const before = (await report()).value;
      await turns.turnUntilMoved(turn.encoder, async () => (await report()).value[turn.param]!);
      const shown = await report();
      expect(shown.value[turn.param], `${turn.encoder} moved parameter ${turn.param} up`).toBeGreaterThan(before[turn.param]!);
      expect(shown.selected, `${turn.encoder} selected its cell`).toBe(turn.param);
      expect(
        shown.value.filter((v, i) => i !== turn.param && v !== before[i]),
        `${turn.encoder} moved no other value`,
      ).toEqual([]);
    }

    for (const frame of FRAMES.slice(1)) {
      await pressSource((r) => r.page === frame.page, `the source key drawing page ${frame.page}`);
      problems.push(...(await shows(frame.golden, frame.page)));
    }
    expect(problems, 'the frames of the key script that differ from the host goldens').toEqual([]);

    // A knob of the machine is a stock LFO destination: the stock list keeps a row whose word +0x24 covers the LFO's mask. The row a default-glyph knob (here "Cutoff", word 0) takes
    // from the Digitakt II's encoder template holds 0 there (finding 237), so the machines service gives every machine knob the device's destination word. The Digitone II's encoder
    // template already carries the word, so there this case only shows that the knob stays one; the on/off template that holds 0 there has no row in this machine ("Active" is a local
    // control with no word) and is covered by the machines service's record tests. Only the firmware's list and tick show the effect: LFO 1 of track 1 is set to the knob's index by
    // MIDI CC, and the word the voice reads (the DSP transmit frame) then swings.
    const profile = deviceProfile(device);
    const positions = profile.adapter?.machine?.param_slots;
    const fx = (profile as unknown as { fx: { lfo_frame: number } }).fx;
    const CUTOFF = 0;
    const LFO_DEST = 4; // the word of the destination of LFO 1 in the sound array (finding 149)
    expect(positions?.length ?? 0, 'the device profile names the knob positions of the machine').toBeGreaterThan(CUTOFF);
    const index = knobIndex(device, positions![CUTOFF]!);
    for (const [cc, value] of [[108, 0], [104, 64], [109, 80], [102, 112], [103, 5], [105, index]] as const) await sendCc(runtime, 1, cc, value);
    await pollEmulated(session, () => soundWord(runtime, device, 1, LFO_DEST), (w) => w === index << 8, {
      emulatedMs: 1000,
      intervalMs: 20,
      message: 'the stock DEST controller takes the index of the first knob',
    });
    const reads: number[] = [];
    await pollEmulated(
      session,
      async () => {
        reads.push(await halfword(session, fx.lfo_frame + 2 * (index - 25)));
        return Math.max(...reads) - Math.min(...reads);
      },
      (swing) => swing > 0x400,
      { emulatedMs: 4000, intervalMs: 12, message: () => `the first knob's word does not move (reads ${reads.slice(-12).map((r) => r.toString(16)).join(' ')})` },
    );
    await session.expectNoFault('the demo machine pages');
  },
  { dsp: 'link' },
);
