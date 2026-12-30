// Import loops between the top-level modules of a service crate, and the two baselines of the standard service (docs/design/service-standard.md section 5).
//
// An import loop: top-level modules of `services/NAME/src` that reach each other through `crate::X` or `super::X` paths, so that no one of them can be read, tested or moved
// without the others. A module is "looped" when it is in a cycle of that graph (a strongly connected set of two or more modules). Tests (`tests.rs`, `tests/`) are left out.
// The count of looped modules of each service is in config/service-loops-baseline.json (`{ "NAME": { "looped": n, "of": m } }`) and only goes down: a higher count
// is a violation, and so is a lower one that the baseline does not say yet (lower the baseline in the same change).
// The layout and pools baselines (tools/lint/service-layout-baseline.json and service-pools-baseline.json, read by `patchkit service-check`) only shrink: an entry that
// the merge-base does not have is a violation.
import { existsSync, readFileSync, readdirSync, statSync } from 'node:fs';
import { basename, dirname, join, resolve } from 'node:path';
import { growth } from '../../lint/ratchet.mjs';
import { violation } from './violation.mjs';

const LOOPS = 'config/service-loops-baseline.json';
const LAYOUT = ['tools/lint/service-layout-baseline.json', 'tools/lint/service-pools-baseline.json'];

/** The top-level modules of a crate's `src`: `a.rs` and `a/` are `a`. */
const topLevel = (src, excluded) => {
  const names = new Set();
  for (const n of readdirSync(src)) {
    if (n === 'lib.rs' || excluded.has(join(src, n))) continue;
    if (n.endsWith('.rs')) names.add(n.slice(0, -3));
    else if (statSync(join(src, n)).isDirectory()) names.add(n);
  }
  return [...names].toSorted();
};

/** `rsFiles` of one module's folder: its files with how deep their module is, without the tests and what `excluded` holds (`#[cfg(test)] mod x;` and what it loads). */
const rsFiles = (dir, excluded, depth = 0) => {
  const out = [];
  for (const n of readdirSync(dir).toSorted()) {
    const p = join(dir, n);
    if (excluded.has(p)) continue;
    if (statSync(p).isDirectory()) {
      if (n !== 'tests') out.push(...rsFiles(p, excluded, depth + 1));
    } else if (n.endsWith('.rs') && n !== 'tests.rs') out.push({ path: p, depth: n === 'mod.rs' ? depth - 1 : depth });
  }
  return out;
};

/**
 * The text of a Rust file without comments (line, and block with nesting), with every string literal (plain, byte, raw with any number of `#`) and char literal (`'"'`, `'\''`)
 * taken out: a string becomes `"N"`, N its number in `strings`, because the `path` of a `#[path = ".."]` attribute is read from it. A lifetime (`'a`) is not a char literal.
 */
export const scan = (text) => {
  const strings = [];
  const isIdent = (c) => c !== undefined && /[A-Za-z0-9_]/.test(c);
  const n = text.length;
  let out = '';
  let i = 0;
  const put = (body) => {
    strings.push(body);
    out += `"${strings.length - 1}"`;
  };
  while (i < n) {
    const c = text[i];
    const d = text[i + 1];
    if (c === '/' && d === '/') {
      while (i < n && text[i] !== '\n') i++;
      out += ' ';
    } else if (c === '/' && d === '*') {
      let nest = 1;
      i += 2;
      while (i < n && nest) {
        if (text[i] === '/' && text[i + 1] === '*') {
          nest++;
          i += 2;
        } else if (text[i] === '*' && text[i + 1] === '/') {
          nest--;
          i += 2;
        } else {
          i++;
        }
      }
      out += ' ';
    } else if (
      (c === 'r' || (c === 'b' && d === 'r')) &&
      !isIdent(text[i - 1]) &&
      /^#*"/.test(text.slice(i + (c === 'b' ? 2 : 1), i + (c === 'b' ? 2 : 1) + 300))
    ) {
      let j = i + (c === 'b' ? 2 : 1);
      let hashes = 0;
      while (text[j] === '#') {
        hashes++;
        j++;
      }
      const close = `"${'#'.repeat(hashes)}`;
      const end = text.indexOf(close, j + 1);
      put(text.slice(j + 1, end < 0 ? n : end));
      i = end < 0 ? n : end + close.length;
    } else if (c === '"') {
      let j = i + 1;
      while (j < n && text[j] !== '"') j += text[j] === '\\' ? 2 : 1;
      put(text.slice(i + 1, j));
      i = j + 1;
    } else if (c === "'" && d === '\\') {
      let j = i + 3; // the escaped character may itself be a quote
      while (j < n && text[j] !== "'") j++;
      out += ' ';
      i = j + 1;
    } else if (c === "'" && d !== undefined && text[i + 1 + (text.codePointAt(i + 1) > 0xffff ? 2 : 1)] === "'") {
      out += ' ';
      i += (text.codePointAt(i + 1) > 0xffff ? 2 : 1) + 2;
    } else {
      out += c;
      i++;
    }
  }
  return { code: out, strings };
};

