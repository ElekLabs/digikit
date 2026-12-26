import fs from 'node:fs';
import path from 'node:path';
import { parse } from 'smol-toml';
import { repoRoot } from '../firmware-inputs.ts';

/** The parts of a `module.toml` that the dev loop and the DSP mode read. */
export interface ModuleManifest {
  id: string;
  dir: string;
  /** `[module] type`: `machine`, `fx`, `framework`, `tool`, ... */
  type?: string;
  /** `[module] category`: `core` for the modules of the runtime and the patch sets. */
  category?: string;
  /** `[module] role`: `service` for a module that packs to a `.dks`. */
  role?: string;
  requires: string[];
  /** `[module] service`: the name of the service a `role = "service"` module provides. */
  service?: string;
  /** `[[object]]`: where each object is placed. */
  objects: { place?: string }[];
  /** The text of its row in the DIGIKIT menu (the `[module] name`), for a module whose C sources declare `dk_module_menu_row`. */
  menuRow?: string;
}

/** Module roots of the repository, as `tools/patchkit/modroots.py` lists them (relative to the repository root). */
export const MODULE_ROOTS = [
  'modules',
  'runtime',
  'services',
  'tests/fixtures/modules',
  'tests/fixtures/services',
] as const;

const cache = new Map<string, Map<string, ModuleManifest>>();

/** Whether a C source of the module in `dir` declares its DIGIKIT menu row. */
function declaresMenuRow(dir: string, sources: readonly string[]): boolean {
  return sources.some(
    (s) => s.endsWith('.c') && fs.readFileSync(path.join(dir, s), 'utf8').includes('dk_module_menu_row'),
  );
}

/** The manifest in FILE (a `module.toml`); `undefined` when it names no module id. */
function manifestOf(file: string): ModuleManifest | undefined {
  const doc = parse(fs.readFileSync(file, 'utf8')) as {
    module?: Record<string, unknown>;
    object?: { place?: string; sources?: string[] }[];
  };
  const m = doc.module ?? {};
  const id = typeof m.id === 'string' ? m.id : '';
  if (!id) return undefined;
  return {
    id,
    dir: path.dirname(file),
    type: m.type as string | undefined,
    category: m.category as string | undefined,
    role: m.role as string | undefined,
    service: m.service as string | undefined,
    requires: Array.isArray(m.requires) ? m.requires.map(String) : [],
    objects: (doc.object ?? []).map((o) => ({ place: o.place })),
    menuRow: declaresMenuRow(
      path.dirname(file),
      (doc.object ?? []).flatMap((o) => o.sources ?? []),
    )
      ? (m.name as string)
      : undefined,
  };
}

/** Every module below ROOT by id (cached per root). Two modules with one id are an error. */
export function moduleManifests(root: string = repoRoot()): Map<string, ModuleManifest> {
  const known = cache.get(root);
  if (known) return known;
  const found = new Map<string, ModuleManifest>();
  for (const sub of MODULE_ROOTS) {
    const base = path.join(root, sub);
    if (!fs.existsSync(base)) continue;
    for (const file of fs.globSync('**/module.toml', {
      cwd: base,
      exclude: (name) => name === 'node_modules' || name === 'target' || name === 'build',
    })) {
      const m = manifestOf(path.join(base, file));
      if (!m) continue;
      const other = found.get(m.id);
      if (other) throw new Error(`duplicate module id ${m.id}: ${other.dir} and ${m.dir}`);
      found.set(m.id, m);
    }
  }
  cache.set(root, found);
  return found;
}

/** The manifest of a module id; throws on an unknown id. */
export function readManifest(id: string, root: string = repoRoot()): ModuleManifest {
  const m = moduleManifests(root).get(id);
  if (!m) throw new Error(`unknown module ${JSON.stringify(id)}`);
  return m;
}

/** The roots and everything they require, each once, in discovery order. */
export function closureOf(roots: readonly string[], read: (id: string) => ModuleManifest = readManifest): string[] {
  const seen: string[] = [];
  const todo = [...roots];
  while (todo.length) {
    const id = todo.shift()!;
    if (seen.includes(id)) continue;
    seen.push(id);
    todo.push(...read(id).requires);
  }
  return seen;
}
