import { repoRoot, scheduledTurns } from '@digi/test-support';
import { trackSetup, withViewObserver } from '@digi/dk-session';
import { landOnPage, viewWatch } from '@digi/regression/runtime/machine-list.ts';
import { machineHash } from '@digi/regression/runtime/project-kit.ts';
import { dynamicRange } from '@digi/regression/runtime/synth.ts';
import { expect } from 'vitest';
import fs from 'node:fs';
import path from 'node:path';
import { installModules } from '@digi/regression/runtime/module-install.ts';
import { moduleArtifact } from '@digi/regression/runtime/module-artifact.ts';
import { stableFrameHash } from '@digi/regression/runtime/panel-waits.ts';
import { DEBUG_MODULE } from '@digi/regression/runtime/debug-module.ts';
import { found, glyphById, H, glyphSet, grid, picture, settledGlyph, type Glyph } from '@digi/regression/runtime/glyph-screen.ts';
import { expectRuntimeReady } from '@digi/regression/runtime/ready.ts';
import { runtimeTests } from '@digi/regression/runtime/runtime-tests.ts';

/** The width of one knob cell of the stock grid. */
const CELL = 26;
const MODULE = 'test/glyph-set';
const FIXTURE = path.join(repoRoot(), 'tests/fixtures/modules/glyph-set');

/** The glyphs of each machine (`g0` ..) and effect (`f0` ..) of the fixture, in parameter order: read from its init, the one place that says which parameter has which glyph. */
function declared(set: Glyph[]): Map<string, Glyph[]> {
  const source = fs.readFileSync(path.join(FIXTURE, 'src/module.c'), 'utf8');
  const out = new Map<string, Glyph[]>();
  let owner = '';
  for (const line of source.split('\n')) {
    const add = /DK_(?:MACHINE|FX)_ID_(\w+),/.exec(line);
    if (add) {
      owner = add[1]!.toLowerCase();
      out.set(owner, []);
    }
    const glyph = /set_glyph\(q, &dk_glyph_(\w+)\)/.exec(line);
    if (glyph) {
      const id = set.find((g) => `${g.id.replace(/[/-]/g, '_')}` === glyph[1])!.id;
      out.get(owner)!.push(glyphById(set, id));
    }
  }
  return out;
}

// dsp 'sharc' is required: the machines and fx services each have a DSP part, which the loader acknowledges only from a DSP (service-files.ts requireCoupledForServices), and the zero peer never answers.
// A device test because only the firmware's own knob draw call shows each glyph drawn in its cell; the table and blit have unit tests.
runtimeTests('every parameter glyph of the set is drawn in its cell, on every machine page and effect page of the fixture', async (runtime) => {
  const { session, dk } = runtime;
  await expectRuntimeReady(session);
  const device = session.options.device;
  await installModules(
    dk,
    [DEBUG_MODULE, MODULE].map((id) => ({ id, artifact: moduleArtifact(device, id) })),
    { device, session },
  );
  const proof = path.join(repoRoot(), 'out', 'runs', 'glyph-set', device);
  fs.mkdirSync(proof, { recursive: true });
  const png = async (tag: string) => fs.writeFileSync(path.join(proof, `${tag}.png`), await session.framePng());
  const set = glyphSet();
  const owners = declared(set);
  const source = 'SRC'; // the logical key of the source page, the same on both devices
  const events = await runtime.listen({ fromBoot: true });
  const setup = trackSetup(dk, events, {
    ready: { clock: runtime.clock, withinMs: 30_000 },
    runTime: { first: dynamicRange(device)[0], modules: () => dk.modules() },
  });
  const turns = scheduledTurns(session, runtime.clock);
  // every machine of the module is assigned its type when the module loads: read them all before the first track setup moves the event cursor
  const types = new Map<string, number>();
  for (const owner of owners.keys())
    if (owner.startsWith('g'))
      types.set(
        owner,
        (
          await events.until('MACHINE_TYPE_ASSIGNED', (e) => ((e.args[0]! >>> 0) & 0xffffff) === machineHash(MODULE, owner), {
            withinMs: 1000,
          })
        ).args[1]!,
      );
  const missing: string[] = [];
  const check = async (owner: string, tag: string) => {
    const screen = await grid(session);
    await png(tag);
    for (const g of owners.get(owner)!) if (found(screen, g).length === 0) missing.push(`${owner} ${g.id}\n${picture(screen)}`);
    return screen;
  };
  for (const [owner, type] of types) {
    await setup.setMachine(0, type);
    await withViewObserver(dk, events, async (base, generation) => {
      await runtime.ui.tap('TRIG 1', { until: { drained: true } });
      await landOnPage(runtime, viewWatch(dk, generation), source, base, { cancelKey: 'NO' });
      await stableFrameHash(runtime);
    });
    const screen = await check(owner, `${owner}-${source.toLowerCase()}`);
    if (owner !== 'g0') continue;
    // the frame follows the value: on the first machine's page are one unipolar value glyph, one bipolar and one states glyph; the encoder under each turns it
    // (the stock grid has a label column, then the encoders A to D at one cell each in the first row and E to H in the second; a burst of events moves the value as the other encoder tests turn)
    for (const id of ['pitch/detune', 'env/curve', 'lfo/trig-mode']) {
      const glyph = glyphById(set, id);
      const [at] = found(screen, glyph);
      expect(at, `${id} is drawn on the first machine's page`).toBeDefined();
      const column = Math.round((at!.x - (CELL - glyph.w) / 2) / CELL) - 1;
      const encoder = `ENC ${'ABCDEFGH'[column + (at!.y >= H / 2 - 4 ? 4 : 0)]}`;
      await turns.burst(encoder, 40, 4, 7.5);
      const after = found(await settledGlyph(runtime, glyph, `${encoder} turned`), glyph);
      expect(after[0]?.frame, `${id}: a turn of ${encoder} picks another frame (frame ${at!.frame} before)`).not.toBe(at!.frame);
      await turns.burst(encoder, 40, -4, 7.5);
      await settledGlyph(runtime, glyph, `${encoder} turned back`);
    }
  }
  // the effects: FUNC + FX opens the page list (three stock pages), the effect pages follow in the order of the module
  for (const [k, owner] of [...owners.keys()].filter((o) => o.startsWith('f')).entries()) {
    await runtime.ui.tap('FX', { until: { drained: true }, held: 'FUNC' });
    for (let i = 0; i < 3 + k; i++) await runtime.ui.tap('DOWN', { until: { drained: true } });
    await stableFrameHash(runtime);
    await check(owner, `${owner}-fx`);
    await runtime.ui.tap('NO', { until: { drained: true } });
  }
  expect(missing, 'glyphs not drawn in their cell').toEqual([]);
  await session.expectNoFault('glyph set');
}, { dsp: 'sharc' });
