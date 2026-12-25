#!/usr/bin/env node
// The A/B of the MODULES list (docs/plans/digikit-menu.md section 5): the same card and the same key script on the emulator, the stock MODULES list (A) against the browser view (B, opened by the debug
// switch in the RIGHT panel). Two `dk:dev` calls write one frame per `shot` step and report the view stack and a frame hash after every step; this script compares the pairs:
//   LOOK       pixel difference of each pair, and the geometry of each frame: the rows (the bands of ink between the title rule and the foot), the first ink column of each row, the full-height edges (panels, bar);
//   BEHAVIOUR  the view stack after each step (a view more or less than the other side), and the frames of the stock dialog and its APPLY count, which both sides show with the same wrapper: they must be equal.
// Each side boots clean (--boot): a kept daemon would start the script from wherever the last one left the screen.
// Usage: node tools/devtools/menu-ab.mjs [--device dt2] [--out DIR] [--report FILE]. Nothing is retired by it; it only reads and writes.
import { execFile } from 'node:child_process';
import fs from 'node:fs';
import path from 'node:path';
import { parseArgs, promisify } from 'node:util';
import { readGrayPng } from '../../packages/test-support/src/oled-png.ts';

const run = promisify(execFile);
const { values } = parseArgs({
  options: {
    device: { type: 'string', default: 'dt2' },
    out: { type: 'string', default: 'out/runs/menu-ab' },
    report: { type: 'string' },
  },
});
const root = path.resolve(import.meta.dirname, '../..');
const out = path.resolve(root, values.out);

// the card: the debug module (it carries the BROWSER switch) and code-only modules of every kind the list shows, the debug module checked
const CARD = 'digikit/debug*,synth:b-short:64,synth:a-module-with-a-long-name:64,synth:c-third:64';
// SETTINGS, DIGIKIT (the ninth row: a loaded module's own row comes after it), its fourth row (MODULES)
const OPEN =
  'tap:NO,tap:SETTINGS,wait:400,tap:DOWN*8,tap:YES,wait:600,tap:UP*8,tap:DOWN*3,tap:YES,wait:600,tap:UP*3,wait:300';
// the same keys on both sides; `list` is where the sides meet: A is the stock list, B the view the debug switch opens (RIGHT on the first row, the last row of its panel: LOAD, INFO, BROWSER)
const OPEN_B = 'tap:RIGHT,wait:300,tap:DOWN,wait:300,tap:DOWN,wait:300,tap:YES,wait:600';
const BODY = [
  'shot:list',
  'tap:DOWN',
  'shot:down',
  'tap:DOWN*2',
  'shot:down3',
  'tap:UP*3',
  'tap:YES',
  'shot:ticked',
  'tap:RIGHT',
  'wait:300',
  'shot:right-panel',
  'tap:LEFT',
  'wait:300',
  'tap:DOWN',
  'tap:YES',
  'shot:two-ticked',
  'tap:YES',
  'shot:one-unticked',
];
// leaving with a pending change asks APPLY n CHANGES? through the stock dialog on both sides; B closes its view first
const CLOSE_A = ['tap:NO', 'wait:600', 'shot:apply-dialog'];
const CLOSE_B = ['tap:NO', 'wait:600', 'tap:NO', 'wait:600', 'shot:apply-dialog'];

async function side(name, keys) {
  const dir = path.join(out, name);
  fs.rmSync(dir, { recursive: true, force: true });
  const { stdout } = await run(
    process.execPath,
    [
      path.join(root, 'tools/devtools/dk-dev.mjs'),
      'emulator',
      '--device',
      values.device,
      '--store',
      CARD,
      '--keys',
      keys.join(','),
      '--out',
      dir,
      '--json',
      '--boot',
    ],
    { cwd: root, maxBuffer: 1 << 26 },
  );
  const report = JSON.parse(
    stdout
      .trim()
      .split('\n')
      .filter((l) => l.startsWith('{'))
      .at(-1),
  );
  return { dir, steps: report.steps };
}

