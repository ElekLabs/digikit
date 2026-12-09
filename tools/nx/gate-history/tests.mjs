// Views over the per-test records (tests.jsonl, written by packages/test-support/src/test-events): the slowest tests,
// flaky tests and files that declare sharc but never used the DSP. Reports, never gate failures.
import { readFileSync, readdirSync, realpathSync } from 'node:fs';
import { join } from 'node:path';

const median = (values) => [...values].sort((a, b) => a - b)[Math.floor(values.length / 2)];
// A record of one test; the other types are per-file records (DSP use outside a test, hook failures).
const isTest = (r) => r.type !== 'unattributed' && r.type !== 'suite-error';
const keyOf = (r) => `${r.file}\0${r.name}`;
const group = (records, keyFn) => {
  const by = new Map();
  for (const r of records) by.set(keyFn(r), [...(by.get(keyFn(r)) ?? []), r]);
  return by;
};

// Test records (type 'test'), per-file records of DSP use outside any test (type 'unattributed') and hook or collection failures (type
// 'suite-error') of JSON-lines
// `texts`; torn lines and other record types are dropped.
export const parseTestRecords = (texts) =>
  texts.flatMap((text) =>
    text.split('\n').flatMap((line) => {
      if (!line.startsWith('{')) return [];
      try {
        const r = JSON.parse(line);
        return r.type === 'test' ||
          r.type === 'unattributed' ||
          r.type === 'suite-error' ||
          (r.type === undefined && r.name)
          ? [r]
          : [];
      } catch {
        return [];
      }
    }),
  );

// The slowest tests by the median duration over runs: [{ file, name, medianMs, runs }]. A cached or skipped test has no
// duration worth ranking, so only passed or failed tests count.
export const slowestTests = (records, top = 10) =>
  [
    ...group(
      records.filter((r) => (isTest(r) && r.state === 'passed') || r.state === 'failed'),
      keyOf,
    ).values(),
  ]
    .map((rs) => ({
      file: rs[0].file,
      name: rs[0].name,
      medianMs: median(rs.map((r) => r.durationMs)),
      runs: new Set(rs.map((r) => r.run)).size,
    }))
    .sort((a, b) => b.medianMs - a.medianMs)
    .slice(0, top);

// Tests that both passed and failed on the same commit and the same tree (clean, or the same dirty-tree hash), in
// different runs (or with a record of each): [{ file, name, commit, tree, passed, failed }]. Records without a commit or
// a tree mark are never compared: a dirty edit between two runs is a different tree.
export const flakyTests = (records) =>
  [
    ...group(
      records.filter((r) => isTest(r) && r.commit && r.tree && (r.state === 'passed' || r.state === 'failed')),
      (r) => `${keyOf(r)}\0${r.commit}\0${r.tree}`,
    ).values(),
  ]
    .map((rs) => ({
      file: rs[0].file,
      name: rs[0].name,
      commit: rs[0].commit,
      tree: rs[0].tree,
      passed: rs.filter((r) => r.state === 'passed').length,
      failed: rs.filter((r) => r.state === 'failed').length,
    }))
    .filter((t) => t.passed > 0 && t.failed > 0)
    .sort((a, b) => b.failed - a.failed);

// Files whose session declared sharc and whose last `lastRuns` runs show no DSP use in any test: [{ file, runs, tests }].
// Fewer than `lastRuns` runs of a file is not enough evidence. A file that used the DSP outside any test in those runs
// (hooks, a session started or reloaded in a hook, a reused runtime, concurrent tests) is not a candidate; it is listed
// by `hookDspFiles`.
const recentRuns = (rs, lastRuns) =>
  [
    ...new Set(
      rs
        .filter((r) => isTest(r))
        .toSorted((a, b) => a.start - b.start)
        .map((r) => r.run),
    ),
  ].slice(-lastRuns);

export const unusedDsp = (records, lastRuns = 3) => {
  const out = [];
  for (const [file, all] of group(records, (r) => r.file)) {
    const rs = all.filter((r) => isTest(r));
    if (!rs.some((r) => r.dspMode === 'sharc')) continue;
    const runs = recentRuns(all, lastRuns);
    if (runs.length < lastRuns) continue;
    if (all.some((r) => r.type === 'unattributed' && r.dsp?.used && runs.includes(r.run))) continue;
    const recent = rs.filter((r) => runs.includes(r.run));
    if (recent.every((r) => !r.dsp?.used)) out.push({ file, runs: runs.length, tests: recent.length });
  }
  return out.sort((a, b) => b.tests - a.tests);
};

// Files that declared sharc, show no DSP use in any test of the last `lastRuns` runs, but did use it outside a test:
// [{ file, runs, calls }]. Their DSP use cannot be pinned to a test.
export const hookDspFiles = (records, lastRuns = 3) => {
  const out = [];
  for (const [file, all] of group(records, (r) => r.file)) {
    const rs = all.filter((r) => isTest(r));
    if (!rs.some((r) => r.dspMode === 'sharc')) continue;
    const runs = recentRuns(all, lastRuns);
    const hook = all.filter((r) => r.type === 'unattributed' && r.dsp?.used && runs.includes(r.run));
    if (hook.length > 0 && !rs.some((r) => runs.includes(r.run) && r.dsp?.used))
      out.push({
        file,
        runs: new Set(hook.map((r) => r.run)).size,
        calls: [...new Set(hook.flatMap((r) => r.dsp.calls))],
      });
  }
  return out;
};

