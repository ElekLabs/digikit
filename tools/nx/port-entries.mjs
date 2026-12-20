// Which declarations a generated port file (a file of the folder `ports/<dev>-<version>/`, written by tools/patchkit/port_resolve.py) changed, and who uses them.
// Every named entry of the file (`[[anchor]]`, `[[hook]]`, ...) comes from a declaration of the same name in `ports/fw/**.toml`. Who uses it is
// read from the use index (port-uses.mjs: the objects, manifests and files that name it), never from the `users` of the declaration. A change in a
// few entries selects their users, not every device run of the device. A change outside the named entries (`[port]`, `[limits]`) or in an entry nothing
// names (a `[[region]]` too) can reach anything: it is `wide`, and the caller keeps the rule for a device file (every affected device run of the device).
import { parse } from 'smol-toml';

/** JSON text of `v` with the keys sorted at every depth: two entries are equal exactly when every nested value is. */
export const canonical = (v) =>
  JSON.stringify(v, (_, x) =>
    x && typeof x === 'object' && !Array.isArray(x)
      ? Object.fromEntries(
          Object.keys(x)
            .toSorted()
            .map((k) => [k, x[k]]),
        )
      : x,
  );
const key = canonical;

/** `text` -> { named: Map('table:name' -> canonical entry), other: Map(table -> canonical value) }. */
const entriesOf = (text) => {
  const named = new Map();
  const other = new Map();
  for (const [table, v] of Object.entries(text === undefined ? {} : parse(text))) {
    if (Array.isArray(v) && v.every((e) => typeof e?.name === 'string'))
      for (const e of v) named.set(`${table}:${e.name}`, key(e));
    else other.set(table, canonical(v));
  }
  return { named, other };
};

/** The names of the entries that differ between the generated file `head` and `base` (texts; undefined when absent), and whether
 * something outside the named entries differs (`[port]`, `[limits]`: a new image, other memory limits). */
export const entryDiff = ({ head, base }) => {
  const a = entriesOf(base);
  const b = entriesOf(head);
  const tables = new Set([...a.other.keys(), ...b.other.keys()]);
  const other = [...tables].some((t) => a.other.get(t) !== b.other.get(t));
  const changed = new Set();
  for (const id of new Set([...a.named.keys(), ...b.named.keys()]))
    if (a.named.get(id) !== b.named.get(id)) changed.add(id.slice(id.indexOf(':') + 1));
  return { changed: [...changed], other };
};

/** The users of the entries that differ between the generated file `head` and `base`.
 * `lookup(name)`: { users: string[], wide: boolean } from the use index (port-uses.mjs), base and head united; wide when nobody can be said to be
 * the only reader of the entry (nothing names it, or a file no project owns does).
 * Returns { users: string[], wide: boolean }: wide when something outside the named entries differs or a changed entry (a `[[region]]` too) is wide. */
export const portEntryUsers = ({ head, base, lookup }) => {
  const { changed, other } = entryDiff({ head, base });
  let wide = other;
  const users = new Set();
  for (const name of changed) {
    const got = lookup(name);
    if (!got || got.wide) wide = true;
    else got.users.forEach((u) => users.add(u));
  }
  return { users: [...users], wide };
};
