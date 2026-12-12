// The rename map of the test ledger diff (`test-ledger.mjs --diff OLD NEW --map FILE`): proves a rename or move PR lost no case.
// A case id is `runner|file|full name`, so a rename removes one id and adds another; the map says which pairs are the same case.
//
// Map file, one line each (`#` starts a comment):
//   OLD_ID -> NEW_ID                         a rename or move
//   OLD_ID -> NEW_ID [devices,dsp changed]   the same, and the case's devices, dsp or level changed (name every one that did)
//   OLD_ID -> dropped: covered by ID         an assertion drop; ID is a case of NEW that covers it
//   runner|old/file.ts|* -> runner|new/file.ts|*   every removed case of a file, keeping the names
// The map is committed in the PR that moves the tests and deleted after the merge.
//
// Fails (errors non-empty) when: a removed id is neither mapped nor allowed; a target or a covering id is absent from NEW; a mapped
// case changed devices, dsp or level without the marker naming it; a line names an OLD id that is not removed (stale).

const ATTRS = ['devices', 'dsp', 'level'];
const MARK = /\s*\[([a-z, |]+) changed\]\s*$/;
const DROP = /^dropped:\s*covered by\s+(.+)$/;

/** Parses the map text into entries `{ from, to?, covered?, marked: Set }`. A line without ` -> ` is an error entry. */
export const parseMap = (text) => {
  const entries = [];
  for (const raw of text.split('\n')) {
    const line = raw.replace(/(^|\s)#.*/, '').trim();
    if (!line) continue;
    const at = line.indexOf(' -> ');
    if (at < 0) {
      entries.push({ bad: line });
      continue;
    }
    const from = line.slice(0, at).trim();
    let rest = line.slice(at + 4).trim();
    const drop = DROP.exec(rest);
    if (drop) {
      entries.push({ from, covered: drop[1].trim(), marked: new Set() });
      continue;
    }
    const m = MARK.exec(rest);
    const marked = new Set(m ? m[1].split(/[,|]/).map((s) => s.trim()) : []);
    if (m) rest = rest.slice(0, m.index).trim();
    entries.push({ from, to: rest, marked });
  }
  return entries;
};

const same = (a, b) => JSON.stringify(a ?? null) === JSON.stringify(b ?? null);

/** `{ errors, lines, mapped, dropped, levelMoves, unexplained }` of the map over the removed and added cases of two ledgers. */
export const applyMap = (oldLedger, newLedger, entries, allow = []) => {
  const oldBy = new Map(oldLedger.cases.map((c) => [c.id, c]));
  const newBy = new Map(newLedger.cases.map((c) => [c.id, c]));
  const removed = oldLedger.cases.filter((c) => !newBy.has(c.id)).map((c) => c.id);
  const removedSet = new Set(removed);
  const isAllowed = (id) => allow.some((p) => (p.endsWith('*') ? id.startsWith(p.slice(0, -1)) : p === id));
  const errors = [];
  const handled = new Set();
  const targets = new Set();
  let mapped = 0;
  let dropped = 0;
  let levelMoves = 0;

  const concrete = [];
  for (const e of entries) {
    if (e.bad) {
      errors.push(`map line without " -> ": ${e.bad}`);
    } else if (e.from.endsWith('*')) {
      const from = e.from.slice(0, -1);
      const to = e.to?.endsWith('*') ? e.to.slice(0, -1) : undefined;
      if (to === undefined) {
        errors.push(`prefix line needs a prefix target: ${e.from} -> ${e.to ?? e.covered}`);
        continue;
      }
      const hits = removed.filter((id) => id.startsWith(from));
      if (hits.length === 0) errors.push(`stale map line (no removed case): ${e.from}`);
      for (const id of hits) concrete.push({ from: id, to: to + id.slice(from.length), marked: e.marked });
    } else concrete.push(e);
  }

  for (const e of concrete) {
    if (!removedSet.has(e.from)) {
      errors.push(`stale map line (not removed): ${e.from}`);
      continue;
    }
    handled.add(e.from);
    if (e.covered !== undefined) {
      if (!newBy.has(e.covered)) errors.push(`covering case absent from NEW: ${e.covered} (for ${e.from})`);
      else dropped++;
      continue;
    }
    const target = newBy.get(e.to);
    if (!target) {
      errors.push(`map target absent from NEW: ${e.to} (for ${e.from})`);
      continue;
    }
    targets.add(e.to);
    mapped++;
    const was = oldBy.get(e.from);
    for (const a of ATTRS) {
      if (same(was[a], target[a])) continue;
      if (a === 'level') levelMoves++;
      if (!e.marked.has(a)) errors.push(`${a} changed without "[${a} changed]": ${e.from} -> ${e.to}`);
    }
  }

  for (const id of removed)
    if (!handled.has(id) && !isAllowed(id)) errors.push(`removed, not mapped or allowed: ${id}`);
  const unexplained = newLedger.cases.filter((c) => !oldBy.has(c.id) && !targets.has(c.id)).map((c) => c.id);
  const lines = [
    `ledger map: ${mapped} renamed, ${dropped} dropped (covered), ${levelMoves} changed level, ${unexplained.length} added without a map line, ${errors.length} errors`,
    ...errors.map((e) => `  error: ${e}`),
    ...unexplained.map((id) => `  added: ${id}`),
  ];
  return { errors, lines, mapped, dropped, levelMoves, unexplained };
};
