import { mkdirSync, mkdtempSync, readdirSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { afterEach, describe, expect, it } from 'vitest';
import {
  checkSet,
  glyphJsonOf,
  type LoadedGlyph,
  loadDesign,
  loadOverlay,
  loadSet,
  memorySource,
  nodeSource,
  Raster,
  renderGlyph,
  setJson,
} from '@digi/dkglyph';
import { overlayFiles } from './support/overlay-files.ts';

/** Number of 8-connected groups of set pixels. */
function components(r: Raster): number {
  const seen = new Set<number>();
  let n = 0;
  for (let y = 0; y < r.h; y += 1)
    for (let x = 0; x < r.w; x += 1) {
      if (!r.get(x, y) || seen.has(y * r.w + x)) continue;
      n += 1;
      const stack = [[x, y]] as Array<[number, number]>;
      while (stack.length) {
        const [cx, cy] = stack.pop()!;
        if (cx < 0 || cy < 0 || cx >= r.w || cy >= r.h || !r.get(cx, cy) || seen.has(cy * r.w + cx)) continue;
        seen.add(cy * r.w + cx);
        for (let dy = -1; dy <= 1; dy += 1) for (let dx = -1; dx <= 1; dx += 1) stack.push([cx + dx, cy + dy]);
      }
    }
  return n;
}

describe('Raster', () => {
  it('draws arcs without gaps for every radius and sweep', () => {
    for (const r of [2, 3, 5, 6, 9, 13])
      for (const [a, b] of [
        [135, 405],
        [0, 90],
        [200, 340],
        [350, 20],
        [0, 360],
      ] as const) {
        const p = new Raster(2 * r + 1, 2 * r + 1);
        p.arc(r, r, r, a, b);
        expect(p.count(), `r=${r} ${a}..${b}`).toBeGreaterThan(0);
        expect(components(p), `r=${r} ${a}..${b}`).toBe(1);
      }
  });

  it('puts 0 degrees right and grows clockwise on the screen', () => {
    const p = new Raster(11, 11);
    p.arc(5, 5, 5, 0, 90);
    expect(p.get(10, 5)).toBe(1);
    expect(p.get(5, 10)).toBe(1);
    expect(p.get(5, 0)).toBe(0);
  });

  it('plots steep functions as one connected stroke with one pixel run per column', () => {
    const p = new Raster(16, 9);
    p.plot((t) => (t < 0.5 ? -1 : 1), { x0: 0, y0: 0, w: 16, h: 9 });
    expect(components(p)).toBe(1);
    for (let x = 0; x < 16; x += 1) {
      let any = false;
      for (let y = 0; y < 9; y += 1) any ||= p.get(x, y) === 1;
      expect(any).toBe(true);
    }
  });

  it('plots an exact 45 degree line as one pixel per column', () => {
    const p = new Raster(9, 9);
    p.plot((t) => 1 - 2 * t, { x0: 0, y0: 0, w: 9, h: 9 });
    expect(p.count()).toBe(9);
    for (let x = 0; x < 9; x += 1) expect(p.get(x, x)).toBe(1);
  });

  it('plots a dotted constant on even columns only', () => {
    const p = new Raster(9, 3);
    p.plot(() => 0, { x0: 0, y0: 0, w: 9, h: 3, dotted: true });
    expect(p.toRows()[1]).toBe('#.#.#.#.#');
    expect(p.count()).toBe(5);
  });

  it('counts clipped pixels instead of drawing them', () => {
    const p = new Raster(4, 4);
    p.line(-2, 0, 5, 0);
    expect(p.clipped).toBe(4);
    expect(p.count()).toBe(4);
  });
});

describe('renderGlyph', () => {
  it('merges equal neighbouring frames and maps every sample to a kept frame', () => {
    const r = renderGlyph({
      size: [4, 4],
      range: 'unipolar',
      frames: 5,
      draw: (p, v) => p.rect(0, 0, v < 0.4 ? 1 : 2, 1),
    });
    expect(r.frames.length).toBe(2);
    expect(r.valueMap).toEqual([0, 0, 1, 1, 1]);
  });

  it('renders transition frames for each ordered pair of states', () => {
    const r = renderGlyph({
      size: [4, 4],
      states: ['a', 'b'],
      draw: (p, i) => p.px(i, 0),
      transition: { frames: 2, draw: (p, from, to, t) => p.px(Math.round(from + (to - from) * t), 1) },
    });
    expect(r.transitions?.map((t) => [t.from, t.to, t.frames.length])).toEqual([
      [0, 1, 2],
      [1, 0, 2],
    ]);
  });

  it('builds transitions only for the listed pairs', () => {
    const r = renderGlyph({
      size: [4, 4],
      states: ['a', 'b', 'c'],
      draw: (p, i) => p.px(i, 0),
      transition: {
        frames: 2,
        pairs: [
          ['a', 'b'],
          ['b', 'a'],
        ],
        draw: (p, from, to, t) => p.px(Math.round(from + (to - from) * t), 1),
      },
    });
    expect(r.transitions?.map((t) => [t.from, t.to])).toEqual([
      [0, 1],
      [1, 0],
    ]);
  });
});

describe('set loading and check', () => {
  const dirs: string[] = [];
  afterEach(() => {
    for (const d of dirs.splice(0)) rmSync(d, { recursive: true, force: true });
  });

  /** A design root with the set "t" (the default) holding the files; returns the root. */
  function makeSet(files: Record<string, string>, setName = 't'): string {
    const dir = mkdtempSync(path.join(tmpdir(), 'dkglyph-'));
    dirs.push(dir);
    writeFileSync(path.join(dir, 'design.toml'), 'default_set = "t"\n');
    writeFileSync(path.join(dir, 'tokens.toml'), '[sizes]\nsmall = [3, 3]\n');
    writeFileSync(path.join(dir, 'catalogue.toml'), '[[glyph]]\nid = "a/gone"\nv1 = true\n');
    const setDir = path.join(dir, 'sets', setName);
    mkdirSync(setDir, { recursive: true });
    writeFileSync(path.join(setDir, 'set.toml'), `name = "${setName}"\n`);
    for (const [name, text] of Object.entries(files)) {
      const file = path.join(setDir, 'glyphs', name);
      mkdirSync(path.dirname(file), { recursive: true });
      writeFileSync(file, text);
    }
    return dir;
  }

  const load = (dir: string, name = 't') => loadSet(loadDesign(dir, nodeSource), name);

  it('isolates a broken glyph and still loads the others', async () => {
    const dir = makeSet({
      'a/ok.glyph.mjs': "export default { size: 'small', pixels: '###\\n#.#\\n###' };",
      'a/bad.glyph.mjs': "export default { size: 'small', draw() { throw new Error('boom'); } };",
    });
    const set = await load(dir);
    const byId = Object.fromEntries(set.glyphs.map((g) => [g.id, g]));
    expect(byId['a/ok']?.rendered?.frames.length).toBe(1);
    expect(byId['a/bad']?.error?.message).toBe('boom');
    expect(byId['a/bad']?.error?.where).toMatch(/bad\.glyph\.mjs:\d+/);
  });

  it('reloads a glyph file after an edit', async () => {
    const dir = makeSet({ 'a/x.glyph.mjs': "export default { size: [2, 1], pixels: '#.' };" });
    expect((await load(dir)).glyphs[0]?.rendered?.frames[0]?.toRows()).toEqual(['#.']);
    await new Promise((r) => setTimeout(r, 20));
    writeFileSync(path.join(dir, 'sets/t/glyphs/a/x.glyph.mjs'), "export default { size: [2, 1], pixels: '.#' };");
    expect((await load(dir)).glyphs[0]?.rendered?.frames[0]?.toRows()).toEqual(['.#']);
  });

  it('reports a pixel rows size mismatch, clipping and missing catalogue entries', async () => {
    const dir = makeSet({
      'a/short.glyph.mjs': "export default { size: 'small', pixels: '###\\n###' };",
      'a/clip.glyph.mjs': "export default { size: 'small', draw(p) { p.rect(2, 2, 3, 3); } };",
    });
    const set = await load(dir);
    const report = checkSet(set);
    expect(report.errors.some((e) => e.id === 'a/short' && e.text.includes('2 pixel rows'))).toBe(true);
    expect(report.errors.some((e) => e.id === 'a/clip' && e.text.includes('outside'))).toBe(true);
    expect(report.warnings.some((w) => w.id === 'a/short' && w.text.includes('catalogue'))).toBe(true);
    expect(report.missingV1).toEqual(['a/gone']);
  });

  it('reports a value glyph with a NaN frame count as an error', async () => {
    const dir = makeSet({
      'a/nan.glyph.mjs': "export default { size: 'small', range: 'unipolar', frames: NaN, draw(p) { p.px(0, 0); } };",
    });
    const report = checkSet(await load(dir));
    expect(report.errors.some((e) => e.id === 'a/nan' && e.text.includes('frame count'))).toBe(true);
  });

  it('reports a design root without tokens.toml as a set-level error', async () => {
    const dir = makeSet({});
    rmSync(path.join(dir, 'tokens.toml'));
    const report = checkSet(await load(dir));
    expect(report.errors.some((e) => e.id === '(set)' && e.text.includes('tokens.toml'))).toBe(true);
  });

  it('reports a set without glyphs/ as an error', async () => {
    const dir = makeSet({});
    const report = checkSet(await load(dir));
    expect(report.errors.some((e) => e.id === '(set)' && e.text.includes('glyphs/'))).toBe(true);
  });

  it('makes a missing catalogue id an error in the default set and only coverage in another set', async () => {
    const dir = makeSet({ 'a/ok.glyph.mjs': "export default { size: 'small', pixels: '###\\n#.#\\n###' };" });
    mkdirSync(path.join(dir, 'sets/other/glyphs'), { recursive: true });
    writeFileSync(path.join(dir, 'sets/other/set.toml'), 'name = "other"\n');
    const main = checkSet(await load(dir));
    const other = checkSet(await load(dir, 'other'));
    expect(main.errors.some((e) => e.id === 'a/gone')).toBe(true);
    expect(other.errors.some((e) => e.id === 'a/gone')).toBe(false);
    expect(other.missingV1).toEqual(['a/gone']);
  });

  describe('module overlay', () => {
    const SET_GLYPHS = {
      'a/s.glyph.mjs': "export default { size: 'small', pixels: '###\\n#.#\\n###' };",
      'a/v.glyph.mjs': "export default { size: 'small', range: 'unipolar', frames: 3, draw(p) { p.px(0, 0); } };",
      'a/m.glyph.mjs': "export default { size: 'small', states: ['x', 'y'], draw(p, i) { p.px(i, 0); } };",
    };

    /** The set with the module's files laid over it, checked. */
    async function overlay(files: Record<string, string>) {
      const dir = makeSet(SET_GLYPHS);
      const moduleDir = path.join(dir, 'mod');
      for (const [name, text] of Object.entries(files)) {
        const file = path.join(moduleDir, 'glyphs', name);
        mkdirSync(path.dirname(file), { recursive: true });
        writeFileSync(file, text);
      }
      const set = await loadOverlay(await load(dir), moduleDir);
      return { set, report: checkSet(set) };
    }
    const errorsOf = (r: { report: { errors: Array<{ id: string; text: string }> } }, id: string) =>
      r.report.errors.filter((e) => e.id === id);

    it('replaces the set glyph of the same id and adds a new id', async () => {
      const r = await overlay({
        'a/s.glyph.mjs': "export default { size: 'small', pixels: '#..\\n.#.\\n..#' };",
        'a/new.glyph.mjs': "export default { size: 'small', pixels: '###\\n###\\n###' };",
      });
      const byId = Object.fromEntries(r.set.glyphs.map((g) => [g.id, g]));
      expect(r.set.glyphs.length).toBe(4);
      expect(byId['a/s']?.origin).toBe('module');
      expect(byId['a/s']?.rendered?.frames[0]?.toRows()).toEqual(['#..', '.#.', '..#']);
      expect(byId['a/v']?.origin).toBe('set');
      expect(byId['a/new']?.origin).toBe('module');
      expect(Object.fromEntries(setJson(r.set).glyphs.map((g) => [g.id, g.origin]))).toEqual({
        'a/s': 'module',
        'a/v': 'set',
        'a/m': 'set',
        'a/new': 'module',
      });
      expect(r.set.overlay?.additions.map((g: LoadedGlyph) => g.id)).toEqual(['a/new']);
      expect(r.report.errors.filter((e) => e.id.startsWith('a/') && e.id !== 'a/gone')).toEqual([]);
      expect(r.report.infos.map((i) => i.id)).toEqual(['a/new']);
    });

    it('reports an override that changes the size class', async () => {
      const r = await overlay({ 'a/s.glyph.mjs': "export default { size: [3, 3], pixels: '###\\n#.#\\n###' };" });
      expect(errorsOf(r, 'a/s').some((e) => e.text.includes('size'))).toBe(true);
    });

    it('reports an override that changes the kind', async () => {
      const r = await overlay({ 'a/s.glyph.mjs': "export default { size: 'small', states: ['x', 'y'], draw() {} };" });
      expect(errorsOf(r, 'a/s').some((e) => e.text.includes('kind'))).toBe(true);
    });

    it('reports an override that changes the value range', async () => {
      const r = await overlay({
        'a/v.glyph.mjs': "export default { size: 'small', range: 'bipolar', frames: 3, draw(p) { p.px(0, 0); } };",
      });
      expect(errorsOf(r, 'a/v').some((e) => e.text.includes('range'))).toBe(true);
    });

    it('reports an override that changes the state names or their order', async () => {
      const r = await overlay({
        'a/m.glyph.mjs': "export default { size: 'small', states: ['y', 'x'], draw(p, i) { p.px(i, 0); } };",
      });
      expect(errorsOf(r, 'a/m').some((e) => e.text.includes('states'))).toBe(true);
    });
  });
});

describe('glyph JSON from a file tree', () => {
  const dirs: string[] = [];
  afterEach(() => {
    for (const d of dirs.splice(0)) rmSync(d, { recursive: true, force: true });
  });

  /** A small design root on disk (the real tokens, one glyph that imports a helper from a sibling folder), and the same files in memory. */
  function smallRoot() {
    const dir = mkdtempSync(path.join(tmpdir(), 'dkglyph-tree-'));
    dirs.push(dir);
    const put = (rel: string, text: string) => {
      mkdirSync(path.dirname(path.join(dir, rel)), { recursive: true });
      writeFileSync(path.join(dir, rel), text);
    };
    put('design.toml', 'default_set = "t"\n');
    put('tokens.toml', readFileSync(path.resolve(import.meta.dirname, '../../../sdk/design/tokens.toml'), 'utf8'));
    put('catalogue.toml', '');
    put('sets/t/set.toml', 'name = "t"\n');
    put('sets/t/glyphs/wave/shape.mjs', 'export const w = 3;');
    put(
      'sets/t/glyphs/a/wide.glyph.mjs',
      "import { w } from '../wave/shape.mjs'; export default { size: 'knob', draw(p) { p.rect(w, 3, 2, 2); } };",
    );
    const files = new Map<string, Uint8Array>();
    const walk = (at: string, rel: string) => {
      for (const e of readdirSync(path.join(dir, rel), { withFileTypes: true }))
        if (e.isDirectory()) walk(`${at}/${e.name}`, path.join(rel, e.name));
        else files.set(`${at}/${e.name}`, readFileSync(path.join(dir, rel, e.name)));
    };
    walk('/digikit/sdk/design', '');
    overlayFiles(files);
    const source = {
      get(p: string) {
        const f = files.get(p);
        if (!f) throw new Error(`no file ${p}`);
        return f;
      },
      list: (d: string) => [...files.keys()].filter((p) => p.startsWith(`${d}/`)).toSorted(),
    };
    return { dir, source };
  }

  it('is what the file system gives, with the module overlay and the helper files its glyphs import', async () => {
    const { dir, source } = smallRoot();
    const fromTree = await glyphJsonOf(memorySource(source), '/digikit/sdk/design', { module: '/mod' });
    const fromDisk = await glyphJsonOf(nodeSource, dir, { module: undefined });
    expect(fromTree.errors).toEqual([]);
    expect(fromTree.glyphs.find((g) => g.id === 'own/dot')?.origin).toBe('module');
    expect(fromTree.glyphs.find((g) => g.id === 'own/quoted')?.origin).toBe('module');
    // the set glyph that imports ../wave/shape.mjs comes out the same
    expect(fromDisk.glyphs.map((g) => g.id)).toEqual(['a/wide']);
    expect(fromTree.glyphs.filter((g) => g.id !== 'own/dot' && g.id !== 'own/quoted')).toEqual(fromDisk.glyphs);
  });
});
