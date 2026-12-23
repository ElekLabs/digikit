// Rule `objects`: the undefined symbols of the built objects of apps and content modules are SDK imports, dkrt_*, dk_ui_*, dk_app_* or the SHARC externs the SDK documents;
// a symbol never names a firmware anchor, and `[object.externs]` never maps one. Objects of content modules are build output, never committed.
// For the built objects of content modules it asks patchkit where the objects of this tree's sources are stored (`patchkit build --paths`).
import { existsSync, readFileSync } from 'node:fs';
import { dirname, join, resolve } from 'node:path';
import { spawnSync } from 'node:child_process';
import { fileURLToPath } from 'node:url';
import { classify, filesUnder, realPath, rel, relOrAbs, suffix } from './modules.mjs';
import { hasDecl, readImports } from '../../../packages/runtime-abi/src/sdk-decl.ts';
import { lineOf, violation } from './violation.mjs';

const repo = resolve(dirname(fileURLToPath(import.meta.url)), '../../..');
// Content modules that patch the firmware themselves (they have [[op]] and anchor externs by design: patchkit's own example of a hook;
// the test service takes a raw hook like a core service file does). They are exempt from the objects and apps rules.
const FIRMWARE_PATCH_MODULES = new Set(['test/registry-demo', 'test/svc-test', 'test/local-step']);
const ANCHOR = /^(cf|dsp|hook|pk)\./;
const EXTERN_DOC = /\.EXTERN\s+([A-Za-z_][A-Za-z0-9_]*)/g;

/**
 * Known copies: a content module whose object defines a function the system package also defines, with the reason and the plan step that removes it. `symbols` names the functions
 * (`*` for any). The rule of docs/design/design-system.md "UI layers": a generic function lives once, in the system package, and a module calls it as an import.
 */
export const DUPLICATE_EXCEPTIONS = [];

/** (the SDK's import names, the SHARC externs that sdk/dsp/contract and sdk/templates document, the names the system package serves: the imports of the service `runtime`). */
function sdkSymbols(root) {
  const table = hasDecl(root) ? readImports(root) : [];
  const imports = new Set(table.map((i) => i.name));
  const served = new Set(table.filter((i) => i.service === 'runtime').map((i) => i.name));
  const externs = new Set();
  for (const d of ['sdk/dsp/contract', 'sdk/templates']) {
    for (const p of filesUnder(join(root, d))) {
      if (!['.s', '.inc', '.asm'].includes(suffix(p))) continue;
      for (const m of readFileSync(p, 'utf8').matchAll(EXTERN_DOC)) externs.add(m[1]);
    }
  }
  return [imports, externs, served];
}

/**
 * `patchkit build --paths` (the packed CLI dist/patchkit/patchkit, which Nx builds and caches as patchkit:cli; no release build here): the cache entry of each object for the
 * sources of this tree (nothing is built), by module directory. null only when `root` is not this checkout (the tests' trees); a module patchkit cannot hash here is named and skipped. When patchkit
 * cannot answer this throws with its error: a failed read is never a report on whatever object an older build left in out/cache/dko.
 */
function storedObjects(root, mods) {
  if (realPath(root) !== realPath(repo)) return null;
  // only the content modules: a core object is a file of the module (fetch-objects takes it from the store by the one key rule)
  const dirs = mods.filter((m) => classify(root, m) !== 'core').map((m) => rel(root, m.dir));
  if (!dirs.length) return {};
  const done = spawnSync(join(repo, 'dist/patchkit/patchkit'), ['--root', repo, 'build', '--paths', ...dirs], {
    cwd: repo,
    encoding: 'utf8',
    maxBuffer: 1 << 28,
  });
  if (done.error) throw new Error(`layercheck: patchkit build --paths could not run: ${done.error.message}`);
  if (done.status !== 0) {
    const lines = (done.stderr || done.stdout || '').trim().split('\n');
    throw new Error(`layercheck: patchkit build --paths failed: ${lines[0] || `exit status ${done.status}`}`);
  }
  const data = JSON.parse(done.stdout);
  // a module whose hash cannot be computed here (no toolchain: the test job of CI) is named, never read from another cache entry
  const unknown = Object.entries(data)
    .filter(([, files]) => files === null)
    .map(([key]) => key);
  if (unknown.length)
    console.error(
      `layercheck: the objects of ${unknown.join(', ')} are not checked: the hash of their sources cannot be computed here (is the toolchain installed?)`,
    );
  return Object.fromEntries(Object.entries(data).map(([key, files]) => [realPath(join(root, key)), files ?? {}]));
}

/**
 * Where the built object `relPath` of the module is: in the module for `core/*`. For a content module it is the cache entry of this
 * tree's sources from `stored` (undefined when not built for them), or, without `stored`, `out/cache/dko/<id>/<path>`.
 */
