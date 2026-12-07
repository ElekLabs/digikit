import { litPixels, pollUntil, repoRoot, scheduledTurns } from '@digi/test-support';
import { trackSetup, withViewObserver } from '@digi/dk-session';
import { landOnPage, viewWatch } from '@digi/regression/runtime/machine-list.ts';
import { machineHash } from '@digi/regression/runtime/project-kit.ts';
import { dynamicRange } from '@digi/regression/runtime/synth.ts';
import { expect } from 'vitest';
import { execFileSync } from 'node:child_process';
import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import { record } from '@digi/regression/runtime/artifacts.ts';
import { shot } from '@digi/regression/runtime/fx-session.ts';
import { installModules } from '@digi/regression/runtime/module-install.ts';
import { moduleArtifact } from '@digi/regression/runtime/module-artifact.ts';
import { stableFrameHash } from '@digi/regression/runtime/panel-waits.ts';
import { DEBUG_MODULE } from '@digi/regression/runtime/debug-module.ts';
import { expectRuntimeReady } from '@digi/regression/runtime/ready.ts';
import { runtimeTests } from '@digi/regression/runtime/runtime-tests.ts';

const repo = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '../../../..');
const W = 128;
const H = 64;
/** The width of one knob cell of the stock grid. */
const CELL = 26;

interface Glyph {
  w: number;
  h: number;
  frames: boolean[][][];
}

/** The glyph the fixture gives LEVEL (`filter/cutoff` of the default set): its frames as pixel grids, from the glyph tool's own export. */
function cutoff(): Glyph {
  const out = execFileSync('node', [path.join(repo, 'packages/dkglyph/cli/glyphs.mjs'), 'json'], {
    cwd: repo,
    maxBuffer: 64 * 1024 * 1024,
  });
  const set = JSON.parse(out.toString()) as { glyphs: { id: string; w: number; h: number; frames: string[] }[] };
  const g = set.glyphs.find((x) => x.id === 'filter/cutoff')!;
  const frames = g.frames.map((hex) => {
    const bytes = Buffer.from(hex, 'hex');
    // one hex string per frame: w*h bits, row-major, MSB first
    return Array.from({ length: g.h }, (_, y) =>
      Array.from({ length: g.w }, (_, x) => ((bytes[(y * g.w + x) >> 3]! >> (7 - ((y * g.w + x) & 7))) & 1) === 1),
    );
  });
  return { w: g.w, h: g.h, frames };
}

/** The OLED as a grid of lit pixels. */
async function grid(session: { frameBytes(): Promise<Uint8Array> }): Promise<boolean[][]> {
  const frame = await session.frameBytes();
  return Array.from({ length: H }, (_, y) => Array.from({ length: W }, (_, x) => litPixels(frame, x, x + 1, y, y + 1) === 1));
}

/** Where a frame of the glyph is on the screen exactly, lit as drawn or all inverted (the selected cell's XOR highlight), as `{ frame, x, y }`. */
function found(screen: boolean[][], glyph: Glyph): { frame: number; x: number; y: number }[] {
  const hits: { frame: number; x: number; y: number }[] = [];
  glyph.frames.forEach((f, frame) => {
    for (let y = 0; y + glyph.h <= H; y++) {
      for (let x = 0; x + glyph.w <= W; x++) {
        let same = true;
        let inverted = true;
        for (let r = 0; r < glyph.h && (same || inverted); r++) {
          for (let c = 0; c < glyph.w; c++) {
            if (screen[y + r]![x + c]! === f[r]![c]!) inverted = false;
            else same = false;
          }
        }
        if (same || inverted) hits.push({ frame, x, y });
      }
    }
  });
  return hits;
}

/** The pixels of the `w` x `h` area at (x, y) as a string, equal strings are equal pictures. */
const area = (screen: boolean[][], x: number, y: number, w: number, h: number) =>
  screen
    .slice(y, y + h)
    .map((row) => row.slice(x, x + w).map((on) => (on ? '1' : '0')).join(''))
    .join('/');

/** The screen as text, for a failure message. */
const picture = (screen: boolean[][]) => screen.map((row) => row.map((on) => (on ? '#' : '.')).join('')).join('\n');

/** The screen once the glyph shows whole again: the value popup of the title bar covers the top rows of the cell while the encoder is active, so the frame is read when the pixels are the glyph's own. */
async function settledGlyph(runtime: { session: { frameBytes(): Promise<Uint8Array> }; clock: Parameters<typeof pollUntil>[0] }, glyph: Glyph, within: string) {
  return pollUntil(runtime.clock, () => grid(runtime.session), (screen) => found(screen, glyph).length > 0, {
    withinMs: 10_000,
    intervalMs: 250,
    message: () => `the glyph is whole again after ${within}`,
  });
}