// the geometry of a frame: width 128, height 64 (the PNG is 4x)
function geometry(png) {
  const img = readGrayPng(png),
    s = img.width / 128,
    ink = (x, y) => img.pixels[y * s * img.width + x * s] > 127;
  const rows = [];
  let from = -1;
  for (let y = 8; y <= 64; y++) {
    const any = y < 64 && Array.from({ length: 128 }, (_, x) => x).some((x) => ink(x, y));
    if (any && from < 0) from = y;
    if (!any && from >= 0) {
      const first = Array.from({ length: 128 }, (_, x) => x).find((x) =>
        Array.from({ length: y - from }, (_, k) => k).some((k) => ink(x, from + k)),
      );
      rows.push({ y: from, h: y - from, x: first });
      from = -1;
    }
  }
  const edges = Array.from({ length: 128 }, (_, x) => x).filter((x) =>
    Array.from({ length: 56 }, (_, k) => k).every((k) => ink(x, 8 + k)),
  );
  return { rows, edges, ink: (x, y) => ink(x, y), w: 128, h: 64 };
}

const frames = (side_) =>
  Object.fromEntries(
    side_.steps.filter((s) => s.shot).map((s) => [path.basename(s.shot, '.png'), fs.readFileSync(s.shot)]),
  );

const a = await side('A-stock', [...OPEN.split(','), ...BODY, ...CLOSE_A]);
const b = await side('B-ours', [...OPEN.split(','), ...OPEN_B.split(','), ...BODY, ...CLOSE_B]);
const fa = frames(a),
  fb = frames(b);
const lines = [
  `# MODULES list A/B on ${values.device}: stock (A) against the browser view (B)`,
  '',
  `card: ${CARD}`,
  '',
  '## Look',
  '',
  '| shot | differing pixels | A rows (y:h@x) | B rows (y:h@x) | A edges | B edges |',
  '| --- | --- | --- | --- | --- | --- |',
];
for (const name of Object.keys(fa)) {
  const ga = geometry(fa[name]),
    gb = geometry(fb[name]);
  let diff = 0;
  for (let y = 0; y < 64; y++) for (let x = 0; x < 128; x++) diff += ga.ink(x, y) !== gb.ink(x, y) ? 1 : 0;
  const rowsText = (g) => g.rows.map((r) => `${r.y}:${r.h}@${r.x}`).join(' ');
  lines.push(
    `| ${name} | ${diff} (${((diff / 8192) * 100).toFixed(1)}%) | ${rowsText(ga)} | ${rowsText(gb)} | ${ga.edges.join(',')} | ${gb.edges.join(',')} |`,
  );
}
lines.push(
  '',
  '## Behaviour',
  '',
  'The views on the firmware stack at each shot (the number above the main screen). B has one view more while the browser is open, since the stock list stays under it; the stock APPLY dialog is the same wrapper on both sides.',
  '',
  '| shot | stack A | stack B |',
  '| --- | --- | --- |',
);
const atShot = (steps) =>
  Object.fromEntries(steps.filter((x) => x.shot).map((x) => [path.basename(x.shot, '.png'), x.stack.length]));
const [da, db] = [atShot(a.steps), atShot(b.steps)];
for (const name of Object.keys(da)) lines.push(`| ${name} | ${da[name]} | ${db[name]} |`);
const dialog = {
  equal: fa['apply-dialog'] && fb['apply-dialog'] && Buffer.compare(fa['apply-dialog'], fb['apply-dialog']) === 0,
};
lines.push(
  '',
  `APPLY dialog after the same toggles: ${dialog.equal ? 'identical on both sides' : 'DIFFERENT'}`,
  '',
  `frames: ${a.dir} and ${b.dir}`,
);
const text = lines.join('\n') + '\n';
if (values.report) fs.writeFileSync(values.report, text);
process.stdout.write(text);
