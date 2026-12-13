import { spawnSync } from 'node:child_process';
import fs from 'node:fs';
import path from 'node:path';
import { parse } from 'smol-toml';
import { repoRoot } from '../index.ts';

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
  /** The manifest is outside `MODULE_ROOTS` (a fixture service): patchkit does not discover it, the module's Nx `pack` target names it with `--manifest`. */
  outside?: boolean;
}

/** Module roots of the repository, as `tools/patchkit/modroots.py` lists them (relative to the repository root). */
export const MODULE_ROOTS = ['modules', 'runtime', 'services', 'tests/fixtures/modules'] as const;

const cache = new Map<string, Map<string, ModuleManifest>>();

/** The manifest in FILE (a `module.toml`); `undefined` when it names no module id. */
function manifestOf(file: string): ModuleManifest | undefined {
  const doc = parse(fs.readFileSync(file, 'utf8')) as {
    module?: Record<string, unknown>;
    object?: { place?: string }[];
  };
  const m = doc.module ?? {};
  const id = String(m.id ?? '');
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
  };
}

/** What `nx show project ID --json` prints, or the failure: Nx's own message. */
export type ShowProject = (id: string, root: string) => { json: string } | { failed: string };

const showProject: ShowProject = (id, root) => {
  const run = spawnSync('node', ['tools/nx/nx.mjs', 'show', 'project', id, '--json'], { cwd: root, encoding: 'utf8' });
  if (run.status === 0) return { json: run.stdout };
  return { failed: `${run.stderr}${run.stdout}`.trim() || String(run.error ?? `exit ${run.status}`) };
};

/**
 * A module that no module root holds but Nx knows (a fixture service: `tests/fixtures/services/NAME/dks`): the project of its `pack` target names its folder. Nx is the one
 * owner of how such a module is built, so dk:dev asks it instead of widening the roots. `undefined`: Nx has no such project, or the project is no module; any other failure of
 * Nx is an error with its message.
 */
function viaNx(id: string, root: string, show: ShowProject): ModuleManifest | undefined {
  const shown = show(id, root);
  if ('failed' in shown) {
    if (/Could not find project/.test(shown.failed)) return undefined;
    throw new Error(`nx show project ${id} failed: ${shown.failed}`);
  }
  const project = JSON.parse(shown.json) as { root?: string; targets?: Record<string, unknown> };
  const file = project.root ? path.join(root, project.root, 'module.toml') : '';
  if (!project.targets?.pack || !fs.existsSync(file)) return undefined;
  const found = manifestOf(file);
  return found?.id === id ? { ...found, outside: true } : undefined;
}

/** The modules that Nx named, per root: kept apart from the modules of the roots, which `moduleManifests` lists for every caller. */
const outsideCache = new Map<string, Map<string, ModuleManifest>>();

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

/** The manifest of a module id; throws on an unknown id. `show` is how Nx is asked for a module outside the roots. */
export function readManifest(id: string, root: string = repoRoot(), show: ShowProject = showProject): ModuleManifest {
  let m = moduleManifests(root).get(id) ?? outsideCache.get(root)?.get(id);
  if (!m) {
    m = viaNx(id, root, show);
    if (m) outsideCache.set(root, (outsideCache.get(root) ?? new Map()).set(id, m));
  }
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
