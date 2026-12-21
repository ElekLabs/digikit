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
      if (n !== 'tests') out.push(...rsFiles(p, depth + 1));
    } else if (n.endsWith('.rs') && n !== 'tests.rs') out.push({ path: p, depth: n === 'mod.rs' ? depth - 1 : depth });
  }
  return out;
};

/** The text without comments (line and block) and without string literals. */
const code = (text) =>
  text
    .replace(/\/\*[\s\S]*?\*\//g, ' ')
    .replace(/\/\/[^\n]*/g, ' ')
    .replace(/"(?:\\.|[^"\\])*"/g, '""');

/** The text without the bodies of `#[cfg(test)] mod x { .. }` (tests are left out, and their `super::` is the file's own module). */
const withoutTestModules = (text) => {
  let out = text;
  for (;;) {
    const m = /#\[cfg\(test\)\]\s*(?:pub\s+)?mod\s+\w+\s*\{/.exec(out);
    if (!m) return out;
    let depth = 1;
    let i = m.index + m[0].length;
    while (i < out.length && depth) {
      if (out[i] === '{') depth++;
      else if (out[i] === '}') depth--;
      i++;
    }
    out = out.slice(0, m.index) + out.slice(i);
  }
};

/** The paths a `use` tree names, each as a list of segments with renames dropped: `a::{b, c::{d, self}}` gives `a::b`, `a::c::d`, `a::c`. */
export const usePaths = (tree) => {
  const tokens = tree.match(/[A-Za-z_][A-Za-z0-9_]*|::|[{},*]/g) ?? [];
  let i = 0;
  const parse = (prefix) => {
    const out = [];
    const seg = [...prefix];
    while (i < tokens.length) {
      const t = tokens[i];
      if (t === '::') {
        i++;
      } else if (t === '{') {
        i++;
        for (;;) {
          out.push(...parse(seg));
          if (tokens[i] === ',') {
            i++;
            continue;
          }
          break;
        }
        if (tokens[i] === '}') i++;
        return out;
      } else if (t === ',' || t === '}') {
        break;
      } else if (t === '*') {
        i++;
      } else if (t === 'as') {
        i += 2; // the new name is not a path
      } else {
        seg.push(t);
        i++;
      }
    }
    if (seg.length > prefix.length || prefix.length) out.push(seg);
    return out;
  };
  return parse([]);
};

/** The top-level module a path of a file at `depth` reaches (`depth` is how many modules deep the file's module is below the crate root), or undefined. */
const reached = (segs, depth) => {
  let up = 0;
  let k = 0;
  if (segs[0] === 'crate') {
    k = 1;
  } else {
    while (segs[k] === 'super') {
      up++;
      k++;
    }
    if (up !== depth + 1) return undefined; // `self::` and a shorter `super::` stay inside the module
  }
  return segs[k];
};

/** The edges between top-level modules: module -> the modules its files name by `crate::X` or `super::X` paths, in `use` trees of any shape and in inline paths. */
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
      let text = withoutTestModules(code(readFileSync(path, 'utf8')));
      const names = [];
      text = text.replace(/\buse\s+([^;]*);/g, (_, tree) => {
        for (const segs of usePaths(tree)) names.push(reached(segs, depth));
        return ' ';
      });
      for (const [, lead, name] of text.matchAll(/\b(crate|(?:super::)+)(?:::)?(\w+)/g)) {
        names.push(reached(lead === 'crate' ? ['crate', name] : [...lead.split('::').filter(Boolean), name], depth));
      }
      for (const name of names) if (name && mods.has(name) && name !== m) graph.get(m).add(name);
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
