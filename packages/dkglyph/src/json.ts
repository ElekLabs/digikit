import { checkSet, type CheckReport } from './check.ts';
import type { Raster } from './raster.ts';
import { type CatalogueEntry, loadDesign } from './design.ts';
import { loadOverlay } from './overlay.ts';
import { loadSet } from './set.ts';
import type { FileSource } from './source.ts';
import type { LoadedSet } from './set.ts';

export interface GlyphJson {
  id: string;
  group: string;
  title: string;
  tags: string[];
  invertible: boolean;
  /** `module` for a glyph of the module's own `glyphs/` folder, else `set` (also without an overlay) */
  origin: 'set' | 'module';
  kind: 'static' | 'value' | 'states';
  w: number;
  h: number;
  /** one hex string per frame: w*h bits, row-major, MSB first, padded with zero bits to a whole byte */
  frames: string[];
  range?: 'unipolar' | 'bipolar';
  valueMap?: number[];
  states?: string[];
  transitions?: Array<{ from: number; to: number; frames: string[] }>;
}

export interface SetJson {
  name: string;
  title: string;
  description: string;
  glyphs: GlyphJson[];
}

export function hexOf(r: Raster): string {
  const bytes = new Uint8Array(Math.ceil((r.w * r.h) / 8));
  for (let i = 0; i < r.w * r.h; i += 1) if (r.get(i % r.w, Math.floor(i / r.w))) bytes[i >> 3]! |= 0x80 >> (i & 7);
  return Array.from(bytes, (b) => b.toString(16).padStart(2, '0')).join('');
}

/** The built set as plain data; glyphs that failed to load are left out. */
export function setJson(set: LoadedSet): SetJson {
  const glyphs: GlyphJson[] = [];
  for (const g of set.glyphs) {
    if (!g.rendered || !g.def) continue;
    const r = g.rendered;
    glyphs.push({
      id: g.id,
      group: g.group,
      title: g.def.title ?? g.id,
      tags: g.def.tags ?? [],
      invertible: g.def.invertible !== false,
      origin: g.origin ?? 'set',
      kind: r.kind,
      w: r.w,
      h: r.h,
      frames: r.frames.map(hexOf),
      ...(r.range ? { range: r.range } : {}),
      ...(r.valueMap ? { valueMap: r.valueMap } : {}),
      ...(r.states ? { states: r.states } : {}),
      ...(r.transitions
        ? { transitions: r.transitions.map((t) => ({ from: t.from, to: t.to, frames: t.frames.map(hexOf) })) }
        : {}),
    });
  }
  return { name: set.name, title: set.title, description: set.description, glyphs };
}

/** What `glyphs.mjs json` prints and the module build reads (`build::glyphs` in patchkit): the built set, its check report, the files that failed and the catalogue. */
export function glyphJson(set: LoadedSet): SetJson & {
  report: CheckReport;
  errors: Array<{ id: string; message: string; where: string }>;
  catalogue: CatalogueEntry[];
} {
  const errors = set.glyphs.filter((g) => g.error).map((g) => ({ id: g.id, ...g.error! }));
  return { ...setJson(set), report: checkSet(set), errors, catalogue: set.catalogue };
}

/** The glyph JSON of a design root: the named set (the default one without a name), with the module folder's glyphs laid over it when one is given. */
export async function glyphJsonOf(source: FileSource, designDir: string, opts: { set?: string; module?: string } = {}) {
  const design = loadDesign(designDir, source);
  const set = await loadSet(design, opts.set ?? design.defaultSet);
  return glyphJson(opts.module ? await loadOverlay(set, opts.module) : set);
}