const CFG_TEST = /\bcfg\s*\(\s*(?:all\s*\(\s*)?test\s*[,)]/;
const ATTRS = String.raw`((?:#\s*\[[^\]]*\]\s*)*)`;

/** The `mod name;` declarations of a scanned file: `{ name, test, path, at }`, `path` the string of a `#[path = ".."]` attribute (or undefined), `at` the index. */
const declarations = ({ code, strings }) =>
  [...code.matchAll(new RegExp(`${ATTRS}(?:pub(?:\\s*\\([^)]*\\))?\\s+)?\\bmod\\s+(\\w+)\\s*;`, 'g'))].map((m) => {
    const path = /\bpath\s*=\s*"(\d+)"/.exec(m[1]);
    return { name: m[2], test: CFG_TEST.test(m[1]), path: path ? strings[Number(path[1])] : undefined, at: m.index };
  });

/** The directory a module's child files are in: the file's own folder for `lib.rs`, `main.rs`, `mod.rs` and a file loaded by `#[path]`, else the folder named after the file. */
const childDir = (file, viaPath) => {
  const base = basename(file);
  return viaPath || ['lib.rs', 'main.rs', 'mod.rs'].includes(base)
    ? dirname(file)
    : join(dirname(file), base.slice(0, -3));
};

/** Where a declaration's file is: the `#[path]` (relative to the folder of the declaring file), else `name.rs` or `name/mod.rs` in the child folder. */
const declaredFile = (file, decl, viaPath = false) => {
  if (decl.path !== undefined) return resolve(dirname(file), decl.path);
  const dir = childDir(file, viaPath);
  return existsSync(join(dir, `${decl.name}.rs`)) ? join(dir, `${decl.name}.rs`) : join(dir, decl.name, 'mod.rs');
};

/** Every file and folder of the crate that a `#[cfg(test)] mod x;` loads (the file, and the folder of its children): tests are left out wherever they are. */
const testPaths = (src) => {
  const out = new Set();
  const walk = (dir) => {
    for (const n of readdirSync(dir)) {
      const p = join(dir, n);
      if (statSync(p).isDirectory()) walk(p);
      else if (n.endsWith('.rs')) {
        for (const d of declarations(scan(readFileSync(p, 'utf8'))).filter((x) => x.test)) {
          const file = declaredFile(p, d);
          out.add(file);
          if (d.path === undefined) {
            out.add(join(childDir(p), d.name));
            if (basename(file) === 'mod.rs') out.add(dirname(file));
          }
        }
      }
    }
  };
  walk(src);
  return out;
};

/** For every character, how many inline `mod x { .. }` blocks enclose it (a `super::` inside one names the file's module). */
const inlineDepths = (text) => {
  const depths = new Int32Array(text.length);
  const stack = [];
  let mods = 0;
  for (let i = 0; i < text.length; i++) {
    if (text[i] === '{') {
      const isMod = /\bmod\s+\w+\s*$/.test(text.slice(Math.max(0, i - 80), i));
      stack.push(isMod);
      if (isMod) mods++;
    } else if (text[i] === '}' && stack.length) {
      if (stack.pop()) mods--;
    }
    depths[i] = mods;
  }
  return depths;
};

/** The text without the bodies of `#[cfg(test)] mod x { .. }` (tests are left out, and their `super::` is the file's own module). */
const withoutTestModules = (text) => {
  const re = new RegExp(`${ATTRS}(?:pub(?:\\s*\\([^)]*\\))?\\s+)?\\bmod\\s+\\w+\\s*\\{`, 'g');
  let out = text;
  for (;;) {
    let found;
    for (const m of out.matchAll(re)) {
      if (CFG_TEST.test(m[1])) {
        found = m;
        break;
      }
    }
    if (!found) return out;
    let depth = 1;
    let i = found.index + found[0].length;
    while (i < out.length && depth) {
      if (out[i] === '{') depth++;
      else if (out[i] === '}') depth--;
      i++;
    }
    out = out.slice(0, found.index) + out.slice(i);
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

/** The top-level module a path of a file at `depth` reaches (`depth` is how many modules deep the file's module is below the crate root, less one), or undefined. */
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

/** The modules a file's text names, with the files its `#[path]` declarations load (`more`, one module deeper). */
const read = (path, depth) => {
  const scanned = scan(readFileSync(path, 'utf8'));
  const text0 = withoutTestModules(scanned.code);
  const inline = inlineDepths(text0);
  const names = [];
  // `super::` inside an inline `mod x { }` names the file's module, one level more for each
  const text = text0.replace(/\buse\s+([^;]*);/g, (m, tree, at) => {
    for (const segs of usePaths(tree)) names.push(reached(segs, depth + inline[at]));
    return ' '.repeat(m.length);
  });
  // a path with no `use`: `crate::a::f()`, `<crate::a::T>::f`, `x as super::a::T`, with spaces or a line break around `::`
  for (const m of text.matchAll(/\b(crate\s*::|(?:super\s*::\s*)+)\s*(\w+)/g)) {
    const lead = m[1].replace(/\s+/g, '').split('::').filter(Boolean);
    names.push(reached([...lead, m[2]], depth + inline[m.index]));
  }
  const loaded = declarations({ code: text0, strings: scanned.strings })
    .filter((d) => !d.test && d.path !== undefined)
    .map((d) => ({ path: declaredFile(path, d), depth: depth + inline[d.at] + 1, viaPath: true }));
  return { names, loaded };
};

/**
 * The edges between top-level modules: module -> the modules its files name by `crate::X` or `super::X` paths, in `use` trees of any shape and in inline paths.
 * Read: a `mod.rs` as its module, a `super::` inside an inline `mod { }`, a file loaded by `#[path = ".."]` (as a child of the module that declares it, and as the module
 * itself when `lib.rs` declares it), and no test: `tests.rs`, a `tests/` folder, an inline `#[cfg(test)] mod`, and the file a `#[cfg(test)] mod x;` loads.
 * Not read: a path a `macro_rules!` builds from its arguments (a `$crate::` written out in a macro body is read like `crate::`).
 */
export const edges = (src) => {
  const excluded = testPaths(src);
  const rootFile = join(src, 'lib.rs');
  const rootPaths = existsSync(rootFile)
    ? declarations(scan(readFileSync(rootFile, 'utf8'))).filter((d) => !d.test && d.path !== undefined)
    : [];
  const mods = new Set(topLevel(src, excluded));
  const loadedAtRoot = new Map(rootPaths.map((d) => [d.name, declaredFile(rootFile, d, true)]));
  // a module `lib.rs` loads by `#[path]` is the one of that name, not the one the file is called
  for (const [name, file] of loadedAtRoot) {
    const stem = basename(file, '.rs');
    if (stem !== name && dirname(file) === src) mods.delete(stem);
    mods.add(name);
  }
  const graph = new Map([...mods].map((m) => [m, new Set()]));
  for (const m of mods) {
    const files = [];
    if (loadedAtRoot.has(m)) {
      files.push({ path: loadedAtRoot.get(m), depth: 0, viaPath: true });
    } else {
      const file = join(src, `${m}.rs`);
      if (existsSync(file)) files.push({ path: file, depth: 0 });
      const dir = join(src, m);
      if (existsSync(dir) && statSync(dir).isDirectory()) files.push(...rsFiles(dir, excluded, 1));
    }
    const seen = new Set(files.map((f) => f.path));
    for (let i = 0; i < files.length; i++) {
      const { path, depth } = files[i];
      if (!existsSync(path)) continue;
      const { names, loaded } = read(path, depth);
      for (const f of loaded) {
        if (!seen.has(f.path) && !excluded.has(f.path)) {
          seen.add(f.path);
          files.push(f);
        }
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
  return LAYOUT.flatMap((file) => grownEntries(root, file));
}

const grownEntries = (root, file) => {
  if (!existsSync(join(root, file))) return [];
  const pick = (data) => Object.entries(data).flatMap(([name, ids]) => ids.map((id) => `${name}: ${id}`));
  let grown;
  try {
    grown = growth(root, file, pick);
  } catch {
    return []; // no merge-base to compare with (a shallow clone)
  }
  return grown.map((x) =>
    violation(
      file,
      'service-layout-baseline',
      `the baseline lists \`${x}\`, which the merge-base does not`,
      'fix what the service lacks; the list only shrinks',
    ),
  );
};
