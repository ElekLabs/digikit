// Contract pins: hashes of what the controller and the object format promise, each pinned to the version constant that says its meaning changed.
// A pin follows behaviour, not code locations: functions are found by name anywhere in their crate, and comments, doc comments
// and whitespace never move a hash, so moving code to another file or reformatting it passes.
//
//   1. RPC surface, against `SCHEMA_VERSION` (proto.rs): the sorted method names `Controller::rpc` matches on, and the types of
//      proto.rs (struct and enum names, field names and types, variants, attributes). The controller contract suite
//      (`emulator-daemon-tests`) proves what each call does.
//   2. Snapshot bytes, against `SNAPSHOT_FORMAT` (snapshot_store.rs): the golden files `snapshot-golden.txt` of the machine and boot crates (each in its own
//      crate root, so editing one invalidates that crate's cached test), whose hashes the unit tests of `Board::snap_save` (BORD,
//      DMA, ESDH, timers, gate, PEE3) and `PanelLeds::snap_save` (LED2) check against their serialised bytes on fixed values, and
//      whose `format` lines must equal SNAPSHOT_FORMAT; plus the body of `Emulator::save_state`
//      and `load_state` (the sections CPU_, BUS_, EMU_, FRMS and PCMC are written inline and need firmware to run). The latter is
//      structural until the engine split extracts serialisers that a byte golden can cover.
//   3. Stored object, against `GENERATION` (packages/dksharc/src/dko.rs): the types of the object and of its `.prov.json` and `.names.json`
//      sidecars, whose bytes the object cache and the store are filed under.
//
// The pins are in packages/emulator/control/contract-pins.json.
//
//   node tools/nx/contract-pins.mjs          check
//   node tools/nx/contract-pins.mjs --write  pin the current hashes and versions
import { createHash } from 'node:crypto';
import { readdirSync, readFileSync, writeFileSync } from 'node:fs';
import { dirname, join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';

const root = resolve(dirname(fileURLToPath(import.meta.url)), '../..');
const PINS = 'packages/emulator/control/contract-pins.json';
const GOLDENS = ['packages/emulator/machine/snapshot-golden.txt', 'packages/emulator/boot/snapshot-golden.txt'];
const CONTROL = 'packages/emulator/control/src';
const BOOT = 'packages/emulator/boot/src';
const PROTO = `${CONTROL}/proto.rs`;
const DKO = 'packages/dksharc/src/dko.rs';
const DKO_NAMES = 'packages/dksharc/src/dko_names.rs';

const SURFACES = {
  rpc: {
    fix: 'bump SCHEMA_VERSION when a call changes meaning (a new call needs no bump)',
    what: 'RPC surface',
  },
  snapshot: {
    fix: 'bump SNAPSHOT_FORMAT when a stored snapshot no longer restores the same state',
    what: 'snapshot format',
  },
  object: {
    fix: 'raise GENERATION in packages/dksharc/src/dko.rs when the stored bytes change',
    what: 'object format',
  },
};

/** Source text with comments removed (strings and char literals kept). */
export function stripComments(text) {
  let out = '';
  let i = 0;
  const n = text.length;
  while (i < n) {
    const c = text[i];
    const next = text[i + 1];
    if (c === '/' && next === '/') {
      while (i < n && text[i] !== '\n') i++;
    } else if (c === '/' && next === '*') {
      let depth = 1;
      i += 2;
      while (i < n && depth > 0) {
        if (text[i] === '/' && text[i + 1] === '*') {
          depth++;
          i += 2;
        } else if (text[i] === '*' && text[i + 1] === '/') {
          depth--;
          i += 2;
        } else i++;
      }
      out += ' ';
    } else {
      const len = literalLength(text, i);
      if (len) {
        out += text.slice(i, i + len);
        i += len;
      } else {
        out += c;
        i++;
      }
    }
  }
  return out;
}

/** The length of the string, raw string or char literal that starts at `i`, or 0. */
function literalLength(text, i) {
  const rest = text.slice(i, i + 80);
  const raw = /^b?r(#*)"/.exec(rest);
  if (raw) {
    const end = text.indexOf(`"${raw[1]}`, i + raw[0].length);
    return end < 0 ? text.length - i : end + 1 + raw[1].length - i;
  }
  if (text[i] === '"' || (text[i] === 'b' && text[i + 1] === '"')) {
    let j = i + (text[i] === 'b' ? 2 : 1);
    while (j < text.length && text[j] !== '"') j += text[j] === '\\' ? 2 : 1;
    return j + 1 - i;
  }
  const ch = /^'(\\(?:x[0-9a-fA-F]{2}|u\{[0-9a-fA-F_]+\}|.)|[^'\\])'/.exec(rest);
  return ch ? ch[0].length : 0;
}

