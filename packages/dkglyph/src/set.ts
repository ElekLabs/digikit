import { type CatalogueEntry, type DesignRoot, readToml } from './design.ts';
import { renderGlyph, type RenderedGlyph, type SizeClasses } from './frames.ts';
import { type GlyphDef, glyph } from './glyph.ts';
import type { Overlay } from './overlay.ts';
import { baseName, type FileSource, isDirectory, join } from './source.ts';

export interface GlyphError {
  message: string;
  /** the first stack line inside the glyph file, when there is one */
  where: string;
}

export interface LoadedGlyph {
  id: string;
  group: string;
  file: string;
  /** where the glyph came from; unset in a set loaded without an overlay */
  origin?: 'set' | 'module';
  def?: GlyphDef;
  rendered?: RenderedGlyph;
  error?: GlyphError;
}

export interface LoadedSet {
  /** the set folder */
  dir: string;
  /** where the set's files, and those of a module folder laid over it, are read from */
  source: FileSource;
  name: string;
  title: string;
  description: string;
  /** the default set must cover the catalogue; another set may be partial */
  isDefault: boolean;
  sizes: SizeClasses;
  /** empty outer ring in px per size class; a missing class keeps 1 */
  margins: Readonly<Record<string, number>>;
  catalogue: CatalogueEntry[];
  glyphs: LoadedGlyph[];
  /** set-level problems (tokens.toml, sizes, margins, catalogue) that check reports as errors */
  errors: string[];
  /** set when a module's glyphs were laid over the set */
  overlay?: Overlay;
}

const SUFFIX = '.glyph.mjs';

export function glyphFiles(source: FileSource, dir: string, rel = ''): string[] {
  const out: string[] = [];
  for (const e of (source.entries(join(dir, rel)) ?? []).toSorted((a, b) =>
    a.name < b.name ? -1 : a.name > b.name ? 1 : 0,
  )) {
    const r = rel ? `${rel}/${e.name}` : e.name;
    if (e.isDirectory) out.push(...glyphFiles(source, dir, r));
    else if (e.name.endsWith(SUFFIX)) out.push(r);
  }
  return out;
}

function errorOf(e: unknown, file: string): GlyphError {
  const err = e instanceof Error ? e : new Error(String(e));
  const line = (err.stack ?? '').split('\n').find((l) => l.includes(SUFFIX));
  const m = line?.match(/([^/\\\s(]+\.glyph\.mjs)(?:\?[^:\s)]*)?:(\d+(?::\d+)?)/);
  const where = m ? `${m[1]}:${m[2]}` : (line?.trim() ?? baseName(file));
  return { message: err.message, where };
}

export async function loadGlyph(
  source: FileSource,
  dir: string,
  rel: string,
  prefix: string,
  sizes: SizeClasses,
): Promise<LoadedGlyph> {
  const id = prefix + rel.slice(0, -SUFFIX.length);
  const file = join(dir, rel);
  const out: LoadedGlyph = { id, group: id.split('/')[0]!, file };
  try {
    const mod = await source.load(file);
    if (!mod.default) throw new Error('the file must export a glyph definition as default');
    out.def = glyph(mod.default as GlyphDef);
    out.rendered = renderGlyph(out.def, sizes);
  } catch (e) {
    out.error = errorOf(e, file);
  }
  return out;
}

/** Load one set of a design root. A broken glyph file becomes an error entry; the rest of the set loads. */
export async function loadSet(design: DesignRoot, name: string): Promise<LoadedSet> {
  if (!design.sets.includes(name)) throw new Error(`no set ${name} under ${join(design.dir, 'sets')}`);
  const dir = join(design.dir, 'sets', name);
  const errors = [...design.errors];
  const meta = readToml(design.source, join(dir, 'set.toml'));
  if (!meta) throw new Error(`${join(dir, 'set.toml')} is missing`);
  const glyphs: LoadedGlyph[] = [];
  for (const [base, prefix] of [
    ['glyphs', ''],
    ['fonts', 'fonts/'],
  ] as const) {
    const baseDir = join(dir, base);
    if (!isDirectory(design.source, baseDir)) {
      if (base === 'glyphs') errors.push('glyphs/ is missing');
      continue;
    }
    for (const rel of glyphFiles(design.source, baseDir))
      glyphs.push(await loadGlyph(design.source, baseDir, rel, prefix, design.sizes));
  }
  return {
    dir,
    source: design.source,
    name: typeof meta.name === 'string' ? meta.name : name,
    title: typeof meta.title === 'string' ? meta.title : typeof meta.name === 'string' ? meta.name : name,
    description: typeof meta.description === 'string' ? meta.description : '',
    isDefault: name === design.defaultSet,
    sizes: design.sizes,
    margins: design.margins,
    catalogue: design.catalogue,
    glyphs,
    errors,
  };
}
