import { kindOf } from './glyph.ts';
import type { Raster } from './raster.ts';
import type { LoadedGlyph, LoadedSet } from './set.ts';

export interface Message {
  id: string;
  text: string;
}

export interface CheckReport {
  errors: Message[];
  warnings: Message[];
  /** notes that are neither errors nor warnings: module-local glyphs */
  infos: Message[];
  /** catalogue ids with no glyph file */
  missing: string[];
  /** catalogue ids marked v1 with no glyph file */
  missingV1: string[];
}

function glyphMessages(
  g: LoadedGlyph,
  margins: Readonly<Record<string, number>>,
  errors: Message[],
  warnings: Message[],
): void {
  const err = (text: string) => errors.push({ id: g.id, text });
  if (g.error || !g.rendered || !g.def) {
    err(`${g.error?.message ?? 'did not load'}${g.error ? ` (${g.error.where})` : ''}`);
    return;
  }
  const r = g.rendered;
  for (const p of r.problems) err(p);
  if (r.clipped > 0) err(`${r.clipped} pixel${r.clipped === 1 ? '' : 's'} drawn outside the ${r.w}x${r.h} raster`);
  if (r.kind === 'value' && !(Number.isInteger(r.declaredFrames) && (r.declaredFrames ?? 0) >= 2))
    err(`a value glyph needs an integer frame count of at least 2, has ${r.declaredFrames}`);
  const all = [...r.frames, ...(r.transitions ?? []).flatMap((t) => t.frames)];
  // a font has blank characters (the space)
  if (!g.def.tags?.includes('font') && all.some((f) => f.count() === 0)) err('a frame is empty');
  const margin = typeof g.def.size === 'string' ? (margins[g.def.size] ?? 1) : 1;
  if (g.def.invertible !== false && margin > 0 && all.some((f) => touchesMargin(f, margin)))
    warnings.push({
      id: g.id,
      text: `invertible glyph touches its ${margin}-pixel outer margin, so the selection bar leaves no border`,
    });
}

function touchesMargin(f: Raster, m: number): boolean {
  for (let y = 0; y < f.h; y += 1)
    for (let x = 0; x < f.w; x += 1) if ((x < m || y < m || x >= f.w - m || y >= f.h - m) && f.get(x, y)) return true;
  return false;
}

function overlayMessages(set: LoadedSet, errors: Message[], infos: Message[]): void {
  if (!set.overlay) return;
  for (const { glyph: g, replaced } of set.overlay.overrides) {
    if (!g.def || !replaced.def) continue;
    const err = (text: string) => errors.push({ id: g.id, text });
    const [a, b] = [replaced.def, g.def];
    if (JSON.stringify(a.size) !== JSON.stringify(b.size))
      err(
        `a module glyph must keep the size of the set glyph, which is ${JSON.stringify(a.size)}, not ${JSON.stringify(b.size)}`,
      );
    if (kindOf(a) !== kindOf(b)) {
      err(`a module glyph must keep the kind of the set glyph, which is ${kindOf(a)}, not ${kindOf(b)}`);
      continue;
    }
    if ('range' in a && 'range' in b && a.range !== b.range)
      err(`a module value glyph must keep the range of the set glyph, which is ${a.range}, not ${b.range}`);
    if ('states' in a && 'states' in b && a.states.join(',') !== b.states.join(','))
      err(
        `a module states glyph must keep the states of the set glyph in order: ${a.states.join(', ')}, not ${b.states.join(', ')}`,
      );
  }
  for (const g of set.overlay.additions) {
    if (g.def && !(typeof g.def.size === 'string' && g.def.size in set.sizes))
      errors.push({ id: g.id, text: 'a module-local glyph must use a size class from tokens.toml' });
    infos.push({ id: g.id, text: 'module-local glyph (not in the set)' });
  }
}

export function checkSet(set: LoadedSet): CheckReport {
  const errors: Message[] = [];
  const warnings: Message[] = [];
  const infos: Message[] = [];
  for (const text of set.errors) errors.push({ id: '(set)', text });
  const seen = new Set<string>();
  for (const g of set.glyphs) {
    seen.add(g.id);
    glyphMessages(g, set.margins, errors, warnings);
  }
  overlayMessages(set, errors, infos);
  const listed = new Set<string>();
  for (const c of set.catalogue) {
    if (listed.has(c.id)) errors.push({ id: c.id, text: 'duplicate catalogue id' });
    listed.add(c.id);
  }
  for (const g of set.glyphs)
    if (!listed.has(g.id) && g.origin !== 'module')
      warnings.push({ id: g.id, text: 'glyph id is missing from catalogue.toml' });
  const absent = set.catalogue.filter((c) => !seen.has(c.id));
  if (set.isDefault)
    for (const c of absent) errors.push({ id: c.id, text: 'the default set must provide every catalogue id' });
  return {
    errors,
    warnings,
    infos,
    missing: absent.map((c) => c.id),
    missingV1: absent.filter((c) => c.v1).map((c) => c.id),
  };
}