/** Whitespace-free token text: one space only where two words would otherwise merge; trailing commas dropped. */
export function squash(text) {
  let out = '';
  let i = 0;
  let pendingSpace = false;
  const word = /[A-Za-z0-9_]/;
  while (i < text.length) {
    const len = literalLength(text, i);
    if (len) {
      out += text.slice(i, i + len);
      i += len;
      pendingSpace = false;
    } else if (/\s/.test(text[i])) {
      pendingSpace = true;
      i++;
    } else {
      if (pendingSpace && out && word.test(out.at(-1)) && word.test(text[i])) out += ' ';
      pendingSpace = false;
      out += text[i++];
    }
  }
  return out.replace(/,([)\]}>])/g, '$1');
}

/** The index of the bracket that closes the one at `open`, skipping literals. */
function closeAt(text, open, left = '{', right = '}') {
  let depth = 0;
  for (let i = open; i < text.length; i++) {
    const len = literalLength(text, i);
    if (len) {
      i += len - 1;
      continue;
    }
    if (text[i] === left) depth++;
    else if (text[i] === right && --depth === 0) return i;
  }
  throw new Error(`unbalanced ${left}${right} from offset ${open}`);
}

function rustFiles(dir) {
  return readdirSync(join(root, dir), { withFileTypes: true }).flatMap((e) =>
    e.isDirectory() ? rustFiles(`${dir}/${e.name}`) : e.name.endsWith('.rs') ? [`${dir}/${e.name}`] : [],
  );
}

/** The comment-free text of `fn name` with its body, found by name in any file of `dir`; it must be the only one. */
function findFn(dir, name) {
  const re = new RegExp(`\\bfn ${name}\\b`);
  const hits = [];
  for (const file of rustFiles(dir)) {
    const text = stripComments(readFileSync(join(root, file), 'utf8'));
    const at = re.exec(text);
    if (!at) continue;
    const open = text.indexOf('{', at.index);
    hits.push({ file, text: text.slice(at.index, closeAt(text, open) + 1) });
  }
  if (hits.length !== 1)
    throw new Error(
      `fn ${name}: expected one definition under ${dir}, found ${hits.map((h) => h.file).join(', ') || 'none'}`,
    );
  return hits[0].text;
}

/** The sorted string-literal method names of the arms of `Controller::rpc`'s dispatch match. */
function rpcMethods() {
  const names = rpcMethodsOf(findFn(CONTROL, 'rpc'));
  if (names.length < 10) throw new Error('fn rpc: found no method arms; update contract-pins.mjs');
  return names;
}

