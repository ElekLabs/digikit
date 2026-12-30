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
// Pins: a case's pins (`<tests>/rig/fingerprint/*.json`, `<tests>/pins/*.pcm.json`) are found by folder, because the rig key
// (`module.device.slug`) and a device pin's name are not in the ledger. For every mapped case, each pin file under the OLD tests
// folder of the case must exist at the same place under the NEW folder (same basename), and must be gone from the OLD place when the
// folder changed (an orphan or a leftover is an error). A pin renamed with its case title is declared `pin OLD_PATH -> NEW_PATH`.
//
// A rig case renamed in place (its title is in the key: `<module>.<device>.<slug of the case name>`) is checked with the rig kit's own
// `rigKey`: the old fingerprint must be gone and the one of the new slug present, or a `pin OLD -> NEW` line says otherwise. Without a
// fingerprint a rig run does not write one: the case falls back to the exact `sha256` of its TOML case and fails on any bit difference,
// so an orphaned tolerant pin is a silent loss of its tolerances.
//
// Fails (errors non-empty) when: a removed id is neither mapped nor allowed; a target or a covering id is absent from NEW; a mapped
// case changed devices, dsp or level without the marker naming it; a line names an OLD id that is not removed (stale).

import { rigKey } from '../../packages/sharc-rig-kit/src/fingerprint.ts';

const ATTRS = ['devices', 'dsp', 'level'];
const MARK = /\s*\[([a-z, |]+) changed\]\s*$/;
const DROP = /^dropped:\s*covered by\s+(.+)$/;

/** Parses the map text into entries `{ from, to?, covered?, marked: Set }`. A line without ` -> ` is an error entry. */
export const parseMap = (text) => {
  const entries = [];
  for (const raw of text.split('\n')) {
    const line = raw.replace(/(^|\s)#.*/, '').trim();
    if (!line) continue;
    const pin = /^pin\s+(\S+)\s+->\s+(\S+)$/.exec(line);
    if (pin) {
      entries.push({ pin: pin[1], to: pin[2] });
      continue;
    }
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
/** The folder that holds the pins of a test file: its path up to the first `tests` folder, else its own folder. */
const ownDir = (file) => {
  const m = /^(.*?\/tests)\//.exec(file);
  return m ? m[1] : file.slice(0, Math.max(0, file.lastIndexOf('/')));
};

export const applyMap = (oldLedger, newLedger, entries, allow = [], pins = { old: [], new: [] }) => {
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
  const pinMoves = new Map();
  for (const e of entries) {
    if (e.pin) pinMoves.set(e.pin, e.to);
    else if (e.bad) {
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

  const newPins = new Set(pins.new);
  const dirs = new Map(); // old folder to new folder, of the mapped cases
  for (const e of concrete) {
    const o = oldBy.get(e.from)?.file;
    const n = e.to && newBy.get(e.to)?.file;
    if (o && n) dirs.set(ownDir(o), ownDir(n));
  }
  let pinsMoved = 0;
  const slugOf = (name) => rigKey('m', 'd', name).slice('m.d.'.length);
  const done = new Set();
  for (const e of concrete) {
    const was = oldBy.get(e.from);
    const now = e.to && newBy.get(e.to);
    if (!was?.file || !now?.file || was.name === now.name || !/\.rig\.test\./.test(was.file)) continue;
    const from = ownDir(was.file);
    const to = ownDir(now.file);
    const oldSlug = slugOf(was.name);
    for (const pin of pins.old.filter((p) => p.startsWith(`${from}/`) && /\/fingerprint\/[^/]+\.json$/.test(p))) {
      const base = pin.slice(pin.lastIndexOf('/') + 1, -'.json'.length).split('.');
      if (base.length !== 3 || !(oldSlug === base[2] || oldSlug.endsWith(`-${base[2]}`))) continue;
      const newSlug = slugOf(now.name).slice(oldSlug.length - base[2].length);
      const want =
        pinMoves.get(pin) ??
        `${to}${pin.slice(from.length, pin.lastIndexOf('/') + 1)}${base[0]}.${base[1]}.${newSlug}.json`;
      done.add(pin);
      if (!newPins.has(want)) errors.push(`rig pin orphaned by the new case name: ${pin} (expected ${want})`);
      else if (want !== pin && newPins.has(pin)) errors.push(`pin left behind: ${pin} (moved to ${want})`);
      else if (want !== pin) pinsMoved++;
    }
  }
  for (const [from, to] of dirs)
    for (const pin of pins.old.filter((p) => p.startsWith(`${from}/`) && !done.has(p))) {
      const want = pinMoves.get(pin) ?? `${to}${pin.slice(from.length)}`;
      if (!newPins.has(want)) errors.push(`pin orphaned: ${pin} (expected ${want})`);
      else if (want !== pin && newPins.has(pin)) errors.push(`pin left behind: ${pin} (moved to ${want})`);
      else if (want !== pin) pinsMoved++;
    }
  for (const id of removed)
    if (!handled.has(id) && !isAllowed(id)) errors.push(`removed, not mapped or allowed: ${id}`);
  const unexplained = newLedger.cases.filter((c) => !oldBy.has(c.id) && !targets.has(c.id)).map((c) => c.id);
  const lines = [
    `ledger map: ${mapped} renamed, ${dropped} dropped (covered), ${levelMoves} changed level, ${unexplained.length} added without a map line, ${pinsMoved} pins moved, ${errors.length} errors`,
    ...errors.map((e) => `  error: ${e}`),
    ...unexplained.map((id) => `  added: ${id}`),
  ];
  return { errors, lines, mapped, dropped, levelMoves, unexplained, pinsMoved };
};
