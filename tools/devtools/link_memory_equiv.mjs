#!/usr/bin/env node
// The equivalence proof of the link responder's DSP memory (`periph::dsp_shadow`): boot one device test on the SHARC and on the link responder
// and compare every DSP memory byte the link answers with what the real DSP holds.
//
//   node tools/devtools/link_memory_equiv.mjs [--out DIR] -- <the command that runs the test>
//   node tools/devtools/link_memory_equiv.mjs -- pnpm nx:pilot run core/runtime-capacity-tests:test-device--capacity--dn2 --skip-nx-cache
//
// The command runs twice, with `DIGI_DSP_FORCE=sharc` and with `DIGI_DSP_FORCE=link`, and `DIGI_DSP_PEEK_LOG` set to a file in DIR (default a
// temporary directory): the session appends every `dsp.peek` and `dsp.peek_word` the test makes, with the answer (`packages/test-support/src/session.ts`).
// Pass `--skip-nx-cache` (or run the vitest file directly): a cached result would boot nothing. The i-th read of one run is compared with the i-th of
// the other; the two runs make the same reads when the test does not branch on DSP state.
//
// Result (exit 0 when every known byte is equal and every unknown byte is accounted for):
//   mismatch  a byte the link answers differs from the SHARC's: the DSP transforms this word, so it must stay unknown on link (and its test on sharc).
//   unknown   a byte the SHARC answers and the link does not, by address range: it must be exactly the DSP-written set (effect row words 12, 14
//             and 17 and the call counter word each row's state word names); anything else is a word the ColdFire writes that the shadow misses.
// A run that stops early (a test that fails on link at its first unknown read) leaves fewer reads on the link side; the count is printed.
import { spawnSync } from 'node:child_process';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';

const argv = process.argv.slice(2);
const split = argv.indexOf('--');
const options = split < 0 ? argv : argv.slice(0, split);
const command = split < 0 ? [] : argv.slice(split + 1);
const outAt = options.indexOf('--out');
const out = outAt >= 0 ? options[outAt + 1] : fs.mkdtempSync(path.join(os.tmpdir(), 'link-memory-equiv-'));
if (command.length === 0) {
  console.error('usage: link_memory_equiv.mjs [--out DIR] -- <command that runs one device test>');
  process.exit(2);
}
fs.mkdirSync(out, { recursive: true });

/** Run the test in `mode`; the reads it made: `{ method, params, result }` in order. */
function run(mode) {
  const log = path.join(out, `peeks-${mode}.ndjson`);
  fs.rmSync(log, { force: true });
  const started = Date.now();
  const r = spawnSync(command[0], command.slice(1), {
    stdio: 'inherit',
    env: { ...process.env, DIGI_DSP_FORCE: mode, DIGI_DSP_PEEK_LOG: log },
  });
  const minutes = ((Date.now() - started) / 60000).toFixed(1);
  const reads = fs.existsSync(log)
    ? fs
        .readFileSync(log, 'utf8')
        .split('\n')
        .filter(Boolean)
        .map((line) => JSON.parse(line))
    : [];
  console.log(`${mode}: exit ${r.status}, ${reads.length} reads, ${minutes} min`);
  return { reads, status: r.status };
}

/** The bytes of one answer: a number, or null where the engine does not know the byte. */
function bytesOf(read) {
  const { method, result } = read;
  if (method === 'dsp.peek_word') {
    if (result.value === null) return [null, null, null, null];
    const b = Buffer.alloc(4);
    b.writeUInt32LE(result.value >>> 0);
    return [...b];
  }
  const out = [];
  for (let i = 0; i < result.hex.length; i += 2) {
    const pair = result.hex.slice(i, i + 2);
    out.push(pair === '??' ? null : parseInt(pair, 16));
  }
  return out;
}

const sharc = run('sharc');
const link = run('link');

const mismatches = [];
const unknown = new Map(); // address -> true, for bytes the SHARC knows and the link does not
let compared = 0;
let known = 0;
const pairs = Math.min(sharc.reads.length, link.reads.length);
for (let i = 0; i < pairs; i++) {
  const a = sharc.reads[i];
  const b = link.reads[i];
  const base = a.params.addr >>> 0;
  if (a.method !== b.method || base !== b.params.addr >>> 0) {
    console.log(
      `read ${i}: the runs diverge (${a.method} ${base.toString(16)} / ${b.method} ${(b.params.addr >>> 0).toString(16)}); the rest is not compared`,
    );
    break;
  }
  const real = bytesOf(a);
  const shadow = bytesOf(b);
  for (let k = 0; k < Math.min(real.length, shadow.length); k++) {
    compared++;
    if (shadow[k] === null) {
      if (real[k] !== null) unknown.set(base + k, true);
    } else {
      known++;
      if (real[k] !== shadow[k]) mismatches.push({ read: i, addr: base + k, real: real[k], link: shadow[k] });
    }
  }
}

/** Collapse sorted addresses into `[from, to]` runs of consecutive bytes. */
function ranges(addresses) {
  const sorted = [...addresses].sort((x, y) => x - y);
  const runs = [];
  for (const a of sorted) {
    const last = runs.at(-1);
    if (last && a === last[1] + 1) last[1] = a;
    else runs.push([a, a]);
  }
  return runs;
}
const hex = (n) => `0x${n.toString(16)}`;

console.log(`\ncompared ${compared} bytes of ${pairs} paired reads; the link knew ${known}`);
console.log(`mismatches: ${mismatches.length}`);
for (const m of mismatches.slice(0, 40))
  console.log(`  read ${m.read} ${hex(m.addr)}: sharc ${hex(m.real ?? 0)}, link ${hex(m.link)}`);
if (mismatches.length > 40) console.log(`  ... ${mismatches.length - 40} more`);
const unknownRuns = ranges(unknown.keys());
console.log(
  `unknown on link, known on sharc: ${unknown.size} bytes in ${unknownRuns.length} ranges (must be the DSP-written set)`,
);
for (const [from, to] of unknownRuns.slice(0, 60)) console.log(`  ${hex(from)}..${hex(to)} (${to - from + 1} bytes)`);
if (sharc.reads.length !== link.reads.length)
  console.log(`the runs made ${sharc.reads.length} (sharc) and ${link.reads.length} (link) reads`);
process.exit(mismatches.length === 0 && sharc.status === 0 ? 0 : 1);
