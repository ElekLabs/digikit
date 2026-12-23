import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { trackSetup, withViewObserver } from '@digi/dk-session';
import { landOnPage, viewWatch } from '@digi/regression/runtime/machine-list.ts';
import { machineHash } from '@digi/regression/runtime/machine-hash.ts';
import { dynamicRange } from '@digi/regression/runtime/synth.ts';
import { buildCard } from '@digi/regression/runtime/card-store.ts';
import { moduleArtifact, moduleStorePath } from '@digi/regression/runtime/module-artifact.ts';
import { neededServices, cardPortFile, servicePath } from '@digi/regression/runtime/service-files.ts';
import { stableFrameHash } from '@digi/regression/runtime/panel-waits.ts';
import { DEBUG_MODULE } from '@digi/regression/runtime/debug-module.ts';
import { area, found, glyphById, glyphSet, picture, settledGlyph } from '@digi/regression/runtime/glyph-screen.ts';
import { runtimeRig } from '@digi/regression/device/runtime-rig.ts';
import { expectRuntimeBoot } from '@digi/regression/runtime-boot.ts';
import { describeOn } from '@digi/regression/runtime/devices.ts';
import { repoRoot, scheduledTurns } from '@digi/test-support';
import { afterAll, expect, test } from 'vitest';
import { deviceNeeds } from '@digi/test-support/device-needs';

export const needs = deviceNeeds({
  firmware:
    "the stock cell paint's knob call on the peer-CPU device: a glyph in the cell on the real screen, the stock knob where a parameter has none, and the frame that follows the parameter's value",
  devices: { where: 'capabilities.dsp', is: 'peer' },
  modules: ['digikit/debug', 'test/glyph-params', 'core/services/machines'],
  patchModules: ['core/peer-audio', 'core/health', 'core/input', 'core/card-guard', 'core/rows'],
  incidental: [
    {
      module: 'digikit/debug',
      reason: 'loaded for its debug service (the log the test waits on); its own behaviour is not asserted here',
    },
  ],
});

/** The width of one knob cell of the stock grid. */
const CELL = 26;
/** the stock knob picture a glyph is centred on: 19 columns from the cell paint's x, centred on x + 9 */
const PICTURE = 19;
const FIXTURE = 'test/glyph-params';

// The peer-audio half of glyph-set.device.test.ts (the former glyph.device.test.ts, one glyph and a plain cell): the machines service of this device is the peer-audio file (a peer voice, no DSP part), loaded from the card with the fixture. Only the
// firmware's own knob draw call and its frames show the hook working on this device's cell paint (finding 189); the table and blit have unit tests.
describeOn('st', 'a parameter glyph is drawn in its cell on a peer-audio device', () => {
  const device = 'st' as const;
  let dir: string | undefined;
  afterAll(() => {
    if (dir) fs.rmSync(dir, { recursive: true, force: true });
    handle.runtime.session.keepDiagnostics();
  });
  const pack = (id: string) => ({ name: moduleStorePath(device, id), file: moduleArtifact(device, id) });
  const handle = runtimeRig(device, 'glyph on a peer-audio device', {
    lifecycle: 'fresh',
    image: { kind: 'daemon' },
    fresh: true,
    safety: { policy: 'off' },
    cards: {
      async cardImage() {
        dir = fs.mkdtempSync(path.join(os.tmpdir(), 'glyph-peer-'));
        const packs = [pack(DEBUG_MODULE), pack(FIXTURE)];
        const services = neededServices(packs.map((p) => p.file)).map(({ service, moduleId }) => ({
          name: servicePath(service),
          file: moduleArtifact(device, moduleId),
        }));
        return buildCard(device, {
          dir,
          modules: [cardPortFile(device), ...services, ...packs],
          selection: packs.map((p) => p.name),
        });
      },
    },
  }).fresh();

  test('the glyph replaces the stock knob in its cell and follows the value', async () => {
    const rt = handle.runtime;
    const { dk, session } = rt;
    await expectRuntimeBoot(rt);
    const proof = path.join(repoRoot(), 'out', 'runs', 'glyph', device);
    fs.mkdirSync(proof, { recursive: true });
    const png = async (tag: string) => fs.writeFileSync(path.join(proof, `${tag}.png`), await session.framePng());
    const glyph = glyphById(glyphSet(), 'filter/cutoff');
    const events = await rt.listen({ fromBoot: true });
    const assigned = await events.until(
      'MACHINE_TYPE_ASSIGNED',
      (e) => ((e.args[0]! >>> 0) & 0xffffff) === machineHash(FIXTURE, 'gmach'),
      { withinMs: 1000 },
    );
    const setup = trackSetup(dk, events, {
      ready: { clock: rt.clock, withinMs: 30_000 },
      runTime: { first: dynamicRange(device)[0], modules: () => dk.modules() },
    });
    await setup.setMachine(0, assigned.args[1]!);
    await withViewObserver(dk, events, async (base, generation) => {
      await rt.ui.tap('TRIG 1', { until: { drained: true } });
      await landOnPage(rt, viewWatch(dk, generation), 'SYN', base, { cancelKey: 'NO' });
      await stableFrameHash(rt);
    });
    const start = await settledGlyph(rt, glyph, 'the page opened');
    await png('a-start');
    const before = found(start, glyph);
    expect(before, `the glyph is drawn once in its cell at the start:\n${picture(start)}`).toHaveLength(1);
    const { frame: frame0, x, y } = before[0]!;

    // the frame follows the value: the encoder under the glyph's column turns LEVEL (a label column, then one encoder per cell)
    const column = (cellX: number) => Math.round((cellX - (PICTURE - glyph.w) / 2) / CELL) - 1;
    const encoder = (cellX: number) => `ENC ${'ABCDEFGH'[column(cellX)]}`;
    const turns = scheduledTurns(session, rt.clock);
    await turns.burst(encoder(x), 40, 4, 7.5);
    const turned = await settledGlyph(rt, glyph, `${encoder(x)} turned`);
    await png('b-turned');
    const after = found(turned, glyph);
    expect(after, `the glyph stays in its cell after ${encoder(x)} turned (frame ${frame0} before):\n${picture(turned)}`).toHaveLength(1);
    expect({ x: after[0]!.x, y: after[0]!.y }).toEqual({ x, y });
    expect(after[0]!.frame, `a higher value picks a later frame (frame ${frame0} before):\n${picture(turned)}`).toBeGreaterThan(frame0);

    // the next cell is PLAIN, which has no glyph: the stock knob is drawn there, and it follows its value
    const next = x + CELL;
    const noGlyphNext = (screen: boolean[][]) => found(screen, glyph).filter((h) => h.x > x + 4);
    expect(noGlyphNext(turned), 'no glyph frame in the next cell').toEqual([]);
    const plainBefore = area(turned, next, y, glyph.w, glyph.h);
    expect(plainBefore.includes('1'), 'the stock knob is drawn in the next cell').toBe(true);
    await turns.burst(encoder(next), 40, 4, 7.5);
    const last = await settledGlyph(rt, glyph, `${encoder(next)} turned`);
    await png('c-plain-turned');
    expect(area(last, next, y, glyph.w, glyph.h), 'the stock knob follows its value').not.toBe(plainBefore);
    expect(noGlyphNext(last), 'still no glyph frame there').toEqual([]);
    await session.expectNoFault('glyph proof on a peer-audio device');
  });
});
