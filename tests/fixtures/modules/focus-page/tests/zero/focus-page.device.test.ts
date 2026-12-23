import { readTopMenu, readTopMenuItems, readViewStack, scheduledTurns, viewClassOf, viewStackFacts } from '@digi/test-support';
import { emulatorRead } from '@digi/test-support/device';
import { expect } from 'vitest';
import { installModule } from '@digi/regression/runtime/module-install.ts';
import { moduleArtifact } from '@digi/regression/runtime/module-artifact.ts';
import { runtimeTests } from '@digi/regression/runtime/runtime-tests.ts';
import { pollEmulated } from '@digi/regression/runtime/waits.ts';
import { deviceNeeds } from '@digi/test-support/device-needs';

export const needs = deviceNeeds({
  devices: ['dn2'],
  modules: ['test/focus-page'],
  sources: ['sdk/decl/imports/runtime.toml', 'sdk/include/dk/ui/controls/focus.h'],
});

/**
 * What only the firmware shows of a parameter page driven by `dk_focus` (docs/design/design-system.md section 16): the glue in the system package reads the real block clock and the real input events of a
 * full-screen view, and the view pool's defaults apply to what the page leaves. The fixture `test/focus-page` has six cells in two pages of four; the logic of each rule is a unit test of the glue
 * (`runtime/core/focus`) and the cells (`packages/dkcontrols`). Here:
 * - a turn of an encoder changes the cell it belongs to, by its feel, and the module writes the value it is told;
 * - the cell turned last shows its value (the peek), and the peek ends by the block clock alone, with no event (the fixture reads it in `draw`);
 * - LEFT and RIGHT change the pages (encoder A then turns the fifth cell);
 * - PAGE, YES and NO are not taken by the page: the module sees them and the pool's defaults run (NO closes the view).
 * Each wait is on the module's own report (values it wrote, the page and the peek its last frame showed).
 */
const REPORT = 0x0f;
/** `DK_KEY_*` of sdk/include/dk/shared/keys.h. */
const KEY = { yes: 10, no: 12, page: 22 } as const;
/** `DK_FOCUS_CELLS_*` of sdk/include/dk/ui/controls/focus.h. */
const ACTION = { changed: 1, pageChanged: 2, consumed: 4 } as const;
const NONE = -1;

type Report = {
  open: number;
  draws: number;
  values: number[];
  peek: number;
  page: number;
  taken: number;
  left: number;
  action: number;
  arg0: number;
  arg1: number;
  lastKey: number;
  component: number;
};

