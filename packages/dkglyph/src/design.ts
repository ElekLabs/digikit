import { readdirSync, readFileSync, statSync } from 'node:fs';
import path from 'node:path';
import { parse } from 'smol-toml';
import type { SizeClasses } from './frames.ts';

export interface CatalogueEntry {
  id: string;
  group: string;
  v1: boolean;
  note: string;
}

/** The design root: what every set shares. */
export interface DesignRoot {
  dir: string;
  defaultSet: string;
  /** folder names under sets/ */
  sets: string[];
  sizes: SizeClasses;
  margins: Readonly<Record<string, number>>;
  catalogue: CatalogueEntry[];
  /** root-level problems (tokens.toml, sizes, margins, catalogue) that check reports as errors */
  errors: string[];
}

/** The parsed file, or undefined when it does not exist. */
export function readToml(file: string): Record<string, unknown> | undefined {
  try {
    return parse(readFileSync(file, 'utf8')) as Record<string, unknown>;
  } catch (e) {
    if ((e as NodeJS.ErrnoException).code === 'ENOENT') return undefined;
    throw new Error(`${path.basename(file)}: ${(e as Error).message}`);
  }
}

export function isDirectory(dir: string): boolean {
  try {
    return statSync(dir).isDirectory();
  } catch {
    return false;
  }
}

/** Read the design root: the default set, the shared sizes, margins and catalogue, and the set folders. */
export function loadDesign(dir: string): DesignRoot {
  const abs = path.resolve(dir);
  const errors: string[] = [];
  const sets = isDirectory(path.join(abs, 'sets'))
    ? readdirSync(path.join(abs, 'sets'), { withFileTypes: true })
        .filter((e) => e.isDirectory())
        .map((e) => e.name)
        .sort()
    : [];
  const designFile = readToml(path.join(abs, 'design.toml'));
  if (!designFile) throw new Error(`${path.join(abs, 'design.toml')} is missing`);
  const defaultSet = designFile.default_set;
  if (typeof defaultSet !== 'string' || !sets.includes(defaultSet))
    throw new Error(`design.toml: default_set ${String(defaultSet)} is not a folder under sets/`);
  const metaFile = readToml(path.join(abs, 'tokens.toml'));
  if (!metaFile) errors.push('tokens.toml is missing');
  const meta = metaFile ?? {};
  const posInt = (n: unknown) => typeof n === 'number' && Number.isInteger(n) && n >= 1;
  const sizes: Record<string, readonly [number, number]> = {};
  for (const [k, v] of Object.entries((meta.sizes as Record<string, unknown>) ?? {}))
    if (Array.isArray(v) && v.length === 2 && posInt(v[0]) && posInt(v[1])) sizes[k] = [v[0] as number, v[1] as number];
    else errors.push(`tokens.toml: [sizes] ${k} must be [w, h] with positive integers`);
  const margins: Record<string, number> = {};
  for (const [k, v] of Object.entries((meta.margins as Record<string, unknown>) ?? {}))
    if (typeof v === 'number' && Number.isInteger(v) && v >= 0) margins[k] = v;
    else errors.push(`tokens.toml: [margins] ${k} must be a non-negative integer`);
  const cat = readToml(path.join(abs, 'catalogue.toml')) ?? {};
  const catalogue: CatalogueEntry[] = [];
  ((cat.glyph as Array<Record<string, unknown>>) ?? []).forEach((g, i) => {
    if (typeof g.id !== 'string') {
      errors.push(`catalogue.toml: entry ${i + 1} has no string id`);
      return;
    }
    catalogue.push({
      id: g.id,
      group: String(g.group ?? g.id.split('/')[0]),
      v1: g.v1 === true,
      note: String(g.note ?? ''),
    });
  });
  return { dir: abs, defaultSet, sets, sizes, margins, catalogue, errors };
}
