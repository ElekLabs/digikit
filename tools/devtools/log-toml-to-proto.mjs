#!/usr/bin/env node
// One-shot conversion of the log events of sdk/decl/log.toml ([[log.kind]], [log.consts], [log.guard_kinds]) to sdk/proto/dk/log/*.proto
// (docs/plans/typed-log-events.md, phase 1). The comment above each kind becomes the comment of its message.
//
// REMOVAL: delete this file with the sdk-split command (2026-12-24). It stays for one week so that a branch that adds a log kind to
// log.toml can carry it across: run it on the branch's log.toml (a file that still holds `[[log.kind]]`), then add the new messages by hand
// to the files it writes, or take its output for the new kind only.
//
//   node tools/devtools/log-toml-to-proto.mjs --from <log.toml> [--out sdk/proto/dk/log]
//
// Expected: "wrote 13 files, 72 kinds" and the files below --out. Files are overwritten.

import { mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';

const args = process.argv.slice(2);
const flag = (name, fallback) => {
  const i = args.indexOf(name);
  return i >= 0 ? args[i + 1] : fallback;
};
const from = flag('--from');
const out = flag('--out', 'sdk/proto/dk/log');
if (!from) {
  console.error('usage: log-toml-to-proto.mjs --from <log.toml> [--out DIR]');
  process.exit(2);
}

/** The file of each kind (by name), and the file's one-line purpose. */
const FILES = {
  boot: [
    'The boot of the runtime and of the peer CPU.',
    [
      'BOOT_START',
      'SAFE',
      'BOOT_RECORD',
      'UI_FIRST',
      'STABLE',
      'RAM_KEEP',
      'FW_READY',
      'SEL_LONG',
      'PEER_STAGE',
      'PEER_EVENT',
    ],
  ],
  card: [
    'The card, its guard and the settings record.',
    ['CARD_CHECK', 'UPLOAD', 'CARD_REFUSED', 'CARD_GUARD_REFUSED', 'SETTINGS_LOAD', 'SETTINGS_WRITE'],
  ],
  crash: [
    'Crash and fault records of the boot before.',
    ['CRASH_FOUND', 'CRASH_DETAIL', 'CRASH_MOD', 'CRASH_REG', 'CRASH_STACK', 'CRASH_TAIL', 'FAULT_FOUND'],
  ],
  dsp: [
    'The DSP: health, diagnostics, its link queue and the sample pool.',
    [
      'HEALTH',
      'DSP_DIAG',
      'DSP_STOPPED',
      'DSP_ABSENT',
      'DSP_LINK',
      'DSP_SWEEP',
      'POOL_LOAD',
      'POOL_PUBLISH',
      'POOL_LOST',
      'POOL_INVALID',
    ],
  ],
  debug: [
    'Events of the debug module and its opt-in observers.',
    ['DEBUG_SET', 'INPUT_TAKEN', 'PARAM_CHANGE', 'SETUP_DONE', 'VIEW_CHANGED', 'VALUE_CHANGED', 'HEAP_CHANGED'],
  ],
  machine: [
    'Machine types and effects, and their guard.',
    [
      'MACHINE_CHANGE',
      'MACHINE_FAULT',
      'MACHINE_DISABLED',
      'TABLE_BAD',
      'MACHINE_TYPE_ASSIGNED',
      'MACHINE_TYPE_EVICTED',
      'FX_FAULT',
      'FX_DISABLED',
    ],
  ],
  module: [
    'Modules: load, list, commit and shortcuts.',
    [
      'MOD_LOAD',
      'MOD_DSP',
      'MOD_LOG',
      'MOD_LIST',
      'MOD_NEEDS',
      'MODULE_COMMIT',
      'MODULE_LATCH',
      'MODULE_FX_ROWS',
      'SHORTCUT_CLASH',
      'SHORTCUT_INACTIVE',
    ],
  ],
  ui: [
    'The menu and the screens of modules.',
    ['MENU', 'VIEW_OPENED', 'VIEW_CLOSED', 'TEXT_INPUT_OPENED', 'TEXT_INPUT_DONE'],
  ],
  project: [
    'The project service.',
    ['PROJECT_LOADED', 'PROJECT_SAVED', 'PROJECT_IGNORED', 'PROJECT_DEFERRED', 'PROJECT_MODULE'],
  ],
  lifecycle: ['The package lifecycle.', ['LIFECYCLE', 'STATE_CARRIED']],
  sequencer: ['The sequencer service.', ['SEQ_CLAIM_REFUSED', 'SEQ_MASK_LATE']],
};

/** Words that share a ring word: argument name -> [field, type or null, bits]; filled from the low bit up, as the readers decode them. */
const PACKED = {
  MACHINE_FAULT: {
    type_voice: [
      ['type', null, 16],
      ['voice', null, 16],
    ],
    kind_faults: [
      ['kind', 'GuardKind', 8],
      ['faults', null, 24],
    ],
  },
  FAULT_FOUND: {
    kind_site_stage: [
      ['kind', null, 8],
      ['site', null, 8],
      ['stage', null, 8],
    ],
  },
  CARD_GUARD_REFUSED: {
    class_kind: [
      ['class', null, 8],
      ['kind', null, 8],
    ],
  },
  CRASH_MOD: {
    phase_stable: [
      ['phase', null, 16],
      ['stable', null, 16],
    ],
  },
  CRASH_FOUND: {
    vector_format: [
      ['vector', null, 8],
      ['format', null, 24],
    ],
  },
};
/** Words that take an enum: kind -> argument -> enum. */
const ENUMS = { MENU: { action: 'MenuAction' } };

const camel = (name) =>
  name
    .split('_')
    .map((w) => w[0] + w.slice(1).toLowerCase())
    .join('');

// ---- read the TOML (its shape is fixed: this is not a general parser) ----

const kinds = [];
const consts = [];
const guards = [];
let section = '';
let pending = [];
let afterArgs = false;
let guardDoc = '';
for (const raw of readFileSync(from, 'utf8').split('\n')) {
  const line = raw.trimEnd();
  if (line === '') {
    afterArgs = false;
    continue;
  }
  if (line.startsWith('#')) {
    const text = line.replace(/^#\s?/, '');
    if (text.startsWith("args: dklog's")) continue;
    if (afterArgs) kinds.at(-1).doc.push(text);
    else pending.push(text);
    continue;
  }
  const header = /^\[\[?([a-z_.]+)\]\]?$/.exec(line);
  if (header) {
    section = header[1];
    afterArgs = false;
    if (section === 'log.kind') {
      kinds.push({ doc: pending, id: 0, name: '', args: [] });
      pending = [];
    } else if (section === 'log.consts') {
      pending = [];
    } else if (section === 'log.guard_kinds') {
      guardDoc = pending.join(' ');
      pending = [];
    }
    continue;
  }
  const body = line.replace(/\s+#.*$/, '');
  if (section === 'log.kind') {
    const k = kinds.at(-1);
    let m;
    if ((m = /^id = (\d+)$/.exec(body))) k.id = Number(m[1]);
    else if ((m = /^name = "(\w+)"$/.exec(body))) k.name = m[1];
    else if ((m = /^args = \[(.*)\]$/.exec(body))) {
      k.args = [...m[1].matchAll(/"([^"]*)"/g)].map((x) => x[1]);
      afterArgs = true;
    }
  } else if (section === 'log.consts') {
    const m = /^(\w+) = (\d+)$/.exec(body);
    if (m) consts.push([m[1], Number(m[2])]);
  } else if (section === 'log.guard_kinds') {
    const m = /^(\d+) = "(\w+)"$/.exec(body);
    if (m) guards.push([Number(m[1]), m[2].toUpperCase()]);
  }
}
if (kinds.length === 0) throw new Error(`${from}: no [[log.kind]]`);

// ---- write the protos ----

const comment = (lines, indent = '') => lines.map((l) => `${indent}//${l ? ` ${l}` : ''}`).join('\n');

function message(k) {
  const lines = [];
  if (k.doc.length) lines.push(comment(k.doc));
  lines.push(`message ${camel(k.name)} {`, `  option (dk.log_id) = ${k.id};`);
  let number = 0;
  const field = (type, name, bits) => {
    number += 1;
    lines.push(`  ${type} ${name} = ${number}${bits ? ` [(dk.bits) = ${bits}]` : ''};`);
  };
  const ignored = k.args.findIndex((a) => a === '-');
  if (k.args.slice(ignored < 0 ? k.args.length : ignored).some((a) => a !== '-'))
    throw new Error(`${k.name}: an unused argument is not last`);
  for (const a of k.args.slice(0, ignored < 0 ? undefined : ignored)) {
    const packed = PACKED[k.name]?.[a];
    if (packed) for (const [name, type, bits] of packed) field(type ?? 'uint32', name, bits);
    else field(ENUMS[k.name]?.[a] ?? 'uint32', a);
  }
  lines.push('}');
  return lines.join('\n');
}

mkdirSync(out, { recursive: true });
const used = new Set();
let written = 0;
for (const [file, [purpose, names]] of Object.entries(FILES)) {
  const mine = kinds.filter((k) => names.includes(k.name)).toSorted((a, b) => a.id - b.id);
  mine.forEach((k) => used.add(k.name));
  const parts = [
    `// ${purpose} One message for each kind of log event (sdk/proto/dk/options.proto: (dk.log_id), (dk.bits)).\n// Written once by tools/devtools/log-toml-to-proto.mjs from sdk/decl/log.toml; the schema is edited here.`,
    'syntax = "proto3";\n\npackage dk.log;\n\nimport "dk/options.proto";',
  ];
  if (file === 'ui' && consts.length) {
    const lines = [
      comment(['What a MENU event says the menu did: its `action`, argument 0.']),
      'enum MenuAction {',
      '  MENU_ACTION_UNSPECIFIED = 0;',
    ];
    for (const [n, v] of consts) lines.push(`  ${n} = ${v};`);
    lines.push('}');
    parts.push(lines.join('\n'));
  }
  if (file === 'machine' && guards.length) {
    const lines = [
      comment([guardDoc || 'What the DSP guard found.']),
      'enum GuardKind {',
      '  GUARD_KIND_UNSPECIFIED = 0;',
    ];
    for (const [n, v] of guards) lines.push(`  ${v} = ${n};`);
    lines.push('}');
    parts.push(lines.join('\n'));
  }
  for (const k of mine) parts.push(message(k));
  writeFileSync(join(out, `${file}.proto`), `${parts.join('\n\n')}\n`);
  written += 1;
}
const lost = kinds.filter((k) => !used.has(k.name)).map((k) => k.name);
if (lost.length) throw new Error(`kinds with no file: ${lost.join(', ')}`);

const ids = new Set(kinds.map((k) => k.id));
const gaps = [];
for (let i = 1; i <= Math.max(...ids); i += 1) if (!ids.has(i)) gaps.push(i);
writeFileSync(
  join(out, 'reserved.proto'),
  `${[
    '// The numbers of log kinds that are not in use. A retired kind keeps its number here and it is never given again.',
    'syntax = "proto3";\n\npackage dk.log;',
    `message Reserved {\n  reserved ${gaps.join(', ')};\n}`,
  ].join('\n\n')}\n`,
);
written += 1;
console.log(`wrote ${written} files, ${kinds.length} kinds`);
