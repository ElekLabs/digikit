// Import loops between the top-level modules of a service crate, and the two baselines of the standard service (docs/design/service-standard.md section 5).
//
// An import loop: top-level modules of `services/NAME/src` that reach each other through `crate::X` or `super::X` paths, so that no one of them can be read, tested or moved
// without the others. A module is "looped" when it is in a cycle of that graph (a strongly connected set of two or more modules). Tests (`tests.rs`, `tests/`) are left out.
// The count of looped modules of each service is in config/service-loops-baseline.json (`{ "NAME": { "looped": n, "of": m } }`) and only goes down: a higher count
// is a violation, and so is a lower one that the baseline does not say yet (lower the baseline in the same change).
// The layout baseline (tools/lint/service-layout-baseline.json, read by `patchkit service-check`) only shrinks: an entry that the merge-base does not have is a violation.
import { existsSync, readFileSync, readdirSync, statSync } from 'node:fs';
import { join } from 'node:path';
import { growth } from '../../lint/ratchet.mjs';
import { violation } from './violation.mjs';

const LOOPS = 'config/service-loops-baseline.json';
const LAYOUT = 'tools/lint/service-layout-baseline.json';

/** The top-level modules of a crate's `src`: `a.rs` and `a/` are `a`. */
const topLevel = (src) => {
  const names = new Set();
  for (const n of readdirSync(src)) {
    if (n === 'lib.rs') continue;
    if (n.endsWith('.rs')) names.add(n.slice(0, -3));
    else if (statSync(join(src, n)).isDirectory()) names.add(n);
  }
  return [...names].toSorted();
};

const rsFiles = (dir, depth = 0) => {
  const out = [];
  for (const n of readdirSync(dir).toSorted()) {
    const p = join(dir, n);
    if (statSync(p).isDirectory()) {
      if (n !== 'tests') out.push(...rsFiles(p, depth + 1).map((f) => ({ ...f, depth: f.depth })));
    } else if (n.endsWith('.rs') && n !== 'tests.rs') out.push({ path: p, depth });
  }
  return out;
};

/** The edges between top-level modules: module -> the modules its files name by `crate::X`, `super::X` (from a file of the module's own folder level) or `super::super::X`. */
export const edges = (src) => {
  const mods = new Set(topLevel(src));
  const graph = new Map([...mods].map((m) => [m, new Set()]));
  for (const m of mods) {
    const file = join(src, `${m}.rs`);
    const files = [];
    if (existsSync(file)) files.push({ path: file, depth: 0 });
    const dir = join(src, m);
    if (existsSync(dir) && statSync(dir).isDirectory()) files.push(...rsFiles(dir, 1));
    for (const { path, depth } of files) {
      const text = readFileSync(path, 'utf8')
        .split('\n')
        .filter((l) => !l.trimStart().startsWith('//'))
        .join('\n');
      // `super::` leaves the module only from its top-level file (depth 0); one more `super::` from a file one folder down
      const paths = [...text.matchAll(/\b(crate|(?:super::)+)(?:::)?(\w+)/g)];
      for (const [, lead, name] of paths) {
        const ups = lead === 'crate' ? 0 : lead.split('super').length - 1;
        const reaches = lead === 'crate' || ups === depth + 1 || (depth === 0 && ups === 1);
        if (reaches && mods.has(name) && name !== m) graph.get(m).add(name);
      }
    }
  }
  return graph;
};

/** The modules that are in a cycle (a strongly connected set of at least two). */
export const looped = (graph) => {
  const reach = (from) => {
    const seen = new Set();
    const stack = [...graph.get(from)];
    while (stack.length) {
      const n = stack.pop();
      if (seen.has(n)) continue;
      seen.add(n);
      stack.push(...(graph.get(n) ?? []));
    }
    return seen;
  };
  return [...graph.keys()].filter((m) => reach(m).has(m));
};

/** `{ NAME: { looped, of } }` for the service crates under `services/`. */
export const counts = (root) => {
  const out = {};
  const dir = join(root, 'services');
  if (!existsSync(dir)) return out;
  for (const name of readdirSync(dir).toSorted()) {
    const src = join(dir, name, 'src');
    if (!existsSync(src) || !statSync(src).isDirectory()) continue;
    const graph = edges(src);
    out[name] = { looped: looped(graph).length, of: graph.size };
  }
  return out;
};

export function checkServiceLoops(root) {
  const out = [];
  const baseline = existsSync(join(root, LOOPS)) ? JSON.parse(readFileSync(join(root, LOOPS), 'utf8')) : {};
  for (const [name, { looped: n, of }] of Object.entries(counts(root))) {
    const was = baseline[name]?.looped ?? 0;
    if (n === was) continue;
    out.push(
      violation(
        `services/${name}/src`,
        'service-loops',
        n > was
          ? `${n} of ${of} top-level modules import each other in a loop, the baseline allows ${was}`
          : `${n} of ${of} top-level modules import each other in a loop, the baseline still says ${was}`,
        n > was
          ? 'let the module that is lower in the service not name the one above it (pass what it needs in)'
          : `lower the entry of ${name} in ${LOOPS} to ${n}`,
      ),
    );
  }
  return out;
}

export function checkServiceLayoutBaseline(root) {
  if (!existsSync(join(root, LAYOUT))) return [];
  const pick = (data) => Object.entries(data).flatMap(([name, ids]) => ids.map((id) => `${name}: ${id}`));
  let grown;
  try {
    grown = growth(root, LAYOUT, pick);
  } catch {
    return []; // no merge-base to compare with (a shallow clone)
  }
  return grown.map((x) =>
    violation(
      LAYOUT,
      'service-layout-baseline',
      `the baseline lists \`${x}\`, which the merge-base does not`,
      'fix what the service lacks; the list only shrinks',
    ),
  );
}
