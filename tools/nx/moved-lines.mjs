#!/usr/bin/env node
// The moved-lines check (AGENTS.md, docs/TESTING.md "Moved lines"): removed lines against added lines as multisets across all files,
// so code that moved lands as a match wherever it went. What is left is what a reviewer must read.
import { execFileSync } from 'node:child_process';
import { pathToFileURL } from 'node:url';

const USAGE = `usage: node tools/nx/moved-lines.mjs [--strict] [BASE] [HEAD]
  BASE defaults to origin/main, HEAD to HEAD; the diff is BASE...HEAD (from their merge-base).
  Lines are trimmed and blank lines dropped; removed lines match added lines as multisets across files.
  Reports counts, then new (added, unmatched) and gone (removed, unmatched) lines per file with line numbers.
  Noise, listed apart and not counted as new or gone: use/import/mod/export-from lines ("imports") and
  visibility-only changes ("visibility", e.g. fn -> pub(crate) fn).
  Exit 0 for a report; --strict exits 1 when any line is new or gone. An unknown flag exits 2.`;

const IMPORT =
  /^(?:pub(?:\([^)]*\))?\s+)?(?:use|mod)\s|^import[\s{*'"]|^export\s[^=]*\sfrom\s|^#\[cfg\([^)]*\)\]\s*(?:pub(?:\([^)]*\))?\s+)?mod\s/;
const VIS = /^(?:pub(?:\([^)]*\))?|export)\s+/;

const norm = (s) => s.trim();

// Parse `git diff -U0` text into [{ file, line, text }] for removed and added lines (line = number in the old or new file).
export function parseDiff(text) {
  const removed = [];
  const added = [];
  let oldFile = null;
  let newFile = null;
  let o = 0;
  let n = 0;
  let inHunk = false;
  for (const raw of text.split('\n')) {
    if (raw.startsWith('diff --git ')) {
      inHunk = false;
      oldFile = newFile = null;
    } else if (!inHunk && raw.startsWith('--- ')) {
      oldFile = raw.slice(4).replace(/^a\//, '');
    } else if (!inHunk && raw.startsWith('+++ ')) {
      newFile = raw.slice(4).replace(/^b\//, '');
    } else if (raw.startsWith('@@')) {
      const m = /^@@ -(\d+)(?:,\d+)? \+(\d+)/.exec(raw);
      if (!m) continue;
      o = Number(m[1]);
      n = Number(m[2]);
      inHunk = true;
    } else if (inHunk && raw.startsWith('-')) {
      removed.push({ file: oldFile === '/dev/null' ? newFile : oldFile, line: o++, text: raw.slice(1) });
    } else if (inHunk && raw.startsWith('+')) {
      added.push({ file: newFile === '/dev/null' ? oldFile : newFile, line: n++, text: raw.slice(1) });
    }
  }
  return { removed, added };
}

// Match removed against added. Returns counts and the entry lists.
export function analyze({ removed, added }) {
  const keep = (list) => list.map((e) => ({ ...e, key: norm(e.text) })).filter((e) => e.key !== '');
  const rem = keep(removed);
  const add = keep(added);
  const imports = { removed: [], added: [] };
  const sides = [rem, add].map((list, i) =>
    list.filter((e) => {
      if (!IMPORT.test(e.key)) return true;
      imports[i ? 'added' : 'removed'].push(e);
      return false;
    }),
  );
  let [r, a] = sides;
  const pool = (list, keyOf) => {
    const m = new Map();
    for (const e of list) {
      const k = keyOf(e);
      if (!m.has(k)) m.set(k, []);
      m.get(k).push(e);
    }
    return m;
  };
  const consume = (adds, removedPool, keyOf, onMatch) =>
    adds.filter((e) => {
      const hit = removedPool.get(keyOf(e));
      if (!hit || hit.length === 0) return true;
      const gone = hit.pop();
      gone.used = true;
      onMatch(e);
      return false;
    });
  const moved = [];
  a = consume(
    a,
    pool(r, (e) => e.key),
    (e) => e.key,
    (e) => moved.push(e),
  );
  r = r.filter((e) => !e.used);
  const stripped = (e) => e.key.replace(VIS, '');
  const visibility = [];
  a = consume(a, pool(r, stripped), stripped, (e) => visibility.push(e));
  r = r.filter((e) => !e.used);
  return {
    counts: {
      removed: rem.length,
      added: add.length,
      moved: moved.length,
      visibility: visibility.length,
      imports: imports.removed.length + imports.added.length,
      new: a.length,
      gone: r.length,
    },
    moved,
    visibility,
    imports,
    new: a,
    gone: r,
  };
}

const group = (entries) => {
  const byFile = new Map();
  for (const e of entries) {
    if (!byFile.has(e.file)) byFile.set(e.file, []);
    byFile.get(e.file).push(e);
  }
  return [...byFile].toSorted(([x], [y]) => (x < y ? -1 : 1));
};

const section = (title, entries) => {
  if (entries.length === 0) return [];
  const out = [`${title} (${entries.length})`];
  for (const [file, list] of group(entries)) {
    out.push(`  ${file}`);
    for (const e of list.toSorted((x, y) => x.line - y.line)) out.push(`    ${e.line}: ${e.key}`);
  }
  return out;
};

export function format(res) {
  const c = res.counts;
  return [
    `removed ${c.removed}, added ${c.added}, matched as moved ${c.moved}`,
    `noise: ${c.imports} import/use/mod lines, ${c.visibility} visibility-only`,
    `new ${c.new}, gone ${c.gone}`,
    ...section('new', res.new),
    ...section('gone', res.gone),
    ...section('visibility', res.visibility),
    ...section('imports (removed)', res.imports.removed),
    ...section('imports (added)', res.imports.added),
  ].join('\n');
}

export function main(argv, git = (args) => execFileSync('git', args, { encoding: 'utf8', maxBuffer: 1 << 30 })) {
  const pos = [];
  let strict = false;
  for (const a of argv) {
    if (a === '--help' || a === '-h') return { out: USAGE, code: 0 };
    if (a === '--strict') strict = true;
    else if (a.startsWith('-')) return { out: `unknown flag ${a}\n${USAGE}`, code: 2 };
    else pos.push(a);
  }
  const [base = 'origin/main', head = 'HEAD'] = pos;
  const diff = git(['diff', '-U0', '--no-color', '--no-ext-diff', '--no-renames', `${base}...${head}`]);
  const res = analyze(parseDiff(diff));
  return { out: format(res), code: strict && (res.counts.new > 0 || res.counts.gone > 0) ? 1 : 0 };
}

if (import.meta.url === pathToFileURL(process.argv[1] ?? '').href) {
  const { out, code } = main(process.argv.slice(2));
  (code === 2 ? process.stderr : process.stdout).write(`${out}\n`);
  process.exitCode = code;
}