// dsp 'sharc' is required, not a choice: the module and both services (machines, fx) have a DSP part that the installer loads and the machine is only assigned a type once it is up; nothing here reads the audio.
// This is a device test because only the firmware's own knob draw call and its frames show the hook working; the table and blit have unit tests.
runtimeTests('a parameter glyph is drawn in its cell in place of the stock knob', async (runtime) => {
  const { session, dk } = runtime;
  await expectRuntimeReady(session);
  const device = session.options.device;
  // the debug module is selected with the module: the runtime events (machine type, frames) come from its log
  await installModules(
    dk,
    [DEBUG_MODULE, 'test/glyph-params'].map((id) => ({ id, artifact: moduleArtifact(device, id) })),
    { device, session },
  );
  const artifacts = path.join(session.runDir, 'glyph-proof');
  fs.mkdirSync(artifacts, { recursive: true });
  // PNGs for a person to look at, kept after a pass like fx-routing's: out/runs/glyph/<device>/
  const proof = path.join(repoRoot(), 'out', 'runs', 'glyph', device);
  fs.mkdirSync(proof, { recursive: true });
  const png = async (tag: string) => fs.writeFileSync(path.join(proof, `${tag}.png`), await session.framePng());
  const glyph = cutoff();
  const source = device === 'dt2' ? 'SRC' : 'SYN';
  // The module's machine goes on track 1 by its type (MACHINE_TYPE_ASSIGNED, then the track setup waits on the sound's machine word), and the source page is opened with a wait on the frame: no list position, no time.
  const events = await runtime.listen({ fromBoot: true });
  const assigned = await events.until(
    'MACHINE_TYPE_ASSIGNED',
    (e) => ((e.args[0]! >>> 0) & 0xffffff) === machineHash('test/glyph-params', 'gmach'),
    { withinMs: 1000 },
  );
  const setup = trackSetup(dk, events, {
    ready: { clock: runtime.clock, withinMs: 30_000 },
    runTime: { first: dynamicRange(device)[0], modules: () => dk.modules() },
  });
  await setup.setMachine(0, assigned.args[1]!);
  await withViewObserver(dk, events, async (base, generation) => {
    await runtime.ui.tap('TRIG 1', { until: { drained: true } });
    await landOnPage(runtime, viewWatch(dk, generation), source, base, { cancelKey: 'NO' });
    await stableFrameHash(runtime);
  });
  const start = await settledGlyph(runtime, glyph, 'the page opened');
  const before = found(start, glyph);
  await shot(session, artifacts, 'a-start');
  await png('a-start');
  record(artifacts, 'glyph-before', { before });
  expect(before, `the glyph is drawn once in its cell at the start:\n${picture(start)}`).toHaveLength(1);
  const { frame: frame0, x, y } = before[0]!;

  // the frame follows the value: the encoder under the glyph's column turns LEVEL (the stock grid has a label column, then the encoders A to D at one cell each)
  const column = (cellX: number) => Math.round((cellX - (CELL - glyph.w) / 2) / CELL) - 1;
  const encoder = (cellX: number) => `ENC ${'ABCD'[column(cellX)]}`;
  // the firmware takes one step of a turn event whatever its detents, so the value moves by a burst of events, as the other encoder tests turn
  const turns = scheduledTurns(session, runtime.clock);
  await turns.burst(encoder(x), 40, 4, 7.5);
  const turned = await settledGlyph(runtime, glyph, `${encoder(x)} turned`);
  const after = found(turned, glyph);
  await shot(session, artifacts, 'b-turned');
  await png('b-turned');
  record(artifacts, 'glyph-turned', { after });
  expect(after, `the glyph stays in its cell after ${encoder(x)} turned (frame ${frame0} before):\n${picture(turned)}`).toHaveLength(1);
  expect({ x: after[0]!.x, y: after[0]!.y }).toEqual({ x, y });
  expect(after[0]!.frame, `a higher value picks a later frame (frame ${frame0} before; ${encoder(x)} turned):\n${picture(turned)}`).toBeGreaterThan(frame0);

  // the next cell is PLAIN, which has no glyph: the stock knob is drawn there, and it follows its value
  const next = x + CELL;
  const noGlyphNext = (screen: boolean[][]) => found(screen, glyph).filter((h) => h.x > x + 4);
  expect(noGlyphNext(turned), 'no glyph frame in the next cell').toEqual([]);
  const plainBefore = area(turned, next, y, glyph.w, glyph.h);
  expect(plainBefore.includes('1'), 'the stock knob is drawn in the next cell').toBe(true);
  await turns.burst(encoder(next), 40, 4, 7.5);
  const last = await settledGlyph(runtime, glyph, `${encoder(next)} turned`);
  expect(area(last, next, y, glyph.w, glyph.h), 'the stock knob follows its value').not.toBe(plainBefore);
  expect(noGlyphNext(last), 'still no glyph frame there').toEqual([]);
  await session.expectNoFault('glyph proof');
}, { dsp: 'sharc' });