// Emulator cost of the tests (the `emu` of a record: audio seconds and DSP instruction totals), ranked by total instructions with
// the rate beside it. A test needs `minAudioS` of emulated audio to rank (a shorter one gives no usable rate). Costs of one test
// are summed per run and the median over runs is shown; the core is part of the key, since a rate across two cores compares nothing.
// Per module: the same totals over the tests whose DSP use names `load:<module>`, an upper bound for the module (the test's other
// work is in it). [{ file, name, core, audioS, insns, rate, runs }] and [{ module, core, tests, insns, audioS, rate }].
const sum = (values) => values.reduce((a, b) => a + b, 0);
const costed = (records, minAudioS) =>
  records.filter((r) => isTest(r) && r.state === 'passed' && r.emu && r.emu.audioS >= minAudioS);

export const emuCostRanking = (records, { top = 10, minAudioS = 1 } = {}) =>
  [...group(costed(records, minAudioS), (r) => `${keyOf(r)}\0${r.emu.core}`).values()]
    .map((rs) => ({
      file: rs[0].file,
      name: rs[0].name,
      core: rs[0].emu.core,
      audioS: median(rs.map((r) => r.emu.audioS)),
      insns: median(rs.map((r) => r.emu.dspInsns)),
      rate: median(rs.map((r) => r.emu.dspInsns / r.emu.audioS)),
      runs: new Set(rs.map((r) => r.run)).size,
    }))
    .sort((a, b) => b.insns - a.insns)
    .slice(0, top);

export const emuCostByModule = (records, { top = 10, minAudioS = 1 } = {}) => {
  const rows = [];
  for (const [key, rs] of group(
    costed(records, minAudioS).flatMap((r) =>
      (r.dsp?.calls ?? []).filter((c) => c.startsWith('load:')).map((c) => ({ ...r, module: c.slice(5) })),
    ),
    (r) => `${r.module}\0${r.emu.core}`,
  )) {
    const [module, core] = key.split('\0');
    const insns = sum(rs.map((r) => r.emu.dspInsns));
    const audioS = sum(rs.map((r) => r.emu.audioS));
    rows.push({ module, core, tests: rs.length, insns, audioS, rate: insns / audioS });
  }
  return rows.sort((a, b) => b.insns - a.insns).slice(0, top);
};

const gi = (n) => `${(n / 1e9).toFixed(2)} G`;

export const testsReport = (records, { top = 10, lastRuns = 3 } = {}) => {
  const lines = [`slowest tests by median over runs (${records.filter((r) => isTest(r)).length} records)`];
  for (const t of slowestTests(records, top))
    lines.push(`  ${(t.medianMs / 1000).toFixed(1).padStart(8)} s  x${t.runs}  ${t.file}  ${t.name}`);
  const cost = emuCostRanking(records, { top });
  lines.push(
    'emulator cost: DSP instructions of tests with 1 s or more of emulated audio (median over runs, rate per audio s)',
  );
  for (const t of cost)
    lines.push(
      `  ${gi(t.insns).padStart(10)}  ${gi(t.rate).padStart(9)}/s  ${t.audioS.toFixed(1).padStart(6)} s  ${t.core}  ${t.file}  ${t.name}`,
    );
  const modules = emuCostByModule(records, { top });
  lines.push('emulator cost per module (tests that loaded it; an upper bound)');
  for (const m of modules)
    lines.push(
      `  ${gi(m.insns).padStart(10)}  ${gi(m.rate).padStart(9)}/s  ${String(m.tests).padStart(4)} tests  ${m.core}  ${m.module}`,
    );
  const flaky = flakyTests(records);
  lines.push(`flaky: passed and failed on the same commit and tree (${flaky.length})`);
  for (const t of flaky.slice(0, top))
    lines.push(`  ${t.passed} ok ${t.failed} fail  ${t.commit} ${t.tree}  ${t.file}  ${t.name}`);
  const unused = unusedDsp(records, lastRuns);
  lines.push(`declared sharc, no DSP use in the last ${lastRuns} runs (${unused.length})`);
  for (const f of unused.slice(0, top)) lines.push(`  ${f.tests} tests  ${f.file}`);
  const hooks = hookDspFiles(records, lastRuns);
  lines.push(
    `DSP used only outside a test (hooks, reused runtime, concurrent tests; not a candidate) (${hooks.length})`,
  );
  for (const f of hooks.slice(0, top)) lines.push(`  ${f.file}  ${f.calls.join(', ')}`);
  return lines.join('\n');
};

// Every tests.jsonl of the worktrees' out/ (a shared out/ is read once) newer than `since`.
export const readTestFiles = (worktrees, since, fs = { readdirSync, readFileSync, realpathSync }) => {
  const seen = new Set();
  const texts = [];
  const read = (file) => {
    try {
      texts.push(fs.readFileSync(file, 'utf8'));
    } catch {
      // unreadable or gone
    }
  };
  for (const wt of worktrees) {
    let out;
    try {
      out = fs.realpathSync(join(wt, 'out'));
    } catch {
      continue;
    }
    if (seen.has(out)) continue;
    seen.add(out);
    const list = (dir) => {
      try {
        return fs.readdirSync(dir);
      } catch {
        return [];
      }
    };
    for (const d of list(join(out, 'runs/nx'))) {
      if (d.endsWith('.log')) continue;
      for (const f of list(join(out, 'runs/nx', d)))
        if (/^tests(-\d+)?\.jsonl(\.1)?$/.test(f)) read(join(out, 'runs/nx', d, f));
    }
    for (const f of list(join(out, 'test-events'))) if (/\.jsonl(\.1)?$/.test(f)) read(join(out, 'test-events', f));
  }
  return parseTestRecords(texts).filter((r) => (r.end ?? r.at) >= since);
};
