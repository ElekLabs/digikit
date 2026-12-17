// Who uses which fact of a device file (`devices/<stem>.toml`), for the selection of an edit of it. Most tables are read by many things (the
// emulator profile, patchkit, the workbench), so an edit of them selects every device run of the device (device-owners.mjs rule 1). The `[ui]` tables
// are read only by the device-file helpers of test-support (through the parsed file's `.ui`: no Rust, Python or app code reads `ui`), and a
// device test sees a fact only by using it:
//   - `[ui.views].<name>` (and `[ui.machine_list]`, which is the view `machine_list`): the tests whose import closure names the view, in a
//     `{ view: '<name>' }` wait or a `viewClassOf(device, '<name>')` call;
//   - any other `[ui]` fact (the stack offsets, `current_slot_byte`, `[ui.machine_list]`, `[ui.sound_menu]`, `[ui.boot_window]`): the tests whose closure
//     uses an export of the helper file that reads it (a file named after the table, else one that names the key);
//   - anything that cannot be told (another table, a patch set edit, a fact no helper reads, a parse error, a new file): wide.
// Pure over texts; the callers (gate-context.mjs for the facts, test-subset.mjs for the closures) do the I/O.
import { globSync, readFileSync } from 'node:fs';
import { join } from 'node:path';
import { canonical } from './port-entries.mjs';
import { changedTables, tablesOf } from './device-tables.mjs';

/** The folder of the helpers that read the parsed device file's `.ui`. */
export const READER_DIR = 'packages/test-support/src';

/** `{ path: text }` of the non-test files of READER_DIR that read `file.ui` (the parsed device file's property), repository-relative. */
export const readerSources = (workspaceRoot) =>
  Object.fromEntries(
    globSync(`${READER_DIR}/**/*.ts`, { cwd: workspaceRoot })
      .filter((f) => !f.endsWith('.test.ts'))
      .map((f) => [f, readFileSync(join(workspaceRoot, f), 'utf8')])
      .filter(([, text]) => /\bfile\??\.ui\b/.test(text))
      .toSorted(([a], [b]) => a.localeCompare(b)),
  );

const isTable = (v) => v !== null && typeof v === 'object' && !Array.isArray(v);

/**
 * What an edit changes in `[ui]`: `{ views: [names], scalars: [keys of [ui]], subtables: [tables below [ui] other than views] }`; `[ui.machine_list]`
 * counts as the view `machine_list` too. Undefined when the edit touches anything outside `[ui]`, changes nothing, or cannot be read.
 */
export const changedUiFacts = (base, head) => {
  const tables = changedTables(base, head);
  if (!tables?.length || !tables.every((t) => t === 'ui' || t.startsWith('ui.'))) return undefined;
  const uiOf = (file) => {
    const { ui } = tablesOf(file);
    return isTable(ui) ? ui : {};
  };
  const a = uiOf(base);
  const b = uiOf(head);
  const views = new Set();
  const scalars = [];
  const subtables = [];
  for (const key of new Set([...Object.keys(a), ...Object.keys(b)])) {
    if (canonical(a[key]) === canonical(b[key])) continue;
    if (key === 'views') {
      const was = isTable(a.views) ? a.views : {};
      const is = isTable(b.views) ? b.views : {};
      for (const name of new Set([...Object.keys(was), ...Object.keys(is)]))
        if (canonical(was[name]) !== canonical(is[name])) views.add(name);
    } else if (isTable(a[key]) || isTable(b[key])) {
      subtables.push(key);
      if (key === 'machine_list') views.add('machine_list');
    } else scalars.push(key);
  }
  return { views: [...views].toSorted(), scalars: scalars.toSorted(), subtables: subtables.toSorted() };
};

const exportsOf = (text) =>
  [...text.matchAll(/^export\s+(?:async\s+)?(?:function|const|class)\s+(\w+)/gm)].map((m) => m[1]);

/**
 * The helper files that read the facts other than the view names, with their exports: `[{ file, names }]`; undefined when a fact has no helper.
 * A subtable `a_b` is read by the file `a-b.ts` when there is one, else by the files that name it (`.a_b` or `'a_b'`); a key of `[ui]` by the files that name it.
 */
export const accessorsOf = (facts, sources) => {
  const files = new Set();
  const found = (hit) => {
    hit.forEach((f) => files.add(f));
    return hit.length > 0;
  };
  const paths = Object.keys(sources);
  for (const key of facts.scalars)
    if (!found(paths.filter((p) => new RegExp(`['"]${key}['"]`).test(sources[p])))) return undefined;
  for (const table of facts.subtables) {
    const named = paths.filter((p) => p.endsWith(`/${table.replaceAll('_', '-')}.ts`));
    const hit = named.length
      ? named
      : paths.filter((p) => new RegExp(`(?:\\.|\\?\\.|['"])${table}\\b`).test(sources[p]));
    if (!found(hit)) return undefined;
  }
  return [...files].toSorted().map((file) => ({ file, names: exportsOf(sources[file]) }));
};

/** The facts an edit of one device file changes, ready for `usesFacts`: `{ views, accessors }`; undefined (wide) when they cannot be told. */
export const deviceFactsOf = (base, head, sources) => {
  const changed = changedUiFacts(base, head);
  if (!changed) return undefined;
  const accessors = accessorsOf(changed, sources);
  return accessors ? { views: changed.views, accessors } : undefined;
};

const viewPattern = (name) => new RegExp(`view:\\s*['"]${name}['"]|viewClassOf\\([^)]*['"]${name}['"]`);

// A wait or a class lookup whose view is not a literal (`{ view: name }`, `{ view }`, `viewClassOf(device, name)`): it cannot be judged, so it counts as using every view.
// The helpers of READER_DIR pass a name through as a parameter (their callers hold the name), so they are not looked at.
const DYNAMIC_VIEW =
  /view:\s*(?!['"\s])[A-Za-z_$]|\{\s*view\s*[,}]|viewClassOf\([^,()]+(?:\([^)]*\))?[^,()]*,\s*(?!['"\s])/;

/** Whether a test whose import closure is `closure` (`[{ path, text }]`) uses the changed facts: a changed view named in it, or an export of a reading helper used by a file other than the helper. */
export const usesFacts = (facts, closure) => {
  const dynamic = (path, text) =>
    facts.views.length > 0 && !path.startsWith(`${READER_DIR}/`) && DYNAMIC_VIEW.test(text);
  const named = (text) => facts.views.some((name) => viewPattern(name).test(text));
  const called = (path, text) =>
    facts.accessors.some(({ file, names }) => path !== file && names.some((n) => new RegExp(`\\b${n}\\b`).test(text)));
  for (const { path, text } of closure) {
    if (named(text) || dynamic(path, text)) return true;
    if (called(path, text)) return true;
  }
  return false;
};
