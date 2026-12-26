// Who uses which firmware declaration (`ports/fw/**.toml` entry), derived from what is built and written, never listed by hand.
// An entry is used by an artifact project when its name (or a longer name that starts with it, such as the `.exit.1` of a hook
// or `hook.<name>.stock` of a `[[fill]]`) appears in the project's files: as an undefined relocation symbol of a committed
// object, in a `module.toml`, or as a literal in a source file (`anchorAddress('cf.usb.fn.ep0_send')`, a byte string, an
// assembly name). The hits come from one `git grep` (port-uses-scan.mjs); this file is pure.
// A hook that is used also uses its `site`, `fn` and `exits`. A declaration file listed in tools/nx/port-uses.generated.json
// holds entries no file names (the parameter rows of core/rows): the project it maps to uses all of them.
// `users` in ports/fw stays hand-kept (patchkit gen reads it as the service-membership input); selection reads this index only and
// `check-port-users.mjs --report` prints where the two differ.
import { parse } from 'smol-toml';

// Known limit: a `[[struct]]` name is cut at its capital (`cf.view.struct`), which credits the whole group. That covers core/ui by accident;
// services/fx and services/machines write only the generated type names and are not credited (docs/TESTING.md).
/** The extended regular expression of one candidate name in a file (also the pattern of the `git grep`). */
export const TOKEN_PATTERN = '(cf|dsp)\\.[a-z0-9_]+(\\.[a-z0-9_]+)*';
const TOKEN = new RegExp(TOKEN_PATTERN, 'g');

/** The candidate names in `text`. */
export const tokensIn = (text) => [...text.matchAll(TOKEN)].map((m) => m[0]);

/** Every dot-separated prefix of `name`, itself included. */
const prefixesOf = (name) => {
  const out = [];
  for (let s = name; s.length; s = s.slice(0, Math.max(s.lastIndexOf('.'), 0))) out.push(s);
  return out;
};

/** The lookup of tokens to entries over the entry `names`: `(token) => entry[]`.
 * A token names the longest dot-separated prefix of it (after an optional `hook.`) that is an entry (`cf.x.exit.1` -> `cf.x`), and every entry it is
 * itself a prefix of (a name built by concatenation, `cf.x` -> `cf.x`, `cf.x.ref.1`, `cf.x.ref.2`). */
export const entryLookup = (names) => {
  const below = new Map(); // prefix -> entries that start with it
  for (const name of names) for (const p of prefixesOf(name)) below.set(p, [...(below.get(p) ?? []), name]);
  return (token) => {
    const found = new Set();
    for (const t of [token, token.startsWith('hook.') ? token.slice(5) : undefined]) {
      if (t === undefined) continue;
      const above = prefixesOf(t).find((s) => names.has(s));
      if (above !== undefined) found.add(above);
      (below.get(t) ?? []).forEach((n) => found.add(n));
    }
    return [...found];
  };
};

/** The entries a token names (see entryLookup). */
export const entriesOf = (token, names) => entryLookup(names)(token);

/** `[{ file, text }]` of ports/fw declarations, `generated`: { file -> project } -> Map(name -> { table, file, generated?, links: names an used entry drags in }). */
export const declarations = (files, generatedOf = {}) => {
  const out = new Map();
  for (const { file, text } of files) {
    const parsed = parse(text);
    const generated = generatedOf[file];
    for (const [table, v] of Object.entries(parsed)) {
      if (!Array.isArray(v)) continue;
      for (const e of v) {
        if (typeof e?.name !== 'string') continue;
        const links = [e.site, e.fn, ...(Array.isArray(e.exits) ? e.exits.map((x) => String(x).split(/\s/)[0]) : [])];
        out.set(e.name, { table, file, generated, links: links.filter((l) => typeof l === 'string') });
      }
    }
  }
  return out;
};

/** Whether a file is part of an artifact: a committed object or a manifest (not a source that merely names the entry). */
export const isArtifactFile = (file) => file.endsWith('.dko.json') || file.endsWith('/module.toml');

/** The index. `decls`: declarations(). `hits`: [{ file, token }]. `ownerOf(file)`: the project owning the file, or undefined.
 * A hit in a file no project owns leaves the entry `unowned`: nobody can be said to be the only reader.
 * Returns Map(name -> { users: Set(project), artifacts: Set(project), sourced: boolean, unowned: boolean }): `artifacts` are the users whose
 * object or manifest names the entry (a project that only mentions it in a source is a user, not an artifact); `sourced` is false for an entry
 * no file mentions and no `generated` owner covers. */
export const buildIndex = ({ decls, hits, ownerOf }) => {
  const names = new Set(decls.keys());
  const lookup = entryLookup(names);
  const out = new Map(
    [...names].map((n) => [n, { users: new Set(), artifacts: new Set(), sourced: false, unowned: false }]),
  );
  const mark = (name, project, artifact) => {
    const e = out.get(name);
    e.sourced = true;
    if (project === undefined) {
      e.unowned = true;
      return;
    }
    e.users.add(project);
    if (artifact) e.artifacts.add(project);
  };
  const owners = new Map();
  const ownerCached = (file) => {
    if (!owners.has(file)) owners.set(file, ownerOf(file));
    return owners.get(file);
  };
  const direct = new Map(); // `name\0project\0artifact` -> [name, project, artifact]
  const tokenCache = new Map();
  for (const { file, token } of hits) {
    if (!tokenCache.has(token)) tokenCache.set(token, lookup(token));
    const found = tokenCache.get(token);
    if (!found.length) continue;
    const project = ownerCached(file);
    const artifact = project !== undefined && isArtifactFile(file);
    for (const name of found) direct.set(`${name}\0${project}\0${artifact}`, [name, project, artifact]);
  }
  for (const [name, d] of decls)
    if (d.generated !== undefined) direct.set(`${name}\0${d.generated}\0true`, [name, d.generated, true]);
  const seen = new Set();
  const spread = (name, project, artifact) => {
    const key = `${name}\0${project}\0${artifact}`;
    if (seen.has(key)) return;
    seen.add(key);
    mark(name, project, artifact);
    for (const link of decls.get(name).links) if (names.has(link)) spread(link, project, artifact);
  };
  for (const [name, project, artifact] of direct.values()) spread(name, project, artifact);
  return out;
};

/** Whether a change to an entry cannot be attributed to projects: a file no project owns names it, or it is no entry at all (`e` undefined). An entry nothing names
 * is not wide: it is defined and unused, so no test sees it and a change to it selects nothing. */
export const isWide = (e) => !e || e.unowned;

/** Union of indexes (base and head): an edit that drops a use and changes the entry in one commit still selects the old user. */
export const unionIndex = (...indexes) => {
  const out = new Map();
  for (const index of indexes)
    for (const [name, e] of index) {
      const o = out.get(name) ?? { users: new Set(), artifacts: new Set(), sourced: false, unowned: false };
      e.users.forEach((u) => o.users.add(u));
      e.artifacts.forEach((u) => o.artifacts.add(u));
      o.sourced ||= e.sourced;
      o.unowned ||= e.unowned;
      out.set(name, o);
    }
  return out;
};

/** The `users` of every entry of a declaration file's text, as written. */
export const writtenUsers = (text) => {
  const out = new Map();
  for (const v of Object.values(parse(text)))
    if (Array.isArray(v))
      for (const e of v) if (typeof e?.name === 'string') out.set(e.name, Array.isArray(e.users) ? e.users : []);
  return out;
};