runtimeTests(
  'a parameter page driven by dk_focus',
  async (rt) => {
    const { session, dk } = rt;
    const device = session.options.device;
    const module = 'test/focus-page';
    const turns = scheduledTurns(session, rt.clock);
    await installModule(dk, module, moduleArtifact(device, module), { device, session });
    const report = async (): Promise<Report> => {
      const reply = await dk.request(REPORT);
      expect(reply.status, 'the module registered its command in init').toBe(0);
      const b = Buffer.from(reply.body);
      return {
        open: b.readUInt32BE(0),
        draws: b.readUInt32BE(4),
        values: Array.from({ length: 6 }, (_, i) => b.readInt32BE(8 + 4 * i)),
        peek: b.readInt32BE(32),
        page: b.readUInt32BE(36),
        taken: b.readUInt32BE(40),
        left: b.readUInt32BE(44),
        action: b.readUInt32BE(48),
        arg0: b.readInt32BE(52),
        arg1: b.readInt32BE(56),
        lastKey: b.readUInt32BE(60),
        component: b.readInt32BE(64),
      };
    };

    // SETTINGS: the module's row FOCUS PAGE is the last; YES opens the view (the stack is at rest when the help bubble is on top)
    const facts = viewStackFacts(device);
    if (!facts) throw new Error(`${device} has no [ui] facts`);
    const readMem = emulatorRead(session);
    const idle = viewClassOf(device, 'help_bubble');
    await pollEmulated(session, async () => (await readViewStack(readMem, facts, 32))[0]?.vptr, (top) => top === idle, { emulatedMs: 60_000, message: 'the stack is not at rest (the help bubble on top)', retry: true });
    await rt.ui.tap('SETTINGS', { until: { view: 'settings' } });
    const selected = async () => (await readTopMenu(readMem, facts)).selected;
    const step = async (key: 'UP' | 'DOWN', to: number) =>
      rt.ui.tap(key, { until: { state: selected, done: (n: number) => n === to, what: `the menu cursor on row ${to}` } });
    const rows = await readTopMenuItems(readMem, facts);
    for (let at = await selected(); at > 0; at--) await step('UP', at - 1);
    for (let at = 0; at < rows - 1; at++) await step('DOWN', at + 1);
    await rt.ui.tap('YES', { until: { state: report, done: (r: Report) => r.open === 1 && r.draws > 0, what: 'the focus page open and drawn' } });
    const opened = await report();
    expect(opened.component, 'dk_focus_add_cells accepted the six cells').toBe(0);
    expect(opened.peek, 'nothing is peeked before a turn').toBe(NONE);

    const turn = (enc: string, detents: number, done: (r: Report) => boolean, what: string) =>
      rt.ui.turn(enc, detents, { until: { state: report, done, what } });

    // a turn of B belongs to the second cell (DENS, a small number: one value a detent); the module writes it, and the cell shows its value
    await turn('ENC B', 2, (r) => r.action === ACTION.changed && r.values[1] === 10, 'DENS written by the module');
    const peeked = await pollEmulated(session, report, (r) => r.peek === 1, { emulatedMs: 5_000, message: 'the turned cell shows its value' });
    expect(peeked.arg0, 'the change names cell 1').toBe(1);
    // the peek ends after the knob has settled, with no event: the next frames show no peeked cell
    await pollEmulated(session, report, (r) => r.peek === NONE, { emulatedMs: 30_000, message: 'the peek ended with no event' });

    // a turn of A belongs to the stock-role cell (VOL): it moves in module words, whole stock units of 256, up for a turn right
    // the stock encoder filter swallows the first counts after rest (finding 201): one event of a turn may move nothing, so events are sent one at a time until the module reports the value moved
    const vol = (await report()).values[0]!;
    const { value: after } = await turns.turnUntilMoved('ENC A', async () => (await report()).values[0]!);
    expect(after, 'a turn right raises VOL').toBeGreaterThan(vol);
    expect(after % 256, 'by whole stock units').toBe(0);

    // the switch cell (D): one detent right is on
    await turn('ENC D', 1, (r) => r.values[3] === 1, 'SYNC on after one detent');

    // RIGHT moves to the second page, where encoder A is the fifth cell; LEFT moves back
    await rt.ui.tap('RIGHT', { until: { state: report, done: (r: Report) => r.page === 1, what: 'the second page shown' } });
    await turn('ENC A', 1, (r) => r.values[4] === 1, 'the fifth cell written by encoder A on the second page');
    await rt.ui.tap('LEFT', { until: { state: report, done: (r: Report) => r.page === 0, what: 'the first page shown' } });

    // PAGE and YES are the module's: the page reports no action for them, the module saw the press and the pool's defaults ran (the view is still open: PAGE goes on to the stock views, YES is stopped)
    const before = await report();
    await rt.ui.tap('YES', { until: { state: report, done: (r: Report) => r.left > before.left && r.lastKey === KEY.yes, what: 'YES left to the module' } });
    await rt.ui.tap('PAGE', { until: { state: report, done: (r: Report) => r.lastKey === KEY.page, what: 'PAGE left to the module' } });
    expect((await report()).action, 'the page took none of them').toBe(before.action);

    // NO is the module's too, and the pool's default for it closes the view
    await rt.ui.tap('NO', { until: { state: report, done: (r: Report) => r.open === 0, what: 'NO closing the view' } });
    expect((await report()).lastKey, 'the module saw NO first').toBe(KEY.no);
    await session.expectNoFault('a parameter page driven by dk_focus');
  },
  { dsp: 'zero', devices: ['dn2'] },
);