/** The sorted method names of the string-literal arms (`"a" | "b" [if guard] =>`) of a match in `body`. */
export function rpcMethodsOf(body) {
  const names = new Set();
  for (const arm of body.matchAll(/^\s*((?:"[^"\n]+"\s*\|\s*)*"[^"\n]+")\s*(?:if\b[^\n]*)?=>/gm))
    for (const lit of arm[1].matchAll(/"([^"]+)"/g)) names.add(lit[1]);
  return [...names].toSorted();
}

/** The type definitions of a Rust file as normalised text: names, fields, types, variants and attributes. */
function typesOf(file, least) {
  const text = stripComments(readFileSync(join(root, file), 'utf8'));
  const items = [];
  for (const m of text.matchAll(/((?:#\[[^\]]*\]\s*)*)(?:pub(?:\([a-z]+\))?\s+)?(struct|enum)\s+(\w+)/g)) {
    let end = m.index + m[0].length;
    const rest = text.slice(end);
    const stop = /[{(;]/.exec(rest);
    if (!stop) continue;
    if (stop[0] === ';') end += stop.index + 1;
    else if (stop[0] === '{') end += closeAt(rest, stop.index) + 1;
    else {
      end += closeAt(rest, stop.index, '(', ')') + 1;
      end += /^[^;{]*;/.exec(text.slice(end))?.[0].length ?? 0;
    }
    items.push(squash(text.slice(m.index, end)));
  }
  if (items.length < least) throw new Error(`${file}: found no types; update contract-pins.mjs`);
  return items.toSorted();
}

function constant(file, name) {
  const m = new RegExp(`pub const ${name}: u32 = (\\d+);`).exec(readFileSync(join(root, file), 'utf8'));
  if (!m) throw new Error(`${file}: ${name} not found`);
  return Number(m[1]);
}

const sha = (...parts) => createHash('sha256').update(parts.join('\n--\n')).digest('hex');

function current() {
  const snapshotFormat = constant(`${CONTROL}/snapshot_store.rs`, 'SNAPSHOT_FORMAT');
  const goldens = GOLDENS.map((g) => ({ path: g, text: readFileSync(join(root, g), 'utf8') }));
  const errors = goldens.flatMap(({ path, text }) => {
    const format = /^format (\d+)$/m.exec(text)?.[1];
    return Number(format) === snapshotFormat
      ? []
      : `snapshot format: ${path} says format ${format} but SNAPSHOT_FORMAT is ${snapshotFormat}; a bump and every golden's format line go together (DIGI_UPDATE_SNAPSHOT_GOLDEN=1 cargo test -p machine -p elektron-native-boot snapshot_bytes_are_pinned rewrites the hashes and keeps the format line, which you edit)`;
  });
  const boot = (n) => squash(findFn(BOOT, n));
  return {
    errors,
    nows: {
      rpc: {
        version: constant(PROTO, 'SCHEMA_VERSION'),
        sha256: sha(rpcMethods().join('\n'), typesOf(PROTO, 3).join('\n')),
      },
      snapshot: {
        version: snapshotFormat,
        sha256: sha(...goldens.map((g) => g.text), boot('save_state'), boot('load_state')),
      },
      object: {
        version: constant(DKO, 'GENERATION'),
        sha256: sha(...typesOf(DKO, 4), ...typesOf(DKO_NAMES, 1)),
      },
    },
  };
}

/** The decision: the pin against the current hash and constant; a message or undefined. */
function verdict(surface, pin, now, scriptName = 'node tools/nx/contract-pins.mjs') {
  if (!pin) return `${surface.what}: no pin; run ${scriptName} --write`;
  if (pin.version !== now.version)
    return `${surface.what}: the pin holds version ${pin.version} but the source says ${now.version}; update the pin (${scriptName} --write)`;
  if (pin.sha256 !== now.sha256) {
    if (surface === SURFACES.snapshot)
      return `snapshot bytes changed: if a stored snapshot no longer restores the same state, bump SNAPSHOT_FORMAT and update the goldens (${GOLDENS.join(', ')}; DIGI_UPDATE_SNAPSHOT_GOLDEN=1 cargo test -p machine -p elektron-native-boot snapshot_bytes_are_pinned), then update the pin (${scriptName} --write)`;
    return `${surface.what} changed: ${surface.fix}, or update the pin (${scriptName} --write)`;
  }
  return undefined;
}

if (process.argv[1] === fileURLToPath(import.meta.url)) {
  const { errors, nows } = current();
  if (process.argv.includes('--write')) {
    if (errors.length) {
      console.error(`contract-pins: ${errors.join('\n')}`);
      process.exit(1);
    }
    writeFileSync(join(root, PINS), `${JSON.stringify(nows, null, 2)}\n`);
    console.log('contract-pins: written');
  } else {
    const pins = JSON.parse(readFileSync(join(root, PINS), 'utf8'));
    const bad = [...errors, ...Object.entries(SURFACES).flatMap(([k, s]) => verdict(s, pins[k], nows[k]) ?? [])];
    if (bad.length) {
      console.error(`contract-pins: ${bad.join('\n')}`);
      process.exit(1);
    }
    console.log(`contract-pins: ${Object.keys(SURFACES).length} surfaces match their pins`);
  }
}
