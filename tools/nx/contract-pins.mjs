// Contract pins: two hashes of controller code, each pinned to the version constant that says its meaning changed.
//
//   1. RPC surface: control's proto.rs, dispatch.rs (the method list) and `Controller::rpc` (the method match) against `SCHEMA_VERSION` (proto.rs). A client talks to the
//      daemon through that surface, and the controller contract suite (`emulator-contract-tests`) proves what each call does.
//   2. Snapshot container: the host code that saves and restores a pair (`save_state`, `load_state`, `restore_state`,
//      `checkpoint_state`, `save_cache`, the checkpoint save and its resume key, the store) against `SNAPSHOT_FORMAT`
//      (snapshot_store.rs). What the peripherals put in a snapshot is guest code and moves the guest key; this is the
//      host side that decides what a stored snapshot holds.
//
// The hash covers the code without comments and blank lines, so a comment edit passes. The pins are in
// packages/emulator/control/contract-pins.json.
//
//   node tools/nx/contract-pins.mjs          check
//   node tools/nx/contract-pins.mjs --write  pin the current hashes and versions
import { createHash } from 'node:crypto';
import { readFileSync, writeFileSync } from 'node:fs';
import { dirname, join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';

const root = resolve(dirname(fileURLToPath(import.meta.url)), '../..');
const PINS = 'packages/emulator/control/contract-pins.json';
const C = 'packages/emulator/control/src';

/** Whole files and named functions of each pinned surface. */
export const SURFACES = {
  rpc: {
    constant: { file: `${C}/proto.rs`, name: 'SCHEMA_VERSION' },
    parts: [{ file: `${C}/proto.rs` }, { file: `${C}/dispatch.rs` }, { file: `${C}/controller.rs`, fns: ['rpc'] }],
    fix: 'bump SCHEMA_VERSION when a call changes meaning (a new call needs no bump)',
    what: 'RPC surface',
  },
  snapshot: {
    constant: { file: `${C}/snapshot_store.rs`, name: 'SNAPSHOT_FORMAT' },
    parts: [
      { file: `${C}/snapshot_store.rs` },
      { file: `${C}/controller/checkpoint/resume.rs` },
      { file: `${C}/controller/checkpoint.rs`, fns: ['checkpoint_save', 'digests', 'write_whole', 'resume_token'] },
      { file: `${C}/controller.rs`, fns: ['save_cache'] },
      { file: 'packages/emulator/coupled/src/lib.rs', fns: ['restore_state', 'checkpoint_state'] },
      { file: 'packages/emulator/boot/src/runtime.rs', fns: ['save_state', 'load_state', 'save_state_arch'] },
    ],
    fix: 'bump SNAPSHOT_FORMAT when a stored snapshot no longer restores the same state',
    what: 'snapshot format',
  },
};

const code = (text) =>
  text
    .split('\n')
    .map((l) => l.trim())
    .filter((l) => l && !l.startsWith('//'))
    .join('\n');

/** The text of `fn name` with its braces, or undefined. */
export function fnText(text, name) {
  const at = new RegExp(`\\bfn ${name}\\b`).exec(text);
  if (!at) return undefined;
  const open = text.indexOf('{', at.index);
  let depth = 0;
  for (let i = open; i < text.length; i++) {
    if (text[i] === '{') depth++;
    else if (text[i] === '}' && --depth === 0) return text.slice(at.index, i + 1);
  }
  return undefined;
}

/** The decision: the pin against the current hash and constant; a message or undefined. */
export function verdict(surface, pin, now, scriptName = 'node tools/nx/contract-pins.mjs') {
  if (!pin) return `${surface.what}: no pin; run ${scriptName} --write`;
  if (pin.version !== now.version)
    return `${surface.what}: the pin holds version ${pin.version} but the source says ${now.version}; update the pin (${scriptName} --write)`;
  if (pin.sha256 !== now.sha256)
    return `${surface.what} changed: ${surface.fix}, or update the pin (${scriptName} --write)`;
  return undefined;
}

function current(surface) {
  const h = createHash('sha256');
  for (const part of surface.parts) {
    const text = readFileSync(join(root, part.file), 'utf8');
    const pieces = part.fns
      ? part.fns.map(
          (n) =>
            fnText(text, n) ??
            (() => {
              throw new Error(`${part.file}: fn ${n} not found; update SURFACES in tools/nx/contract-pins.mjs`);
            })(),
        )
      : [text];
    h.update(`${part.file}\n${code(pieces.join('\n'))}\n`);
  }
  const src = readFileSync(join(root, surface.constant.file), 'utf8');
  const m = new RegExp(`pub const ${surface.constant.name}: u32 = (\\d+);`).exec(src);
  if (!m) throw new Error(`${surface.constant.file}: ${surface.constant.name} not found`);
  return { version: Number(m[1]), sha256: h.digest('hex') };
}

if (process.argv[1] === fileURLToPath(import.meta.url)) {
  const nows = Object.fromEntries(Object.entries(SURFACES).map(([k, s]) => [k, current(s)]));
  if (process.argv.includes('--write')) {
    writeFileSync(join(root, PINS), `${JSON.stringify(nows, null, 2)}\n`);
    console.log('contract-pins: written');
  } else {
    const pins = JSON.parse(readFileSync(join(root, PINS), 'utf8'));
    const bad = Object.entries(SURFACES).flatMap(([k, s]) => verdict(s, pins[k], nows[k]) ?? []);
    if (bad.length) {
      console.error(`contract-pins: ${bad.join('\n')}`);
      process.exit(1);
    }
    console.log('contract-pins: 2 surfaces match their pins');
  }
}
