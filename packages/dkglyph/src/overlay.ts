import path from 'node:path';
import { isDirectory } from './design.ts';
import { glyphFiles, type LoadedGlyph, type LoadedSet, loadGlyph } from './set.ts';

export interface Overlay {
  /** the module folder */
  moduleDir: string;
  /** module glyphs that replace a set glyph, with the glyph they replaced */
  overrides: Array<{ glyph: LoadedGlyph; replaced: LoadedGlyph }>;
  /** module glyphs whose id is not in the set */
  additions: LoadedGlyph[];
}

/** Lay a module's own glyphs (`<moduleDir>/glyphs/<family>/<name>.glyph.mjs`) over a loaded set. The set is not changed. */
export async function loadOverlay(set: LoadedSet, moduleDir: string): Promise<LoadedSet> {
  const dir = path.resolve(moduleDir);
  const glyphsDir = path.join(dir, 'glyphs');
  const own: LoadedGlyph[] = [];
  if (isDirectory(glyphsDir))
    for (const rel of glyphFiles(glyphsDir))
      own.push({ ...(await loadGlyph(glyphsDir, rel, '', set.sizes)), origin: 'module' });
  const overlay: Overlay = { moduleDir: dir, overrides: [], additions: [] };
  const byId = new Map<string, LoadedGlyph>(set.glyphs.map((g) => [g.id, { ...g, origin: 'set' }]));
  for (const g of own) {
    const replaced = byId.get(g.id);
    if (replaced?.origin === 'set') overlay.overrides.push({ glyph: g, replaced });
    else overlay.additions.push(g);
    byId.set(g.id, g);
  }
  return { ...set, glyphs: [...byId.values()], overlay };
}
