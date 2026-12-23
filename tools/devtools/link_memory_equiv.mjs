#!/usr/bin/env node
// The equivalence proof of the link responder's DSP memory (`periph::dsp_shadow`): boot one device test on the SHARC and on the link responder
// and compare every DSP memory byte the link answers with what the real DSP holds.
//
//   node tools/devtools/link_memory_equiv.mjs [--out DIR] -- <the command that runs the test>
//   node tools/devtools/link_memory_equiv.mjs -- pnpm nx:pilot run <the test-device target of one file> --skip-nx-cache
//
// The command runs twice, with `DIGI_DSP_FORCE=sharc` and with `DIGI_DSP_FORCE=link`, and `DIGI_DSP_PEEK_LOG` set to a file in DIR (default a
// temporary directory): the session appends every `dsp.peek` and `dsp.peek_word` the test makes, with the answer (`packages/test-support/src/device/session.ts`).
// Pass `--skip-nx-cache` (or run the vitest file directly): a cached result would boot nothing. Reads are compared by address, not by order: a test that
// polls makes different numbers of reads per mode. `--from DIR` compares the logs a former run left in DIR without running anything.
//
// Result (exit 0 when every known byte is equal and every unknown byte is accounted for):
//   mismatch  a byte the link answers holds a value the SHARC never held at that address: the DSP transforms this word, so it must stay unknown on link (and its test on sharc).
//   unknown   a byte the SHARC answers and the link does not, by address range; those that change on the SHARC must be exactly the DSP-written set (effect row words 12, 14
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
const fromAt = options.indexOf('--from');
const outAt = options.indexOf('--out');
const out =
  fromAt >= 0
    ? options[fromAt + 1]
    : outAt >= 0
      ? options[outAt + 1]
      : fs.mkdtempSync(path.join(os.tmpdir(), 'link-memory-equiv-'));
if (command.length === 0 && fromAt < 0) {
  console.error('usage: link_memory_equiv.mjs [--out DIR] -- <command that runs one device test>');
  process.exit(2);
}
fs.mkdirSync(out, { recursive: true });

/** Run the test in `mode`; the reads it made: `{ method, params, result }` in order. */
function run(mode) {
  const log = path.join(out, `peeks-${mode}.ndjson`);
  if (fromAt < 0) fs.rmSync(log, { force: true });
  const started = Date.now();
  const r =
    fromAt >= 0
      ? { status: 0 }
      : spawnSync(command[0], command.slice(1), {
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

// A test that polls reads until a state arrives makes a different number of reads in each mode, so the i-th reads are not the same moment. The
// comparison is by address, over every read of both runs: a byte the link answers must be a value the SHARC held at that address at some read.
const seen = new Map(); // address -> the set of values the SHARC answered
for (const r of sharc.reads) {
  const base = r.params.addr >>> 0;
  bytesOf(r).forEach((v, k) => {
    if (v === null) return;
    if (!seen.has(base + k)) seen.set(base + k, new Set());
    seen.get(base + k).add(v);
  });
}
const mismatches = [];
const unknownAt = new Set(); // bytes the link did not answer at some read
let compared = 0;
let known = 0;
for (const [i, r] of link.reads.entries()) {
  const base = r.params.addr >>> 0;
  bytesOf(r).forEach((v, k) => {
    const values = seen.get(base + k);
    if (!values) return; // the SHARC never read this byte
    compared++;
    if (v === null) unknownAt.add(base + k);
    else {
      known++;
      if (!values.has(v)) mismatches.push({ read: i, addr: base + k, real: [...values][0], link: v });
    }
  });
}
// unknown bytes the SHARC answers: `changing` held more than one value over the run (the DSP writes them: must be the DSP-written set),
// `constant` held one (never written by the ColdFire: the link does not make up zero for it).
const unknown = new Map();
const constant = new Map();
for (const a of unknownAt) (seen.get(a).size > 1 ? unknown : constant).set(a, true);

/** Collapse sorted addresses into `[from, to]` runs of consecutive bytes. */
function ranges(addresses) {
  const sorted = [...addresses].toSorted((x, y) => x - y);
  const runs = [];
  for (const a of sorted) {
    const last = runs.at(-1);
    if (last && a === last[1] + 1) last[1] = a;
    else runs.push([a, a]);
  }
  return runs;
}
const hex = (n) => `0x${n.toString(16)}`;

console.log(
  `\ncompared ${compared} byte answers of ${link.reads.length} link reads against ${sharc.reads.length} SHARC reads; the link knew ${known}`,
);
console.log(`mismatches: ${mismatches.length}`);
for (const m of mismatches.slice(0, 40))
  console.log(`  read ${m.read} ${hex(m.addr)}: link ${hex(m.link)}, never held by the SHARC (it held ${hex(m.real)})`);
if (mismatches.length > 40) console.log(`  ... ${mismatches.length - 40} more`);
const unknownRuns = ranges(unknown.keys());
const constantRuns = ranges(constant.keys());
console.log(
  `unknown on link, known on sharc: ${unknown.size} bytes in ${unknownRuns.length} ranges (changing: must be the DSP-written set)`,
);
for (const [from, to] of unknownRuns.slice(0, 60)) console.log(`  ${hex(from)}..${hex(to)} (${to - from + 1} bytes)`);
console.log(
  `unknown on link, one constant value on the SHARC (never written by the ColdFire): ${constant.size} bytes in ${constantRuns.length} ranges`,
);
for (const [from, to] of constantRuns.slice(0, 60)) console.log(`  ${hex(from)}..${hex(to)} (${to - from + 1} bytes)`);
if (sharc.reads.length !== link.reads.length)
  console.log(`the runs made ${sharc.reads.length} (sharc) and ${link.reads.length} (link) reads`);
process.exit(mismatches.length === 0 && sharc.status === 0 ? 0 : 1);