function objectPath(root, m, relPath, stored) {
  if (classify(root, m) === 'core') return join(m.dir, relPath);
  if (stored !== null) return stored[realPath(m.dir)]?.[relPath]; // an entry of other sources (another worktree shares out/) is never read
  return join(root, 'out/cache/dko', m.id, relPath);
}

const isObject = (v) => v !== null && typeof v === 'object' && !Array.isArray(v);

/** Objects of content modules and fixtures are build output (the cache); only `core/*` objects are committed. */
export function checkCommittedObjects(root, mods) {
  const out = [];
  for (const m of mods) {
    if (classify(root, m) === 'core') continue;
    for (const f of filesUnder(m.dir).filter((p) => p.endsWith('.dko.json'))) {
      out.push(
        violation(
          `${rel(root, f)}:1`,
          'objects',
          `${m.id} is a content module and has an object file in its tree`,
          'delete it; `patchkit build` and `patchkit pack` keep the objects in out/cache/dko',
        ),
      );
    }
  }
  return out;
}

export function checkObjects(root, mods) {
  const out = [];
  const [imports, sdkExterns, served] = sdkSymbols(root);
  const serviceAbi = join(root, 'runtime/core/abi/src/core_imports.rs');
  const serviceImports = new Set(
    existsSync(serviceAbi) ? [...readFileSync(serviceAbi, 'utf8').matchAll(/^\s*fn (\w+)\(/gm)].map((m) => m[1]) : [],
  );
  // the core tables a service module may call (sdk/decl/services.toml `[[core_table]]`), which core_imports.rs does not list
  const declared = join(root, 'sdk/decl/services.toml');
  const coreTables = existsSync(declared)
    ? [...readFileSync(declared, 'utf8').matchAll(/^\[\[core_table\]\]\nname = "(\w+)"/gm)].map((m) => m[1])
    : [];
  const stored = storedObjects(root, mods);
  for (const m of mods) {
    const kind = classify(root, m);
    const isApp = kind === 'core' && m.mod.role === 'app';
    if ((kind === 'core' && !isApp) || FIRMWARE_PATCH_MODULES.has(m.id)) continue;
    const mrel = rel(root, m.dir);
    const explicitImports = new Set(
      (m.manifest.service_import ?? [])
        .flatMap((binding) => binding.names ?? [])
        .filter((name) => !serviceImports.has(name) && !name.startsWith('dkc_') && !name.startsWith('dk_service_')),
    );
    if (m.mod.role === 'service') for (const n of [...serviceImports, ...coreTables]) explicitImports.add(n);
    for (const obj of m.manifest.object ?? []) {
      for (const [sym, anchor] of Object.entries(obj.externs ?? {})) {
        out.push(
          violation(
            `${mrel}/module.toml:${lineOf(m.text, sym)}`,
            'objects',
            `${m.id} maps its symbol ${sym} to the firmware anchor ${anchor}`,
            'call an SDK import or an adapter export; anchors are resolved only by adapters',
          ),
        );
      }
      const path = objectPath(root, m, obj.path ?? '', stored);
      if (!path) continue; // not built for these sources: nothing to read
      let data;
      try {
        data = JSON.parse(readFileSync(path, 'utf8'));
      } catch (e) {
        // a content module's object is built only for some sources; a core app's object is a file fetch-objects put in the module
        if (classify(root, m) !== 'core') continue;
        throw new Error(`layercheck: the object of ${m.id} cannot be read (${path}): ${e.message}`, { cause: e });
      }
      for (const s of isObject(data) ? (data.symbols ?? []) : []) {
        const name = s.name;
        if (s.section !== undefined && s.section !== null) {
          const excepted = DUPLICATE_EXCEPTIONS.some(
            (e) => e.module === m.id && (e.symbols.includes('*') || e.symbols.includes(name)),
          );
          if (kind !== 'core' && served.has(name) && !excepted)
            out.push(
              violation(
                `${relOrAbs(root, path)}:1`,
                'objects',
                `the object of ${m.id} defines ${name}, which the system package serves as an import`,
                'delete the copy and call the import; a generic function lives once, in the system package',
              ),
            );
          continue;
        }
        const ok =
          imports.has(name) ||
          explicitImports.has(name) ||
          sdkExterns.has(name) ||
          ['dkrt_', 'dk_ui_', 'dk_app_', 'dkm_'].some((p) => name.startsWith(p));
        if (ANCHOR.test(name) || !ok) {
          out.push(
            violation(
              `${relOrAbs(root, path)}:1`,
              'objects',
              `the object of ${m.id} needs the symbol ${name}, which is neither a declared import nor a permitted adapter export`,
              'use the SDK, a [[service_import]] declaration or an adapter export; a firmware anchor belongs to an adapter',
            ),
          );
        }
      }
    }
  }
  return out;
}
